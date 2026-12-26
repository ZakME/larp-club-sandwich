//! (local) What the shaders know of the things rays hit: room for twice as many, and the paint of the ones placed in
//! bulk. Read in build 1.0.2.1 (b99f876b).
//!
//! Everything a ray can hit has a record: 68 bytes for the shaders, by a number in its instance's ID. The title makes
//! 8,192 of them, which is what the 13 bits of that number hold, and leaves a thing out that asks for one when they are
//! gone, near or far, another one every frame. Downtown at the title's own detail takes half of them, so the rows of
//! [`super::lod`] had little to give there. Here they are 16,384, in 14 bits. An instance has two numbers of 24 bits:
//!
//! - its ID: the thing's place in its batch in bits 0 to 9, the record in 10 to 22, a flag in 23;
//! - its contribution: the model's first part in bits 0 to 13, and nothing above.
//!
//! So the record takes bit 23 and the flag goes to the contribution's. One function of the title writes both
//! ([`WRITER`]); what reads them is changed in the shaders, all of it (`larp-shader`'s `emit/by_hash/code.rs`,
//! `RECORD_BITS`, and `shaders/replace`). The two go together: neither works without the other.
//!
//! A batch's record says where the list of its things is, with the paint and the wear of each. For batches the title
//! merges anew every frame (containers, bins, signs) what writes the record never looks where their list is and says
//! "none", so all of them had the first paint and no wear: teal containers in the glass, maroon ones on the street
//! ([`LIST`]). What draws them takes the same list.

use super::read;

/// Where the title makes the two numbers, of a structure whose things have records:
/// `or eax, r13d; movzx r13d, r15b; shl r13d, 23; or r13d, eax` (r13d the place in the batch, eax the record from bit 10
/// on, r15b the flag, r12d the contribution).
const WRITER: (usize, [u8; 14]) = (0x04E9_3D74, [0x44, 0x09, 0xe8, 0x45, 0x0f, 0xb6, 0xef, 0x41, 0xc1, 0xe5, 0x17, 0x41, 0x09, 0xc5]);
/// `or r13d, eax; movzx eax, r15b; shl eax, 23; or r12d, eax; nop`: eax is loaded anew right after.
const WRITES: [u8; 14] = [0x41, 0x09, 0xc5, 0x41, 0x0f, 0xb6, 0xc7, 0xc1, 0xe0, 0x17, 0x41, 0x09, 0xc4, 0x90];

/// How many the title makes, and how many things it gathers for the structure: `mov eax, 0x2000` of the one function
/// that everything of that size asks.
const COUNT: (usize, [u8; 5]) = (0x05B2_86E0, [0xb8, 0x00, 0x20, 0x00, 0x00]);
const COUNTS: [u8; 5] = [0xb8, 0x00, 0x40, 0x00, 0x00];

/// Where a batch has no list that stays on the card: `je` past everything, "none"; and to where the frame's list is taken.
const LIST: (usize, [u8; 2]) = (0x0003_A0C1, [0x74, 0x18]);
const LISTS: [u8; 2] = [0x74, 0xde];

/// The title's own copy of the number.
const MADE: usize = 0x0840_643C;

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: a jump of the same length to a branch of the same function, compared before it is written.
    if let Err(e) = unsafe { larp_loader::patch(base + LIST.0, &LIST.1, &LISTS) } {
        tracing::warn!("ray tracing: things placed in bulk have the first paint in reflections, as the title has it: title+{:#x}: {e}", LIST.0);
    }
    // SAFETY: whole instructions of the same length, compared before they are written.
    if let Err(e) = unsafe { larp_loader::patch(base + WRITER.0, &WRITER.1, &WRITES) } {
        tracing::error!("ray tracing: things will have the wrong looks in reflections: title+{:#x}: {e}", WRITER.0);
        return;
    }
    // `LARP_RT_RECORDS=0`: as many as the title makes, in the new place.
    if std::env::var("LARP_RT_RECORDS").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    if files() == Some(false) {
        tracing::error!("ray tracing: the shader-replace folder is of an older version than this program: take the folder that came with it. Until then shadows and reflections have less in them");
        return;
    }
    if larp_gpu::console::current() == larp_gpu::console::Console::SeriesS {
        // That console has 5,120 whatever this says.
        return;
    }
    // SAFETY: as above.
    match unsafe { larp_loader::patch(base + COUNT.0, &COUNT.1, &COUNTS) } {
        Ok(()) => tracing::info!("ray tracing: room for 16,383 things for the title's 8,191"),
        Err(e) => tracing::warn!("ray tracing: room for 8,191 things, as the title has it: title+{:#x}: {e}", COUNT.0),
    }
}

