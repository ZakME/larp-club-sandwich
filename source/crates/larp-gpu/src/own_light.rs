//! The reflections' own copy of the title's light cache, with walls for the lamps that have no shadow map.
//!
//! The light around (irradiance cache) is one set of probes: the street reads it and so do the programs that light a reflection's hits. Its
//! `CS_IrradianceCache_Shade` lets a lamp that wants a shadow map and has none shine through every wall. `crate::cell_lamps` can stop that
//! light, but in the title's own cache, where the street would change with it. So here each program that writes the probes' light runs a second time
//! behind the title's own run ([`WRITERS`]), with the views of that light alone turned to buffers of ours, and Shade with the walls. The hit
//! programs of reflections ([`lights_hits`]) and the pass of the second reflections read ours in place of the title's.
//! The title's run is as it was, and nothing of the title's is written with another value: what else these programs write
//! (Shade's and ShadeCopy's count of back faces for a probe) does not hang on the light and is the same number again.
//!
//! A buffer or picture of ours is the twin of one of the title's, known by its place ([`Key`]): the title has four sets of probes (as the SH step
//! leaves them and filtered, of this frame and of the one before) and two pictures, and turns them about from frame to frame. Nothing is copied to start with: while the first frames run ([`SEED`]) what these programs take over from the frame before is read
//! from the title's ([`Way::Before`]), and the hits read the title's. One run of the title's without ours behind it and all begins again.
//!
//! What a frame takes: Shade, the two copies, the SH step and its filter once more. By night alone, only while there are lamps in the rays' list
//! that want a map and have none ([`set_lamps`]), and not with `own_light 0` in `live/switch.txt`: then nothing here is read, and a few frames later
//! ([`STOP`]) nothing runs.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::num::NonZeroU32;
use std::sync::{Mutex, MutexGuard};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_R11G11B10_FLOAT, DXGI_SAMPLE_DESC};

use crate::descriptor::View;
use crate::descriptor::host::HostHeap;

/// What of ours a program is shown in place of an entry of one of its tables: bits 0-23 the view heap's slot, 24-29 the entry, 30 which of
/// the two tables, 31 set. (A list's state holds two of them for every dispatch.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown(NonZeroU32);

impl Shown {
    fn new(place: &Place, slot: u32) -> Option<Self> {
        let fits = slot < 1 << 24 && place.entry < 1 << 6 && place.table < 2;
        NonZeroU32::new(1 << 31 | u32::from(place.table) << 30 | u32::from(place.entry) << 24 | slot).filter(|_| fits).map(Self)
    }

    pub(crate) fn table(self) -> u8 {
        (self.0.get() >> 30 & 1) as u8
    }

    pub(crate) fn entry(self) -> usize {
        (self.0.get() >> 24 & 63) as usize
    }

    pub(crate) fn slot(self) -> u32 {
        self.0.get() & 0xff_ffff
    }
}

/// Of one program.
pub(crate) type Views = [Option<Shown>; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Reads what was there before this frame's runs: ours once it is whole, else the title's.
    Before,
    /// Reads what one of the programs before it in the frame wrote: always ours.
    Now,
    /// Writes some of the probes.
    Some,
    /// Writes all the others or all: from then on ours is whole.
    Whole,
}

struct Place {
    table: u8,
    entry: u16,
    way: Way,
}

const fn at(table: u8, entry: u16, way: Way) -> Place {
    Place { table, entry, way }
}

/// The programs that write the probes' light, in the order they run in, and where the light is in their tables.
const WRITERS: [(&str, &[Place]); 5] = [
    // CS_IrradianceCache_Shade: a second bounce from the probes, into the picture of the rays' light (8 x 8 a probe).
    (SHADE, &[at(0, 32, Way::Before), at(1, 13, Way::Some)]),
    // CS_IrradianceCache_ShadeCopy: the probes have new numbers every frame, the light goes along.
    ("655606bde02cfb00", &[at(1, 1, Way::Before), at(1, 3, Way::Whole)]),
    // CS_IrradianceCache_RadianceCopy: the same for the picture.
    ("d1644714f77a1cc1", &[at(1, 1, Way::Before), at(1, 2, Way::Whole)]),
    // CS_IrradianceCache_IntegrateIrradianceSH: from the picture to 27 numbers a probe.
    ("0a5d4f9047b3dce4", &[at(1, 2, Way::Now), at(1, 3, Way::Some)]),
    // CS_IrradianceCache_SpatialFilter_Separable: the last, along one axis after the other. The hits read what the third wrote.
    ("24da8a76ee9d2bda", &[at(1, 2, Way::Now), at(1, 5, Way::Whole)]),
];
const SHADE: &str = "a53a7977fe762268";
/// The probes in the first table of a hit program, and of the second reflections' pass.
const HIT: Place = at(0, 20, Way::Before);
const SECOND: Place = at(0, 11, Way::Before);

