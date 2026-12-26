//! (local) How sharp things in ray-traced reflections are, changed while the title runs (the menu's rows of
//! [`RtSharp`], `LARP_RT_LEAVES`, `LARP_RT_TEXTURES`, `LARP_RT_NORMALS`). Read in build 1.0.2.1 (b99f876b).
//!
//! Leaves. A reflection's ray that meets a texel without a leaf goes on to the next card, but three times only (once for
//! glass 50 m off); the card after that counts as solid, holes and all. And the holes are read from a level of the
//! texture so coarse that they are gone: crowns were a few big blobs. Both are the title's saving: with [`TESTS`] tests a
//! ray and the finest level the leaves are there one by one, for no cost that could be measured.
//!
//! Textures. A hit has no neighbours to compare with, so its texture's level comes from how wide a pixel is at that
//! distance, `log2(2 * angle * distance) + 7`: right for a texture of 256 texels a metre. Containers and walls have a
//! quarter of that and less, so they came out two levels too coarse, more seen at a slant. At level 0 instead signs and rooms were
//! sharper than the street's. The programs with a normal map ("Surface detail" below) now get the street's own level from the
//! triangle's corners (`larp-shader`'s `true_level.rs`), and the angle is a pixel's true size there: divided by k all is `log2(k)`
//! levels finer, and 0 is the finest there is. The title's formula gets 0 for it in them. The programs without a normal map still
//! have that formula, so while those are asked for the angle is 0.
//!
//! Surface detail. Every material has a program for hits that reads its normal map and one that does not; the title
//! takes the first for near-mirrors only, not for glass, water or what is just shiny.
//!
//! What mirrors the world where a reflection shows it is not the title's: see [`larp_gpu::mirror`].
//!
//! The leaves of trees in the water's reflections had a level and a cost of their own in the shaders: see `CS_Raytrace`
//! in `larp-shader`'s `emit/by_hash/code.rs`.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use larp_game::settings::RtSharp;

use super::fixes::give_back;
use super::{ROW, ROWS, read, write};

/// How many cards without a leaf a ray goes through, by the quality tier's row: opaque, glass and water, far away and near,
/// as the title has them in tiers 1 to 3. It makes a byte of each.
const TESTS_AT: [(usize, i32); 6] = [(0xC4, 1), (0xC8, 1), (0xCC, 4), (0xD0, 4), (0xD4, 3), (0xD8, 4)];
const TIERS: std::ops::Range<usize> = 1..4;
const TESTS: i32 = 32;

/// `atanf` of a pixel's size at one metre: the angle rays test leaves with (opaque, glass, water), and the one hits read
/// their textures with.
const LEAF_ANGLES: [(usize, [u8; 5]); 3] = [
    (0x0358_E65C, [0xe8, 0x1f, 0x22, 0x9b, 0x02]),
    (0x0358_E670, [0xe8, 0x0b, 0x22, 0x9b, 0x02]),
    (0x0358_E684, [0xe8, 0xf7, 0x21, 0x9b, 0x02]),
];
const TEXTURE_ANGLE: (usize, [u8; 5]) = (0x0359_4D5C, [0xe8, 0x1f, 0xbb, 0x9a, 0x02]);
/// `vmovss [rsp + 0xb0], xmm0`, right after it: the angle's place in the block of numbers hits are shaded with, its +0x10.
const ANGLE_KEPT: (usize, [u8; 9]) = (0x0359_4D61, [0xc5, 0xfa, 0x11, 0x84, 0x24, 0xb0, 0x00, 0x00, 0x00]);
/// In its place: `eax` to there and the high half of `rax` to the block's +0x30, which the title leaves as it was and no program for
/// hits reads. There is the title's own angle whatever the row says: what `larp-shader`'s `emit/by_hash/code.rs` has signs with light
/// of their own read. Called, so `rsp` is 8 further. The title writes `rax` and the flags anew before it reads them.
const KEEP_ANGLES: [u8; 19] = [
    0x89, 0x84, 0x24, 0xb8, 0x00, 0x00, 0x00, // mov [rsp + 0xb8], eax
    0x48, 0xc1, 0xe8, 0x20, // shr rax, 32
    0x89, 0x84, 0x24, 0xd8, 0x00, 0x00, 0x00, // mov [rsp + 0xd8], eax
    0xc3, // ret
];

