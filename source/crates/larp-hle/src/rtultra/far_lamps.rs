//! (local) What the street's far lamps in reflections are made from (`larp_gpu::far_lamps`; `far_lamps 1` in the live controls).
//! Read in build 1.0.2.1 (b99f876b).
//!
//! The title keeps the lamps of its map a second time, as light alone, in files by sector ([`SECTORS`]): some 260,000 for the whole
//! map, where only some thousand real ones are loaded. A byte a lamp says how much of it shines: 0 while the real lamp at its place
//! does. Of both the street draws what the camera sees as balls and cones of light over the picture; the hits of reflections know the
//! 248 real lamps of a list of their own ([`HITS`]) and one lamp of the files, the strongest of a small list by the hit's cell, whose
//! even light they leave out where they have an answer of ours (crates/larp-shader, near_ray). So a lamp of the files is taken with
//!
//! - its own byte, squared as the title has it: 1 where no real lamp is there, and while a real one comes in over 55 to 85 m of the camera
//!   what that one (by the root of its alpha, in the hits' list too) still lacks;
//! - all of it, where the real lamp is loaded and not in the hits' list. Then with that one's size too ([`Sizes`]).
//!
//! A thread of ours reads all this through the system, which fails where memory is gone and does not fault. How bright a lamp is by
//! the time of day and with what colour the title's own functions say; they are asked on the thread that sets up its frame
//! ([`frame`]), some a frame. Nothing of the title's is written.
//!
//! Two things of the title's turn within a frame and must not be taken as they are met. It empties the hits' list and fills it again
//! every frame (its count is 0 in four looks of ten), so only a whole one counts ([`listed`]). And an eighth of the lamps go out by chance,
//! one question in sixty ([`BRIGHT`]): the street has that for one frame, a set of ours keeps it a second. Those are taken with their mean ([`mean`]).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use larp_gpu::far_lamps::{Ends, Kind, LAMPS, Lamp};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::read;

/// How bright the light with a number is now (win64: ecx; xmm0), and its colour (rcx: where to, edx).
const BRIGHT: usize = 0x0004_bd60;
const BRIGHT_BYTES: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
const COLOUR: usize = 0x0004_be40;
const COLOUR_BYTES: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20];
/// The table of lights (`BRIGHT` and `COLOUR` read it): what its rows point into, how many, the first, a row's bytes.
const LIGHTS: (usize, usize, usize, usize) = (0x0752_89a0, 0x0752_89ac, 0x0752_89b0, 24);
/// The colour of a light without one: the lamp's own is taken then (title+0x4e50267).
const NO_COLOUR: usize = 0x09f3_61c8;

/// The loaded sectors: their list, how many, and a sector's bytes.
const SECTORS: usize = 0x0898_2228;
const SECTOR_COUNT: usize = 0x0898_2224;
const SECTOR: usize = 0x50;
/// All of its lamps' colour and strength, and their reach, go times these (title+0x4e50940).
const LOOK: usize = 0x0898_1f90;
const STRENGTH: usize = 0x0898_1f9c;
const REACH: usize = 0x0898_1fd0;
/// How far the levels are drawn, and over how much they fade (title+0x554d830).
const ENDS: usize = 0x06b5_26d4;
const WIDTHS: usize = 0x06b5_26e0;
const CAMERA: usize = 0x08d4_22f0;
/// The pool of real lamps: a pointer to its first, a lamp's bytes, how many places.
const POOL: usize = 0x0abb_e7c0 + 72;
/// The hits' list: how many, the first, a lamp's bytes, and where the pool's lamp stands in it.
const HITS: (usize, usize, usize, usize) = (0x088c_d830, 0x088c_e130, 0x3d0, 0x288);

/// The thing a lamp of the pool belongs to; a thing's type, and that of props (the others are buildings, cars and people).
const THING: usize = 0xe8;
const TYPE: usize = 0x30;
const PROP: u8 = 4;

const MOST_SECTORS: u32 = 2000;
const MOST_POOL: u32 = 20_000;
const MOST_LIGHTS: u32 = 1_000_000;
/// How many looks in a row may find no whole list of the hits before it counts as empty.
const NO_LIST: u32 = 10;
/// Numbers asked of the title a frame.
const ASKED: usize = 500;
/// How often the thread looks at the shares, and at least how long lies between two sets of lamps.
const LOOK_EVERY: Duration = Duration::from_millis(100);
const GIVE_EVERY: Duration = Duration::from_secs(1);
/// How far the camera goes before the lamps are chosen anew: that much more is taken than is drawn.
const MARGIN: f32 = 100.0;
/// A real lamp stands at the place of one of the files within this, in m. (Of 1,149 pairs all have the same reach too.)
const SAME: f32 = 0.06;