/// So many whole frames of ours behind the title's before anything reads what they left.
const SEED: u32 = 3;
/// Buffers and pictures of ours at most: the six, and room for some new ones when a game is loaded.
const MOST: usize = 10;
/// The view heap's slots never handed out (`crate::descriptor::host`, past the second reflections'): two for each.
pub(crate) const SLOTS: u32 = 2 * MOST as u32;
/// A twin not used for so many frames may stand for another of the title's: no list on the card reads it.
const REST: u64 = 16;

/// Which of the title's: its place, and its kind (a buffer's bytes, a picture's size and format).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    place: u64,
    shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Buffer(u64),
    Picture(u64, u32, i32),
}

struct Twin<R> {
    key: Key,
    whole: bool,
    used: u64,
    resource: R,
    /// The view heaps that show it.
    heaps: Vec<u64>,
}

/// What is kept of the twins, apart from the card (`R`: what a twin is on it).
struct Book<R> {
    twins: Vec<Twin<R>>,
    /// Whole frames in a row, [`SEED`] at most.
    chains: u32,
    /// Which of [`WRITERS`] ran since the filter of the frame before, or the filter alone.
    ran: u8,
    failed: bool,
}

impl<R> Book<R> {
    const fn new() -> Self {
        Self { twins: Vec::new(), chains: 0, ran: 0, failed: false }
    }

    fn ready(&self) -> bool {
        self.chains >= SEED && !self.failed
    }

    /// The title wrote its light and ours did not follow, or nothing is asked for: all begins again.
    fn lost(&mut self) {
        self.chains = 0;
        self.ran = 0;
        self.twins.iter_mut().for_each(|t| t.whole = false);
    }

    /// The twin of `key`, as `way` has use for it: none is the title's own. `make` makes one.
    fn twin(&mut self, key: Key, way: Way, frame: u64, make: impl FnOnce() -> Option<R>) -> Result<Option<usize>, ()> {
        if self.failed {
            return Err(());
        }
        let found = self.twins.iter().position(|t| t.key == key);
        let i = match (found, way) {
            (Some(i), Way::Before) => return Ok((self.ready() && self.twins[i].whole).then(|| self.use_it(i, frame))),
            (None, Way::Before) => return Ok(None),
            (Some(i), _) => i,
            // Nothing before it in this frame wrote it.
            (None, Way::Now) => return Err(()),
            (None, _) => {
                let rested = self.twins.iter().position(|t| t.key.shape == key.shape && t.used + REST < frame);
                if let Some(i) = rested {
                    self.twins[i].key = key;
                    self.twins[i].whole = false;
                    i
                } else if let Some(resource) = (self.twins.len() < MOST).then(make).flatten() {
                    self.twins.push(Twin { key, whole: false, used: frame, resource, heaps: Vec::new() });
                    self.twins.len() - 1
                } else {
                    self.failed = true;
                    return Err(());
                }
            }
        };
        Ok(Some(self.use_it(i, frame)))
    }

    fn use_it(&mut self, i: usize, frame: u64) -> usize {
        self.twins[i].used = self.twins[i].used.max(frame);
        i
    }

    /// Writer `which` has run with the twins `wrote` (those it leaves whole).
    fn wrote(&mut self, which: usize, wrote: &[usize]) {
        for &i in wrote {
            self.twins[i].whole = true;
        }
        // (The filter runs three times, for each axis.)
        const LAST: u8 = 1 << (WRITERS.len() - 1);
        if 1 << which != LAST {
            self.ran = self.ran & !LAST | 1 << which;
        } else if self.ran != LAST {
            // Shade and the SH step may have nothing to do, but they are sent all the same.
            self.chains = if self.ran == LAST - 1 { (self.chains + 1).min(SEED) } else { 0 };
            self.ran = LAST;
        }
    }
}