/// Which program of a material a list of hits gets, the list (0 near-mirrors, 1 the rest) added to its first:
/// `add eax, r13d; lea rax, [rax + rax*2]`.
const PROGRAM: (usize, [u8; 7]) = (0x0359_4F67, [0x44, 0x01, 0xe8, 0x48, 0x8d, 0x04, 0x40]);

/// The finest level.
pub const FINEST: f64 = 0.0;
pub const TEXTURES_MAX: f64 = 64.0;
static LEAVES: AtomicBool = AtomicBool::new(true);
/// The title's angle times this for the textures, as its bits: 1 as the street.
static TEXTURE_SCALE: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static NORMALS: AtomicBool = AtomicBool::new(true);

/// What could be put in place, by [`RtSharp`].
static READY: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
/// A number of ours that the title's code reads in [`PROGRAM`]: 1 as the title has it, 0 the program with the normal map
/// for every list.
static PLAIN: AtomicUsize = AtomicUsize::new(0);

/// A row's value; `None` is what this build does without one.
pub fn ask(what: RtSharp, value: Option<f64>) {
    match what {
        RtSharp::Leaves => LEAVES.store(value != Some(0.0), Relaxed),
        RtSharp::Textures => TEXTURE_SCALE.store(texture_scale(value).to_bits(), Relaxed),
        RtSharp::Normals => NORMALS.store(value != Some(0.0), Relaxed),
        RtSharp::Mirrors => larp_gpu::mirror::ask(value.map(|v| v as u32)),
    }
}

fn texture_scale(finer: Option<f64>) -> f32 {
    match finer {
        Some(k) if k.is_finite() && k > 0.0 => 1.0 / k.clamp(1.0, TEXTURES_MAX) as f32,
        Some(FINEST) => 0.0,
        _ => 1.0,
    }
}

/// In place of `atanf` for the leaves.
extern "system" fn leaf_angle(size: f32) -> f32 {
    if LEAVES.load(Relaxed) { 0.0 } else { size.atan() }
}

/// The angle for the textures by the row.
fn texture_angle(size: f32) -> f32 {
    if NORMALS.load(Relaxed) { size.atan() * f32::from_bits(TEXTURE_SCALE.load(Relaxed)) } else { 0.0 }
}

/// In place of `atanf` for the textures: [`texture_angle`] in the low half, the title's own in the high one, for [`KEEP_ANGLES`].
extern "system" fn texture_angles(size: f32) -> u64 {
    u64::from(texture_angle(size).to_bits()) | u64::from(size.atan().to_bits()) << 32
}

/// # Safety
/// As [`install`].
unsafe fn angles(base: usize) -> Result<(), String> {
    let (call, kept) = (TEXTURE_ANGLE, ANGLE_KEPT);
    // SAFETY: the image's code, by contract; read only.
    let is = |rva: usize, old: &[u8]| unsafe { std::slice::from_raw_parts((base + rva) as *const u8, old.len()) } == old;
    if !is(call.0, &call.1) || !is(kept.0, &kept.1) {
        return Err(format!("title+{:#x} is not the code it should be", call.0));
    }
    // SAFETY: a call of a function of one number, which ours is too, and the one instruction that reads what it gives back, which the
    // stub does in its place; both or none.
    unsafe {
        larp_loader::call_site(base + call.0, &call.1, texture_angles as *const () as usize).map_err(|e| format!("title+{:#x}: {e}", call.0))?;
        larp_loader::call_stub(base + kept.0, &kept.1, &KEEP_ANGLES)
            .map_err(|e| give_back(base, [(call.0, &call.1[..])].into_iter(), format!("title+{:#x}: {e}", kept.0)))
    }
}

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    let calls = |calls: &[(usize, [u8; 5])], hook: extern "system" fn(f32) -> f32| {
        // All or none: compared before the first is written, and given back if a later one cannot be.
        // SAFETY: the image's code, by contract; read only.
        if let Some((rva, _)) = calls.iter().find(|(rva, old)| unsafe { std::slice::from_raw_parts((base + rva) as *const u8, 5) } != old) {
            return Err(format!("title+{rva:#x} is not the call it should be"));
        }
        for (i, (rva, old)) in calls.iter().enumerate() {
            // SAFETY: a call of a function of one number, which the hook is too; compared before it is written. On an error the
            // ones before it get the title's bytes again.
            unsafe {
                larp_loader::call_site(base + rva, old, hook as usize)
                    .map_err(|e| give_back(base, calls[..i].iter().map(|(rva, old)| (*rva, &old[..])), format!("title+{rva:#x}: {e}")))?;
            }
        }
        Ok(())
    };
    // SAFETY: as this function's.
    let done = [
        unsafe { tests_known(base) }.and_then(|()| calls(&LEAF_ANGLES, leaf_angle)),
        unsafe { angles(base) },
        unsafe { programs(base) },
    ];
    for ((done, ready), what) in done.into_iter().zip(&READY).zip(["leaves", "textures", "surface detail"]) {
        match done {
            Ok(()) => ready.store(true, Relaxed),
            Err(e) => tracing::warn!("reflections: {what} as the title has them: {e}"),
        }
    }
}

