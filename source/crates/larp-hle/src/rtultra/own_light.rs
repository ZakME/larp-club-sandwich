//! (local) Whether the reflections' own light cache has anything to do (`larp_gpu::own_light`). Read in build 1.0.2.1 (b99f876b).
//!
//! It is there for lamps that want a shadow map and have none. The title keeps 84 places for such maps, each with the lamp it is of, and a list of
//! the lamps its rays know. Both are its own image's memory, read here on a thread of our own; nothing is written. It empties the list and fills it
//! again every frame, and its count says nothing for more than a third of the time (measured), so one look at a fixed place in the frame could
//! always miss it.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use super::far_lamps::{copy, one};

/// The rays' lamps: how many, the first, a lamp's bytes, and in it which want a map ([`WANTS`]) and its name.
const COUNT: usize = 0x088c_d830;
const LAMPS: usize = 0x088c_e130;
const LAMP: usize = 0x3d0;
const FLAGS: usize = 0x7c;
const WANTS: u32 = 0x180;
const NAME: usize = 0x340;
const MOST: u32 = 248;
/// The places of the maps: the first, how many, a place's bytes, and in it the name of its lamp.
const MAPS: usize = 0x084c_57c0;
const PLACES: usize = 84;
const PLACE: usize = 0x150;
const OF: usize = 0x130;

/// How often the thread looks, and how often it tries in one look, a millisecond apart.
const LOOK_EVERY: Duration = Duration::from_millis(250);
const TRIES: usize = 30;

static BASE: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
/// What the last look found, once.
static FOUND: AtomicU32 = AtomicU32::new(NOTHING);
const NOTHING: u32 = u32::MAX;

/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn install(base: usize) {
    if !super::fixes::left_stock("ownlight") {
        BASE.store(base, Relaxed);
    }
}

/// How many of `lamps` (each [`LAMP`] bytes) want a map and are none of `has`.
fn without(lamps: &[u8], has: &[u64]) -> u32 {
    let wants = |l: &&[u8]| {
        let flags = u32::from_le_bytes(l[FLAGS..][..4].try_into().unwrap_or_default());
        let name = u64::from_le_bytes(l[NAME..][..8].try_into().unwrap_or_default());
        flags & WANTS != 0 && name != 0 && !has.contains(&name)
    };
    lamps.chunks_exact(LAMP).filter(wants).count() as u32
}

/// One look: none where the list is not whole.
fn look(base: usize) -> Option<u32> {
    let count = one::<u32>(base + COUNT).filter(|n| (1..=MOST).contains(n))?;
    let lamps: Vec<u8> = copy(base + LAMPS, count as usize * LAMP)?;
    let places: Vec<u8> = copy(base + MAPS, PLACES * PLACE)?;
    if one::<u32>(base + COUNT) != Some(count) {
        return None;
    }
    let has: Vec<u64> = places.chunks_exact(PLACE).map(|p| u64::from_le_bytes(p[OF..][..8].try_into().unwrap_or_default())).collect();
    Some(without(&lamps, &has))
}

fn run(base: usize) {
    loop {
        std::thread::sleep(LOOK_EVERY);
        if !larp_gpu::own_light::asked() {
            continue;
        }
        for _ in 0..TRIES {
            if let Some(n) = look(base) {
                FOUND.store(n, Relaxed);
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Once a frame, on the thread that sets it up (from `far_windows`' hook).
pub(super) fn frame() {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return;
    }
    if larp_gpu::own_light::asked() && !STARTED.swap(true, Relaxed) {
        let made = std::thread::Builder::new().name("larp own light".to_owned()).spawn(move || run(base));
        if let Err(e) = made {
            tracing::warn!("the reflections' own light cache: no thread: {e}");
        }
    }
    let found = FOUND.swap(NOTHING, Relaxed);
    larp_gpu::own_light::set_lamps((found != NOTHING).then_some(found));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_that_want_a_map_and_have_none() {
        let mut lamps = vec![0u8; 6 * LAMP];
        for (l, (flags, name)) in lamps.chunks_exact_mut(LAMP).zip([(0x180u32, 1u64), (0x80, 2), (0x100, 3), (0, 4), (0x7f, 5), (0x180, 0)]) {
            l[FLAGS..][..4].copy_from_slice(&flags.to_le_bytes());
            l[NAME..][..8].copy_from_slice(&name.to_le_bytes());
        }
        assert_eq!(without(&lamps, &[2, 0]), 2);
        assert_eq!(without(&lamps, &[1, 2, 3]), 0);
    }

    /// The whole look, at an image of ours: the count's place, the list and the maps' places.
    #[test]
    fn a_look_finds_them_and_an_emptied_list_says_nothing() {
        let mut image = vec![0u8; LAMPS + LAMP * 4 - MAPS];
        let base = (image.as_mut_ptr() as usize).wrapping_sub(MAPS);
        let mut put = |at: usize, bytes: &[u8]| image[at - MAPS..][..bytes.len()].copy_from_slice(bytes);
        put(MAPS + PLACE * 83 + OF, &7u64.to_le_bytes());
        for (i, name) in [7u64, 8, 9].into_iter().enumerate() {
            put(LAMPS + LAMP * i + FLAGS, &0x80u32.to_le_bytes());
            put(LAMPS + LAMP * i + NAME, &name.to_le_bytes());
        }
        assert_eq!(look(base), None);
        put(COUNT, &3u32.to_le_bytes());
        assert_eq!(look(base), Some(2));
        put(COUNT, &(MOST + 1).to_le_bytes());
        assert_eq!(look(base), None);
    }
}
