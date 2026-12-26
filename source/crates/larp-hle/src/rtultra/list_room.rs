//! (local) Room for more things in the main ray-tracing structure. Read in build 1.0.2.1 (b99f876b).
//!
//! The title's near structure takes 32,768 instances, and what comes after is left out. A ray's hit keeps the number of
//! its instance in 15 bits, in every program that makes or reads one, so what those rays can hit has to stay below that.
//! But a far plant is in twice: a card turned to the camera, for reflections, and one turned to the sun (mask 0x20 and
//! nothing else), for the rays to the sun and the lamps. Those only ask whether something is in the way and keep no
//! number. In the countryside the second kind is 12,000 of 30,000.
//!
//! So there is room for 61,440 ([`ROOM`]), and when more than fit the 15 bits are in, the cards for the sun go behind all
//! others, before the list is given to the card ([`GIVEN_CALL`]). With fewer nothing is moved.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use super::{lod, read, write};

/// Right after the main structure is made, before anything of its size is: `mov rdi, [rsi + 0x88]`, how many instances
/// each of its four structures takes (rsi the main one's). al is in use.
const CAPS: (usize, [u8; 7]) = (0x00CB_FA3D, [0x48, 0x8b, 0xbe, 0x88, 0x00, 0x00, 0x00]);
/// The same, and `mov dword [rdi], 0xf000`: the near one's. All sizes are made from this (`title+0x22c990`).
const ROOMS: [u8; 14] = [0x48, 0x8b, 0xbe, 0x88, 0x00, 0x00, 0x00, 0xc7, 0x07, 0x00, 0xf0, 0x00, 0x00, 0xc3];
/// How many that is. Not 65,536: the ring of 64 bytes for each goes up to the card whole, every frame, and over 4 MB an upload is a
/// buffer of its own (`larp_gpu::staging`), and a count in 16 bits would start again at 0.
pub(super) const ROOM: u32 = 0xf000;

/// The first call after a structure is filled and before its list is copied for the card, with the structure in rcx.
const GIVEN_CALL: usize = 0x016E_FACB;
const GIVEN: usize = 0x007B_5750;

/// Of the main structure: how many instances there are, and where; of each its model's number, 16 bits, beside it; and by
/// structure how many are in it, twice (what is built, and what the card goes through).
const COUNT: usize = 0x24;
const LIST: usize = 0x28;
const MODELS: (usize, usize) = (0x44, 0x48);
const IN_EACH: [usize; 2] = [0x38, 0x58];
/// An instance: 0x60 bytes. Its mask, and the byte with "in the near structure" in its lowest bit.
const INSTANCE: usize = 0x60;
type Instance = [u64; INSTANCE / 8];
const MASK: usize = 0x43;
const IN: usize = 0x4B;
/// Seen by the rays to the sun and the lamps only.
const SUN: u8 = 0x20;
/// How many the 15 bits have numbers for: the last one is "none" to the pass that follows things (`larp_gpu::rr_objects`).
pub(super) const NUMBERS: u32 = 0x7fff - 1;
/// From how many on it is worth a look which are for the sun.
const LOOK: u32 = NUMBERS / 100 * 80;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
/// Of the last fill, how many there were with a number a hit has to hold.
static SEEN: AtomicU32 = AtomicU32::new(0);
/// Where the cards wait while the rest moves up, kept from fill to fill.
static ASIDE: Mutex<(Vec<Instance>, Vec<u16>)> = Mutex::new((Vec::new(), Vec::new()));

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    if super::fixes::left_stock("room") || larp_gpu::console::current() == larp_gpu::console::Console::SeriesS {
        return;
    }
    BASE.store(base, Relaxed);
    // The order first: without it no more may go in.
    // SAFETY: a call of the title's, compared before it is written; whole instructions entered at their first byte only
    // (the branch before them goes there), the stub does the same and one number more.
    let done = unsafe {
        larp_loader::callhook::redirect_call(base + GIVEN_CALL, base + GIVEN, before_given)
            .map_err(|e| format!("title+{GIVEN_CALL:#x}: {e}"))
            .and_then(|()| larp_loader::call_stub(base + CAPS.0, &CAPS.1, &ROOMS).map_err(|e| format!("title+{:#x}: {e}", CAPS.0)))
    };
    match done {
        Ok(()) => {
            ON.store(true, Relaxed);
            tracing::info!("ray tracing: room for {ROOM} instances for the title's 32,768");
        }
        Err(e) => tracing::warn!("ray tracing: room for 32,768 instances, as the title has it: {e}"),
    }
}

