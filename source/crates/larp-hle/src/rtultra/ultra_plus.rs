//! RT pool sizing for quality 4 (`bvh_quality = ultra+`) on retail 1.0.2.1. Ported from Fidelity 1.7.1
//! (`apps/larp/src/hooks/ultra_plus.rs`, GPL-3.0-or-later); `LARP_RT_ULTRA_PLUS_POOL=0` leaves level 4 with
//! level 3's pool.
//!
//! The pool factory calls the title's quality setup before reading its sizes.
//! Use that call's argument, including on a recreation. The menu value may
//! have changed before the buffers are recreated. Levels 0..=3 keep the
//! title's sizes, and only level 4 doubles Ultra's working capacity.
//!
//! The work limits are per scene fill, not a cap on all visible instances.
//! Keep separately packed IDs alone: in particular, the 24-byte chunk table
//! has 10-bit IDs, and the hit-record table has its own index format.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const SETUP: usize = 0x0325_e740;
const CALL: usize = 0x00bf_b0d8;
const CALL_BYTES: [u8; 5] = [0xe8, 0x63, 0x36, 0x66, 0x02];
static IMAGE: AtomicUsize = AtomicUsize::new(0);

const JOBS: u32 = 1024;
const PLUS_JOBS: u32 = 2 * JOBS;
const VERTICES: u32 = 2 * 0x60_0000;
const ARENA: u64 = 1400 << 20;
const AUXILIARY: u32 = 2 * 0x10_0000;
const _: () = assert!(VERTICES <= 1 << 24 && ARENA <= i32::MAX as u64);

struct Limit {
    ultra: u32,
    plus: u32,
    current: AtomicU32,
}

impl Limit {
    const fn new(ultra: u32, plus: u32) -> Self {
        Self {
            ultra,
            plus,
            current: AtomicU32::new(ultra),
        }
    }

    fn for_level(&self, level: u32) -> u32 {
        if level == 4 { self.plus } else { self.ultra }
    }
}

static WORK: Limit = Limit::new(JOBS, PLUS_JOBS);
static GEOMETRIES: Limit = Limit::new(16 * JOBS, 16 * PLUS_JOBS);
static TRANSFORM_BYTES: Limit = Limit::new(64 * JOBS, 64 * PLUS_JOBS);
static TRANSFORM_END: Limit = Limit::new(JOBS - 1, PLUS_JOBS - 1);
/// (local) [`WORK`] for the plants a fill bends, which can be less for a while ([`limit_bends`]). Behind [`WORK`] in [`LIMITS`].
static BENDS: Limit = Limit::new(JOBS, PLUS_JOBS);
const LIMITS: [&Limit; 5] = [&WORK, &GEOMETRIES, &TRANSFORM_BYTES, &TRANSFORM_END, &BENDS];

/// (local) Has the fills from now on bend plants only while less than `to` structures are built, or as the title does.
pub(super) fn limit_bends(to: Option<u32>) {
    loop {
        let work = WORK.current.load(Ordering::SeqCst);
        BENDS.current.store(to.map_or(work, |to| to.min(work)), Ordering::SeqCst);
        // ([`setup`] may have come between: never more than there is room for.)
        if WORK.current.load(Ordering::SeqCst) == work {
            return;
        }
    }
}

/// (local) Whether [`limit_bends`] does anything: the code is in, and the console is not the one with a lower limit of its own.
///
/// # Safety
/// `base` is the mapped retail image.
pub(super) unsafe fn bends_limited(base: usize) -> bool {
    // SAFETY: by contract.
    IMAGE.load(Ordering::Acquire) == base && unsafe { ((base + 0x0842_07d8) as *const u8).read() } != 0
}

/// How many structures a fill builds or moves at the level that is on.
pub(super) fn work_limit() -> u32 {
    WORK.current.load(Ordering::Relaxed)
}

/// Whether a fill builds up to [`PLUS_JOBS`] structures at this level.
pub(super) fn doubled(level: u32) -> bool {
    level == 4 && IMAGE.load(Ordering::Acquire) != 0
}

/// Only the high side of the title's high/low selection changes. Many of
/// these MOV instructions sit between a CMP and its CMOV. Preserve flags,
/// all other registers and the zero-extension of the 32-bit destination.
#[derive(Clone, Copy)]
enum Op {
    Eax,
    Ecx,
    Edx,
    Ebp,
    R8d,
    AddEax,
}

