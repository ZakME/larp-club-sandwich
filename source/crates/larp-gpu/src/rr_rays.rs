//! The water's ray numbers move with the frames while Ray Reconstruction
//! takes them.
//!
//! The water's two ray pre-passes ([`crate::rr_layers::WATER_PRE_PASSES`]) read
//! each ray's two numbers from the title's table of 128 x 128 at the texel of
//! the pixel's position, and the frame picks only which of the table's slices,
//! so a pixel's rays come round again every few frames in a pattern fixed to
//! the screen, which Ray Reconstruction cannot tell from the scene. Foxhound's
//! beer 0.13.0 hashes fresh numbers there for each pixel and frame. Their rules
//! (`crates/larp-shader/src/emit/by_hash/code.rs`, "the water's ray
//! pre-passes") move the texel instead, as the opaque pre-pass's rule does: by
//! `(37k, 89k)`, each mod 128, with `k` the word at user-data dword 7
//! ([`DWORD`]). The opaque pre-pass reads its frame from the title's constants;
//! the water's have no room for that, so the word is `k` itself: the frames
//! presented, `>> 3` and `& 31`, while Ray Reconstruction takes the frames, so
//! the texel moves every 8 frames to 32 places before it comes back, and 0
//! otherwise, by which the texel is the title's.
//!
//! From Fidelity's `rr/rays.rs` (GPL-3.0-or-later).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use larp_shader::emit::UserData;

/// The user-data dword the word is written at: the second of the title's four
/// root constants (dwords 6 to 9), which the passes' code does not read; it
/// writes `s7` before it reads it.
const DWORD: u32 = 7;

/// The word after `frames` presented frames, while Ray Reconstruction takes
/// the frames (`on`) or not.
fn value(frames: u64, on: bool) -> u32 {
    if on { ((frames >> 3) & 31) as u32 } else { 0 }
}

/// Whether `hash` is one of the programs given a word here (the draw state
/// keeps them off its fast bind, which would leave the title's dword 7).
pub(crate) fn is_program(hash: &str) -> bool {
    crate::rr_layers::WATER_PRE_PASSES.contains(&hash)
}

/// For an execution of the compute program `hash`, whose translation reads
/// the user data `user_data`: the dword to write the word at and the word, if
/// it is one of the water's pre-passes and its translation has the rules (it
/// reads the dword).
pub(crate) fn word(hash: &str, user_data: &[UserData]) -> Option<(u32, u32)> {
    if !is_program(hash) {
        return None;
    }
    let on = crate::dlss::rr_active() && crate::rr_raw::takes();
    if !user_data.iter().any(|u| u.index == DWORD) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if on && !SAID.swap(true, Relaxed) {
            tracing::warn!(
                "Ray Reconstruction: the water's ray pre-pass {hash} is translated without its rule, so its ray \
                 numbers stay in the title's pattern"
            );
        }
        return None;
    }
    let word = value(crate::queue::presented(), on);
    static SAID: AtomicBool = AtomicBool::new(false);
    if on && !SAID.swap(true, Relaxed) {
        tracing::info!(
            "Ray Reconstruction: the water's ray numbers move every 8 frames while Ray Reconstruction takes the \
             frames (said once)"
        );
    }
    Some((DWORD, word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_moves_every_8_frames_to_32_places_and_is_0_without_ray_reconstruction() {
        assert_eq!((0..8).map(|f| value(f, true)).collect::<Vec<_>>(), [0; 8]);
        assert_eq!(value(8, true), 1);
        assert_eq!(value(8 * 31, true), 31);
        assert_eq!(value(8 * 32, true), 0);
        assert!((0..1024).all(|f| value(f, false) == 0));
    }

    #[test]
    fn only_the_water_pre_passes_are_given_a_word() {
        use larp_shader::RootType;
        let reads = [UserData { index: DWORD, slot: 2, root: RootType::Constants, dword: 1, sparse: DWORD }];
        for hash in crate::rr_layers::WATER_PRE_PASSES {
            assert_eq!(word(hash, &reads), Some((DWORD, 0)), "{hash}");
            assert_eq!(word(hash, &[]), None, "{hash}");
        }
        for other in ["7168dd781ca7efb9", "fd8393c7f4e0e3da", "441c0b3940ddfa2d", ""] {
            assert_eq!(word(other, &reads), None, "{other}");
        }
    }
}
