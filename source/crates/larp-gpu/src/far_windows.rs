//! The lit windows of far towers in reflections. On by default, `far_windows 0` in `live/switch.txt` switches it off.
//!
//! Past a building's own distance the title draws every window of it as a small quad over the street's picture
//! (`PS_DistantWindowEmissives`, b611cae927f41d36). They are in no ray-tracing structure, so a tower that shines in the
//! street is dark in glass. A pass of ours puts every reflected way through the same quads:
//!
//! - `larp-hle`'s `rtultra/far_windows.rs` reads the title's loaded files of windows ([`Raw`]), and once a frame the numbers
//!   the title draws them with ([`Numbers`]) and the buildings' lights by the time of day;
//! - here a thread sorts each file's windows into a tree of boxes ([`pack`]) and writes it where the card reads it ([`Store`]);
//! - right after [`PASS`], the last of the title's programs that writes a reflected ray's light in glass, the pass
//!   (`shaders/replace/fa2057e001100025.compute.hlsl`) is recorded over the views that program just ran with ([`record`]).
//!
//! It traces no structure of the title's, so no mask is spent and no other ray meets a window; no program of the title's changes.

use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, mpsc};

use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::*;

/// `CS_ResolveScreenSpace`.
pub(crate) const PASS: &str = "130d3d04172e5456";
/// Our program's name in the folder of replacements: no program of the title's has it.
const OWN: &str = "fa2057e001100025";
/// Where [`PASS`] has what we read: the root table (a slot of its root signature) and the entry of it, in the order of the
/// shader's constants.
pub(crate) const VIEWS: [(usize, usize); 15] = [
    (1, 0x20 / 32),   // the hit words
    (1, 0xa0 / 32),   // the view
    (1, 0x160 / 32),  // the rays' words
    (1, 0x1e0 / 32),  // the depth
    (1, 0x200 / 32),  // the light, written
    (1, 0x240 / 32),  // the frame
    (0, 0x1020 / 32), // the pictures' sizes
    (0, 0x2c0 / 32),  // the exposure
    (0, 0x1000 / 32), // the air
    (0, 0x1080 / 32), // the fog
    (0, 0x380 / 32),  // the place
    (0, 0x8a0 / 32),  // the air's ramp
    (0, 0x7c0 / 32),  // the ground's fog
    (0, 0x880 / 32),  // the rain
    (0, 0x320 / 32),  // the sky's shape
];
/// The light again, for its size: the root table, and the bytes to it.
pub(crate) const LIGHT_VIEW: (usize, u64) = (1, 0x200);
/// The root constant that says which reflections: 0 opaque things', 1 glass', 2 water's. Other programs that write the light
/// follow [`PASS`] for the opaque ones, so those get nothing here.
pub(crate) const KIND: usize = 2;

pub fn wanted() -> bool {
    level() > 0
}

/// 1: on; 2: every window met shines the same (to look at places alone).
fn level() -> u32 {
    crate::live::switch("far_windows").map_or(1, |v| u32::try_from(v).unwrap_or(0).min(2))
}

// ---- what the title has ----

/// A loaded file, by the title's addresses and counts of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub id: u32,
    pub windows: u32,
    pub types: u32,
    pub windows_at: usize,
    pub types_at: usize,
}

/// A building's kind of windows, as the title's item has it.
#[derive(Clone, Debug)]
pub struct Type {
    /// Its middle by level, and the distances it begins at by level (the nearer and the farther of each); None: `middle` alone.
    pub levels: Option<([[f32; 3]; 5], [[u16; 2]; 6])>,
    pub middle: [f32; 3],
    /// Its first window in the file, and each one's state from there.
    pub first: u32,
    pub states: Vec<u32>,
    /// Its light among the file's.
    pub light: u32,
    /// Which push off the wall it has without levels.
    pub push: u32,
}

/// A file, copied out of the title's memory.
pub struct Raw {
    pub key: Key,
    /// 28 bytes each: a corner, two half edges, kind and picture.
    pub windows: Vec<[u8; WINDOW_IN]>,
    pub types: Vec<Type>,
    pub lights: Vec<Light>,
}

