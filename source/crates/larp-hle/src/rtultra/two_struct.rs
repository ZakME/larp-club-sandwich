//! (local) The title's own plants beside ours, so that the street's rays meet the ones they always did (`larp_gpu::two_struct`). Read in
//! build 1.0.2.1 (b99f876b).
//!
//! One list goes into the title's main ray-tracing structure, for all of its rays. Our plants in it ([`super::plants`]: the picture's models,
//! all of them, farther out) made the street darker, as its light probes and light cache trace the same one. With `two_struct` on, the title's fill
//! runs twice into the same list:
//!
//! - first over the plants alone, as the title would have them: the versions it gathered, its models for rays, its own distances and
//!   sizes ([`lod::stock`]), and its table that keeps one plant in five by five metres
//!   ([`Cells`]). The sun's structure takes its plants from this run too;
//! - then over everything, with ours.
//!
//! Then every instance gets a mark that says whose it is ([`mark`]): plants of the first run only the title's, of the second only ours, grass
//! only ours, all else for both. The host makes two structures of that. A bent plant is a structure the title builds itself and finds again in the
//! next frame by a key, which is the same for both models of one plant: in the first run the key has one bit turned ([`KEY_AT`]).
//!
//! Where the list gets full, the far stand-ins that are the same in both stay in it once ([`CARDS_TOO`]): countryside has 12,000 of them, two
//! instances each. The title's then has some more than one in five by five metres; nothing else is different.
//!
//! Bending a plant is a build, and the title has room for 2,048 in a frame, people and vehicles among them: what comes last there stands still, or
//! is missing. Both runs bend every plant near enough for the sun's structure, so a forest would ask for twice its plants. The first run only gets
//! what the rest did not need in the last frame ([`budget`]), the nearest plants first; its other plants stand still in the street's structure and
//! the sun's.
//!
//! All else is there once, for both. What only the rows of the menu let in, smaller in the view than the title takes, is ours alone ([`Small`]): a
//! mark costs no instance and no build. Still ours in the street's structure: which of its models a thing has and how it stands, cables past the
//! title's 64 m; and the title only gets plants we let it gather, small ones that it would have left out with them.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use larp_gpu::two_struct::{ADDRESS, MARK, OURS, SOLID, TITLES};

use super::fixes::left_stock;
use super::plants::{CAMERA, ENTRY, FILL, FILL_CALL, FRAME, LISTS, TOO_MANY, handler, nearest};
use super::{lod, read, ultra_plus, write};

/// Where the function for things that bend has the key of one in r14 and looks for it: `mov edx, [title+0x840d8a8]`. rax is loaded
/// right behind it, and the flags are not read.
const KEY_AT: (usize, [u8; 6]) = (0x0326_9FB3, [0x8b, 0x15, 0xef, 0x38, 0x1a, 0x05]);
const KEY_LOADS: usize = 0x0840_D8A8;

/// Of a structure: how many its list of instances has room for, how many are in it, where; how many are in each part of it, and how
/// many parts there are.
const ROOM: usize = 0x20;
const COUNT: usize = 0x24;
const INSTANCES: usize = 0x28;
const PART_COUNTS: usize = 0x38;
const PARTS: usize = 0x10C;
/// The bits of the models it takes ([`super::plants::MODELS`]), and the title's.
const MODEL_BITS: usize = 0xF0;
const TITLES_MODELS: u32 = 0x2001;
/// Its table of plants kept ([`Cells`]): how many, where.
const CELLS: (usize, usize) = (0xCC, 0xD0);
/// Whether something else is put in at the end of a fill.
const AT_THE_END: usize = 0x11C;
/// The settings a fill reads: a copy of the ones the level function wrote.
const FILL_SETTINGS: usize = 0x2B0;
/// In them, how far plants go, and the side of the squares that keep one of them.
const PLANTS_FAR: usize = 0x40;
const CELL: usize = 0x4C;

/// Of an instance in the list: its bytes; the word with its place in a batch, its record and its mask; its geometry's address.
const INSTANCE: usize = 0x60;
const ID: usize = 0x40;
const GEOMETRY: usize = 0x50;
/// The mask of our grass ([`super::grass`]).
const GRASS: u32 = 0x02;
/// Records an instance can name; the last is "none".
const RECORDS: u32 = (1 << 14) - 1;
/// In an entry's word: it goes into the sun's structure too.
const FOR_THE_SUN: u64 = 1 << 15;

/// Instances of the near world from which stand-ins that are the same for both are not put in twice, and up to which they are again. (The
/// title's numbers for them end at 32,767, and [`super::lod`] makes rows give way from 85 %.)
const FULL: u32 = 24_000;
const FREE: u32 = 17_000;
/// Fills it stays so at least: with them in again the list may be full again.
const STAYS: u32 = 1_000;
/// How many structures are built in a frame, and the corners of what bends in them: how many there are now, and for the corners, room for how many.
const BUILDS: usize = 0x0840_D8EC;
const CORNERS: usize = 0x0840_D90C;
const CORNER_ROOM: usize = 0x0842_07DC;
/// Fills until they may go in twice, 0 where they do.
static CARDS_TOO: AtomicU32 = AtomicU32::new(0);

static BASE: AtomicUsize = AtomicUsize::new(0);
/// Whether plants have the picture's models for rays.
static MODELS: AtomicBool = AtomicBool::new(false);
/// What the title's code turns in the key ([`KEY_AT`]): 0, and 1 in the first run.
static KEY: AtomicU64 = AtomicU64::new(0);
type RanWith = ([Vec<[u64; ENTRY / 8]>; 2], Cells);
/// Those of the last frames: nothing of the title's was seen to look at them after a fill, and this is in case.
static KEPT: Mutex<VecDeque<RanWith>> = Mutex::new(VecDeque::new());
const KEEP: usize = 4;
/// The first run of the fill that is going on.
static FIRST: Mutex<Option<First>> = Mutex::new(None);