static BOOK: Mutex<Book<ID3D12Resource>> = Mutex::new(Book::new());
/// Whether the programs that write run a second time, as of the last frame's start ([`set_lamps`]).
static ON: AtomicBool = AtomicBool::new(false);
/// Frames for which they still do once nobody asks for it, and whether the hits may read ours: 0 is off, [`STOP`] is asked for.
static LEFT: AtomicU32 = AtomicU32::new(0);
/// The title records the hits' programs beside those that write the light and not after them (measured). So the hits stop first: those of a frame on
/// its way that were already shown ours find it written, and not with the numbers the probes had two frames before.
const STOP: u32 = 4;
/// The hits read ours.
static READY: AtomicBool = AtomicBool::new(false);
/// Nothing of ours was written since all began again.
static CLEAN: AtomicBool = AtomicBool::new(true);
/// Frames for which the lamps last seen count.
static LAMPS: AtomicU32 = AtomicU32::new(0);
const LAMPS_LAST: u32 = 600;

fn book() -> MutexGuard<'static, Book<ID3D12Resource>> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

/// `switch`: what the live controls say of `own_light`; `title`: of `cell_lamps`, with which the title's own cache has the walls.
fn wanted(night: bool, lamps: bool, switch: Option<i64>, title: Option<i64>) -> bool {
    night && lamps && switch.is_none_or(|n| n > 0) && !title.is_some_and(|n| n > 0)
}

/// Whether the lamps of the rays' list are worth a look (`larp-hle`).
pub fn asked() -> bool {
    crate::mirror::night() && crate::live::switch("own_light").is_none_or(|n| n > 0)
}

/// Once a frame, on the thread that sets it up: how many lamps of the rays' list want a shadow map and have none; none where the list is
/// not whole just now.
pub fn set_lamps(without: Option<u32>) {
    match without {
        Some(n) if n > 0 => LAMPS.store(LAMPS_LAST, Relaxed),
        _ => _ = LAMPS.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1)),
    }
    let asked = wanted(crate::mirror::night(), LAMPS.load(Relaxed) > 0, crate::live::switch("own_light"), crate::live::switch("cell_lamps"));
    let left = left(LEFT.load(Relaxed), asked);
    LEFT.store(left, Relaxed);
    if left < STOP {
        READY.store(false, Relaxed);
    }
    if ON.swap(left > 0, Relaxed) != (left > 0) {
        tracing::debug!(on = left > 0, "the reflections' own light cache");
    }
}

/// [`LEFT`] a frame on.
fn left(was: u32, asked: bool) -> u32 {
    if asked { STOP } else { was.saturating_sub(1) }
}

pub(crate) fn on() -> bool {
    ON.load(Relaxed)
}

/// Which of [`WRITERS`] `hash` is.
pub(crate) fn writer(hash: &str) -> Option<usize> {
    WRITERS.iter().position(|w| w.0 == hash)
}

/// The forms of `CS_RaytracingResolve` that light what a reflection's ray hit, by the mark behind the name: 339 programs of the title's.
/// Each material has one of them, one for the street's probes (ae7b7f3c, c5cb017e, a26571a0, a463d683, bfd1648e, c6735e5f) and one for the cache's
/// own rays, and which three marks they have hangs on its layers.
#[rustfmt::skip]
const FORMS: [&str; 6] = [
    "b1139868", // one layer, 244, and our own copies of some (`larp-hle`, `rtultra/paint.rs`): their hashes are other ones, their names are not
    "18a17e12", // two and four layers, 38
    "a8cec51c", // the big four layer one of roads, ground and houses, 23
    "f1ab080b", // cars, 20
    "21a3730e", // hair and what has its light in its corners, 12, and the one for what has no program
    "a56bfb9c", // far plants' cards
];

/// Whether the program in `container` lights what a reflection's ray hit. By name, for our own copies have new hashes whenever their words change.
pub(crate) fn lights_hits(container: &[u8]) -> bool {
    let name = crate::cullfirst::program_name(container).unwrap_or_default();
    let name = name.rsplit(':').next().unwrap_or(name);
    name.strip_prefix("CS_RaytracingResolve_").or(name.strip_prefix("CS_DummyResolve_")).is_some_and(|form| FORMS.contains(&form))
}

