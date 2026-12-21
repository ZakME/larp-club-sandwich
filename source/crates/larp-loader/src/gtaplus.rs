//! (local) GTA+ membership for a user whose own console account has it (`LARP_GTAPLUS=1`).
//!
//! The title keeps each signed-in user's GTA+ membership in a record (4 users at RVA
//! 0x9890fa0, 0x88 bytes each) that only Rockstar's servers fill: ROS
//! `GetMSStorePurchaseAccessToken`, the store's purchase id, then ROS
//! `GetSubscriptionDataXbl` (Active, SubStartTime, SubEndTime). Offline none of it answers.
//!
//! The record: +0x00 user index, +0x0c the membership type (0, "GTAPLUS"), +0x10 the info
//! (u8 active, u64 start, u64 end), +0x28 "an answer came", +0x2c where it came from (0 the
//! server), +0x30 the answer's kind (2 a good one), +0x34 the request state (1 asked for, by
//! the title's refresh at 0x5ac20b0 -> 0x1d2a640; 2 in flight; 0 idle), +0x58 when.
//! The title's readers want all of it: the data-driven condition (0x19cf670) asks +0x28
//! first, the status reader (0x5902fc0) asks +0x30 == 2, then the active byte
//! (`HasMembership` 0x19cf6b0). Answering only the active byte is not enough.
//!
//! So this answers the title's request the way the server's good answer does: the per-user
//! tick (0x3dba9a0, run under the table's lock by 0x3dba940) is hooked, and when its record
//! has a request asked for (+0x34 == 1) the title's own updater (0x3dbb130, what the tick
//! calls on a good answer) is called with "active", from the server, kind 2. It fills the
//! record and sends the title's membership events (info received / membership changed),
//! then the request is put back to idle as the tick does after an answer. Offline the title
//! never asks (its refresh waits for a Rockstar sign-in, user +0x280 at 0x9848c70), so the
//! playing user's record (index at 0x6c31b50) is also answered the first time the tick sees
//! it with no answer. If the record loses it again (the title's expiry check), it is
//! answered again, at most every ten seconds.
//!
//! Off unless `LARP_GTAPLUS=1`; nothing is patched then. Notes:
//! `D:\larp-tools\gtaplus\findings.txt`.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// The per-user membership tick (one record).
const TICK: usize = 0x3db_a9a0;
/// push rsi; push rdi; sub rsp, 0x48
const TICK_ENTRY: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x48];
/// The record's updater: (record, info, source, kind).
const UPDATE: usize = 0x3db_b130;
/// The title's clock its expiry check reads: (out, 0), seconds.
const CLOCK: usize = 0x520_6a00;
/// The title's milliseconds clock, as the tick stamps an answer (+0x58).
const NOW_MS: usize = 0x4e4_ba80;
/// The index of the user playing (the title's getter 0x5268620 reads it).
const ACTIVE_USER: usize = 0x6c3_1b50;
/// The membership type the title names "GTAPLUS".
const GTAPLUS: i32 = 0;

static BASE: AtomicUsize = AtomicUsize::new(0);
static TICKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TICK_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// Users answered at least once (bit per user index).
static ANSWERED: AtomicU32 = AtomicU32::new(0);

/// The record's info, as the title lays it out (24 bytes).
#[repr(C)]
struct Info {
    active: u8,
    _pad: [u8; 7],
    start: u64,
    end: u64,
}

type Tick = extern "system" fn(*mut u8);
type Update = extern "system" fn(*mut u8, *const Info, u32, *const u32);
type Clock = extern "system" fn(*mut u64, u32) -> *mut u64;
type NowMs = extern "system" fn() -> u64;

extern "system" fn tick(record: *mut u8) {
    // SAFETY: the title's record (`record` as the tick gets it), under the table's lock.
    unsafe { answer_if_asked(record) };
    // SAFETY: the title's function as it was (`detour`'s trampoline), same signature.
    let original: Tick = unsafe { std::mem::transmute(TICK_ORIGINAL.load(Ordering::Acquire)) };
    original(record)
}