pub(super) fn models(installed: bool) {
    MODELS.store(installed, Relaxed);
}

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    if left_stock("twostruct") {
        return;
    }
    // SAFETY: a whole instruction entered at its first byte only; the stub loads the same register.
    match unsafe { larp_loader::call_stub(base + KEY_AT.0, &KEY_AT.1, &key_stub(KEY.as_ptr() as usize, base + KEY_LOADS)) } {
        Ok(()) => BASE.store(base, Relaxed),
        Err(e) => tracing::warn!("reflections have no ray structure of their own: title+{:#x}: {e}", KEY_AT.0),
    }
}

/// [`KEY_AT`], with r14 turned by what is at `key`.
fn key_stub(key: usize, loads: usize) -> Vec<u8> {
    let mut c = vec![0x48, 0xb8]; // mov rax, key
    c.extend((key as u64).to_le_bytes());
    c.extend([0x4c, 0x33, 0x30]); // xor r14, [rax]
    c.extend([0x48, 0xb8]); // mov rax, what the title loads
    c.extend((loads as u64).to_le_bytes());
    c.extend([0x8b, 0x10, 0xc3]); // mov edx, [rax]; ret
    c
}

/// A set of records.
struct Records(Vec<u64>);

impl Records {
    fn none() -> Records {
        Records(vec![0; (RECORDS as usize + 1) / 64])
    }

    fn insert(&mut self, record: u16) {
        self.0[usize::from(record) / 64] |= 1 << (record % 64);
    }

    fn remove(&mut self, record: u16) {
        self.0[usize::from(record) / 64] &= !(1 << (record % 64));
    }

    fn contains(&self, record: u16) -> bool {
        self.0[usize::from(record) / 64] >> (record % 64) & 1 != 0
    }

    fn iter(&self) -> impl Iterator<Item = usize> {
        (0..=RECORDS as u16).filter(|r| self.contains(*r)).map(usize::from)
    }
}

/// The plants of a structure's lists, as the title gathered them.
pub(super) struct Plants {
    settings: lod::Settings,
    /// Their entries, for each list, and where each was.
    lists: [Vec<[u64; ENTRY / 8]>; 2],
    at: [Vec<usize>; 2],
    records: Records,
    stand_ins: Records,
    small: Small,
}

/// Which of the things for both the title would have left out: it takes what is seen under some angle, by the radius of the whole and the distance
/// of its middle (`title+0x55ab4f0`), or for what is placed in batches by each one's own (`title+0x3264d4e`); the rows let in more.
///
/// A lamp is one thing with all of its glasses: the two heads of a signal are 4 m apart, and the title goes by the size of both. Compared with
/// the title's own list at four places by day and by night: this names 98 of 100 it has not, and 1 of 100 it has.
struct Small {
    /// By record; nothing of plants, cables and what has none.
    things: Vec<Thing>,
    /// The tangents of the title's angle, and of what ours leaves nothing under: [`THING`]s, all else. `None` where ours is no smaller.
    angles: Option<[f32; 3]>,
}

/// What is drawn under one record: its kind, its middle and its radius, 0 for nothing.
#[derive(Clone, Copy, Default)]
struct Thing {
    kind: u8,
    sphere: [f32; 4],
}

/// A draw handler's radius where it is placed in batches, and those kinds; of what it draws, the middle and the radius.
const RADIUS: usize = 0x25C;
const BATCHES: [u8; 3] = [6, 8, 27];
const SPHERE: usize = 0x20;
/// Kinds: people, whose drawable is larger than they are; vehicles; cables, whose place their instance does not say.
const PERSON: u8 = 0;
const PERSONS_RADIUS: f32 = 1.0;
const CABLE: u8 = 2;
/// The mask of a person's own instances, and all masks things have. What has another is not of the list gathered (some 4,000 of the city downtown): its
/// record is 0, which is that of the first thing in the list.
const PEOPLE: u32 = 0x80;
const THINGS: [u32; 5] = [0x04, 0x20, 0x40, 0x60, PEOPLE];
/// Where the angles are in the settings; all the title's are the same number, so the smallest is taken where a level has others.
const ANGLES: [usize; 10] = [0x04, 0x08, 0x0C, 0x10, 0x14, 0x18, 0x1C, 0x28, 0x30, 0x34];
/// Of them those of things that move or break and the map's small ones, which may be far finer than the others ([`lod`]), and the kinds that these
/// let in. What else is as small is in with something larger, for the title as well: a scooter's wheels, the chain of a gate, a weapon, stand-ins.
const FINE: [usize; 4] = [0x08, 0x0C, 0x28, 0x30];
const THING: [u8; 4] = [7, 15, 19, 20];
/// Past this, in metres, only batches: the stand-ins of bridges, cranes and the like out there are in whatever their angle.
const SINGLE: f32 = 600.0;

fn square(v: [f32; 3]) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

impl Small {
    fn new(titles: &lod::Settings, ours: &lod::Settings) -> Small {
        let least = |s: &lod::Settings, but: &[usize]| {
            ANGLES.iter().filter(|at| !but.contains(at)).map(|at| f32::from_bits(s[at / 4])).fold(f32::INFINITY, f32::min)
        };
        let (titles, others, ours) = (least(titles, &[]), least(ours, &FINE), least(ours, &[]));
        let angles = (ours > 0.0 && ours < titles && titles < 45.0).then(|| [titles, ours * 0.9, others * 0.9].map(|a| a.to_radians().tan()));
        Small { things: vec![Thing::default(); RECORDS as usize + 1], angles }
    }