pub const WINDOW_IN: usize = 28;
/// A light by the time of day: brightness late | early << 16 (halves), its number among the title's, the minute it begins |
/// minutes it is spread over << 16, colour late, colour early.
pub type Light = [u32; 5];

/// The numbers of a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Numbers {
    pub time: u32,
    pub cells: u32,
    pub gamma: f32,
    pub strength: f32,
    pub fade: f32,
    pub pane: f32,
    pub pane_most: f32,
    pub level: u32,
    pub atlas: u32,
    pub seed: u32,
    pub start: u32,
    pub factors: [f32; 7],
    pub offs: [f32; 6],
    pub palette: [u32; 65],
}

// ---- how the shader reads it ----

const NODE: usize = 32;
const WINDOW: usize = 32;
const TYPE: usize = 100;
const LIGHT: usize = 20;
const FILE: usize = 64;
/// The files' list in a frame's head, and how many of them there can be.
const LIST: usize = 400;
const FILES: usize = 200;
const HEAD: usize = (LIST + FILE * FILES).next_multiple_of(256);
/// Heads in turn: more than there are frames under way.
const HEADS: usize = 16;
const LEAF: usize = 4;
const SPACE: usize = 64 << 20;
/// Bytes let go are given out again after this many frames.
const REST: u64 = HEADS as u64;

/// A file as the card reads it: nodes, windows, types, lights, one after the other.
#[derive(Default)]
struct Packed {
    bytes: Vec<u8>,
    windows_at: usize,
    types_at: usize,
    lights_at: usize,
    lights: Vec<Light>,
    low: [f32; 3],
    high: [f32; 3],
    /// Half the diagonal of its largest window.
    half: f32,
    /// How long a way from the eye is at least before it meets a lit window of it, the fade not counted ([`nearest`]).
    nearest: f32,
}

fn put(bytes: &mut [u8], at: usize, words: &[u32]) {
    for (to, word) in bytes[at..at + 4 * words.len()].chunks_exact_mut(4).zip(words) {
        to.copy_from_slice(&word.to_le_bytes());
    }
}