/// How full the list is, for [`lod`]: `(how many, of)`.
///
/// # Safety
/// `main` is the title's main structure.
pub(super) unsafe fn load(main: usize) -> (u32, u32) {
    // SAFETY: the title's own counters, by contract; read only.
    let (count, room) = unsafe { (read::<u32>(main, COUNT), read::<u32>(main, 0x20)) };
    if !ON.load(Relaxed) || room != ROOM {
        return (count, room);
    }
    // (What was seen is the last fill's: read in the middle of the next one it is no more than the count says.)
    fuller((SEEN.load(Relaxed).min(count), NUMBERS), (count, room))
}

/// The one of two lists that has less room left: the numbers may do while the places run out.
fn fuller(a: (u32, u32), b: (u32, u32)) -> (u32, u32) {
    if u64::from(a.0) * u64::from(b.1) >= u64::from(b.0) * u64::from(a.1) { a } else { b }
}

/// Ahead of [`GIVEN`].
///
/// # Safety
/// The title's code runs into it through a thunk of [`larp_loader::callhook`], with a filled structure in rcx.
unsafe extern "C" fn before_given(regs: *mut larp_loader::callhook::Regs) {
    // SAFETY: by contract; the title's own pointer.
    unsafe {
        let main = read::<usize>(BASE.load(Relaxed), lod::MAIN);
        if main != 0 && (*regs).rcx as usize == main {
            SEEN.store(settle(main), Relaxed);
        }
    }
}

/// Puts what only the rays to the sun and the lamps see behind the rest if there are more in the near structure than
/// [`NUMBERS`], and what still has no number out of it. Returns how many need one.
///
/// # Safety
/// `main` is a filled structure of the title's that nothing else reads or writes.
unsafe fn settle(main: usize) -> u32 {
    // SAFETY: by contract: `count` instances at `list`, and as many models' numbers when the two counts are the same.
    unsafe {
        let (count, list) = (read::<u32>(main, COUNT) as usize, read::<usize>(main, LIST));
        if count <= LOOK as usize || list == 0 || count > ROOM as usize {
            return count as u32;
        }
        let near: usize = read(main, IN_EACH[0]);
        let (mut suns, mut near_suns) = (0, 0);
        for at in (0..count).map(|i| list + i * INSTANCE) {
            let sun = read::<u8>(at, MASK) == SUN;
            suns += usize::from(sun);
            near_suns += u32::from(sun && read::<u8>(at, IN) & 1 != 0);
        }
        let others = (count - suns) as u32;
        if near == 0 || read::<u32>(near, 0) <= NUMBERS {
            return others;
        }
        let models: (u32, usize) = (read(main, MODELS.0), read(main, MODELS.1));
        let moved = models.0 as usize == count && models.1 != 0;
        if moved {
            behind(list, models.1, count);
            if read::<u32>(near, 0) - near_suns.min(read(near, 0)) <= NUMBERS {
                return others;
            }
        }
        // The first that have no number and need one are the first left out, as the title leaves out what comes last. (With
        // the cards where they were it is whatever comes last, cards or not.)
        let (mut number, mut out) = (0u32, 0u32);
        for i in 0..count {
            let at = list + i * INSTANCE;
            let bits = read::<u8>(at, IN);
            if bits & 1 == 0 {
                continue;
            }
            if number >= NUMBERS && !(moved && read::<u8>(at, MASK) == SUN) {
                write(at, IN, bits & !1);
                out += 1;
            } else {
                number += 1;
            }
        }
        if out > 0 {
            for each in IN_EACH {
                let n: usize = read(main, each);
                if n != 0 {
                    write(n, 0, read::<u32>(n, 0).saturating_sub(out));
                }
            }
        }
        others
    }
}