    /// Notes what record `record` draws.
    ///
    /// # Safety
    /// `h` is its draw handler, up to date for the frame being made.
    unsafe fn note(&mut self, record: u16, kind: u8, h: usize) {
        if self.angles.is_none() {
            return;
        }
        // SAFETY: by contract; the title reads the same in the fill.
        let sphere = unsafe {
            if BATCHES.contains(&kind) {
                [0.0, 0.0, 0.0, read(h, RADIUS)]
            } else {
                match read::<usize>(h, handler::DRAWABLE) {
                    0 => return,
                    drawable => read(drawable, SPHERE),
                }
            }
        };
        self.things[usize::from(record)] = Thing { kind, sphere };
    }

    /// For each instance, whether the title would have left it out.
    ///
    /// # Safety
    /// `list` has `count` instances, just filled.
    unsafe fn ours(&self, list: usize, count: usize) -> Vec<bool> {
        let mut is = vec![false; count];
        let Some([titles, ours, others]) = self.angles.map(|a| a.map(|a| a * a)) else { return is };
        // What is not placed in batches goes by the whole: its instances, each record's largest, and of each lamp the box around the middles of
        // its glasses with the largest of their radii.
        let mut single = Vec::with_capacity(count / 4);
        let mut most = vec![0f32; self.things.len()];
        let mut lamps: HashMap<usize, ([[f32; 3]; 2], f32)> = HashMap::new();
        for (i, is) in is.iter_mut().enumerate() {
            let at = list + i * INSTANCE;
            // SAFETY: by contract.
            let id = unsafe { read::<u32>(at, ID) };
            let record = (id >> 10 & RECORDS) as usize;
            let Thing { kind, sphere: s } = self.things[record];
            if s[3].is_nan() || s[3] <= 0.0 || !THINGS.contains(&(id >> 24)) || kind == PERSON && id >> 24 != PEOPLE {
                continue;
            }
            // SAFETY: by contract.
            let m = unsafe { read::<[[f32; 4]; 4]>(at, 0) };
            let middle = std::array::from_fn(|i| s[0] * m[0][i] + s[1] * m[1][i] + s[2] * m[2][i] + m[3][i]);
            let scale = m[..3].iter().map(|v| square([v[0], v[1], v[2]])).fold(0.0, f32::max);
            let radius = if kind == PERSON { PERSONS_RADIUS } else { scale * s[3] * s[3] };
            let (away, seen) = (square(middle), radius / square(middle));
            if !seen.is_finite() {
                continue;
            }
            if BATCHES.contains(&kind) {
                *is = seen < titles;
                continue;
            }
            // Those farther off are not judged, but count for the whole.
            if away < SINGLE * SINGLE {
                single.push((i, record));
            }
            if kind == handler::LAMP {
                let ([lo, hi], largest) = lamps.entry(record).or_insert(([middle; 2], radius));
                *lo = std::array::from_fn(|i| lo[i].min(middle[i]));
                *hi = std::array::from_fn(|i| hi[i].max(middle[i]));
                *largest = largest.max(radius);
            } else {
                most[record] = most[record].max(seen);
            }
        }
        for (&record, ([lo, hi], radius)) in &lamps {
            let half = square(std::array::from_fn(|i| (hi[i] - lo[i]) / 2.0)).sqrt();
            most[record] = (half + radius.sqrt()).powi(2) / square(std::array::from_fn(|i| (hi[i] + lo[i]) / 2.0));
        }
        for (i, record) in single {
            // What is smaller than even ours takes is in for another reason, with the title too. Not lamps, which have a far smaller one.
            let kind = self.things[record].kind;
            let ours = if THING.contains(&kind) { ours } else { others };
            is[i] = most[record] < titles && (kind == handler::LAMP || most[record] >= ours);
        }
        is
    }
}

/// The plants of the main structure, where the title is to have its own; none where it is not or cannot.
///
/// # Safety
/// `main` is the main structure, with its lists complete.
pub(super) unsafe fn plants(main: usize, frame: u32) -> Option<Plants> {
    let base = BASE.load(Relaxed);
    // SAFETY: the title's image.
    if base == 0 || !larp_gpu::two_struct::both() || !unsafe { ultra_plus::bends_limited(base) } {
        return None;
    }
    // SAFETY: by contract.
    unsafe {
        let mut plants = gather(main, frame, lod::stock(main, read(main, FILL_SETTINGS))?);
        plants.near_first(read(base, CAMERA));
        Some(plants)
    }
}

/// # Safety
/// As [`plants`].
unsafe fn gather(main: usize, frame: u32, settings: lod::Settings) -> Plants {
    // SAFETY: by contract.
    let small = Small::new(&settings, &unsafe { read(main, FILL_SETTINGS) });
    let mut p = Plants { settings, lists: [Vec::new(), Vec::new()], at: [Vec::new(), Vec::new()], records: Records::none(), stand_ins: Records::none(), small };
    for ((count, list), (to, at)) in LISTS.into_iter().zip(p.lists.iter_mut().zip(&mut p.at)) {
        // SAFETY: the structure's list, by contract, and draw handlers that the title reads right after this.
        unsafe {
            let (count, list) = (read::<u32>(main, count), read::<usize>(main, list));
            if list == 0 || count > TOO_MANY {
                continue;
            }
            for entry in (0..count as usize).map(|i| list + i * ENTRY) {
                let h = read::<usize>(entry, 0);
                if h == 0 || read::<u32>(h, handler::FRAME) != frame || read::<i32>(h, handler::PLACE) == -1 {
                    continue;
                }
                let has = |(at, bits): (usize, u8)| read::<u8>(h, at) & bits != 0;
                let (record, kind) = (read::<u16>(h, handler::RECORD), read::<u8>(h, handler::KIND.0));
                if u32::from(record) >= RECORDS {
                    continue;
                }
                if kind != handler::KIND.1 || !has(handler::PLANT) {
                    if kind != CABLE && !has(handler::PLANT) {
                        p.small.note(record, kind, h);
                    }
                    continue;
                }
                to.push(read(entry, 0));
                at.push(entry);
                p.records.insert(record);
                if has(handler::STAND_INS) {
                    p.stand_ins.insert(record);
                }
            }
        }
    }
    p
}