static BASE: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);

/// The lights' numbers that are asked for, and what the title said of them.
struct Asked {
    numbers: Vec<u32>,
    next: usize,
    known: HashMap<u32, Shine>,
    /// How bright the ones that go out by chance are in the mean.
    means: HashMap<u32, f32>,
    /// Another answer than before was among them.
    changed: bool,
}

/// How bright, and a colour of its own.
type Shine = (f32, Option<[u8; 3]>);

static ASK: Mutex<Option<Asked>> = Mutex::new(None);

fn asked() -> MutexGuard<'static, Option<Asked>> {
    ASK.lock().unwrap_or_else(|e| e.into_inner())
}

/// # Safety
/// `base` is the title's image, not running yet.
pub(super) unsafe fn install(base: usize) {
    if super::fixes::left_stock("farlamps") {
        return;
    }
    // SAFETY: the title's code, by contract.
    if unsafe { read::<[u8; 5]>(base, BRIGHT) != BRIGHT_BYTES || read::<[u8; 7]>(base, COLOUR) != COLOUR_BYTES } {
        tracing::warn!("far lamps in reflections: none: title+{BRIGHT:#x} or {COLOUR:#x} is another function");
        return;
    }
    BASE.store(base, Relaxed);
}

/// Once a frame, on the thread that sets it up (from `far_windows`' hook).
///
/// # Safety
/// The title runs, on that thread.
pub(super) unsafe fn frame() {
    let base = BASE.load(Relaxed);
    if base == 0 || !larp_gpu::far_lamps::wanted() {
        return;
    }
    larp_gpu::far_lamps::frame();
    if !STARTED.swap(true, Relaxed) {
        let made = std::thread::Builder::new().name("larp far lamps".to_owned()).spawn(move || run(base));
        if let Err(e) = made {
            tracing::warn!("far lamps in reflections: no thread: {e}");
        }
    }
    let mut asked = asked();
    let Some(ask) = asked.as_mut().filter(|a| !a.numbers.is_empty()) else { return };
    type Bright = unsafe extern "win64" fn(u32) -> f32;
    type Colour = unsafe extern "win64" fn(*mut u32, u32);
    // SAFETY: their first bytes were compared in `install`; they read the title's table of lights, and take any number.
    let (bright, colour): (Bright, Colour) = unsafe { (std::mem::transmute(base + BRIGHT), std::mem::transmute(base + COLOUR)) };
    // SAFETY: the title's image.
    let none: u32 = unsafe { read(base, NO_COLOUR) };
    for _ in 0..ASKED.min(ask.numbers.len()) {
        let number = ask.numbers[ask.next % ask.numbers.len()];
        ask.next = (ask.next + 1) % ask.numbers.len();
        let mut own = none;
        // SAFETY: as above; `own` is the one dword the second writes.
        let shine = unsafe {
            colour(&mut own, number);
            bright(number)
        };
        let shine = ask.means.get(&number).copied().unwrap_or(shine);
        let [r, g, b, _] = own.to_le_bytes();
        let shine = (if shine.is_finite() { shine.max(0.0) } else { 0.0 }, (own != none && own != 0).then_some([r, g, b]));
        if ask.known.insert(number, shine) != Some(shine) {
            ask.changed = true;
        }
    }
}

// ---- reading, on our thread ----

/// `count` of `T` at `at`, or none if it is not all there. `T` is of numbers alone: any bytes are one.
pub(super) fn copy<T: Copy + Default>(at: usize, count: usize) -> Option<Vec<T>> {
    if at < 0x1_0000 || count == 0 {
        return None;
    }
    let (mut to, bytes, mut got) = (vec![T::default(); count], count * size_of::<T>(), 0);
    // SAFETY: `to` has that many bytes; the read is the system's and fails where nothing is mapped.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, to.as_mut_ptr().cast(), bytes, &mut got) };
    (ok != 0 && got == bytes).then_some(to)
}

