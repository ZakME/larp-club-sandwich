//! Seeds for the opaque and water reflection pre-passes.
//!
//! While Ray Reconstruction takes the frames, the translator uses a seed
//! and the pixel's coordinates to select a texel in the title's 128 x 128
//! sample table. Zero keeps the title's lookup. The two opaque passes are
//! gated by [`crate::rr_raw`] on direct, full-resolution reflections. The two
//! water passes retain their independent gate here.
//!
//! From Fidelity 1.7.0's `rr/rays.rs` (GPL-3.0-or-later). The rules are in
//! `crates/larp-shader/src/emit/by_hash/code.rs` ("Both opaque and water ray
//! pre-passes") and the lookup in `lower.rs` (`reflection_texel`).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use larp_shader::emit::UserData;

/// The user-data dword the word is written at: the second of the title's four
/// root constants (dwords 6 to 9), which the passes' code does not read; it
/// writes `s7` before it reads it.
pub(crate) const DWORD: u32 = 7;

#[derive(Clone, Copy)]
pub(crate) enum Stream {
    Opaque,
    OpaqueSsr,
    Water,
    WaterSsr,
}

/// Bit 31 signals an active lookup, including at frame zero and wrap.
/// Two stream bits keep the four passes distinct. The shader hashes the
/// remaining frame bits with the pixel coordinates.
fn value(frame: u64, stream: Stream) -> u32 {
    0x8000_0000 | ((frame as u32 & 0x1fff_ffff) << 2) | stream as u32
}

/// All dispatches of a pass within one render frame share its seed.
/// Use the presentation counter only without a render-frame hook.
pub(crate) fn seed(stream: Stream) -> u32 {
    let frame = crate::frame::current();
    value(if frame == 0 { crate::queue::presented() } else { frame }, stream)
}

/// Whether `hash` is one of the programs given a word here (the draw state
/// keeps them off its fast bind, which would leave the title's dword 7).
pub(crate) fn is_program(hash: &str) -> bool {
    crate::rr_layers::WATER_PRE_PASSES.contains(&hash)
}

/// Whether the water's pre-passes have a seed now: with it they filter the
/// water's surface over the pixel before they make its rays (`lower.rs`'s
/// `water_footprint`), and the guide pass filters it alike.
pub(crate) fn water_seeded() -> bool {
    crate::dlss::rr_active() && crate::rr_raw::takes()
}

/// For an execution of the compute program `hash`, whose translation reads
/// the user data `user_data`: the dword to write the word at and the word, if
/// it is one of the water's pre-passes and its translation has the rules (it
/// reads the dword).
pub(crate) fn word(hash: &str, user_data: &[UserData]) -> Option<(u32, u32)> {
    let [water, ssr] = crate::rr_layers::WATER_PRE_PASSES;
    let stream = if hash == water {
        Stream::Water
    } else if hash == ssr {
        Stream::WaterSsr
    } else {
        return None;
    };
    let on = water_seeded();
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
    let word = if on { seed(stream) } else { 0 };
    static SAID: AtomicBool = AtomicBool::new(false);
    if on && !SAID.swap(true, Relaxed) {
        tracing::info!(
            "Ray Reconstruction: water samples use a per-pixel lookup with a new seed each render frame (said once)"
        );
    }
    Some((DWORD, word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_streams_are_distinct_and_change_each_frame_even_across_wrap() {
        let mut seen = std::collections::HashSet::new();
        for stream in [Stream::Opaque, Stream::OpaqueSsr, Stream::Water, Stream::WaterSsr] {
            for frame in 0..1024 {
                let word = value(frame, stream);
                assert_ne!(word & 0x8000_0000, 0);
                assert!(seen.insert(word));
            }
            assert_ne!(value((1 << 29) - 1, stream), value(1 << 29, stream));
            assert_eq!(value(1 << 29, stream), value(0, stream));
        }
    }

    #[test]
    fn only_water_passes_reading_the_seed_get_a_word_and_it_is_zero_with_rr_off() {
        let user = [UserData { index: DWORD, slot: 2, root: larp_shader::RootType::Constants, dword: 1, sparse: DWORD }];
        assert!(!crate::dlss::rr_active());
        for hash in crate::rr_layers::WATER_PRE_PASSES {
            assert_eq!(word(hash, &user), Some((DWORD, 0)));
            assert_eq!(word(hash, &[]), None);
        }
        for hash in crate::rr_raw::PROGRAMS {
            assert_eq!(word(hash, &user), None);
        }
    }
}