/// An IEEE half as a float (`f16tof32`).
fn half(h: u16) -> f32 {
    let (sign, e, m) = (if h >> 15 != 0 { -1.0 } else { 1.0 }, i32::from(h >> 10 & 31), f32::from(h & 1023));
    sign * match e {
        0 => m * 2f32.powi(-24),
        31 => if m == 0.0 { f32::INFINITY } else { f32::NAN },
        e => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

/// A float as the nearest half, for brightnesses.
pub fn to_half(v: f32) -> u16 {
    if !(v > 0.0) {
        return 0;
    }
    if v >= 65504.0 {
        return 0x7bff;
    }
    if v < 2f32.powi(-14) {
        return (v * 2f32.powi(24)).round() as u16;
    }
    // (The rounding may carry into the exponent, which is right.)
    let bits = v.to_bits() + 0x1000;
    ((bits >> 13) - (112 << 10)) as u16
}

struct Quad {
    low: [f32; 3],
    high: [f32; 3],
    middle: [f32; 3],
    words: [u32; 8],
}

fn quad(window: &[u8; WINDOW_IN], types: &[Type], index: u32, half_most: &mut f32) -> Option<Quad> {
    let word = |i: usize| u32::from_le_bytes([window[4 * i], window[4 * i + 1], window[4 * i + 2], window[4 * i + 3]]);
    let edge = |i: usize| half(u16::from_le_bytes([window[12 + 2 * i], window[13 + 2 * i]]));
    let about = word(6);
    let of = types.get((about & 0xffff) as usize)?;
    let state = *of.states.get(index.checked_sub(of.first)? as usize)?;
    let at = [0, 1, 2].map(|i| f32::from_bits(word(i)));
    let (a, b) = ([0, 1, 2].map(edge), [3, 4, 5].map(edge));
    let mut quad = Quad { low: at, high: at, middle: [0.0; 3], words: [0; 8] };
    let mut across = 0f32;
    for i in 0..3 {
        for corner in [at[i] - a[i], at[i] - b[i], at[i] - a[i] - b[i]] {
            quad.low[i] = quad.low[i].min(corner);
            quad.high[i] = quad.high[i].max(corner);
        }
        quad.middle[i] = at[i] - 0.5 * (a[i] + b[i]);
        across += (a[i].abs() + b[i].abs()).powi(2);
    }
    if !quad.middle.iter().chain(&quad.low).chain(&quad.high).all(|v| v.is_finite()) {
        return None;
    }
    *half_most = half_most.max(0.5 * across.sqrt());
    quad.words = [word(0), word(1), word(2), word(3), word(4), word(5), about & 0x00ff_ffff, state];
    Some(quad)
}

/// A window is lit where its building's middle is further off than the building's distance (less the fade, which a head takes off).
/// It lies `beside` the middle, so the way to it is at least the distance less that.
fn nearest(raw: &Raw) -> f32 {
    let mut beside = vec![0f32; raw.types.len()];
    for w in &raw.windows {
        let float = |i: usize| f32::from_le_bytes([w[4 * i], w[4 * i + 1], w[4 * i + 2], w[4 * i + 3]]);
        let edges: f32 = (0..6).map(|i| half(u16::from_le_bytes([w[12 + 2 * i], w[13 + 2 * i]])).abs()).sum();
        if let (Some(b), Some(of)) = (beside.get_mut(usize::from(u16::from_le_bytes([w[24], w[25]]))), raw.types.get(usize::from(u16::from_le_bytes([w[24], w[25]])))) {
            let off = (0..3).map(|i| (float(i) - of.middle[i]).powi(2)).sum::<f32>().sqrt();
            // (Four times: a window grows by so much at most.)
            *b = b.max(off + 4.0 * edges);
        }
    }
    let begins = |of: &Type| match &of.levels {
        Some((_, reach)) => reach.iter().flatten().fold(f32::MAX, |a, &b| a.min(f32::from(b))),
        None => f32::from_bits(NO_LEVELS.load(Relaxed)),
    };
    raw.types.iter().zip(&beside).map(|(of, b)| begins(of) - b).fold(f32::MAX, f32::min)
}

fn pack(raw: &Raw) -> Packed {
    let mut packed = Packed { nearest: nearest(raw), low: [f32::MAX; 3], high: [f32::MIN; 3], ..Default::default() };
    let mut quads: Vec<Quad> =
        raw.windows.iter().enumerate().filter_map(|(i, w)| quad(w, &raw.types, i as u32, &mut packed.half)).collect();
    if quads.is_empty() {
        return packed;
    }
    // A node's children lie side by side, so the tree has 2n - 1 nodes with every leaf below it filled as the halving falls.
    let mut nodes: Vec<([f32; 3], [f32; 3], u32, u32)> = vec![([0.0; 3], [0.0; 3], 0, 0)];
    let mut open = vec![(0usize, 0usize, quads.len())];
    while let Some((node, from, to)) = open.pop() {
        let (mut low, mut high, mut near, mut far) = ([f32::MAX; 3], [f32::MIN; 3], [f32::MAX; 3], [f32::MIN; 3]);
        for q in &quads[from..to] {
            for i in 0..3 {
                low[i] = low[i].min(q.low[i]);
                high[i] = high[i].max(q.high[i]);
                near[i] = near[i].min(q.middle[i]);
                far[i] = far[i].max(q.middle[i]);
            }
        }
        if to - from <= LEAF {
            nodes[node] = (low, high, from as u32, (to - from) as u32);
            continue;
        }
        let axis = (0..3).max_by(|&a, &b| (far[a] - near[a]).total_cmp(&(far[b] - near[b]))).unwrap_or(0);
        let middle = (to - from) / 2;
        quads[from..to].select_nth_unstable_by(middle, |a, b| a.middle[axis].total_cmp(&b.middle[axis]));
        let first = nodes.len();
        nodes[node] = (low, high, first as u32, 0);
        nodes.extend([([0.0; 3], [0.0; 3], 0, 0); 2]);
        open.push((first, from, from + middle));
        open.push((first + 1, from + middle, to));
    }
    (packed.low, packed.high) = (nodes[0].0, nodes[0].1);
    packed.windows_at = NODE * nodes.len();
    packed.types_at = packed.windows_at + WINDOW * quads.len();
    packed.lights_at = packed.types_at + TYPE * raw.types.len();
    packed.bytes = vec![0; (packed.lights_at + LIGHT * raw.lights.len()).next_multiple_of(16)];
    for (i, (low, high, first, count)) in nodes.iter().enumerate() {
        let (l, h) = (low.map(f32::to_bits), high.map(f32::to_bits));
        put(&mut packed.bytes, NODE * i, &[l[0], l[1], l[2], h[0], h[1], h[2], *first, *count]);
    }
    for (i, quad) in quads.iter().enumerate() {
        put(&mut packed.bytes, packed.windows_at + WINDOW * i, &quad.words);
    }
    for (i, of) in raw.types.iter().enumerate() {
        put(&mut packed.bytes, packed.types_at + TYPE * i, &type_words(of, raw.lights.len()));
    }
    for (i, light) in raw.lights.iter().enumerate() {
        put(&mut packed.bytes, packed.lights_at + LIGHT * i, light);
    }
    packed.lights.clone_from(&raw.lights);
    packed
}

/// A type: its middle, its light (bit 31: it has no levels), and by level its two distances and its middle.
fn type_words(of: &Type, lights: usize) -> [u32; TYPE / 4] {
    let mut words = [0u32; TYPE / 4];
    words[..3].copy_from_slice(&of.middle.map(f32::to_bits));
    let light = of.light.min(lights.saturating_sub(1) as u32) & 0xff_ffff;
    match &of.levels {
        Some((middles, reach)) => {
            words[3] = light;
            for (i, [near, far]) in reach.iter().enumerate() {
                words[4 + i] = u32::from(*near) | u32::from(*far) << 16;
            }
            for (i, middle) in middles.iter().enumerate() {
                words[10 + 3 * i..13 + 3 * i].copy_from_slice(&middle.map(f32::to_bits));
            }
        }
        None => {
            words[3] = light | 1 << 31;
            words[4] = NO_LEVELS.load(Relaxed);
            words[5] = of.push.min(5);
        }
    }
    words
}

/// The distance of a type without levels, a number of the title's code (as bits).
static NO_LEVELS: AtomicU32 = AtomicU32::new(0);

pub fn set_no_levels(distance: f32) {
    NO_LEVELS.store(distance.to_bits(), Relaxed);
}

/// Which bytes of the store are free, first fit.
struct Room {
    free: Vec<(usize, usize)>,
    resting: Vec<(u64, usize, usize)>,
}

impl Room {
    fn new(from: usize, to: usize) -> Self {
        Self { free: vec![(from, to - from)], resting: Vec::new() }
    }

    fn take(&mut self, len: usize) -> Option<usize> {
        let len = len.next_multiple_of(256);
        let i = self.free.iter().position(|f| f.1 >= len)?;
        let at = self.free[i].0;
        self.free[i] = (at + len, self.free[i].1 - len);
        if self.free[i].1 == 0 {
            self.free.remove(i);
        }
        Some(at)
    }

    fn leave(&mut self, now: u64, at: usize, len: usize) {
        self.resting.push((now, at, len.next_multiple_of(256)));
    }

    fn frame(&mut self, now: u64) {
        let resting = std::mem::take(&mut self.resting);
        for (then, at, len) in resting {
            if now.wrapping_sub(then) <= REST {
                self.resting.push((then, at, len));
                continue;
            }
            let i = self.free.partition_point(|f| f.0 < at);
            self.free.insert(i, (at, len));
            if self.free.get(i + 1).is_some_and(|f| f.0 == at + len) {
                self.free[i].1 += self.free.remove(i + 1).1;
            }
            if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == at {
                self.free[i - 1].1 += self.free.remove(i).1;
            }
        }
    }
}

struct Placed {
    at: usize,
    packed: Packed,
}

enum Slot {
    /// Being sorted.
    Under,
    In(Placed),
    /// There was no room, or it has nothing to show.
    Out,
}

/// The buffer the card reads: heads first, then the files.
struct Store {
    _resource: ID3D12Resource,
    _heap: Option<ID3D12Heap>,
    card: u64,
    bytes: *mut u8,
}

// SAFETY: a mapping that lives as long as the process; written under `STATE`'s lock only.
unsafe impl Send for Store {}
// SAFETY: as above.
unsafe impl Sync for Store {}

impl Store {
    fn make() -> Option<Self> {
        let host = crate::host::host()?;
        let pool = crate::hostmem::Pool::RayTracing;
        let (resource, heap, bytes) = match host.uav_buffer_in_gpu_upload_heap(pool, SPACE as u64, 0) {
            Some((resource, heap, bytes)) => (resource, Some(heap), bytes),
            None => {
                let (resource, bytes) = host.shared_buffer(pool, SPACE as u64)?;
                (resource, None, bytes)
            }
        };
        tracing::info!(megabytes = SPACE >> 20, on_card = heap.is_some(), "far windows in reflections: their memory made");
        // SAFETY: a live buffer.
        let card = unsafe { resource.GetGPUVirtualAddress() };
        Some(Self { _resource: resource, _heap: heap, card, bytes })
    }

    fn write(&self, at: usize, bytes: &[u8]) {
        assert!(at + bytes.len() <= SPACE);
        // SAFETY: inside the mapping, by the line above; no list in flight reads bytes just given out ([`Room`]).
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.bytes.add(at), bytes.len()) };
    }
}