pub(super) fn one<T: Copy + Default>(at: usize) -> Option<T> {
    copy(at, 1).map(|v| v[0])
}

/// How bright the light in a row of the table is in the mean, where it goes by chance (title+0x4bdd5-0x4be24): `at_random`'s two brightnesses
/// and how many of 65,536 numbers bring the second.
fn mean([usual, other]: [f32; 2], often: u32) -> f32 {
    let p = often.min(65_536) as f32 / 65_536.0;
    usual * (1.0 - p) + other * p
}

/// The lights of `numbers` whose brightness goes by chance now, with its mean. The title's rows change with its hours.
fn means(base: usize, numbers: &[u32]) -> Option<HashMap<u32, f32>> {
    let (into, count, first, row) = LIGHTS;
    let count = one::<u32>(base + count).filter(|c| (1..=MOST_LIGHTS).contains(c))?;
    let (into, rows): (usize, Vec<u8>) = (one(base + into)?, copy(one(base + first)?, row * count as usize)?);
    let mut found = HashMap::new();
    let mut known: HashMap<[u32; 3], Option<f32>> = HashMap::new();                 // (many lights share a record)
    for &number in numbers.iter().filter(|n| **n < count) {
        let of = &rows[row * number as usize..][..row];
        let word = |at: usize| u32::from_le_bytes([of[at], of[at + 1], of[at + 2], of[at + 3]]);
        // bit 0 on, 1 always the first brightness (with bit 2 clear: another table), 3 always whole
        if of[0x14] & 0b1011 != 1 {
            continue;
        }
        let place = [word(0), word(4), word(0xc)];
        let light = *known.entry(place).or_insert_with(|| {
            let [a, b, c] = place.map(|v| v as usize);
            let list: usize = one(into + 32 * a + 8)?;
            let record: [u32; 8] = one(one::<usize>(list + 64 * b + 0x18)? + 32 * c)?;
            let two = [record[1], record[2]].map(f32::from_bits);
            (record[5] > 0 && two[0] != two[1] && two.iter().all(|v| v.is_finite())).then(|| mean(two, record[5]))
        });
        found.extend(light.map(|v| (number, v)));
    }
    Some(found)
}

/// A loaded sector by its addresses: another file at the same place has other ones, or another count.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
struct Key {
    look: usize,
    place: usize,
    planes: usize,
    shares: usize,
    count: u16,
}

/// A lamp of a file with what the title adds to it by the time of day.
#[derive(Clone, Copy)]
struct Filed {
    lamp: Lamp,
    number: u32,
}

fn key(row: &[u8]) -> Option<Key> {
    let p = |at: usize| usize::from_le_bytes(row[at..at + 8].try_into().unwrap_or_default());
    let (look, place, planes, more) = (p(0x20), p(0x28), p(0x30), p(0x38));
    if look == 0 || place == 0 || more == 0 {
        return None;
    }
    let count: u16 = one(place + 8)?;
    let shares: usize = one(more + 8)?;
    (count > 0 && shares != 0).then_some(Key { look, place, planes, shares, count })
}

fn normal(v: [f32; 3]) -> [f32; 3] {
    let long = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if long > 1e-6 { v.map(|c| c / long) } else { [0.0, 0.0, -1.0] }
}

/// A direction folded onto a square, whose third part is what is left (title+0x4e50d50).
fn unfolded([x, y]: [f32; 2]) -> [f32; 3] {
    let z = 1.0 - x.abs() - y.abs();
    let fold = (-z).max(0.0);
    normal([x - fold.copysign(x), y - fold.copysign(y), z])
}

fn half(h: u16) -> f32 {
    let (sign, up, low) = (u32::from(h >> 15) << 31, u32::from(h >> 10 & 31), u32::from(h & 0x3ff));
    match up {
        0 => f32::from_bits(sign | 0x3f80_0000) * low as f32 / 16_777_216.0,
        31 => 0.0,
        _ => f32::from_bits(sign | (up + 112) << 23 | low << 13),
    }
}