/// # Safety
/// `base` is the title's image.
unsafe fn tests_known(base: usize) -> Result<(), String> {
    for tier in TIERS {
        for (at, stock) in TESTS_AT {
            // SAFETY: the title's data, by contract.
            let is = unsafe { read::<i32>(base, ROWS + tier * ROW + at) };
            if is != stock {
                return Err(format!("tier {tier} has {is} at {at:#x}, not {stock}"));
            }
        }
    }
    Ok(())
}

/// # Safety
/// As [`install`].
unsafe fn programs(base: usize) -> Result<(), String> {
    let (rva, old) = PROGRAM;
    let at = larp_loader::near_data(base + rva, 4).map_err(|e| e.to_string())?;
    // SAFETY: a block of ours of that size; then whole instructions entered at their first only, which the stub does with
    // our number, in a register that is loaded anew right after.
    unsafe {
        (at as *mut u32).write_volatile(1);
        larp_loader::call_stub(base + rva, &old, &program_stub(at)).map_err(|e| format!("title+{rva:#x}: {e}"))?;
    }
    PLAIN.store(at, Relaxed);
    Ok(())
}

/// [`PROGRAM`] with the list times our number.
fn program_stub(ours: usize) -> Vec<u8> {
    let mut c = vec![0x48, 0xb9]; // mov rcx, our number
    c.extend((ours as u64).to_le_bytes());
    c.extend([0x8b, 0x09]); // mov ecx, [rcx]
    c.extend([0x41, 0x0f, 0xaf, 0xcd]); // imul ecx, r13d
    c.extend([0x01, 0xc8]); // add eax, ecx
    c.extend([0x48, 0x8d, 0x04, 0x40]); // lea rax, [rax + rax*2]
    c.push(0xc3); // ret
    c
}

/// Once a frame.
///
/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn frame(base: usize) {
    if READY[RtSharp::Leaves as usize].load(Relaxed) {
        // SAFETY: by contract; each a number of the title's data that it reads whole, every frame.
        unsafe { write_tests(base, LEAVES.load(Relaxed)) };
    }
    let plain = PLAIN.load(Relaxed);
    if plain != 0 {
        // SAFETY: our own number, which the title only reads.
        unsafe { write(plain, 0, u32::from(!NORMALS.load(Relaxed))) };
    }
}

/// # Safety
/// `base` is the title's image.
unsafe fn write_tests(base: usize, fine: bool) {
    for tier in TIERS {
        for (at, stock) in TESTS_AT {
            // SAFETY: by contract.
            unsafe { write(base, ROWS + tier * ROW + at, if fine { TESTS } else { stock }) };
        }
    }
}