/// The cards for the sun behind the others, both in the order they were in, with the models' numbers.
///
/// # Safety
/// `count` instances at `list` and as many numbers at `models`.
unsafe fn behind(list: usize, models: usize, count: usize) {
    let mut aside = ASIDE.lock().unwrap_or_else(|e| e.into_inner());
    let (cards, theirs) = &mut *aside;
    cards.clear();
    theirs.clear();
    let mut to = 0;
    // SAFETY: by contract; `to` is never past `i`, and the cards kept aside fill the end exactly.
    unsafe {
        let (list, models) = (list as *mut Instance, models as *mut u16);
        for i in 0..count {
            if (list.add(i) as *const u8).add(MASK).read() == SUN {
                cards.push(list.add(i).read());
                theirs.push(models.add(i).read());
            } else {
                if to != i {
                    list.add(i).copy_to(list.add(to), 1);
                    models.add(i).copy_to(models.add(to), 1);
                }
                to += 1;
            }
        }
        list.add(to).copy_from_nonoverlapping(cards.as_ptr(), cards.len());
        models.add(to).copy_from_nonoverlapping(theirs.as_ptr(), theirs.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A structure of `masks` and which structures each is in; what is behind the pointers is left to the process.
    fn structure(entries: &[(u8, u8)]) -> usize {
        let list = Box::leak(vec![[0u64; INSTANCE / 8]; entries.len().max(1)].into_boxed_slice());
        let models = Box::leak((0..entries.len().max(1)).map(|i| (i % 60_000) as u16).collect::<Vec<_>>().into_boxed_slice());
        let near = entries.iter().filter(|e| e.1 & 1 != 0).count() as u32;
        let main = Box::leak(vec![0u64; 0x40].into_boxed_slice()).as_mut_ptr() as usize;
        unsafe {
            for (i, (mask, bits)) in entries.iter().enumerate() {
                let at = list.as_ptr() as usize + i * INSTANCE;
                write(at, 0, i as u32);
                write(at, MASK, *mask);
                write(at, IN, *bits);
            }
            write(main, 0x20, ROOM);
            write(main, COUNT, entries.len() as u32);
            write(main, LIST, list.as_ptr() as usize);
            write(main, MODELS.0, entries.len() as u32);
            write(main, MODELS.1, models.as_ptr() as usize);
            for each in IN_EACH {
                write(main, each, Box::leak(vec![near, 7].into_boxed_slice()).as_ptr() as usize);
            }
        }
        main
    }

    /// Each entry: its number from before, its mask, its structures, its model's number.
    fn entries(main: usize) -> Vec<(u32, u8, u8, u16)> {
        unsafe {
            let (n, list, models) = (read::<u32>(main, COUNT) as usize, read::<usize>(main, LIST), read::<usize>(main, MODELS.1));
            (0..n).map(|i| (read(list + i * INSTANCE, 0), read(list + i * INSTANCE, MASK), read(list + i * INSTANCE, IN), read(models + 2 * i, 0))).collect()
        }
    }

    fn near(main: usize) -> [u32; 2] {
        IN_EACH.map(|each| unsafe { read::<u32>(read::<usize>(main, each), 0) })
    }

    #[test]
    fn nothing_moves_while_all_have_a_number() {
        // The countryside as it was: 18,000 and 12,000.
        let main = structure(&(0..30_000).map(|i| (if i % 5 < 2 { SUN } else { 0x40 }, 3)).collect::<Vec<_>>());
        let was = entries(main);
        assert_eq!(unsafe { settle(main) }, 18_000);
        assert!(entries(main) == was && near(main) == [30_000; 2]);
    }

    #[test]
    fn the_suns_cards_go_behind_and_keep_their_order() {
        let main = structure(&(0..45_000).map(|i| (if i % 3 == 0 { SUN } else { 0x02 }, if i % 7 == 0 { 2 } else { 1 })).collect::<Vec<_>>());
        assert_eq!(unsafe { settle(main) }, 30_000);
        let now = entries(main);
        assert!(now[..30_000].iter().all(|e| e.1 != SUN) && now[30_000..].iter().all(|e| e.1 == SUN));
        assert!(now[..30_000].windows(2).chain(now[30_000..].windows(2)).all(|w| w[0].0 < w[1].0));
        // What is beside an entry goes with it, and nothing was left out.
        assert!(now.iter().all(|e| e.3 == (e.0 % 60_000) as u16 && e.2 == if e.0 % 7 == 0 { 2 } else { 1 }));
        assert_eq!(near(main), [(0..45_000).filter(|i| i % 7 != 0).count() as u32; 2]);
    }

    #[test]
    fn what_has_no_number_is_left_out_but_the_suns_cards_stay() {
        let main = structure(&(0..60_000).map(|i| (if i % 3 == 0 { SUN } else { 0x60 }, 3)).collect::<Vec<_>>());
        assert_eq!(unsafe { settle(main) }, 40_000);
        let now = entries(main);
        let (mut number, mut suns) = (0, 0);
        for e in &now {
            if e.2 & 1 != 0 {
                assert!(e.1 == SUN || number < NUMBERS);
                suns += u32::from(e.1 == SUN);
                number += 1;
            }
            // The far structure keeps all.
            assert_eq!(e.2 & 2, 2);
        }
        assert_eq!((number, suns, near(main)), (NUMBERS + 20_000, 20_000, [NUMBERS + 20_000; 2]));
    }

    #[test]
    fn a_list_without_models_beside_it_is_not_moved() {
        let main = structure(&(0..40_000).map(|i| (if i % 2 == 0 { SUN } else { 0x60 }, 1)).collect::<Vec<_>>());
        unsafe { write(main, MODELS.0, 5u32) };
        unsafe { settle(main) };
        let now = entries(main);
        assert!(now.iter().enumerate().all(|(i, e)| e.0 == i as u32 && e.2 == u8::from(i < NUMBERS as usize)));
        assert_eq!(near(main), [NUMBERS; 2]);
    }

    #[test]
    fn the_rows_go_by_the_list_with_less_room() {
        // The countryside: the numbers. Cards without end: the places.
        assert_eq!(fuller((30_000, NUMBERS), (42_000, ROOM)), (30_000, NUMBERS));
        assert_eq!(fuller((10_000, NUMBERS), (61_440, ROOM)), (61_440, ROOM));
        assert!(u64::from(ROOM) * 64 < 4 << 20 && ROOM < 1 << 16);
    }

    #[test]
    fn the_stub_is_the_titles_instruction_and_the_room() {
        assert_eq!((&ROOMS[..7], &ROOMS[7..9], u32::from_le_bytes(ROOMS[9..13].try_into().unwrap()), ROOMS[13]), (&CAPS.1[..], &[0xc7, 0x07][..], ROOM, 0xc3));
    }

    #[test]
    #[ignore = "a measurement"]
    fn how_long_it_takes() {
        for (n, every) in [(30_000usize, 3usize), (45_000, 3), (61_000, 2)] {
            let mut times: Vec<f64> = (0..9)
                .map(|_| {
                    let main = structure(&(0..n).map(|i| (if i % every == 0 { SUN } else { 0x40 }, 3)).collect::<Vec<_>>());
                    let cold = vec![1u8; 64 << 20];
                    std::hint::black_box(cold.iter().map(|b| u64::from(*b)).sum::<u64>());
                    let t = std::time::Instant::now();
                    unsafe { settle(main) };
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!("{n}: {:.3} ms, most {:.3}", times[4], times[8]);
        }
    }
}