impl Op {
    fn original(self, value: u32) -> Vec<u8> {
        let mut bytes = match self {
            Self::Eax => vec![0xb8],
            Self::Ecx => vec![0xb9],
            Self::Edx => vec![0xba],
            Self::Ebp => vec![0xbd],
            Self::R8d => vec![0x41, 0xb8],
            Self::AddEax => vec![0x05],
        };
        bytes.extend(value.to_le_bytes());
        bytes
    }

    fn stub(self, word: &AtomicU32) -> Vec<u8> {
        // Load the address in the destination, then read one aligned dword.
        // EAX uses MOV moffs32 directly. ADD borrows RCX across the add,
        // with PUSH/POP preserving the result flags. No calls into Rust.
        let (head, tail): (&[u8], &[u8]) = match self {
            Self::Eax => (&[0xa1], &[]),
            Self::Ecx => (&[0x48, 0xb9], &[0x8b, 0x09]),
            Self::Edx => (&[0x48, 0xba], &[0x8b, 0x12]),
            Self::Ebp => (&[0x48, 0xbd], &[0x8b, 0x6d, 0x00]),
            Self::R8d => (&[0x49, 0xb8], &[0x45, 0x8b, 0x00]),
            Self::AddEax => (&[0x51, 0x48, 0xb9], &[0x03, 0x01, 0x59]),
        };
        let address = (word as *const AtomicU32 as usize as u64).to_le_bytes();
        [head, &address, tail, &[0xc3]].concat()
    }
}

use Op::*;

// Instruction RVAs, not addresses of the four-byte immediate within them.
const SITES: &[(usize, Op, &Limit)] = &[
    // Per-fill build and vertex-work admissions, including the shared gate
    // at 515fa73. A previous-fill record may still need a current-fill slot.
    (0x0007_51e5, Ecx, &WORK),
    (0x006a_8a37, Eax, &WORK),
    (0x006a_8e95, Eax, &WORK),
    (0x0326_6df8, Edx, &WORK),
    (0x0326_6f2c, Edx, &WORK),
    (0x0326_8ee6, Eax, &WORK),
    (0x0326_96c4, Eax, &WORK),
    (0x0326_a127, Eax, &BENDS),
    (0x0326_b463, Eax, &WORK),
    (0x0503_b5ef, Eax, &WORK),
    (0x0515_fa73, Ecx, &WORK),
    (0x0536_d731, Eax, &WORK),
    (0x0552_dc4a, Eax, &WORK),
    (0x0557_5ad8, Ecx, &WORK),
    // Both map and queue reservations, the two metadata buffers, the
    // compaction queue limit and the post-build size slots.
    (0x00bf_b524, Eax, &WORK),
    (0x00bf_b576, AddEax, &WORK),
    (0x00bf_b5c9, Eax, &WORK),
    (0x00bf_b622, AddEax, &WORK),
    (0x00bf_ba49, Edx, &WORK),
    (0x0007_5276, R8d, &WORK),
    (0x00bf_bc54, Ecx, &WORK),
    // 176-byte and 72-byte geometry tables. The first count doubles as
    // the resize key at bfb4a4 for both map and queue reservations.
    (0x00bf_b48f, Ebp, &GEOMETRIES),
    (0x00bf_b4d5, Eax, &GEOMETRIES),
    (0x0325_f25d, Eax, &GEOMETRIES),
    (0x0325_f2a3, Eax, &GEOMETRIES),
    // Reserve the last transform as before. Allocation and binding use
    // the same byte size per plane before the game's plane multiplier.
    (0x016f_1779, Edx, &TRANSFORM_END),
    (0x0325_f212, Eax, &TRANSFORM_BYTES),
    (0x0326_0e8c, Eax, &TRANSFORM_BYTES),
];

/// Invoked by the pool factory on its setup thread before it allocates
/// anything. The original setup also selects the title's high-detail path.
unsafe extern "system" fn setup(level: u32) {
    let base = IMAGE.load(Ordering::Acquire);
    // SAFETY: CALL_BYTES calls this exact one-argument function. The
    // caller discards its return register. Only that call site was redirected.
    let original: unsafe extern "system" fn(u32) = unsafe { std::mem::transmute(base + SETUP) };
    unsafe { original(level) };
    if level == 4 {
        // SAFETY: these are the aligned setup outputs for this build. Keep
        // the active arena size (+84207f0) untouched: the factory compares
        // against it to decide whether to recreate the backing block.
        unsafe {
            ((base + 0x0842_07dc) as *mut u32).write(VERTICES);
            ((base + 0x0842_07e0) as *mut u64).write(ARENA);
            ((base + 0x0842_07e8) as *mut u32).write(AUXILIARY);
            ((base + 0x0842_07ec) as *mut u32).write(AUXILIARY);
        }
    }
    for limit in LIMITS {
        limit
            .current
            .store(limit.for_level(level), Ordering::Release);
    }
    if level == 4 {
        tracing::info!(
            "Ultra+ RT pool requested: {} work entries, {} vertices, {} MiB arena, {} geometry records",
            PLUS_JOBS,
            VERTICES,
            ARENA >> 20,
            GEOMETRIES.plus
        );
    }
}