/// Whether the files in `shaders/replace` know the records as they are here, by one that came with that; `None` without any.
/// (Older ones read the 8,192nd as the first.)
pub(super) fn files() -> Option<bool> {
    larp_gpu::shader_replace::has("0873f80dd84a3c5c", "compute")
}

/// How many things get a record; 0 before the title made them.
///
/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn room(base: usize) -> u32 {
    // SAFETY: the title's own number, by contract; read only. The last one is never given out.
    unsafe { read::<u32>(base, MADE) }.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's instructions and ours, run on the same thing: `(ID, contribution)`.
    fn run(code: &[u8], place: u32, record: u32, flag: u8, part: u32) -> (u32, u32) {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above, with a `ret` behind them.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
            ((at + code.len()) as *mut u8).write(0xc3);
        }
        let (mut id, mut contribution) = (u64::from(place & 0x3ff), u64::from(part));
        // SAFETY: the instructions change rax, r12, r13 and the flags.
        unsafe {
            std::arch::asm!("call {f}", f = in(reg) at, inout("rax") u64::from(record << 10) => _, inout("r13") id, inout("r12") contribution, in("r15") u64::from(flag));
        }
        // What the title does next.
        id &= 0xFF_FFFF;
        contribution &= 0xFF_FFFF;
        (id as u32, contribution as u32)
    }

    #[test]
    fn a_thing_keeps_its_place_part_and_flag_and_its_record_has_a_bit_more() {
        for (place, record, flag, part) in [(0, 0, 0u8, 1u32), (1_023, 8_190, 1, 16_383), (5, 4_321, 1, 77), (1_023, 8_190, 0, 16_383)] {
            assert_eq!(run(&WRITER.1, place, record, flag, part), (place | record << 10 | u32::from(flag) << 23, part));
        }
        for (place, record, flag, part) in [(0, 0, 0u8, 1u32), (1_023, 8_190, 1, 16_383), (5, 8_192, 1, 77), (1_023, 16_382, 1, 16_383), (1_023, 16_382, 0, 1)] {
            let (id, contribution) = run(&WRITES, place, record, flag, part);
            // As the shaders take them apart.
            assert_eq!((id & 0x3ff, id >> 10 & 0x3fff, contribution & 0x3fff, contribution >> 23 & 1), (place, record, part, u32::from(flag)));
        }
    }

    #[test]
    fn a_batch_without_a_kept_list_takes_the_frames() {
        let to = |jump: [u8; 2]| (LIST.0 + 2).wrapping_add_signed(isize::from(jump[1] as i8));
        // Past everything (`mov [rsi + 0x38], eax`), and `mov rcx, [rdi + 0x298]`.
        assert_eq!((to(LIST.1), to(LISTS)), (0x0003_A0DB, 0x0003_A0A1));
    }

    #[test]
    fn the_last_record_is_not_the_word_for_none() {
        let made = u32::from_le_bytes(COUNTS[1..].try_into().unwrap());
        assert_eq!((made, u32::from_le_bytes(COUNT.1[1..].try_into().unwrap())), (16_384, 8_192));
        // The title gives out numbers below `made - 1`, and its shaders have 14 bits for them.
        assert!(made - 2 < 0xffff && made <= 1 << 14);
    }
}