fn reader(hash: &str, lights_hits: bool) -> Option<&'static Place> {
    if hash == crate::mirror::PASS {
        return Some(&SECOND);
    }
    lights_hits.then_some(&HIT)
}

/// Whether a program's tables may be other than the title's now: they are made at every bind then.
pub(crate) fn is_program(hash: &str, lights_hits: bool) -> bool {
    on() && writer(hash).is_some() || READY.load(Relaxed) && reader(hash, lights_hits).is_some()
}

/// What a program that reads the light for reflections is shown; nothing for any other. `view`: what a table's entry names.
pub(crate) fn read(hash: &str, lights_hits: bool, heap: &HostHeap, view: impl Fn(u8, u16) -> Option<View>) -> Views {
    let mut views = Views::default();
    if !on() || !READY.load(Relaxed) {
        return views;
    }
    let Some(place) = reader(hash, lights_hits) else { return views };
    if let Some(key) = view(place.table, place.entry).as_ref().and_then(key) {
        let mut book = book();
        if let Ok(Some(i)) = book.twin(key, place.way, crate::frame::current(), || None) {
            views[0] = shown(&mut book, i, heap, place);
        }
    }
    views
}

/// What the second run of writer `which` is shown, and which twins it leaves whole; none if it cannot run.
pub(crate) fn write(which: usize, heap: &HostHeap, view: impl Fn(u8, u16) -> Option<View>) -> Option<(Views, Vec<usize>)> {
    let (mut views, mut whole) = (Views::default(), Vec::new());
    CLEAN.store(false, Relaxed);
    let mut book = book();
    for (to, place) in views.iter_mut().zip(WRITERS[which].1) {
        let seen = view(place.table, place.entry)?;
        let key = key(&seen)?;
        if let Some(i) = book.twin(key, place.way, crate::frame::current(), || make(&key)).ok()? {
            *to = Some(shown(&mut book, i, heap, place)?);
            if place.way == Way::Whole {
                whole.push(i);
            }
        }
    }
    Some((views, whole))
}

/// Writer `which` ran behind the title's.
pub(crate) fn wrote(which: usize, whole: &[usize]) {
    let mut book = book();
    book.wrote(which, whole);
    let ready = book.ready() && LEFT.load(Relaxed) == STOP;
    if READY.swap(ready, Relaxed) != ready {
        tracing::info!(ready, twins = book.twins.len(), "reflections read a light cache of their own, with walls for lamps without a shadow map");
    }
}

/// A writer of the title's ran and ours did not.
pub(crate) fn lost() {
    if !CLEAN.swap(true, Relaxed) {
        READY.store(false, Relaxed);
        book().lost();
    }
}

/// The name of what a view shows, a buffer's part or a picture.
fn key(view: &View) -> Option<Key> {
    if let Some((place, bytes)) = crate::descriptor::host::buffer_range(view) {
        return (place != 0 && bytes > 0).then_some(Key { place, shape: Shape::Buffer(bytes) });
    }
    let texture = crate::rr_layers::texture_of(view)?;
    let (View::Shader(place, _) | View::Unordered(place, _, _)) = view else { return None };
    // SAFETY: a plain query of a live texture.
    let d = unsafe { texture.GetDesc() };
    // (The views of ours take the picture's own format, so it must be the one it has in build 1.0.2.1.)
    (d.Format == DXGI_FORMAT_R11G11B10_FLOAT && d.MipLevels == 1 && d.DepthOrArraySize == 1).then_some(Key { place: *place as u64, shape: Shape::Picture(d.Width, d.Height, d.Format.0) })
}

fn make(key: &Key) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let made = match key.shape {
        Shape::Buffer(bytes) => host.uav_buffer(crate::hostmem::Pool::RayTracing, bytes),
        Shape::Picture(width, height, format) => picture(&host.device, width, height, DXGI_FORMAT(format))
            .inspect_err(|e| tracing::warn!("no light cache of their own for reflections: {e}"))
            .ok(),
    }?;
    crate::host::name(&made, || "layer: the reflections' own light cache".to_owned());
    Some(made)
}

/// A picture any program may read and write with no change of its layout between (it is always in the common one, as a buffer is): the waits
/// between the runs are all it needs.
fn picture(device: &ID3D12Device, width: u64, height: u32, format: DXGI_FORMAT) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: width,
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made) }
        .map_err(|e| format!("a picture of {width}x{height} could not be made ({e})"))?;
    let made = made.ok_or("a picture could not be made")?;
    crate::hostmem::committed(crate::hostmem::Pool::RayTracing, &heap, &made);
    Ok(made)
}