/// The angles' and sizes' bytes, as the title makes numbers of them (title+0x4e50b20-0x4e50c41, 0x4e50e20).
fn kind(kind: u8, inner: u8, outer: u8, side: [f32; 3]) -> Option<Kind> {
    let (inner, outer) = (f32::from(inner), f32::from(outer));
    match kind {
        1 => Some(Kind::Ball),
        2 => {
            let outer = (outer * 0.705_882_37).min(89.0);
            let inner = (inner * 0.705_882_37).min(outer - 1.0).max(1.0);
            let (outer, inner) = (outer.to_radians().cos(), inner.to_radians().cos());
            Some(Kind::Spot(outer, if inner - outer > 1e-6 { 1.0 / (inner - outer) } else { 1e6 }))
        }
        4 => Some(Kind::Pipe(outer * 0.549_019_63)),
        32 => Some(Kind::Pane(side, [inner, outer].map(|s| (s * 0.125_490_2).max(0.001)))),
        _ => None,
    }
}

/// All lamps of a file, in its order; none where one is left out.
fn sector(k: &Key) -> Option<Vec<Option<Filed>>> {
    let n = usize::from(k.count);
    let p = |at: usize| one::<usize>(at);
    let at: Vec<[f32; 3]> = copy(p(k.place)?, n)?;
    let colour: Vec<[u8; 4]> = copy(p(k.place + 0x10)?, n)?;
    let strength: Vec<f32> = copy(p(k.place + 0x20)?, n)?;
    let number: Vec<u32> = copy(p(k.place + 0x30)?, n)?;
    let kinds: Vec<u8> = copy(p(k.place + 0x90)?, n)?;
    let level: u16 = one(k.place + 0x130)?;
    let axis: Vec<[f32; 3]> = copy(p(k.look)?, n)?;
    let reach: Vec<f32> = copy(p(k.look + 0x10)?, n)?;
    let inner: Vec<u8> = copy(p(k.look + 0x40)?, n)?;
    let outer: Vec<u8> = copy(p(k.look + 0x50)?, n)?;
    // (these two may be missing)
    let has = |at: usize| one::<u16>(k.look + at).is_some_and(|c| usize::from(c) >= n);
    let side: Option<Vec<[u16; 2]>> = if has(0x68) { copy(p(k.look + 0x60)?, n) } else { None };
    let which: Option<Vec<u32>> = if has(0x88) { copy(p(k.look + 0x80)?, n) } else { None };
    let most = which.iter().flatten().map(|w| (w & 0xffff) as usize).max().unwrap_or(0);
    let planes: Option<(Vec<[f32; 4]>, Vec<f32>)> =
        if most > 0 && k.planes != 0 { copy(p(k.planes)?, most + 1).zip(copy(p(k.planes + 0x10)?, most + 1)) } else { None };
    let lamps = (0..n).map(|i| {
        let side = side.as_ref().map_or([1.0, 0.0, 0.0], |s| unfolded(s[i].map(|h| 2.0 * half(h) - 1.0)));
        let kind = kind(kinds[i], inner[i], outer[i], side)?;
        let plane = which.as_ref().filter(|w| w[i] != 0).zip(planes.as_ref()).map_or([0.0; 4], |(w, (planes, widths))| {
            let (at, wide) = ((w[i] & 0xffff) as usize, widths[(w[i] & 0xffff) as usize]);
            let [x, y, z, off] = planes[at];
            let per = 1.0 / wide.abs().max(0.01);
            [x * per, y * per, z * per, (off + wide.max(0.0)) * per]
        });
        let sound = at[i].iter().chain(&axis[i]).chain(&plane).chain([&reach[i], &strength[i]]).all(|v| v.is_finite());
        let [r, g, b, _] = colour[i];
        let lamp = Lamp { at: at[i], reach: reach[i], axis: normal(axis[i]), kind, colour: [r, g, b], strength: strength[i], plane, level: level.min(2) as u8, disc: 0 };
        (sound && reach[i] > 0.0 && strength[i] > 0.0).then_some(Filed { lamp, number: number[i] })
    });
    Some(lamps.collect())
}

/// Where a thing of the title's stands: metres and parts of 32 m, from byte 0x70 of it on.
fn stands(e: &[u8]) -> Option<[f32; 3]> {
    let word = |at: usize| f32::from_le_bytes([e[at], e[at + 1], e[at + 2], e[at + 3]]);
    let part = |at: usize| 32.0 * f32::from(i16::from_le_bytes([e[at], e[at + 1]]));
    let at = [word(0x70) + part(0x7c), word(0x74) + part(0x7e), word(0x78)];
    at.iter().all(|c| c.abs() < 1e5).then_some(at)
}

