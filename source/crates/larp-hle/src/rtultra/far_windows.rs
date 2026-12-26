//! (local) What the lit windows of far towers in reflections are drawn from (`larp_gpu::far_windows`; `far_windows 1` in the live
//! controls). Read in build 1.0.2.1 (b99f876b).
//!
//! The title keeps the windows of its far buildings in files by region. Once a frame a function of its render set-up
//! ([`SETUP`]) runs before the jobs that pick this frame's windows out of them. Ahead of it, on the same thread, the files
//! loaded since are copied (one a frame) and the frame's numbers are read. Nothing of the title's is written.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use larp_gpu::far_windows::{Key, Light, Numbers, Raw, Type, WINDOW_IN};

use super::read;

const SETUP: usize = 0x035d_34d0;
const SETUP_BYTES: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x48];
/// A light's brightnesses, times and colours by its number (win64; it only reads the title's table of lights).
const LIGHT: usize = 0x04da_33f0;
const LIGHT_BYTES: [u8; 11] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x4c, 0x8b, 0x5c, 0x24, 0x58];

const FILES: usize = 0x08d3_b7d8;
const FILE_COUNT: usize = 0x08d3_b7d4;
const FILE: usize = 0x38;
const ITEM: usize = 0x70;
/// The title's list of streamed files; a file's word there says whether its windows may be shown ([`shown`]).
const STREAMED: usize = 0x0a02_4310;
/// More than the title has room for: a count above says that we read something else.
const MOST_FILES: u32 = 200;
const MOST_TYPES: u32 = 0x1_0000;
const MOST_WINDOWS: u32 = 1 << 20;
const MOST_LIGHTS: u32 = 1 << 20;

/// Where the numbers of the title's draw are.
mod numbers {
    pub const TIME: usize = 0x08d3_bbf0;
    pub const CELLS: usize = 0x06b5_2718;
    pub const GAMMA: usize = 0x06b5_271c;
    pub const BRIGHT: usize = 0x06b5_2710;
    pub const BRIGHT_BY_TIME: usize = 0x0ab4_a924;
    pub const FADE: usize = 0x06b5_2728;
    /// Either's lowest bit: no fade.
    pub const NO_FADE: [usize; 2] = [0x08d3_bc1c, 0x08d3_bc24];
    pub const PANE: usize = 0x06b5_2720;
    pub const PANE_MOST: usize = 0x06b5_2724;
    pub const LEVEL: usize = 0x06b5_26f8;
    pub const MIDDLE: usize = 0x06b5_26fc;
    pub const START: usize = 0x08d3_bc20;
    pub const FACTORS: usize = 0x08d3_bc00;
    pub const OFFS: usize = 0x08d3_ba00;
    /// How many pushes [`OFFS`] has; a kind without levels has the last.
    pub const OFF_COUNT: usize = 0x08d3_b9fc;
    /// 64 colours of 3 bytes, from which the title fills its buffer each frame (the 65th is white).
    pub const PALETTE: usize = 0x08d3_ba20;
    pub const SEED: usize = 0x0ab5_cdc4;
    /// The rooms' picture, and the one while it is not loaded.
    pub const ROOMS: [usize; 2] = [0x08d3_bc50, 0x09f3_61d0];
    pub const VIEW_HEAP: usize = 0x0a94_3aa8;
    pub const NO_LEVELS: usize = 0x0615_9c5c;
}

static BASE: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static TURN: AtomicUsize = AtomicUsize::new(0);