impl Plants {
    /// The title bends them in the order of the list, so where builds are short it is the far ones that stand still.
    fn near_first(&mut self, camera: [f32; 3]) {
        for (list, at) in self.lists.iter_mut().zip(&mut self.at) {
            // SAFETY: the draw handlers of a moment ago ([`gather`]).
            let away = |entry: &[u64; ENTRY / 8]| unsafe { nearest(camera, read(entry[0] as usize, handler::BOX), read(entry[0] as usize, handler::BOX + 16)) };
            let mut both: Vec<_> = list.iter().zip(at.iter()).map(|(entry, at)| (away(entry), *entry, *at)).collect();
            both.sort_by(|a, b| a.0.total_cmp(&b.0));
            (*list, *at) = both.into_iter().map(|(_, entry, at)| (entry, at)).unzip();
        }
    }

    /// Leaves out the stand-ins that go as far with ours as with the title: they are for both then.
    fn share_cards(&mut self, factors: &[f32]) {
        for (list, at) in self.lists.iter_mut().zip(&mut self.at) {
            // SAFETY: the draw handlers of a moment ago ([`gather`]).
            let record = |entry: &[u64; ENTRY / 8]| unsafe { read::<u16>(entry[0] as usize, handler::RECORD) };
            let keeps: Vec<bool> = list.iter().map(|e| !self.stand_ins.contains(record(e)) || factors[usize::from(record(e))] != 1.0).collect();
            for (entry, _) in list.iter().zip(&keeps).filter(|(_, keep)| !**keep) {
                self.records.remove(record(entry));
            }
            let mut keep = keeps.iter();
            list.retain(|_| *keep.next().unwrap_or(&true));
            let mut keep = keeps.iter();
            at.retain(|_| *keep.next().unwrap_or(&true));
        }
    }
}

/// The title's table for keeping one plant in each square: how strong the best one there was, and which.
struct Cells(Vec<u64>);

impl Cells {
    const NONE: u64 = 0xFFFF_FFFF_0000_0000;
    /// More than the title's own numbers come to.
    const MOST: f32 = 1024.0;

    /// Empty, for these settings. (As `title+0x325ee95` makes it.)
    fn of(settings: &lod::Settings) -> Option<Cells> {
        let [far, side] = [PLANTS_FAR, CELL].map(|at| f32::from_bits(settings[at / 4]));
        if side == 0.0 {
            return Some(Cells(Vec::new()));
        }
        let across = (0.5 * far / side).trunc();
        (0.0..=Cells::MOST).contains(&across).then(|| Cells(vec![Cells::NONE; across as usize * across as usize]))
    }
}

/// Structures built, and corners.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Built {
    builds: u32,
    corners: u32,
}

impl Built {
    /// # Safety
    /// `base` is the title's image.
    unsafe fn now(base: usize) -> Built {
        // SAFETY: the title's counters, set back before the first fill of a frame.
        unsafe { Built { builds: read(base, BUILDS), corners: read(base, CORNERS) } }
    }

    fn since(self, o: Built) -> Built {
        Built { builds: self.builds.saturating_sub(o.builds), corners: self.corners.saturating_sub(o.corners) }
    }
}

/// What the first run built in the last frame, and what all else did.
static LAST: Mutex<Option<(Built, Built)>> = Mutex::new(None);

/// How many structures the first run may build, with room for so many. What all else needed in the last frame stays free, with a tenth of the room
/// above it for what comes behind the main structure and for growth. Never over half: after a jump the last frame says nothing.
fn budget(room: Built, last: Option<(Built, Built)>) -> u32 {
    let Some((first, rest)) = last else { return 0 };
    let free = |room: u32, rest: u32| (room - room / 10).saturating_sub(rest);
    let builds = free(room.builds, rest.builds).min(room.builds / 2);
    // Corners by the build: of its own in the last frame, else of all else's.
    let of = if first.builds != 0 { first } else { rest };
    let each = of.corners.div_ceil(of.builds.max(1)).max(1);
    builds.min(free(room.corners, rest.corners) / each)
}

/// What the first run put into the list.
struct First {
    from: u32,
    to: u32,
    /// What was built before it, and with it.
    built: [Built; 2],
    /// The lists and the table it ran with ([`KEPT`]).
    ran_with: RanWith,
    records: Records,
    stand_ins: Records,
    small: Small,
}

/// Ahead of the title's fill, with ours all set: its own plants go in. Where the fill is to return to then, if they did.
///
/// # Safety
/// As [`plants`], on the thread that fills, with what [`plants`] gave.
pub(super) unsafe fn before(base: usize, main: usize, mut titles: Plants, factors: &mut [f32]) -> Option<usize> {
    let back = larp_loader::callhook::after_stub(after).map_err(|e| tracing::warn!("reflections have no ray structure of their own: {e}")).ok()?;
    if CARDS_TOO.load(Relaxed) != 0 {
        titles.share_cards(factors);
    }
    // SAFETY: the title's function of one argument, the structure.
    let fill = |main: usize| unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(base + FILL)(main) };
    // SAFETY: by contract.
    let (start, corners) = unsafe { (Built::now(base), read(base, CORNER_ROOM)) };
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner()).take();
    ultra_plus::limit_bends(Some(start.builds.saturating_add(budget(Built { builds: ultra_plus::work_limit(), corners }, last))));
    // SAFETY: by contract.
    let first = unsafe { first(main, titles, factors, MODELS.load(Relaxed), fill) };
    ultra_plus::limit_bends(None);
    // SAFETY: by contract.
    let first = First { built: [start, unsafe { Built::now(base) }], ..first? };
    *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = Some(first);
    Some(back)
}