/// Where `heap` shows twin `i` for `place`. Its slots are written once, before the first program that reads them, and stand for the run.
fn shown(book: &mut Book<ID3D12Resource>, i: usize, heap: &HostHeap, place: &Place) -> Option<Shown> {
    let first = heap.first_single() + crate::descriptor::host::OWN_LIGHT + 2 * i as u32;
    let twin = &mut book.twins[i];
    if !twin.heaps.contains(&heap.paging_id()) {
        match twin.key.shape {
            Shape::Buffer(bytes) => {
                heap.raw_at(first, &twin.resource, 0, bytes);
                heap.raw_uav_at(first + 1, &twin.resource, 0, bytes);
            }
            Shape::Picture(..) => heap.own_picture_at(first, &twin.resource),
        }
        twin.heaps.push(heap.paging_id());
    }
    Shown::new(place, first + u32::from(matches!(place.way, Way::Some | Way::Whole)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn buffer(place: u64) -> Key {
        Key { place, shape: Shape::Buffer(1_835_008) }
    }
    const fn picture_at(place: u64) -> Key {
        Key { place, shape: Shape::Picture(1280, 2560, 10) }
    }

    /// A frame of the title's as it was seen at nvilla: the raw probes, the filtered ones and the picture `from` and `to`; what each read is given.
    fn frame(book: &mut Book<u32>, n: u64, from: [Key; 3], to: [Key; 3]) -> Vec<Option<usize>> {
        let mut given = Vec::new();
        let runs = [
            (0, [from[1], to[2]]),
            (1, [from[0], to[0]]),
            (2, [from[2], to[2]]),
            (3, [to[2], to[0]]),
            (0, [from[1], to[2]]),
            (3, [to[2], to[0]]),
            (4, [to[0], to[1]]),
            (4, [to[1], from[0]]),
            (4, [from[0], to[1]]),
        ];
        for (which, keys) in runs {
            let mut whole = Vec::new();
            for (key, place) in keys.iter().zip(WRITERS[which].1) {
                let i = book.twin(*key, place.way, n, || Some(0)).unwrap();
                match place.way {
                    Way::Before | Way::Now => given.push(i),
                    Way::Whole => whole.extend(i),
                    Way::Some => assert!(i.is_some()),
                }
            }
            book.wrote(which, &whole);
        }
        given
    }

    #[test]
    fn it_starts_from_the_titles_and_goes_on_with_its_own() {
        let mut book = Book::new();
        let (a, b) = ([buffer(0x1000), buffer(0x2000), picture_at(1)], [buffer(0x3000), buffer(0x4000), picture_at(2)]);
        for n in 0..u64::from(SEED) {
            assert!(!book.ready());
            let (from, to) = if n % 2 == 0 { (a, b) } else { (b, a) };
            let given = frame(&mut book, n, from, to);
            // Shade's bounce and both copies read the title's; the SH step and the filter ours.
            assert_eq!(given.iter().map(Option::is_some).collect::<Vec<_>>(), [false, false, false, true, false, true, true, true, true]);
        }
        assert!(book.ready());
        let given = frame(&mut book, 3, b, a);
        assert!(given.iter().all(Option::is_some));
        assert_eq!(book.twins.len(), 6);
        // A run without ours.
        book.lost();
        assert!(!book.ready());
        assert_eq!(frame(&mut book, 4, a, b)[1], None);
    }

    #[test]
    fn a_frame_with_a_run_missing_does_not_count() {
        let mut book: Book<u32> = Book::new();
        for which in [0, 1, 3, 4, 4, 4] {
            book.wrote(which, &[]);
        }
        assert_eq!(book.chains, 0);
        for _ in 0..5 {
            for which in [0, 1, 2, 3, 0, 3, 4, 4, 4] {
                book.wrote(which, &[]);
            }
        }
        assert_eq!(book.chains, SEED);
    }

    #[test]
    fn new_places_take_rested_twins_and_too_many_end_it() {
        let mut book = Book::new();
        for k in 0..MOST as u64 {
            assert_eq!(book.twin(buffer(k + 1), Way::Whole, 100, || Some(0)), Ok(Some(k as usize)));
        }
        assert_eq!(book.twin(buffer(99), Way::Whole, 100 + REST + 1, || None), Ok(Some(0)));
        assert_eq!(book.twin(buffer(1), Way::Before, 200, || None), Ok(None));
        assert_eq!(book.twin(picture_at(5), Way::Whole, 200, || Some(0)), Err(()));
        assert!(book.failed);
        assert_eq!(book.twin(buffer(99), Way::Whole, 201, || Some(0)), Err(()));
    }

    #[test]
    fn by_night_with_such_lamps_and_not_twice() {
        assert!(wanted(true, true, None, None));
        assert!(wanted(true, true, Some(1), Some(0)));
        assert!(!wanted(false, true, Some(1), None));
        assert!(!wanted(true, false, Some(1), None));
        assert!(!wanted(true, true, Some(0), None));
        assert!(!wanted(true, true, None, Some(1)));
    }

    #[test]
    fn the_hits_stop_before_the_writers() {
        assert_eq!(left(0, false), 0);
        assert_eq!(left(0, true), STOP);
        let mut n = left(STOP, false);
        assert!(n < STOP && n > 0, "written still, read no more");
        for _ in 0..STOP {
            n = left(n, false);
        }
        assert_eq!(n, 0);
        assert_eq!(left(1, true), STOP);
    }

    #[test]
    fn the_readers_are_the_reflections_alone() {
        assert_eq!(reader("d43289c11944a7a1", true).map(|p| (p.table, p.entry)), Some((0, 20)));
        assert_eq!(reader(crate::mirror::PASS, false).map(|p| (p.table, p.entry)), Some((0, 11)));
        for place in WRITERS.iter().flat_map(|w| w.1).chain([&HIT, &SECOND]) {
            let shown = Shown::new(place, 0xf_4242).unwrap();
            assert_eq!((shown.table(), shown.entry(), shown.slot()), (place.table, usize::from(place.entry), 0xf_4242));
        }
        // The street's probes' rays, the cache's own programs.
        for hash in ["230256e20bfd61ab", "d9efdb70d39c1c86", "46539424133f9b74", "29be03ccaa4e353a", SHADE, "5a51983c7d66607b"] {
            assert!(reader(hash, false).is_none(), "{hash}");
        }
        assert_eq!(writer("5a51983c7d66607b"), None, "the title's own look at what has changed runs once");
    }

    #[test]
    fn every_materials_program_for_reflections_and_none_of_the_streets() {
        let lights = |name: &str| lights_hits(format!("\0\0{name}_Wrapped\0HASH").as_bytes());
        for form in ["b1139868", "18a17e12", "a8cec51c", "f1ab080b", "21a3730e", "a56bfb9c"] {
            assert!(lights(&format!("CS_RaytracingResolve_{form}")) && lights(&format!("standard:CS_RaytracingResolve_{form}")), "{form}");
        }
        assert!(lights("CS_DummyResolve_21a3730e"));
        // The street's probes' and the cache's own.
        for form in ["ae7b7f3c", "c5cb017e", "a26571a0", "a463d683", "bfd1648e", "c6735e5f", "f21e9178", "14a87528", "c2566347", "0db46314", "dcbebc34"] {
            assert!(!lights(&format!("CS_RaytracingResolve_{form}")) && !lights(&format!("CS_DummyResolve_{form}")), "{form}");
        }
        assert!(!lights("CS_IrradianceCache_Shade_823aad37") && !lights_hits(b""));
    }

    /// With the title's containers in the folder `LARP_HIT_CONTAINERS`, each named by its hash and its program's mark: `<hash>.<mark>.bin`.
    #[test]
    #[ignore = "needs the title's programs"]
    fn the_real_containers_are_told_apart() {
        let folder = std::env::var("LARP_HIT_CONTAINERS").expect("LARP_HIT_CONTAINERS");
        let (mut ours, mut others) = (0, 0);
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let form = name.split('.').nth(1).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(blake3::hash(&bytes).to_hex()[..16], name[..16]);
            assert_eq!(lights_hits(&bytes), FORMS.contains(&form), "{name}");
            *(if lights_hits(&bytes) { &mut ours } else { &mut others }) += 1;
        }
        println!("{ours} light reflections' hits, {others} do not");
    }
}