/// # Safety
/// The retail image at base is mapped and no title code has run. The
/// normal Ultra+ to Ultra branch edit must already be installed.
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    // Check the whole group before changing any consumer. Leave the size
    // selector disconnected until every capacity read is in place. Even if
    // the loader runs out of stub space halfway through, all words keep
    // their original Ultra values for the lifetime of the process.
    let check = |rva: usize, expected: &[u8]| -> Result<(), String> {
        // SAFETY: fixed RVAs in the identified retail image.
        let actual =
            unsafe { std::slice::from_raw_parts((base + rva) as *const u8, expected.len()) };
        if actual == expected { Ok(()) } else { Err(format!("unexpected RT pool code at title+{rva:#x}")) }
    };
    check(CALL, &CALL_BYTES)?;
    check(SETUP, &[0x48, 0x83, 0xec, 0x28, 0x83, 0xf9, 3, 0x7d, 0x3e])?;
    for &(rva, op, limit) in SITES {
        check(rva, &op.original(limit.ultra))?;
    }
    for &(rva, op, limit) in SITES {
        // SAFETY: one verified whole instruction, replaced by its
        // register-equivalent load or add from a process-lifetime word.
        unsafe {
            larp_loader::call_stub(
                base + rva,
                &op.original(limit.ultra),
                &op.stub(&limit.current),
            )
        }
        .map_err(|e| format!("title+{rva:#x}: {e}"))?;
    }
    IMAGE.store(base, Ordering::Release);
    // SAFETY: the verified direct call has setup's signature.
    unsafe { larp_loader::call_site(base + CALL, &CALL_BYTES, setup as *const () as usize) }
        .map_err(|e| format!("title+{CALL:#x}: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_four_expands_and_switching_back_resets_every_limit() {
        for level in [0, 1, 2, 3, 4, 3, 5, 4, 0] {
            let jobs = if level == 4 { 2048 } else { 1024 };
            assert_eq!(WORK.for_level(level), jobs);
            assert_eq!(BENDS.for_level(level), jobs);
            assert_eq!(GEOMETRIES.for_level(level), 16 * jobs);
            assert_eq!(TRANSFORM_BYTES.for_level(level), 64 * jobs);
            assert_eq!(TRANSFORM_END.for_level(level), jobs - 1);
        }
        assert_eq!(VERTICES, 12_582_912);
        assert_eq!(ARENA, 1400 * 1024 * 1024);
        assert_eq!(AUXILIARY, 2_097_152);
    }

    #[test]
    fn plants_bend_up_to_a_limit_of_their_own_and_never_past_the_room() {
        let now = || BENDS.current.load(Ordering::SeqCst);
        limit_bends(Some(300));
        assert_eq!((now(), work_limit()), (300, JOBS));
        limit_bends(Some(JOBS + 1));
        assert_eq!(now(), JOBS);
        limit_bends(Some(0));
        limit_bends(None);
        assert_eq!(now(), JOBS);
    }

    #[test]
    fn sites_are_disjoint_and_cover_both_sides_of_each_resize() {
        let mut ranges = vec![CALL..CALL + 5];
        let mut counts = [0; LIMITS.len()];
        for &(rva, op, limit) in SITES {
            let index = LIMITS
                .iter()
                .position(|&other| std::ptr::eq(limit, other))
                .unwrap();
            counts[index] += 1;
            let end = rva + op.original(limit.ultra).len();
            assert!(
                ranges
                    .iter()
                    .all(|other| end <= other.start || other.end <= rva)
            );
            ranges.push(rva..end);
            assert!(op.stub(&limit.current).len() <= 48);
        }
        assert_eq!(counts, [20, 4, 2, 1, 1]);
        assert_eq!(
            CALL + 5 + u32::from_le_bytes(CALL_BYTES[1..].try_into().unwrap()) as usize,
            SETUP
        );
    }
}