/// The props that carry the hits' lamps, each with its lamp's place: the title leaves them out of their lamps' shadow maps (shaders/replace, lamp_post.hlsli).
/// Not buildings that lamps belong to: the light would go through their walls.
fn owners(listed: &HashSet<usize>) -> Vec<larp_gpu::far_lamps::Owner> {
    let mut found: Vec<_> = listed
        .iter()
        .filter_map(|&lamp| {
            let e: Vec<u8> = copy(lamp, THING + 8)?;
            let thing: Vec<u8> = copy(usize::from_le_bytes(e[THING..THING + 8].try_into().ok()?), 0x80)?;
            if thing[TYPE] != PROP { None } else { stands(&e).zip(stands(&thing)) }
        })
        .collect();
    found.sort_by_key(|(lamp, _)| lamp.map(f32::to_bits));                          // (the list's order turns: the same lamps, the same rows)
    found
}

/// The size of a real lamp ([`larp_gpu::far_lamps::disc`]) by its fixture (pool's lamp +0xe0): the radius a half at +0xc0, and of a spot how far its disc is
/// pushed out, the 4th number of its shape (+0x50; title+0x13bbdf, 0x1f070b, 0x2280bf hand it to 0x5523e70). Many lamps share a fixture, and they are the map's:
/// asked for anew after a while, as another may be loaded at the same address.
struct Sizes(HashMap<usize, u32>, Instant);

impl Sizes {
    const RADIUS: usize = 0xc0;
    const SHAPE: usize = 0x50;
    const PUSH: usize = 0xc;

    fn of(&mut self, fixture: usize) -> u32 {
        if self.1.elapsed() > Duration::from_secs(5) {
            *self = Sizes(HashMap::new(), Instant::now());
        }
        *self.0.entry(fixture).or_insert_with(|| {
            let Some(radius) = one::<u16>(fixture + Self::RADIUS) else { return 0 };
            let push = one::<usize>(fixture + Self::SHAPE).and_then(|shape| one::<f32>(shape.checked_add(Self::PUSH)?)).unwrap_or(0.0);
            larp_gpu::far_lamps::disc(radius, push)
        })
    }
}

/// Where real lamps stand: whether the hits' list has them, and their size, by cells of 1 m.
#[derive(Default)]
struct Real(HashMap<[i32; 3], Vec<([f32; 3], bool, u32)>>);

impl Real {
    fn put(&mut self, at: [f32; 3], listed: bool, size: u32) {
        self.0.entry(at.map(|c| c.floor() as i32)).or_default().push((at, listed, size));
    }

    /// The real lamp at `at`: whether it is in the hits' list, and its size.
    fn there(&self, at: [f32; 3]) -> Option<(bool, u32)> {
        let (low, high) = (at.map(|c| (c - SAME).floor() as i32), at.map(|c| (c + SAME).floor() as i32));
        let mut found: Option<(bool, u32)> = None;
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    for (p, listed, size) in self.0.get(&[x, y, z]).into_iter().flatten() {
                        if p.iter().zip(at).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() < SAME * SAME {
                            let (before, other) = found.unwrap_or_default();
                            found = Some((before | listed, other.max(*size)));
                        }
                    }
                }
            }
        }
        found
    }

    /// The pool as it is now (title+0x4ff5220 goes through it; its places are in parts of 32 m). `listed`: the hits' lamps ([`listed`]).
    fn now(base: usize, listed: &HashSet<usize>, sizes: &mut Sizes) -> Option<Real> {
        let pool: usize = one(base + POOL)?;
        let (first, [size, places]) = (one::<usize>(pool)?, one::<[u32; 2]>(pool + 8)?);
        if !(0xe8..=0x1000).contains(&size) || !(1..=MOST_POOL).contains(&places) {
            return None;
        }
        let size = size as usize;
        let all: Vec<u8> = copy(first, size * places as usize)?;
        let mut real = Real::default();
        for (i, e) in all.chunks_exact(size).enumerate() {
            let word = |at: usize| u32::from_le_bytes([e[at], e[at + 1], e[at + 2], e[at + 3]]);
            let far = |at: usize| u64::from(word(at)) | u64::from(word(at + 4)) << 32;
            if far(0) == 0 || !(0x1_0000..1 << 47).contains(&far(0xe0)) {
                continue;
            }
            if let Some(at) = stands(e) {
                let hit = listed.contains(&(first + size * i));
                real.put(at, hit, if hit { 0 } else { sizes.of(far(0xe0) as usize) });
            }
        }
        Some(real)
    }
}