fn store() -> Option<&'static Store> {
    static STORE: OnceLock<Option<Store>> = OnceLock::new();
    STORE.get_or_init(Store::make).as_ref()
}

struct State {
    files: HashMap<Key, Slot>,
    room: Room,
    turn: u64,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE
        .get_or_init(|| Mutex::new(State { files: HashMap::new(), room: Room::new(HEAD * HEADS, SPACE), turn: 0 }))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Where the newest head is, plus one; 0: there is none.
static NEWEST: AtomicU64 = AtomicU64::new(0);

/// Whether the file `key` was given ([`give`]) and is still loaded.
pub fn known(key: &Key) -> bool {
    state().files.contains_key(key)
}

/// A newly loaded file; sorted on a thread of ours.
pub fn give(raw: Raw) {
    static SORT: OnceLock<Option<mpsc::Sender<Raw>>> = OnceLock::new();
    let sort = SORT.get_or_init(|| {
        let (give, take) = mpsc::channel::<Raw>();
        std::thread::Builder::new()
            .name("larp far windows".to_owned())
            .spawn(move || {
                ready();
                for raw in take {
                    sorted(&raw);
                }
            })
            .ok()
            .map(|_| give)
    });
    let key = raw.key;
    let mut state = state();
    state.files.insert(key, Slot::Under);
    if sort.as_ref().is_none_or(|s| s.send(raw).is_err()) {
        state.files.insert(key, Slot::Out);
    }
}

fn sorted(raw: &Raw) {
    let packed = pack(raw);
    let mut state = state();
    // (It may be gone from the title meanwhile.)
    if !matches!(state.files.get(&raw.key), Some(Slot::Under)) {
        return;
    }
    let room = if packed.bytes.is_empty() { None } else { store().zip(state.room.take(packed.bytes.len())) };
    let slot = match room {
        Some((store, at)) => {
            store.write(at, &packed.bytes);
            Slot::In(Placed { at, packed: Packed { bytes: Vec::new(), ..packed } })
        }
        None => {
            if !packed.bytes.is_empty() {
                tracing::warn!(bytes = packed.bytes.len(), "far windows in reflections: no room for a file of them");
            }
            Slot::Out
        }
    };
    state.files.insert(raw.key, slot);
}

/// The lights of file `key` as they are now.
pub fn set_lights(key: &Key, lights: &[Light]) {
    let mut state = state();
    let (Some(Slot::In(file)), Some(store)) = (state.files.get_mut(key), store()) else { return };
    let at = file.at + file.packed.lights_at;
    for (i, (was, now)) in file.packed.lights.iter_mut().zip(lights).enumerate() {
        if was != now {
            let mut bytes = [0; LIGHT];
            put(&mut bytes, 0, now);
            store.write(at + LIGHT * i, &bytes);
            *was = *now;
        }
    }
}

/// A frame begins with `numbers` and the files `loaded`. Those not among them are let go.
pub fn frame(numbers: &Numbers, loaded: &[Key]) {
    let mut state = state();
    let state = &mut *state;
    state.turn += 1;
    let (turn, room) = (state.turn, &mut state.room);
    room.frame(turn);
    state.files.retain(|key, slot| {
        let stays = loaded.contains(key);
        if !stays && let Slot::In(file) = slot {
            let len = file.packed.lights_at + LIGHT * file.packed.lights.len();
            room.leave(turn, file.at, len.next_multiple_of(16));
        }
        stays
    });
    let files: Vec<&Placed> = loaded.iter().filter_map(|k| if let Some(Slot::In(f)) = state.files.get(k) { Some(f) } else { None }).collect();
    let (Some(store), false) = (store(), files.is_empty()) else {
        NEWEST.store(0, Relaxed);
        return;
    };
    let at = turn as usize % HEADS * HEAD;
    store.write(at, &head(numbers, &files));
    NEWEST.store(at as u64 + 1, Relaxed);
}

/// Nothing is shown until the next [`frame`].
pub fn rest() {
    NEWEST.store(0, Relaxed);
}

fn head(n: &Numbers, files: &[&Placed]) -> Vec<u8> {
    let files = &files[..files.len().min(FILES)];
    let mut bytes = vec![0; LIST + FILE * files.len()];
    let f = f32::to_bits;
    let push = n.offs.iter().fold(0f32, |a, b| a.max(b.abs()));
    // (Between a level's two distances with a factor from 0 to 1; no telling with another. The push moves a window too.)
    let between = n.factors[..6].iter().all(|f| (0.0..=1.0).contains(f));
    let nearest = |of: f32| if between { of - n.fade.max(0.0) - 4.0 * push - 1.0 } else { f32::MIN };
    let all = files.iter().fold(f32::MAX, |a, p| a.min(nearest(p.packed.nearest)));
    put(&mut bytes, 0, &[files.len() as u32, n.time, n.cells, f(n.gamma), f(n.strength), f(n.fade), f(n.pane), f(n.pane_most)]);
    put(&mut bytes, 32, &[n.level.min(5), f(all), n.atlas, n.seed, n.start, f(push)]);
    put(&mut bytes, 64, &n.factors.map(f));
    put(&mut bytes, 96, &n.offs.map(f));
    put(&mut bytes, 128, &n.palette);
    for (i, file) in files.iter().enumerate() {
        let (p, at) = (&file.packed, file.at as u32);
        let (low, high) = (p.low.map(f), p.high.map(f));
        let words = [low[0], low[1], low[2], high[0], high[1], high[2], at, at + p.windows_at as u32, at + p.types_at as u32, at + p.lights_at as u32, f(p.half), f(nearest(p.nearest))];
        put(&mut bytes, LIST + FILE * i, &words);
    }
    bytes
}

// ---- the pass ----

struct Pass {
    root: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
}

static MADE: OnceLock<Option<Pass>> = OnceLock::new();

/// Makes the pass; on our thread, so no list waits for the driver's compiler.
fn ready() {
    MADE.get_or_init(|| {
        let made = crate::shader_replace::own(OWN)
            .ok_or_else(|| format!("no {OWN}.compute.dxil"))
            .and_then(|code| Pass::make(&crate::host::host().ok_or("no host device")?.device, &code));
        made.inspect_err(|why| tracing::warn!("far windows in reflections: none: {why}")).ok()
    });
}

impl Pass {
    fn make(device: &ID3D12Device, code: &[u8]) -> Result<Self, String> {
        let root = signature(device).map_err(|e| format!("the root signature ({e})"))?;
        let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(root.clone())),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        };
        // SAFETY: the description points at the live code and root signature through the call.
        let pipeline = unsafe { device.CreateComputePipelineState(&desc) }.map_err(|e| format!("the pipeline ({e})"));
        // SAFETY: made above, not used after.
        unsafe { ManuallyDrop::drop(&mut desc.pRootSignature) };
        Ok(Self { root, pipeline: pipeline? })
    }

    /// The view heap is bound; `words`: [`VIEWS`]' words in [`PASS`]' tables, then the kind.
    fn record(&self, list: &ID3D12GraphicsCommandList, run: &Run) {
        let mut told = [0u32; CONSTANTS];
        told[..VIEWS.len()].copy_from_slice(&run.views);
        told[VIEWS.len()] = run.kind;
        told[VIEWS.len() + 1] = run.head;
        told[VIEWS.len() + 2] = run.test;
        // SAFETY: an open list; the buffers live as long as the process.
        unsafe {
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pipeline);
            list.SetComputeRoot32BitConstants(0, CONSTANTS as u32, told.as_ptr().cast(), 0);
            list.SetComputeRootShaderResourceView(1, run.shifts);
            list.SetComputeRootShaderResourceView(2, run.store);
            list.Dispatch(run.groups[0], run.groups[1], 1);
        }
    }
}

