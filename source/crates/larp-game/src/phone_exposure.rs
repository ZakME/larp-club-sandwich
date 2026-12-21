//! The phone taken out or put away leaves the scene's exposure easing as it
//! does elsewhere ([`hooks::PhoneExposure`](crate::hooks::PhoneExposure),
//! `apps/larp` `hooks/phone_exposure.rs`).
//!
//! The phone's script sets a timecycle modifier when the phone comes up
//! (the depth of field that blurs the scene behind it) and clears it when
//! the phone goes away. Both ask the title to drop its averaged history for
//! 3 frames, a counter that a function of the title counts down one a frame.
//! For those 3 frames the auto exposure takes its target at once instead of
//! easing to it, and with the phone in view that target is about half a stop
//! away: the scene steps brighter or darker on the frame the phone comes up,
//! and back on the frame it goes. Around the phone's set, and the clear of
//! the phone's modifier, the counter gets back what it held before. The
//! modifier and its blur stay; every other set, clear and reset (camera
//! cuts) is the title's.
//!
//! Ported from PengVIn (`crates/pengvin-game/src/phone_exposure.rs`,
//! unstable `ca1766e`, GPL-3.0-or-later), which found it.

use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::Relaxed;

/// Runs `call`; where `phone`, puts back in `counter` what it held before,
/// if what it holds after is the call's own `request` (a frame that counted
/// it down in between keeps its count).
pub fn keep_counter(counter: &AtomicU32, request: u32, phone: bool, call: impl FnOnce()) {
    let before = counter.load(Relaxed);
    call();
    if phone {
        let _ = counter.compare_exchange(request, before, Relaxed, Relaxed);
    }
}

/// Whether the modifier `current` is the phone's: `phone` is its index,
/// once the phone's set has run (-1 before, and for none).
pub fn is_phone(current: i32, phone: i32) -> bool {
    current >= 0 && current == phone
}

/// FNV-1a (64-bit) of `bytes`: how the stretches of the title's code the
/// fix reads are checked before anything is written.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phone_s_request_gives_the_counter_back_what_it_held() {
        const REQUEST: u32 = 3;
        let cases = [
            ("nothing pending", true, 0, REQUEST, 0),
            ("a cut's reset pending", true, 2, REQUEST, 2),
            ("another modifier", false, 0, REQUEST, REQUEST),
            ("a frame counted it down", true, 0, 2, 2),
        ];
        for (name, phone, before, after, want) in cases {
            let counter = AtomicU32::new(before);
            keep_counter(&counter, REQUEST, phone, || counter.store(after, Relaxed));
            assert_eq!(counter.load(Relaxed), want, "{name}");
        }
    }

    #[test]
    fn only_the_phone_s_modifier_set_is_the_phone_s() {
        assert!(is_phone(3553, 3553));
        assert!(!is_phone(63, 3553), "another modifier");
        assert!(!is_phone(-1, -1), "none set and the phone's never set");
    }

    #[test]
    fn fnv1a_is_the_64_bit_one() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }
}