/// For the menu: only where a row does nothing.
pub fn status(what: RtSharp) -> String {
    let ready = match what {
        RtSharp::Mirrors => larp_gpu::mirror::ready(),
        _ => READY[what as usize].load(Relaxed),
    };
    if ready { String::new() } else { "Not adjustable in this build of the game.".to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows are shared, so the tests that ask take turns.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn the_titles_own_is_its_own_to_the_bit() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        for size in [0.0004f32, 0.000_65, 0.01, 1.0] {
            assert_eq!(leaf_angle(size), 0.0);
            assert_eq!(texture_angle(size).to_bits(), size.atan().to_bits());
            ask(RtSharp::Leaves, Some(0.0));
            ask(RtSharp::Textures, Some(FINEST));
            assert_eq!((leaf_angle(size).to_bits(), texture_angle(size)), (size.atan().to_bits(), 0.0));
            // The programs without a normal map have the title's formula still.
            ask(RtSharp::Textures, Some(1.0));
            ask(RtSharp::Normals, Some(0.0));
            assert_eq!(texture_angle(size), 0.0);
            ask(RtSharp::Normals, None);
            ask(RtSharp::Leaves, None);
            ask(RtSharp::Textures, None);
        }
    }

    #[test]
    fn the_titles_own_angle_is_kept_beside_the_rows() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        ask(RtSharp::Textures, Some(FINEST));
        assert_eq!(texture_angles(0.000_641), u64::from(0.000_641f32.atan().to_bits()) << 32);
        ask(RtSharp::Textures, None);
        assert_eq!(TEXTURE_ANGLE.0 + 5, ANGLE_KEPT.0);
        assert_eq!(KEEP_ANGLES[3], ANGLE_KEPT.1[5] + 8);
        assert_eq!(KEEP_ANGLES[14], KEEP_ANGLES[3] + 0x20);
    }

    #[test]
    fn a_texture_is_as_many_levels_finer_as_the_row_says() {
        for (row, levels) in [(Some(1.0), 0.0), (Some(2.0), 1.0), (Some(4.0), 2.0), (Some(8.0), 3.0), (Some(0.1), 0.0), (Some(1e9), 6.0)] {
            assert_eq!(-texture_scale(row).log2(), levels, "{row:?}");
        }
        assert_eq!(texture_scale(Some(FINEST)), 0.0);
        for row in [None, Some(f64::NAN), Some(-2.0)] {
            assert_eq!(texture_scale(row), 1.0, "{row:?}");
        }
    }

    #[test]
    fn the_leaf_tests_of_every_tier_are_written_and_given_back() {
        // The title's rows, from tier 0 on.
        let mut rows = vec![0i32; 4 * ROW / 4];
        for tier in TIERS {
            for (at, stock) in TESTS_AT {
                rows[(tier * ROW + at) / 4] = stock;
            }
        }
        let stock = rows.clone();
        let base = (rows.as_mut_ptr() as usize).wrapping_sub(ROWS);
        // SAFETY: the array has every number that is touched.
        unsafe {
            assert_eq!(tests_known(base), Ok(()));
            write_tests(base, true);
            assert_eq!(rows.iter().filter(|v| **v == TESTS).count(), 18);
            assert_eq!(rows.iter().filter(|v| **v == 0).count(), stock.iter().filter(|v| **v == 0).count());
            assert!(tests_known(base).is_err());
            write_tests(base, false);
        }
        assert_eq!(rows, stock);
        // One byte each.
        assert!((1..=255).contains(&TESTS));
    }

    /// The stub, run: `eax` the material's first program, `r13d` the list.
    #[test]
    fn every_list_gets_the_program_with_the_normal_map() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let mut plain = 1u32;
        let ours = &raw mut plain;
        let stub = program_stub(ours as usize);
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above.
        unsafe { std::ptr::copy_nonoverlapping(stub.as_ptr(), at as *mut u8, stub.len()) };
        for (word, first, list, is) in [(1, 7u64, 0u64, 21u64), (1, 7, 1, 24), (0, 7, 0, 21), (0, 7, 1, 21), (1, 4095, 1, 12_288)] {
            let mut a = first;
            // SAFETY: our own number; the stub changes rax, rcx and the flags.
            unsafe {
                ours.write_volatile(word);
                std::arch::asm!("call {f}", f = in(reg) at, inout("rax") a, out("rcx") _, in("r13") list);
            }
            assert_eq!(a, is, "{word} {first} {list}");
        }
    }

    #[test]
    fn the_calls_replaced_all_go_to_one_function() {
        let to = |(rva, call): (usize, [u8; 5])| rva as i64 + 5 + i64::from(i32::from_le_bytes(call[1..].try_into().unwrap()));
        assert!(LEAF_ANGLES.into_iter().chain([TEXTURE_ANGLE]).all(|c| to(c) == 0x05F4_0880));
    }
}