/// The first run. All of the structure that is not its own is as it was afterwards, but that the plants no longer go into the sun's.
///
/// # Safety
/// As [`before`]; `fill` fills structure `main`.
unsafe fn first(main: usize, titles: Plants, factors: &mut [f32], models: bool, fill: impl FnOnce(usize)) -> Option<First> {
    let Plants { settings, mut lists, at, records, stand_ins, small } = titles;
    let mut cells = Cells::of(&settings)?;
    // SAFETY: the structure's own numbers, by contract, which nothing else reads or writes while it is filled.
    unsafe {
        let from = read::<u32>(main, COUNT);
        let had_lists = LISTS.map(|(count, list)| (read::<u32>(main, count), read::<usize>(main, list)));
        let had_bits = read::<u32>(main, MODEL_BITS);
        let had_settings = read::<lod::Settings>(main, FILL_SETTINGS);
        let had_cells = (read::<u32>(main, CELLS.0), read::<usize>(main, CELLS.1));
        let had_end = read::<u8>(main, AT_THE_END);
        // A part with nothing in it gets an instance of nothing at the end of a fill: that is for the second to do.
        let parts = Some(read::<usize>(main, PART_COUNTS)).filter(|p| *p != 0).map_or(0..0, |p| p..p + 4 * read::<u32>(main, PARTS).min(16) as usize);
        let empty: Vec<usize> = parts.step_by(4).filter(|p| read::<u32>(*p, 0) == 0).collect();
        let had_factors: Vec<(usize, f32)> = records.iter().map(|r| (r, factors[r])).collect();

        for ((count, list), ours) in LISTS.into_iter().zip(&mut lists) {
            write(main, count, ours.len() as u32);
            write(main, list, ours.as_mut_ptr() as usize);
        }
        if models {
            write(main, MODEL_BITS, TITLES_MODELS);
        }
        write(main, FILL_SETTINGS, settings);
        write(main, CELLS.0, cells.0.len() as u32);
        write(main, CELLS.1, cells.0.as_mut_ptr() as usize);
        write(main, AT_THE_END, 0u8);
        empty.iter().for_each(|p| write(*p, 0, 1u32));
        records.iter().for_each(|r| factors[r] = 1.0);
        KEY.store(1, Relaxed);

        fill(main);

        KEY.store(0, Relaxed);
        had_factors.iter().for_each(|(r, k)| factors[*r] = *k);
        empty.iter().for_each(|p| write(*p, 0, read::<u32>(*p, 0).wrapping_sub(1)));
        write(main, AT_THE_END, had_end);
        write(main, CELLS.0, had_cells.0);
        write(main, CELLS.1, had_cells.1);
        write(main, FILL_SETTINGS, had_settings);
        write(main, MODEL_BITS, had_bits);
        for ((count, list), had) in LISTS.into_iter().zip(had_lists) {
            write(main, count, had.0);
            write(main, list, had.1);
        }
        // The sun's structure has them now.
        for entry in at.into_iter().flatten() {
            write(entry, 8, read::<u64>(entry, 8) & !FOR_THE_SUN);
        }
        Some(First { from, to: read(main, COUNT), built: [Built::default(); 2], ran_with: (lists, cells), records, stand_ins, small })
    }
}

/// Behind the title's fill.
///
/// # Safety
/// The fill returns to it through [`larp_loader::callhook::after_stub`].
unsafe extern "C" fn after(_: u64, back: *mut u64) {
    let base = BASE.load(Relaxed);
    let first = FIRST.lock().unwrap_or_else(|e| e.into_inner()).take();
    // SAFETY: by contract: the slot for where the fill was called from, and the main structure, just filled.
    unsafe {
        *back = (base + FILL_CALL + 5) as u64;
        let main = read::<usize>(base, lod::MAIN);
        if let Some(first) = first
            && main != 0
        {
            let n = mark(main, &first);
            let [start, with] = first.built;
            let (own, all) = (with.since(start), Built::now(base));
            *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((own, all.since(own)));
            say(n, own, all, read(base, FRAME));
            let near = read::<usize>(main, PART_COUNTS);
            if near != 0 {
                CARDS_TOO.store(cards_too(CARDS_TOO.load(Relaxed), read(near, 0)), Relaxed);
            }
            let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
            kept.push_back(first.ran_with);
            if kept.len() > KEEP {
                kept.pop_front();
            }
        }
    }
}

/// [`CARDS_TOO`] for the next fill, with `near` instances of the near world in this one.
fn cards_too(now: u32, near: u32) -> u32 {
    match now {
        0 if near < FULL => 0,
        0 => STAYS,
        1 if near >= FREE => 1,
        n => n - 1,
    }
}

/// How many instances are only the title's, only ours, and for both.
type Whose = [u32; 3];

/// Says whose each instance of the list is.
///
/// # Safety
/// `main` is the main structure, just filled.
unsafe fn mark(main: usize, first: &First) -> Whose {
    let mut n = [0; 3];
    // SAFETY: the structure's own list.
    unsafe {
        let (count, room, list) = (read::<u32>(main, COUNT), read::<u32>(main, ROOM), read::<usize>(main, INSTANCES));
        if list == 0 {
            return n;
        }
        let count = count.min(room);
        let small = first.small.ours(list, count as usize);
        for (i, small) in (0..count).zip(small) {
            let at = list + i as usize * INSTANCE;
            let id = read::<u32>(at, ID);
            let bits = match whose(first, i, id) {
                MARK if small => MARK | OURS,
                bits => bits,
            };
            n[if bits & TITLES != 0 { 0 } else if bits & OURS != 0 { 1 } else { 2 }] += 1;
            write(at, GEOMETRY, read::<u64>(at, GEOMETRY) & ADDRESS | bits);
        }
    }
    n
}

/// The bits for instance `i`, with that word. (A stand-in for both is solid in the title's too.)
fn whose(first: &First, i: u32, id: u32) -> u64 {
    let record = (id >> 10 & RECORDS) as u16;
    MARK | if (first.from..first.to).contains(&i) {
        TITLES | if first.stand_ins.contains(record) { SOLID } else { 0 }
    } else if id >> 24 == GRASS || THINGS.contains(&(id >> 24)) && first.records.contains(record) {
        OURS
    } else if first.stand_ins.contains(record) {
        SOLID
    } else {
        0
    }
}