/// # Safety
/// `base` is the title's image, not running yet.
pub(super) unsafe fn install(base: usize) {
    if super::fixes::left_stock("farwindows") {
        return;
    }
    // SAFETY: the title's code, by contract.
    if unsafe { read::<[u8; LIGHT_BYTES.len()]>(base, LIGHT) } != LIGHT_BYTES {
        tracing::warn!("far windows in reflections: none: title+{LIGHT:#x} is another function");
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: by contract; whole instructions without a relative operand.
    if let Err(e) = unsafe { larp_loader::callhook::hook_entry(base + SETUP, &SETUP_BYTES, before) } {
        tracing::warn!("far windows in reflections: none: {e}");
    }
}

unsafe extern "C" fn before(_: *mut larp_loader::callhook::Regs) {
    // SAFETY: the title runs, on the thread that sets up its frame.
    unsafe { super::far_lamps::frame() };
    super::own_light::frame();
    if !larp_gpu::far_windows::wanted() {
        if ON.swap(false, Relaxed) {
            larp_gpu::far_windows::rest();
        }
        return;
    }
    ON.store(true, Relaxed);
    // SAFETY: the title's image, on the thread that sets up its frame.
    unsafe { frame(BASE.load(Relaxed)) };
}

/// Whether the title draws file `id` now: its jobs pass over one whose streaming word has bit 7 and not bit 8 (title+0x35d2cad).
///
/// # Safety
/// `base` is the title's image; `id` is of a file in its list.
unsafe fn shown(base: usize, id: u32) -> bool {
    // SAFETY: by contract.
    unsafe {
        let words: usize = read(base, STREAMED);
        words == 0 || (id & 0x3f_ffff) == 0x3f_ffff || read::<u16>(words, 2 * (id & 0x3f_ffff) as usize) & 0x180 != 0x80
    }
}

/// A list of the title's: `count` of `T` at `at`, empty if it is not there.
///
/// # Safety
/// `at` is 0 or the title's list of that many.
unsafe fn list<T: Copy>(at: usize, count: u32) -> Vec<T> {
    if at == 0 {
        return Vec::new();
    }
    // SAFETY: by contract (records of the title's files lie at any step of 4).
    (0..count as usize).map(|i| unsafe { (at as *const T).add(i).read_unaligned() }).collect()
}

/// The places in a loaded file, all there.
struct Loaded {
    key: Key,
    lights: (usize, u32),
    kinds: (usize, u32),
}

/// # Safety
/// `entry` is one of the title's list of files.
unsafe fn loaded(entry: usize) -> Option<Loaded> {
    // SAFETY: by contract.
    unsafe {
        let (header, windows): (usize, usize) = (read(entry, 0), read(entry, 8));
        if header == 0 || windows == 0 {
            return None;
        }
        let key = Key {
            id: read(entry, 0x30),
            windows: read(windows, 8),
            types: read(header, 4),
            windows_at: read(windows, 0x18),
            types_at: read(header, 8),
        };
        let lights = (read(entry, 0x18), read(entry, 0x14));
        let kinds = (read(entry, 0x28), read(entry, 0x24));
        let sound = key.windows_at != 0
            && key.types_at != 0
            && lights.0 != 0
            && kinds.0 != 0
            && (1..=MOST_WINDOWS).contains(&key.windows)
            && (1..=MOST_TYPES).contains(&key.types)
            && (1..=MOST_LIGHTS).contains(&lights.1)
            && kinds.1 >= key.types;
        sound.then_some(Loaded { key, lights, kinds })
    }
}

/// # Safety
/// `base` is the title's image, on the thread that sets up its frame.
unsafe fn frame(base: usize) {
    // SAFETY: by contract; the title fills and empties its list of files on this thread or before it.
    unsafe {
        let (count, at): (u32, usize) = (read(base, FILE_COUNT), read(base, FILES));
        if at == 0 || count == 0 || count > MOST_FILES {
            larp_gpu::far_windows::rest();
            return;
        }
        let files: Vec<Loaded> = (0..count as usize).map(|i| at + FILE * i).filter(|&e| shown(base, read(e, 0x30))).filter_map(|e| loaded(e)).collect();
        larp_gpu::far_windows::set_no_levels(read(base, numbers::NO_LEVELS));
        match files.iter().find(|f| !larp_gpu::far_windows::known(&f.key)) {
            Some(new) => larp_gpu::far_windows::give(raw(base, new)),
            None if !files.is_empty() => {
                let file = &files[TURN.fetch_add(1, Relaxed) % files.len()];
                larp_gpu::far_windows::set_lights(&file.key, &lights(base, file));
            }
            None => {}
        }
        let keys: Vec<Key> = files.iter().map(|f| f.key).collect();
        match told(base) {
            Some(numbers) => larp_gpu::far_windows::frame(&numbers, &keys),
            None => larp_gpu::far_windows::rest(),
        }
    }
}

/// # Safety
/// As [`frame`].
unsafe fn lights(base: usize, file: &Loaded) -> Vec<Light> {
    type Read = unsafe extern "win64" fn(u32, *mut f32, *mut f32, *mut u32, *mut u32, *mut u32, *mut u32);
    // SAFETY: its first bytes were compared in `install`; it writes one number at each place it is given.
    unsafe {
        let ask: Read = std::mem::transmute(base + LIGHT);
        list::<u32>(file.lights.0, file.lights.1)
            .into_iter()
            .map(|number| {
                let (mut late, mut early, mut begins, mut over, mut colour_late, mut colour_early) = (0f32, 0f32, 0u32, 0u32, 0u32, 0u32);
                ask(number, &mut late, &mut early, &mut begins, &mut over, &mut colour_late, &mut colour_early);
                light(number, [late, early], [begins, over], [colour_late, colour_early])
            })
            .collect()
    }
}

/// As the title packs it for its vertex program.
fn light(number: u32, bright: [f32; 2], minutes: [u32; 2], colours: [u32; 2]) -> Light {
    let [late, early] = bright.map(|b| u32::from(larp_gpu::far_windows::to_half(b)));
    [late | early << 16, number, minutes[0] & 0xffff | minutes[1] << 16, colours[0], colours[1]]
}

/// # Safety
/// As [`frame`].
unsafe fn raw(base: usize, file: &Loaded) -> Raw {
    // SAFETY: by contract; the counts are the title's own.
    unsafe {
        let kinds = list::<u32>(file.kinds.0, file.key.types);
        let middle = read::<u32>(base, numbers::MIDDLE).min(4) as usize;
        let last = read::<u32>(base, numbers::OFF_COUNT).clamp(1, 6) - 1;
        let types = (0..file.key.types as usize)
            .map(|i| kind(file.key.types_at + ITEM * i, kinds[i], middle, last, file.key.windows))
            .collect();
        Raw { key: file.key, windows: list::<[u8; WINDOW_IN]>(file.key.windows_at, file.key.windows), types, lights: lights(base, file) }
    }
}

/// # Safety
/// `item` is a type of a loaded file with `windows` windows.
unsafe fn kind(item: usize, light: u32, middle: usize, last: u32, windows: u32) -> Type {
    // SAFETY: by contract.
    unsafe {
        let counts: [u32; 3] = [read(item, 0x44), read(item, 0x54), read(item, 0x64)];
        let (near, far, middles): (usize, usize, usize) = (read(item, 0x48), read(item, 0x58), read(item, 0x68));
        let states: u32 = read(item, 0x34);
        let corners: [f32; 8] = read(item, 0);
        let mut of = Type {
            levels: None,
            middle: [0, 1, 2].map(|i| 0.5 * (corners[i] + corners[4 + i])),
            first: read(item, 0x2c),
            states: list(read(item, 0x38), if states <= windows { states } else { 0 }),
            light,
            push: last,
        };
        if counts == [6, 6, 5] && near != 0 && far != 0 && middles != 0 {
            let (near, far) = (list::<u16>(near, 6), list::<u16>(far, 6));
            let middles = list::<[f32; 3]>(middles, 5);
            of.middle = middles[middle];
            of.levels = Some((std::array::from_fn(|i| middles[i]), std::array::from_fn(|i| [near[i], far[i]])));
        }
        of
    }
}

/// The numbers the title draws this frame's windows with. None while it has no picture of the rooms.
///
/// # Safety
/// As [`frame`].
unsafe fn told(base: usize) -> Option<Numbers> {
    // SAFETY: by contract.
    unsafe {
        let there = |at: usize| (at != 0).then_some(at);
        let rooms = there(read(base, numbers::ROOMS[0])).or_else(|| there(read(base, numbers::ROOMS[1])))?;
        let view = there(read::<usize>(rooms, 0x28))?;
        let (shown, heap): (usize, usize) = (read(view, 0x18), read(base, numbers::VIEW_HEAP));
        let colours: [[u8; 3]; 64] = read(base, numbers::PALETTE);
        let no_fade = numbers::NO_FADE.iter().any(|&at| read::<u32>(base, at) & 1 != 0);
        Some(Numbers {
            time: read(base, numbers::TIME),
            cells: read(base, numbers::CELLS),
            gamma: read(base, numbers::GAMMA),
            strength: read::<f32>(base, numbers::BRIGHT) * read::<f32>(base, numbers::BRIGHT_BY_TIME),
            fade: if no_fade { 0.0 } else { read::<i32>(base, numbers::FADE) as f32 },
            pane: read(base, numbers::PANE),
            pane_most: read(base, numbers::PANE_MOST),
            level: read(base, numbers::LEVEL),
            atlas: slot(shown, heap)?,
            seed: read(base, numbers::SEED),
            start: read(base, numbers::START),
            factors: read(base, numbers::FACTORS),
            offs: read(base, numbers::OFFS),
            palette: std::array::from_fn(|i| colours.get(i).map_or(u32::MAX, |c| u32::from_le_bytes([c[0], c[1], c[2], 0xff]))),
        })
    }
}

/// Which view of the title's heap at `heap` the one at `shown` is: our heap has it at the same place.
fn slot(shown: usize, heap: usize) -> Option<u32> {
    let bytes = shown.checked_sub(heap).filter(|b| heap != 0 && b % 32 == 0)?;
    u32::try_from(bytes / 32).ok().filter(|&s| s < 1 << 20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_is_known_by_its_place_in_the_heap() {
        assert_eq!(slot(0x5000 + 0x12b * 32, 0x5000), Some(0x12b));
        for (shown, heap) in [(0x4000, 0x5000), (0x5010, 0x5000), (0x5000, 0), (0x5000 + (32 << 20), 0x5000)] {
            assert_eq!(slot(shown, heap), None);
        }
    }

    #[test]
    fn a_light_is_packed_as_the_vertex_program_reads_it() {
        let l = light(77, [1.0, 0.5], [18 * 60, 90], [0xff_8040, 0]);
        assert_eq!(l, [0x3800_3c00, 77, 1080 | 90 << 16, 0xff_8040, 0]);
    }

    /// A file laid out as the title's, read back whole.
    #[test]
    fn a_kind_with_and_without_levels() {
        let (near, far, states) = ([400u16, 500, 600, 700, 800, 900], [800u16, 900, 1000, 1100, 1200, 1300], [7u32, 8, 9]);
        let middles: [[f32; 3]; 5] = std::array::from_fn(|i| [i as f32; 3]);
        let mut item = [0u8; ITEM];
        let mut set = |at: usize, bytes: &[u8]| item[at..at + bytes.len()].copy_from_slice(bytes);
        set(0, &(-2f32).to_le_bytes());
        set(0x10, &6f32.to_le_bytes());
        set(0x2c, &11u32.to_le_bytes());
        set(0x34, &3u32.to_le_bytes());
        set(0x38, &(states.as_ptr() as usize).to_le_bytes());
        for (at, count) in [(0x44, 6u32), (0x54, 6), (0x64, 5)] {
            set(at, &count.to_le_bytes());
        }
        for (at, p) in [(0x48, near.as_ptr() as usize), (0x58, far.as_ptr() as usize), (0x68, middles.as_ptr() as usize)] {
            set(at, &p.to_le_bytes());
        }
        // SAFETY: a record made above over live lists; it is read at any address.
        let whole = unsafe { kind(aligned(&item).as_ptr() as usize, 4, 2, 5, 100) };
        assert_eq!((whole.first, &whole.states[..], whole.light, whole.middle), (11, &states[..], 4, [2.0; 3]));
        let (m, r) = whole.levels.unwrap();
        assert_eq!((m[4], r[0], r[5]), ([4.0; 3], [400, 800], [900, 1300]));
        item[0x44] = 3;
        // SAFETY: as above.
        let plain = unsafe { kind(aligned(&item).as_ptr() as usize, 4, 2, 5, 100) };
        assert!(plain.levels.is_none());
        assert_eq!((plain.middle, plain.push), ([2.0, 0.0, 0.0], 5));
    }

    fn aligned(item: &[u8; ITEM]) -> Box<[u64; ITEM / 8]> {
        Box::new(std::array::from_fn(|i| u64::from_le_bytes(item[8 * i..8 * i + 8].try_into().unwrap())))
    }
}
