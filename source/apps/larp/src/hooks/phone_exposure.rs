//! The phone taken out or put away leaves the scene's exposure easing as
//! it does elsewhere (`larp_game::hooks::PhoneExposure`,
//! `larp_game::phone_exposure`): around the set of the phone's timecycle
//! modifier, and around the clear while it is the one set, the auto
//! exposure's reset counter gets back what it held before, where the call
//! only wrote its own request. The modifier and its blur stay; every other
//! set, clear and reset (camera cuts) is the title's.
//!
//! Ported from PengVIn (`crates/pengvin-game/src/phone_exposure.rs`,
//! unstable `ca1766e`, GPL-3.0-or-later).

use std::sync::OnceLock;
use std::sync::atomic::Ordering::{Acquire, Relaxed};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize};

use larp_game::hooks::PhoneExposure;
use larp_game::phone_exposure::{fnv1a, is_phone, keep_counter};

/// The set and the clear as they were.
static ORIG_SET: AtomicUsize = AtomicUsize::new(0);
static ORIG_CLEAR: AtomicUsize = AtomicUsize::new(0);
/// The image's base and its table entry, set before the detours.
static AT: OnceLock<(usize, PhoneExposure)> = OnceLock::new();
/// The phone's modifier index, once its set has run (-1 before).
static PHONE_INDEX: AtomicI32 = AtomicI32::new(-1);

fn counter(base: usize, p: &PhoneExposure) -> &'static AtomicU32 {
    // SAFETY: the title's aligned u32 in its mapped data, for the process
    // (checked as the one its request and its reader use).
    unsafe { AtomicU32::from_ptr((base + p.counter) as *mut u32) }
}

fn script_modifier(base: usize, p: &PhoneExposure) -> i32 {
    // SAFETY: the title's i32 in its mapped data.
    unsafe { ((base + p.script_modifier) as *const i32).read_volatile() }
}

/// In place of `timecycle_set_script_modifier_by_hash(hash)`.
extern "system" fn set(hash: u32) -> u64 {
    // SAFETY: set to the checked function before the detour was placed.
    let title = unsafe { std::mem::transmute::<usize, extern "system" fn(u32) -> u64>(ORIG_SET.load(Acquire)) };
    let Some(&(base, p)) = AT.get() else {
        return title(hash);
    };
    let phone = hash == p.phone;
    let mut made = 0;
    keep_counter(counter(base, &p), p.request, phone, || made = title(hash));
    if phone {
        PHONE_INDEX.store(script_modifier(base, &p), Relaxed);
    }
    made
}

/// In place of `timecycle_clear_script_modifier()`.
extern "system" fn clear() -> u64 {
    // SAFETY: set to the checked function before the detour was placed.
    let title = unsafe { std::mem::transmute::<usize, extern "system" fn() -> u64>(ORIG_CLEAR.load(Acquire)) };
    let Some(&(base, p)) = AT.get() else {
        return title();
    };
    let phone = is_phone(script_modifier(base, &p), PHONE_INDEX.load(Relaxed));
    let mut made = 0;
    keep_counter(counter(base, &p), p.request, phone, || made = title());
    made
}

/// Detours the set and the clear of the script's timecycle modifier in the
/// image at `base`, if it is a build we have them for and every stretch of
/// its code the fix reads is the one the table names. Call before the
/// title runs.
pub fn phone_exposure(blake3_hex: &str, base: usize) {
    let Some(p) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.phone_exposure) else {
        tracing::warn!("hook: none for this build (phone exposure): the phone may still step the scene's exposure");
        return;
    };
    for (at, len, hash) in p.checked {
        // SAFETY: the image is mapped at `base`; the stretch's bytes are read.
        if fnv1a(unsafe { std::slice::from_raw_parts((base + at) as *const u8, len) }) != hash {
            tracing::warn!(
                "hook: title+{at:#x} is not the code the table names (phone exposure): the phone may still step the \
                 scene's exposure"
            );
            return;
        }
    }
    let _ = AT.set((base, p));
    let detours = [
        ("the set", &p.set, set as *const () as usize, &ORIG_SET),
        ("the clear", &p.clear, clear as *const () as usize, &ORIG_CLEAR),
    ];
    for (name, f, hook, original) in detours {
        // SAFETY: the table is for this exact image (its hash), mapped at
        // `base`, the function compared above, and no title code runs yet.
        if let Err(e) = unsafe { larp_loader::detour(base + f.rva, f.entry, f.rip_relative, hook, original) } {
            tracing::warn!(
                "hook: {name} at title+{:#x} not placed: {e} (phone exposure): the phone may still step the scene's \
                 exposure",
                f.rva
            );
            return;
        }
    }
    tracing::info!("hook: the phone leaves the exposure easing (title+{:#x}, title+{:#x})", p.set.rva, p.clear.rva);
}