/// The pool's lamps in the hits' list, if it is met whole. The title sets its count to 0 every frame and puts the lamps in one by one: whole is
/// what does not grow any more within a millisecond (0 after it: the next frame has begun).
fn listed(base: usize) -> Option<HashSet<usize>> {
    let (count, first, row, lamp) = HITS;
    let now = || one::<u32>(base + count).filter(|c| *c <= 248);
    for _ in 0..30 {
        let before = now()?;
        if before > 0 {
            let rows: Vec<u8> = copy(base + first, row * before as usize)?;
            let same = now()? == before;
            std::thread::sleep(Duration::from_millis(1));
            let after = now()?;
            if same && (after == 0 || after == before) {
                return Some(rows.chunks_exact(row).map(|r| usize::from_le_bytes(r[lamp..lamp + 8].try_into().unwrap_or_default())).collect());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

/// How much of a lamp of the files the glass takes, of 255. `byte`, `flags`: the title's two of the lamp.
fn share(byte: u8, flags: u8, real: Option<bool>) -> u8 {
    if flags & 3 != 2 || flags & 4 == 0 {
        return 0;
    }
    match real {
        Some(false) => 255,
        _ => {
            let b = f32::from(byte) / 255.0;
            (255.0 * b * b + 0.5) as u8
        }
    }
}

/// Which lamp of the files each given one is.
type Place = (Key, usize);

/// Each one's share, and the size of the real spot it stands for, or 0.
fn shares(places: &[Place], lamps: &HashMap<Key, Vec<Option<Filed>>>, real: &Real) -> (Vec<u8>, Vec<u32>) {
    let mut bytes: HashMap<Key, Option<Vec<[u8; 2]>>> = HashMap::new();
    places
        .iter()
        .map(|(key, i)| {
            let own = bytes.entry(*key).or_insert_with(|| copy(key.shares, usize::from(key.count)));
            let (Some(own), Some(Some(filed))) = (own, lamps.get(key).and_then(|l| l.get(*i))) else { return (0, 0) };
            let there = real.there(filed.lamp.at);
            // (a spot's only: what the title makes of a ball's is not known well enough, lamp_disc.hlsli)
            let size = there.filter(|t| !t.0 && matches!(filed.lamp.kind, Kind::Spot(..))).map_or(0, |t| t.1);
            (share(own[*i][0], own[*i][1], there.map(|t| t.0)), size)
        })
        .unzip()
}

fn run(base: usize) {
    let mut lamps: HashMap<Key, Vec<Option<Filed>>> = HashMap::new();
    let mut given: Vec<Place> = Vec::new();
    let mut last: Option<(Instant, [f32; 3])> = None;
    let mut stale = true;
    let (mut hits, mut without) = (HashSet::new(), 0);
    let mut asked_means: Option<Instant> = None;
    let mut sizes = Sizes(HashMap::new(), Instant::now());
    loop {
        std::thread::sleep(LOOK_EVERY);
        if !larp_gpu::far_lamps::wanted() {
            larp_gpu::far_lamps::rest();
            (given, last, stale) = (Vec::new(), None, true);
            continue;
        }
        let Some(loaded) = loaded(base) else { continue };
        let before = lamps.len();
        lamps.retain(|k, _| loaded.contains(k));
        stale |= lamps.len() != before;
        for key in &loaded {
            if !lamps.contains_key(key)
                && let Some(read) = sector(key)
            {
                lamps.insert(*key, read);
                stale = true;
            }
        }
        if stale {
            ask(&lamps);
        }
        if stale || asked_means.is_none_or(|at| at.elapsed() >= GIVE_EVERY) {
            let numbers = asked().as_ref().map_or_else(Vec::new, |a| a.numbers.clone());
            // (none at all if the table can not be read: then nothing is known to be steady, and the lamps wait)
            let Some(means) = means(base, &numbers) else { continue };
            if let Some(a) = asked().as_mut() {
                a.means = means;
            }
            asked_means = Some(Instant::now());
        }
        match listed(base) {
            Some(now) => (hits, without) = (now, 0),
            None => without += 1,
        }
        if without >= NO_LIST {
            hits.clear();
        } else if hits.is_empty() {
            continue;                                                               // (not known yet: every near lamp would count twice)
        }
        let Some(real) = Real::now(base, &hits, &mut sizes) else { continue };
        if !given.is_empty() {
            let (shares, discs) = shares(&given, &lamps, &real);
            larp_gpu::far_lamps::set_shares(&shares);
            larp_gpu::far_lamps::set_discs(&discs);
        }
        larp_gpu::far_lamps::set_owners(&owners(&hits));
        let Some(camera) = one::<[f32; 3]>(base + CAMERA).filter(|c| c.iter().all(|v| v.is_finite())) else { continue };
        let moved = last.is_none_or(|(_, at)| distance(at, camera) > 0.5 * MARGIN);
        let turned = asked().as_ref().is_some_and(|a| a.changed);
        if !(stale || moved || turned) || last.is_some_and(|(when, _)| when.elapsed() < GIVE_EVERY) {
            continue;
        }
        if let Some(a) = asked().as_mut() {
            a.changed = false;
        }
        let Some((mut chosen, places, ends)) = choose(base, &lamps, camera) else { continue };
        let (shares, discs) = shares(&places, &lamps, &real);
        chosen.iter_mut().zip(discs).for_each(|(lamp, disc)| lamp.disc = disc);
        if chosen.is_empty() {
            larp_gpu::far_lamps::rest();
        } else if larp_gpu::far_lamps::give(&chosen, &ends, &shares).is_none() {
            stale = true;
            continue;
        }
        static SAID: AtomicBool = AtomicBool::new(false);
        if !chosen.is_empty() && !SAID.swap(true, Relaxed) {
            tracing::info!(sectors = lamps.len(), on = chosen.len(), "far lamps in reflections: the first set");
        }
        (given, last, stale) = (places, Some((Instant::now(), camera)), false);
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

/// The sectors there are now.
fn loaded(base: usize) -> Option<HashSet<Key>> {
    let count = one::<u32>(base + SECTOR_COUNT).filter(|c| (1..=MOST_SECTORS).contains(c))? as usize;
    let rows: Vec<u8> = copy(one(base + SECTORS)?, SECTOR * count)?;
    Some(rows.chunks_exact(SECTOR).filter_map(key).collect())
}

/// Tells the title's thread which lights to ask for; what is known of them stays.
fn ask(lamps: &HashMap<Key, Vec<Option<Filed>>>) {
    let numbers: HashSet<u32> = lamps.values().flatten().flatten().map(|f| f.number).collect();
    let mut asked = asked();
    let ask = asked.get_or_insert_with(|| Asked { numbers: Vec::new(), next: 0, known: HashMap::new(), means: HashMap::new(), changed: false });
    ask.known.retain(|n, _| numbers.contains(n));
    ask.numbers = numbers.into_iter().collect();
    ask.next = 0;
}

/// The lamps that are lit and within their level's distance, the nearest first, with the look the title gives all of them.
fn choose(base: usize, lamps: &HashMap<Key, Vec<Option<Filed>>>, camera: [f32; 3]) -> Option<(Vec<Lamp>, Vec<Place>, Ends)> {
    let ends = Ends { ends: one(base + ENDS)?, widths: one(base + WIDTHS)? };
    let look: [f32; 3] = one(base + LOOK)?;
    let (strength, reach): (f32, f32) = (one(base + STRENGTH)?, one(base + REACH)?);
    let asked = asked();
    let known = &asked.as_ref()?.known;
    let mut found: Vec<(f32, Lamp, Place)> = Vec::new();
    for (key, of) in lamps {
        for (i, filed) in of.iter().enumerate() {
            let Some(Filed { mut lamp, number }) = *filed else { continue };
            let away = distance(lamp.at, camera);
            if away > ends.ends[usize::from(lamp.level.min(2))] + MARGIN {
                continue;
            }
            let Some(&(bright, own)) = known.get(&number) else { continue };
            // (the title keeps 1/255 steps of it: title+0x1cd8142)
            let bright = (255.0 * bright.min(1.0) + 0.5).floor() / 255.0;
            let colour = own.unwrap_or(lamp.colour);
            lamp.colour = std::array::from_fn(|k| (f32::from(colour[k]) * look[k]).clamp(0.0, 255.0) as u8);
            lamp.strength *= bright * strength;
            lamp.reach *= reach;
            // (a longer reach is no lamp's: memory that was given to something else while it was read)
            if lamp.strength > 0.0 && lamp.reach > 0.0 && lamp.reach < 2000.0 {
                found.push((away, lamp, (*key, i)));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(LAMPS);
    let (lamps, places) = found.into_iter().map(|(_, lamp, place)| (lamp, place)).unzip();
    Some((lamps, places, ends))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamp_is_taken_once() {
        // no real lamp there: the title's byte, squared
        assert_eq!((share(255, 6, None), share(128, 6, None), share(0, 6, None)), (255, 64, 0));
        // a real one: all of it, but where the hits have it only what it lacks, as the street does
        assert_eq!((share(0, 6, Some(false)), share(0, 6, Some(true)), share(159, 6, Some(true))), (255, 0, 99));
        // switched off by its flags
        assert_eq!((share(255, 4, None), share(255, 2, Some(false))), (0, 0));
    }

    #[test]
    fn a_lamp_that_goes_out_by_chance_has_its_mean() {
        assert_eq!((mean([1.0, 0.0], 0), mean([1.0, 0.0], 32_768), mean([0.5, 1.0], 99_999)), (1.0, 0.5, 1.0));
        assert!((mean([1.0, 0.0], 1081) - 0.983_505).abs() < 1e-5);
    }

    #[test]
    fn a_real_lamp_is_found_at_its_place() {
        let mut real = Real::default();
        real.put([-445.29, 1385.52, 23.99], true, 0);
        real.put([10.0, 10.0, 10.0], false, 0x1f_2e66);
        assert_eq!(real.there([-445.31, 1385.50, 24.01]), Some((true, 0)));
        assert_eq!(real.there([9.98, 10.02, 10.0]), Some((false, 0x1f_2e66)));
        assert_eq!(real.there([9.9, 10.0, 10.0]), None);
    }

    #[test]
    fn a_thing_stands_at_metres_and_parts() {
        let mut e = [0u8; 0x80];
        for (at, v) in [(0x70, 9.947f32), (0x74, -8.369), (0x78, 2.163)] {
            e[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        e[0x7c..0x80].copy_from_slice(&[0xee, 0xff, 0x2c, 0x00]);
        let [x, y, z] = stands(&e).unwrap();
        assert!((x + 566.053).abs() < 1e-3 && (y - 1399.631).abs() < 1e-3 && z == 2.163);
    }

    #[test]
    fn bytes_are_angles_and_sizes_as_the_title_has_them() {
        let Some(Kind::Spot(cosine, per)) = kind(2, 0, 106, [0.0; 3]) else { panic!() };
        assert!((cosine - 74.823_53f32.to_radians().cos()).abs() < 1e-6);
        assert!((per - 1.0 / (1f32.to_radians().cos() - cosine)).abs() < 1e-5);
        assert_eq!(kind(4, 0, 100, [0.0; 3]), Some(Kind::Pipe(54.901_962)));
        assert!(kind(7, 1, 1, [0.0; 3]).is_none());
        assert_eq!((half(0x3c00), half(0xb800), half(0)), (1.0, -0.5, 0.0));
    }

    #[test]
    fn a_fixture_has_its_lamps_size() {
        let shape = [0.6f32, 0.9, 1.0, 0.12, 0.1, 0.0];
        let mut fixture = [0u64; 0x20];
        fixture[Sizes::SHAPE / 8] = shape.as_ptr() as u64;
        fixture[Sizes::RADIUS / 8] = 0x2e66;
        let mut sizes = Sizes(HashMap::new(), Instant::now());
        assert_eq!(sizes.of(fixture.as_ptr() as usize), 0x1f_2e66);
        // no shape: a ball's radius alone; no fixture: none
        fixture[Sizes::SHAPE / 8] = 0;
        let mut sizes = Sizes(HashMap::new(), Instant::now());
        assert_eq!((sizes.of(fixture.as_ptr() as usize), sizes.of(0x1_0000)), (0x2e66, 0));
    }

    #[test]
    fn memory_that_is_not_there_is_none() {
        assert!(copy::<u32>(0x1_0000, 4).is_none() && copy::<u32>(0, 4).is_none());
        let there = [7u32, 8, 9];
        assert_eq!(copy::<u32>(there.as_ptr() as usize, 3), Some(vec![7, 8, 9]));
    }
}