/// Every 4,096 frames, and at first.
fn say([titles, ours, both]: Whose, own: Built, all: Built, frame: u32) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let frame = u64::from(frame);
    let next = NEXT.load(Relaxed);
    if frame >= next || next - frame > 4096 {
        NEXT.store(frame + 4096, Relaxed);
        tracing::info!(titles, ours, both, titles_builds = own.builds, builds = all.builds, corners = all.corners, "ray structures: instances of the title's alone, of reflections alone, and for both (local)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u32 = 77;

    /// Room for 8-byte numbers, by the bytes the title's are at.
    struct Block(Vec<u64>);

    impl Block {
        fn new(bytes: usize) -> Block {
            Block(vec![0; bytes / 8])
        }

        fn at(&self) -> usize {
            self.0.as_ptr() as usize
        }

        fn put<T: Copy + PartialEq>(&mut self, at: usize, v: T) {
            assert!(at + size_of::<T>() <= self.0.len() * 8);
            // SAFETY: within the block.
            unsafe { write(self.0.as_mut_ptr() as usize, at, v) }
        }
    }

    /// A structure with one list of things (a kind, a record, and whether it is a stand-in), all of them for the sun's too.
    struct World {
        main: Block,
        list: Block,
        _handlers: Vec<Block>,
        instances: Block,
        _counts: Block,
    }

    fn world(things: &[(u8, u16, bool)]) -> World {
        let (mut main, mut list, mut counts) = (Block::new(0x420), Block::new(ENTRY * things.len()), Block::new(16));
        let mut handlers = Vec::new();
        for (i, &(kind, record, stand_in)) in things.iter().enumerate() {
            let mut h = Block::new(0x340);
            h.put(handler::FRAME, NOW);
            h.put(handler::KIND.0, kind);
            h.put(handler::PLANT.0, 0x80u8);
            h.put(handler::RECORD, record);
            h.put(handler::STAND_INS.0, if stand_in { 8u8 } else { 0 });
            list.put(i * ENTRY, h.at());
            list.put(i * ENTRY + 8, 0x28009u64);
            handlers.push(h);
        }
        let instances = Block::new(INSTANCE * 64);
        counts.put(0, [5u32, 0]);
        main.put(COUNT, 1u32);
        main.put(ROOM, 64u32);
        main.put(INSTANCES, instances.at());
        main.put(LISTS[0].0, things.len() as u32);
        main.put(LISTS[0].1, list.at());
        main.put(MODEL_BITS, 0x101u32);
        main.put(PARTS, 2u32);
        main.put(PART_COUNTS, counts.at());
        main.put(AT_THE_END, 1u8);
        World { main, list, _handlers: handlers, instances, _counts: counts }
    }

    #[test]
    fn what_the_title_would_have_left_out_is_only_ours() {
        // By kind, the radius of the drawable or the batch, its mask, how far, and how large its instance is made: whether it is ours.
        let things = [
            (15u8, 1.0f32, 0x60u32, 50.0f32, 1.0f32, false),
            (15, 1.0, 0x60, 60.0, 1.0, true),
            (15, 1.0, 0x60, 60.0, 2.0, false),
            // smaller than ours takes: in for another reason
            (15, 0.1, 0x60, 60.0, 1.0, false),
            // far stand-ins that are single, and a batch as far
            (15, 9.0, 0x60, 700.0, 1.0, false),
            (6, 9.0, 0x60, 700.0, 1.0, true),
            (6, 1.0, 0x60, 50.0, 1.0, false),
            // a lamp, a person by a radius of 1, and the crowd's own instances
            (handler::LAMP, 0.1, 0x40, 60.0, 1.0, true),
            (PERSON, 17.7, PEOPLE, 60.0, 1.0, true),
            (PERSON, 17.7, PEOPLE, 50.0, 1.0, false),
            (PERSON, 17.7, 0x10, 900.0, 1.0, false),
            (1, 0.0, 0x80, 60.0, 1.0, false),
            // of no thing, whatever has their record
            (15, 1.0, 0x0C, 60.0, 1.0, false),
        ];
        let with = |angle: f32| {
            let mut s = settings(600.0, 5.0);
            ANGLES.iter().for_each(|at| s[at / 4] = angle.to_bits());
            s
        };
        let mut small = Small::new(&with(1.0), &with(0.5));
        let mut list = Block::new(INSTANCE * (things.len() + 4));
        let mut kept = Vec::new();
        let mut put = |i: usize, record: usize, mask: u32, away: f32, scale: f32| {
            let m = [[0.0, scale, 0.0, 0.0], [-scale, 0.0, 0.0, 0.0], [0.0, 0.0, scale, 0.0], [0.0, away, 0.0, 1.0f32]];
            list.put(i * INSTANCE, m);
            list.put(i * INSTANCE + ID, mask << 24 | (record as u32) << 10);
        };
        for (i, &(kind, radius, mask, away, scale, _)) in things.iter().enumerate() {
            let (mut h, mut drawable) = (Block::new(0x340), Block::new(0x40));
            h.put(handler::KIND.0, kind);
            drawable.put(SPHERE, [0.0f32, 0.0, 0.0, if BATCHES.contains(&kind) { 0.0 } else { radius }]);
            h.put(RADIUS, if BATCHES.contains(&kind) { radius } else { 0.0 });
            h.put(handler::DRAWABLE, drawable.at());
            // SAFETY: the blocks above.
            unsafe { small.note(i as u16 + 1, kind, h.at()) };
            put(i, i + 1, mask, away, scale);
            kept.push((h, drawable));
        }
        // A thing has all of its instances or none: the second of the one at 60 m is large.
        put(things.len(), 2, 0x60, 20.0, 1.0);
        // And one of no handler.
        put(things.len() + 1, 0x3fff, 0x60, 900.0, 1.0);
        // A lamp with a second glass 4 m from the first is as large as both.
        put(things.len() + 2, 8, 0x40, 58.0, 1.0);
        put(things.len() + 3, 8, 0x40, 62.0, 1.0);
        let ask = |small: &Small, n: usize| {
            // SAFETY: the blocks above.
            unsafe { small.ours(list.at(), n) }
        };
        assert_eq!(ask(&small, things.len()), things.map(|t| t.5));
        let all = ask(&small, things.len() + 2);
        assert_eq!((all[1], &all[things.len()..]), (false, &[false, false][..]));
        let all = ask(&small, things.len() + 4);
        assert_eq!((all[7], &all[things.len() + 2..]), (false, &[false, false][..]));
        // Where things on walls may be finer than all else, only they are ours down to that: 0.36, 0.6, 0.36 and 0.11 degrees at 50 m.
        let fine = |(kind, radius): (u8, f32)| {
            let mut s = with(0.5);
            [0x08, 0x0C, 0x28, 0x30].iter().for_each(|at| s[at / 4] = 0.2f32.to_bits());
            let mut small = Small::new(&with(1.0), &s);
            small.things[1] = Thing { kind, sphere: [0.0, 0.0, 0.0, radius] };
            ask(&small, 1)[0]
        };
        assert_eq!([(1, 0.314), (1, 0.524), (15, 0.314), (15, 0.1)].map(fine), [false, true, true, false]);
        // With the title's own angles nothing is.
        small.angles = Small::new(&with(1.0), &with(1.0)).angles;
        assert_eq!(ask(&small, things.len()), vec![false; things.len()]);
    }

    fn settings(far: f32, side: f32) -> lod::Settings {
        let mut s = [3u32; 0x170 / 4];
        (s[PLANTS_FAR / 4], s[CELL / 4]) = (far.to_bits(), side.to_bits());
        s
    }

    /// One instance for each entry, with its record: what the title's fill does.
    unsafe fn filled(main: usize) {
        // SAFETY: the structure above.
        unsafe {
            let (n, list) = (read::<u32>(main, LISTS[0].0), read::<usize>(main, LISTS[0].1));
            for i in 0..n as usize {
                let h = read::<usize>(list + i * ENTRY, 0);
                let count = read::<u32>(main, COUNT);
                let at = read::<usize>(main, INSTANCES) + count as usize * INSTANCE;
                let mask = if read::<u8>(h, handler::KIND.0) == 8 { GRASS } else { 0x20 };
                write(at, ID, mask << 24 | u32::from(read::<u16>(h, handler::RECORD)) << 10 | 9);
                write(at, GEOMETRY, 0x0000_1234_5678_0000u64);
                write(main, COUNT, count + 1);
                let part = read::<usize>(main, PART_COUNTS);
                write(part, 0, read::<u32>(part, 0) + 1);
            }
        }
    }

    #[test]
    fn the_first_run_has_the_plants_alone_with_all_of_the_titles() {
        // A tree, a stand-in, a car, grass, and a plant without a record.
        let w = world(&[(6, 1, false), (6, 2, true), (1, 3, false), (8, 4, false), (6, 0xffff, false)]);
        let main = w.main.at();
        let before = w.main.0.clone();
        let mut factors = vec![1.0f32; 1 << 16];
        (factors[1], factors[2], factors[3]) = (4.0, 4.0, 4.0);
        let own = settings(600.0, 5.0);
        // SAFETY: the structure above.
        unsafe {
            let titles = gather(main, NOW, own);
            assert_eq!((titles.lists[0].len(), titles.records.iter().collect::<Vec<_>>(), titles.stand_ins.iter().collect::<Vec<_>>()), (2, vec![1, 2], vec![2]));
            let f = factors.as_ptr() as usize;
            let first = first(main, titles, &mut factors, true, |main| {
                assert_eq!(read::<[f32; 4]>(f, 0), [1.0, 1.0, 1.0, 4.0]);
                assert_eq!((read::<u32>(main, MODEL_BITS), read::<u8>(main, AT_THE_END), KEY.load(Relaxed)), (0x2001, 0, 1));
                assert_eq!(read::<lod::Settings>(main, FILL_SETTINGS), own);
                assert_eq!((read::<u32>(main, CELLS.0), read::<u64>(read::<usize>(main, CELLS.1), 8 * 3599)), (3600, Cells::NONE));
                assert_eq!(read::<[u32; 2]>(read::<usize>(main, PART_COUNTS), 0), [5, 1]);
                // (the sun's still has them)
                assert_eq!(read::<u64>(read::<usize>(main, LISTS[0].1), 8), 0x28009);
                filled(main);
            })
            .unwrap();
            assert_eq!((first.from, first.to, KEY.load(Relaxed)), (1, 3, 0));
            assert_eq!((factors[1], factors[2]), (4.0, 4.0));
            assert_eq!(read::<[u32; 2]>(read::<usize>(main, PART_COUNTS), 0), [7, 0]);
            // Nothing else of the structure is other than before.
            let mut now = w.main.0.clone();
            now[COUNT / 8] = before[COUNT / 8];
            assert_eq!(now, before);
            assert_eq!([0, 1, 2, 3, 4].map(|i| read::<u64>(w.list.at() + i * ENTRY, 8)), [0x20009, 0x20009, 0x28009, 0x28009, 0x28009]);

            // The second, and whose each is.
            filled(main);
            assert_eq!(mark(main, &first), [2, 3, 3]);
            let bits = |i: usize| read::<u64>(w.instances.at() + i * INSTANCE, GEOMETRY);
            let at = 0x1234_5678_0000 | MARK;
            assert_eq!([0, 1, 2, 3, 4, 5, 6, 7].map(bits), [MARK, at | TITLES, at | TITLES | SOLID, at | OURS, at | OURS, at, at | OURS, at]);
        }
    }

    #[test]
    fn the_first_run_bends_what_the_rest_leaves_room_for() {
        let b = |builds, corners| Built { builds, corners };
        let room = b(2048, 12_582_912);
        // Nothing known, and plenty of room.
        assert_eq!((budget(room, None), budget(room, Some((b(0, 0), b(400, 1_000_000))))), (0, 1024));
        // A forest: 1,100 of ours bend, with 150 others.
        assert_eq!(budget(room, Some((b(0, 0), b(1250, 5_000_000)))), 594);
        // The same next frame, whatever the first run itself built.
        assert_eq!(budget(room, Some((b(594, 1_188_000), b(1250, 5_000_000)))), 594);
        // Full, with builds or corners.
        assert_eq!((budget(room, Some((b(0, 0), b(2048, 0)))), budget(room, Some((b(100, 900_000), b(300, 12_000_000))))), (0, 0));
        // Corners are what is short: 1,324,621 of them at 4,000 each.
        assert_eq!(budget(room, Some((b(10, 40_000), b(300, 10_000_000)))), 331);
        assert_eq!(budget(b(0, 0), Some((b(1, 1), b(1, 1)))), 0);
        for rest in (0..=2048).step_by(64) {
            let n = budget(room, Some((b(0, 0), b(rest, rest * 4000))));
            assert!(n <= 1024 && (n == 0 || n + rest <= 1844));
        }
        assert_eq!(b(5, 9).since(b(7, 3)), b(0, 6));
    }

    #[test]
    fn in_a_full_list_a_stand_in_that_is_the_same_for_both_stays_one() {
        let w = world(&[(6, 1, false), (6, 2, true), (6, 3, true)]);
        let main = w.main.at();
        let mut factors = vec![1.0f32; 1 << 16];
        factors[3] = 2.0;
        // SAFETY: the structure above.
        unsafe {
            let mut titles = gather(main, NOW, settings(600.0, 5.0));
            titles.share_cards(&factors);
            let first = first(main, titles, &mut factors, true, |main| filled(main)).unwrap();
            assert_eq!([0, 1, 2].map(|i| read::<u64>(w.list.at() + i * ENTRY, 8)), [0x20009, 0x28009, 0x20009]);
            filled(main);
            assert_eq!(mark(main, &first), [2, 2, 2]);
            let bits = |i: usize| read::<u64>(w.instances.at() + i * INSTANCE, GEOMETRY) & !ADDRESS;
            assert_eq!([1, 2, 3, 4, 5].map(bits), [MARK | TITLES, MARK | TITLES | SOLID, MARK | OURS, MARK | SOLID, MARK | OURS]);
        }
        assert_eq!([(0, FULL - 1), (0, FULL), (STAYS, 0), (1, FREE), (1, FREE - 1)].map(|(now, near)| cards_too(now, near)), [0, STAYS, STAYS - 1, 1, 0]);
    }

    #[test]
    fn the_nearest_plants_bend_first() {
        let mut w = world(&[(6, 1, false), (6, 2, false), (6, 3, true)]);
        for (h, x) in w._handlers.iter_mut().zip([90.0f32, 10.0, 40.0]) {
            h.put(handler::BOX, [[x, -1.0, -1.0, f32::NAN], [x + 5.0, 1.0, 1.0, f32::NAN]]);
        }
        // SAFETY: the structure above.
        let mut titles = unsafe { gather(w.main.at(), NOW, settings(600.0, 5.0)) };
        let was = (titles.lists[0].clone(), titles.at[0].clone());
        titles.near_first([0.0; 3]);
        assert_eq!(titles.lists[0], [1, 2, 0].map(|i| was.0[i]));
        assert_eq!(titles.at[0], [1, 2, 0].map(|i| was.1[i]));
    }

    #[test]
    fn plants_of_an_older_frame_or_without_a_place_are_left_out() {
        let mut w = world(&[(6, 1, false), (6, 2, false), (6, 3, false)]);
        w._handlers[0].put(handler::FRAME, NOW - 1);
        w._handlers[1].put(handler::PLACE, -1i32);
        // SAFETY: the structure above.
        let titles = unsafe { gather(w.main.at(), NOW, settings(600.0, 5.0)) };
        assert_eq!(titles.records.iter().collect::<Vec<_>>(), [3]);
        w.main.put(LISTS[0].1, 0usize);
        // SAFETY: the same.
        assert_eq!(unsafe { gather(w.main.at(), NOW, settings(600.0, 5.0)) }.records.iter().count(), 0);
    }

    #[test]
    fn the_table_of_squares_is_as_big_as_the_titles() {
        let n = |far, side| Cells::of(&settings(far, side)).map(|c| c.0.len());
        assert_eq!((n(600.0, 5.0), n(601.0, 5.0), n(600.0, 0.0)), (Some(3600), Some(3600), Some(0)));
        assert_eq!((n(1.0e9, 5.0), n(f32::NAN, 5.0), n(600.0, -1.0)), (None, None, None));
    }

    #[test]
    fn the_key_is_turned_only_in_the_first_run() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let (mut key, loads) = (0u64, 0x1234_5678u32);
        let stub = key_stub(&raw const key as usize, &raw const loads as usize);
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above.
        unsafe { std::ptr::copy_nonoverlapping(stub.as_ptr(), at as *mut u8, stub.len()) };
        for (k, is) in [(0u64, 0x5000u64), (1, 0x5001)] {
            // SAFETY: a number of ours.
            unsafe { (&raw mut key).write_volatile(k) };
            let (mut r14, mut rdx) = (0x5000u64, 7u64);
            // SAFETY: the stub changes rax, rdx, r14 and the flags.
            unsafe { std::arch::asm!("call {f}", f = in(reg) at, out("rax") _, inout("rdx") rdx, inout("r14") r14) };
            assert_eq!((r14, rdx), (is, 0x1234_5678));
        }
    }
}