/// # Safety
/// `record` is one of the title's four membership records and its lock is held.
unsafe fn answer_if_asked(record: *mut u8) {
    // SAFETY: fields of the record (module notes).
    let (user, kind, state, active) = unsafe {
        (
            (record as *const u32).read(),
            (record.add(0x0c) as *const i32).read(),
            record.add(0x34) as *mut u32,
            record.add(0x10).read(),
        )
    };
    if user >= 4 || kind != GTAPLUS {
        return;
    }
    let base = BASE.load(Ordering::Relaxed);
    if !TICKING.swap(true, Ordering::Relaxed) {
        tracing::info!("GTA+ (LARP_GTAPLUS=1): the title's membership tick runs");
    }
    let bit = 1u32 << user;
    // SAFETY: as above; the active user's index is a plain global of the title.
    let (asked, answered, active_user) =
        unsafe { (state.read() == 1, record.add(0x28).read() != 0, ((base + ACTIVE_USER) as *const i32).read()) };
    let lost = ANSWERED.load(Ordering::Relaxed) & bit != 0 && active != 1;
    // Offline the title never asks (its refresh needs a Rockstar sign-in): the playing user's
    // record is answered the first time it is seen with no answer.
    let first = !answered && user as i32 == active_user;
    if !asked && !lost && !first {
        return;
    }
    // A record that keeps losing it is answered again at most every ten seconds.
    if lost && !asked {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        static LAST: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];
        let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 10_000;
        if now - LAST[user as usize].load(Ordering::Relaxed) < 10_000 {
            return;
        }
        LAST[user as usize].store(now, Ordering::Relaxed);
    }
    // SAFETY: the title's own functions, called as its tick calls them, on its thread,
    // under the lock it holds there.
    unsafe {
        let clock: Clock = std::mem::transmute(base + CLOCK);
        let mut now = 0u64;
        clock(&mut now, 0);
        if now == 0 {
            now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
        }
        // Active since a day ago, for another year (the title's expiry check: now > end).
        let info = Info { active: 1, _pad: [0; 7], start: now.saturating_sub(86_400), end: now + 365 * 86_400 };
        // A good answer from the server: source 0, kind 2 (the tick's on an answer).
        let good: u32 = 2;
        let update: Update = std::mem::transmute(base + UPDATE);
        update(record, &info, 0, &good);
        if asked {
            // What the tick does after an answer: the answer buffer cleared, the kind and the
            // time kept, the request idle.
            record.add(0x38).write_bytes(0, 0x18);
            (record.add(0x30) as *mut u32).write(good);
            let now_ms: NowMs = std::mem::transmute(base + NOW_MS);
            (record.add(0x58) as *mut u32).write(now_ms() as u32);
            state.write(0);
        }
        tracing::info!(user, now, asked, "GTA+ (LARP_GTAPLUS=1): the title's membership record answered: active");
    }
    ANSWERED.fetch_or(bit, Ordering::Relaxed);
}

/// Places the hook if `LARP_GTAPLUS=1`.
///
/// # Safety
/// `base` is the mapped title image (`size` bytes) and none of its code runs yet.
pub unsafe fn install(base: usize, size: usize) {
    if std::env::var("LARP_GTAPLUS").map_or(true, |v| v.trim() != "1") {
        return;
    }
    if [TICK + TICK_ENTRY.len(), UPDATE, CLOCK, NOW_MS, ACTIVE_USER + 4].iter().any(|&end| end > size) {
        tracing::warn!("GTA+ (LARP_GTAPLUS): not placed, the image is too small (another build?)");
        return;
    }
    BASE.store(base, Ordering::Relaxed);
    // SAFETY: a function start of this build (checked against its first bytes by `detour`),
    // whole instructions with no RIP-relative operand; title code is not running yet.
    let placed = unsafe { crate::detour(base + TICK, &TICK_ENTRY, &[], tick as *const () as usize, &TICK_ORIGINAL) };
    match placed {
        Ok(()) => tracing::info!("GTA+ (LARP_GTAPLUS=1): the title's membership requests are answered active"),
        Err(e) => tracing::warn!(error = %e, "GTA+ (LARP_GTAPLUS): not placed (another build?)"),
    }
}