const CONSTANTS: usize = 20;

struct Run {
    views: [u32; VIEWS.len()],
    kind: u32,
    head: u32,
    test: u32,
    shifts: u64,
    store: u64,
    groups: [u32; 2],
}

fn signature(device: &ID3D12Device) -> windows::core::Result<ID3D12RootSignature> {
    use crate::host::{root_param_constants, root_param_descriptor};
    let params = [
        root_param_constants(0, CONSTANTS as u32),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
        root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 1),
    ];
    let sampler = |register, mode| D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: mode,
        AddressV: mode,
        AddressW: mode,
        BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        MaxAnisotropy: 1,
        MaxLOD: D3D12_FLOAT32_MAX,
        ShaderRegister: register,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        ..Default::default()
    };
    let samplers = [
        sampler(0, D3D12_TEXTURE_ADDRESS_MODE_CLAMP),
        sampler(1, D3D12_TEXTURE_ADDRESS_MODE_WRAP),
        sampler(2, D3D12_TEXTURE_ADDRESS_MODE_BORDER),
    ];
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: samplers.len() as u32,
        pStaticSamplers: samplers.as_ptr(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
    };
    // SAFETY: `desc` points at live arrays; the blob's bytes are used before it is let go.
    unsafe {
        let mut blob: Option<ID3DBlob> = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
        let blob = blob.ok_or_else(windows::core::Error::empty)?;
        device.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))
    }
}

/// Records the pass behind a dispatch of [`PASS`] that had `views` and `kind`, in the heap whose table of shifts is `shifts`, for
/// a picture of at most `size`. Whether it was: the list then has our root signature and pipeline.
pub(crate) fn record(list: &crate::host::HostList, views: [u32; VIEWS.len()], kind: u32, shifts: u64, size: [u32; 2]) -> bool {
    let newest = NEWEST.load(Relaxed);
    let test = level();
    if test == 0 || newest == 0 || !matches!(kind, 1 | 2) || size.contains(&0) {
        return false;
    }
    let (Some(Some(pass)), Some(store)) = (MADE.get(), store()) else { return false };
    let run = Run {
        views,
        kind,
        head: (newest - 1) as u32,
        test: test - 1,
        shifts,
        store: store.card,
        groups: size.map(|s| s.div_ceil(8)),
    };
    crate::barriers::sync_wait(list);
    pass.record(&list.list, &run);
    crate::barriers::sync_wait(list);
    static SAID: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
    if !SAID[kind as usize].swap(true, Relaxed) {
        tracing::info!(kind, ?size, atlas_at = run.head, "far windows in reflections: the pass runs (said once a kind)");
    }
    true
}

#[cfg(test)]
mod tests;
