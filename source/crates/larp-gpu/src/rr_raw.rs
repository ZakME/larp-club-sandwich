//! The title's own reflection denoising while Ray Reconstruction takes the frames.
//!
//! While Ray Reconstruction takes the frames, the two spatial reflection filters (`SpatialFilter_Std`
//! and `SpatialFilter`) are told via a user-data word ([`DWORDS`]; [`ON`] = 31) so pixels that traced a
//! ray of their own this frame keep their raw ray colour and hit distance instead of blurring
//! neighbours' rays before Ray Reconstruction runs. Pixels without a ray of their own keep neighbour
//! fill. Where a reflection texel stands for a block of pixels (half resolution below GI Ultra, or the
//! title's 2x upscaler) the temporal resolve (`CS_TemporalResolve2_Opaque_FrameStatistics`) receives 0
//! so puddles/ripples keep temporal blend; where each pixel's reflection is its own
//! ([`per_pixel`]: GI Ultra, `crate::rrhit::full_res_reflections`) it runs raw too.
//!
//! Foxhound's RR improvements (beer 0.13.0, via Fidelity's `rr/raw.rs`, GPL-3.0-or-later):
//!
//! Resolved directly at GI Ultra, the reflections go through neither filter nor that resolve: the
//! title runs `CS_TemporalResolveOpaque_FrameStatistics` (`crate::rrhit::ULTRA_RESOLVE`), then
//! `BilateralBlur`. Each is given the word too: given [`ON`] that resolve mixes no earlier frame in
//! where the pixel has a ray this frame, and the blur takes no mean. That resolve reads dword 6 itself
//! (the title's argument), so its word is at dword 7.
//!
//! From the rays on: at GI Ultra the word goes to six programs more. Given [`ON`], the ray budget's
//! cull (`CS_RayBudgeting_Cull_RayBinning`) gives every pixel with a reflection a ray, not the title's
//! pick of each 2x2 block; the material mask marks no pixel for no ray by a dither; and the water's and
//! the glass's resolves (`CS_TemporalResolveWater`, `CS_TemporalResolveAlpha`) store each pixel's own
//! ray. The two opaque ray pre-passes (`CS_RayPrePass_Opaque_SSR` and the one without screen-space
//! steps) are given the frame's seed in place of [`ON`] and pick each pixel's sample texel by it
//! ([`crate::rr_rays`], Fidelity 1.7.0). Each of the six reads its word at dword 7 and is given it only
//! where each pixel's reflection is its own; below GI Ultra, where the cull and the SSR pre-pass run
//! too, each is given 0.
//!
//! The rules that read the word are `larp-shader`'s `emit/by_hash/code.rs` ("Raw reflections ...").

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use larp_shader::emit::UserData;

use crate::rr_rays::{self as rays, Stream};

/// The programs, sorted: the ray budget's cull, the glass's resolve at GI Ultra, the opaque resolve at
/// GI Ultra ([`crate::rrhit::ULTRA_RESOLVE`]), the water's resolve at GI Ultra, `SpatialFilter_Std`, the
/// SSR pre-pass, the opaque temporal resolve ([`crate::rrhit::RESOLVE`]), `BilateralBlur` (after the
/// resolve at GI Ultra), the material mask, the opaque pre-pass and `SpatialFilter`.
pub(crate) const PROGRAMS: [&str; 11] = [
    "03e3e26783a5799b",
    "1069ceb574bc92ca",
    "4031c6c05fa7ec48",
    "441c0b3940ddfa2d",
    "63381c3250b287fa",
    "7168dd781ca7efb9",
    "71883e40620a567a",
    "dce085c07b9414b6",
    "f0c91b4d2578f5bf",
    "fd8393c7f4e0e3da",
    "ff6fdf23ce0b9048",
];
const NAMES: [&str; 11] = [
    "RayBudgeting_Cull_RayBinning",
    "TemporalResolveAlpha",
    "TemporalResolveOpaque_FrameStatistics",
    "TemporalResolveWater",
    "SpatialFilter_Std",
    "RayPrePass_Opaque_SSR",
    "TemporalResolve2_Opaque_FrameStatistics",
    "BilateralBlur",
    "the material mask",
    "the opaque ray pre-pass",
    "SpatialFilter",
];
/// Whether each of [`PROGRAMS`] runs raw while Ray Reconstruction takes the frames, where each pixel's
/// reflection is a texel of its own: all of them.
const RUNS_RAW_PER_PIXEL: [bool; 11] = [true; 11];
/// The same where a texel stands for a block of pixels: the two filters and the blur. The resolves are
/// given 0 and keep the title's blend with the earlier frames, and the six of GI Ultra's rays are given
/// 0 as well; their rules read the dword, which then holds 0 and not the title's argument.
const RUNS_RAW_SHARED: [bool; 11] = [false, false, false, false, true, false, false, true, false, false, true];

fn runs_raw(program: usize, per_pixel: bool) -> bool {
    if per_pixel { RUNS_RAW_PER_PIXEL[program] } else { RUNS_RAW_SHARED[program] }
}

/// The user-data dword the word is written at, for each of [`PROGRAMS`]. Their root signature has four
/// root constants there (root parameter 2, dwords 6 to 9). The two filters, the opaque resolve and the
/// blur read none of the four, and their rules read the first (`s6`); the resolve at GI Ultra reads the
/// first itself (the title's argument), and its rule reads the second (`s7`). So do the six of GI
/// Ultra's rays: the cull, the material mask and the two pre-passes read the first themselves, and the
/// two resolves read none of the four.
pub(crate) const DWORDS: [u32; 11] = [7, 7, 7, 7, 6, 7, 6, 6, 7, 7, 6];

/// Shift count while Ray Reconstruction takes the frames (31 clears positive counts/weights; 0 keeps).
/// Only the two opaque ray pre-passes are given a seed instead ([`payload`]).
pub(crate) const ON: u32 = 31;

static TAKES: AtomicBool = AtomicBool::new(false);
pub(crate) static RAW: AtomicU64 = AtomicU64::new(0);
pub(crate) static FILTERED: AtomicU64 = AtomicU64::new(0);
pub(crate) static UNREAD: AtomicU64 = AtomicU64::new(0);

/// Returns true if `hash` is one of the reflection programs whose word we own.
pub(crate) fn is_program(hash: &str) -> bool {
    PROGRAMS.binary_search(&hash).is_ok()
}

/// Whether the last upscaler dispatch was Ray Reconstruction's (read by `crate::rr_rays`).
pub(crate) fn takes() -> bool {
    TAKES.load(Relaxed)
}

/// Record whether the last upscaler dispatch was Ray Reconstruction (`true`) or Super Resolution (`false`).
pub(crate) fn upscaled(by_ray_reconstruction: bool) {
    TAKES.store(by_ray_reconstruction, Relaxed);
}

/// Whether each pixel's reflection is a texel of its own: the reflections traced at the screen's
/// resolution and resolved directly (GI Ultra; Fidelity's `reflections_per_pixel`).
fn per_pixel() -> bool {
    crate::rrhit::full_res_reflections()
}

fn value(watching: bool, takes: bool) -> u32 {
    if watching && takes { ON } else { 0 }
}

fn given(program: usize, watching: bool, takes: bool, per_pixel: bool) -> u32 {
    if runs_raw(program, per_pixel) && !kept(program) { value(watching, takes) } else { 0 }
}

/// (local) What [`kept`] keeps when `LARP_RR_RAW_KEEP` is unset: the opaque resolve at GI Ultra and
/// full grid (`CS_TemporalResolveOpaque_FrameStatistics`), whose raw rule mixes no earlier frame in
/// where a pixel has a ray of its own. The title gives a rough
/// surface a ray only some frames (the material mask's dither), and it is the blend over frames
/// that makes that a faint reflection: without it a rough surface shows single rays at full
/// strength, white glossy streaks on a wooden door frame and a painted band saw gone chrome at
/// the test spot spot-7 (2026-12-20). Share of the frame's pixels brighter than 150, full grid
/// on: 11.1% as shipped, 1.1% with this resolve kept, 1.1% with full grid off; the material mask
/// kept instead 5.7%, the ray budget 10.4%, the two ray pre-passes 9.9%, the blur 1.7%. Water's
/// and glass's own resolves stay raw. (They were kept as well for a day, to hide rectangles that
/// flashed in glass reflections: those were rays reading another mesh's UVs in their alpha test,
/// fixed where they are traced, `own_lanes` of `6d7fe7745ab9c6d8` in `larp-shader`.)
const KEEP: &str = "4031c6c05fa7ec48";

/// (local) `LARP_RR_RAW_KEEP=<hash>,<hash>`: programs of [`PROGRAMS`] that are always given 0, so they
/// compute what the title has them compute while the others run raw. Unset: [`KEEP`]. `none` keeps
/// none (LarpSandwich's and Fidelity's behaviour).
fn kept(program: usize) -> bool {
    static KEPT: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    KEPT.get_or_init(|| {
        // (the tests check the raw rules of every program, so they keep none)
        let raw = std::env::var("LARP_RR_RAW_KEEP").unwrap_or_else(|_| if cfg!(test) { "none" } else { KEEP }.to_owned());
        let named: Vec<String> = raw.split(',').map(|h| h.trim().to_ascii_lowercase()).collect();
        let kept: Vec<bool> = PROGRAMS.iter().map(|p| named.iter().any(|n| n == p)).collect();
        if kept.iter().any(|&k| k) {
            let names: Vec<&str> = NAMES.iter().zip(&kept).filter(|(_, k)| **k).map(|(n, _)| *n).collect();
            tracing::info!("Ray Reconstruction: raw reflections: kept as the title has them (LARP_RR_RAW_KEEP): {names:?}");
        }
        kept
    })[program]
}

/// Whether a translation reads the word at `dword`: its rules are in it.
fn reads(user_data: &[UserData], dword: u32) -> bool {
    user_data.iter().any(|u| u.index == dword)
}

fn word_at(program: usize, reads: bool, watching: bool, takes: bool, per_pixel: bool) -> Option<u32> {
    reads.then(|| given(program, watching, takes, per_pixel))
}

fn pre_pass(hash: &str) -> Option<Stream> {
    match hash {
        "7168dd781ca7efb9" => Some(Stream::OpaqueSsr),
        "fd8393c7f4e0e3da" => Some(Stream::Opaque),
        _ => None,
    }
}

/// Convert the raw flag only after accounting for the dispatch. All other programs rely on the exact
/// shift count, and a disabled pass must get 0.
fn payload(hash: &str, flag: u32) -> u32 {
    if flag == ON { pre_pass(hash).map_or(flag, rays::seed) } else { flag }
}

/// For an execution of the compute program `hash`, whose translation reads the user data `user_data`:
/// the dword to write the word at ([`DWORDS`]) and the word, if it is one of [`PROGRAMS`] and reads it.
/// Always one for them, 0 too: their rules read the dword, and what the title's root argument holds
/// there is not theirs to shift by.
pub(crate) fn word(hash: &str, user_data: &[UserData]) -> Option<(u32, u32)> {
    let program = PROGRAMS.binary_search(&hash).ok()?;
    let dword = DWORDS[program];
    let watching = crate::dlss::rr_active();
    let takes = TAKES.load(Relaxed);
    let per_pixel = watching && takes && per_pixel();
    let Some(word) = word_at(program, reads(user_data, dword), watching, takes, per_pixel) else {
        if watching && runs_raw(program, per_pixel) {
            UNREAD.fetch_add(1, Relaxed);
            static SAID: [AtomicBool; PROGRAMS.len()] = [const { AtomicBool::new(false) }; PROGRAMS.len()];
            if !SAID[program].swap(true, Relaxed) {
                tracing::warn!(
                    "Ray Reconstruction: raw reflections: {} ({hash}) is translated without its rule, so its \
                     part of the title's denoising stays",
                    NAMES[program]
                );
            }
        }
        return None;
    };
    if word == ON {
        RAW.fetch_add(1, Relaxed);
        static SAID: [AtomicBool; PROGRAMS.len()] = [const { AtomicBool::new(false) }; PROGRAMS.len()];
        if !SAID[program].swap(true, Relaxed) {
            tracing::info!(
                "Ray Reconstruction: raw reflections: {} ({hash}) runs raw while Ray Reconstruction takes the frames",
                NAMES[program]
            );
        }
    } else if watching {
        FILTERED.fetch_add(1, Relaxed);
        if takes && !runs_raw(program, per_pixel) {
            static SAID: [AtomicBool; PROGRAMS.len()] = [const { AtomicBool::new(false) }; PROGRAMS.len()];
            if !SAID[program].swap(true, Relaxed) {
                tracing::info!(
                    "Ray Reconstruction: raw reflections: {} ({hash}) runs as the title has it while Ray \
                     Reconstruction takes the frames: a reflection texel stands for a block of pixels (half \
                     resolution, or the title's 2x upscaler)",
                    NAMES[program]
                );
            }
        }
    }
    Some((dword, payload(hash, word)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_shader::RootType;

    /// The user data a translation of program `program` reads, as the translator lists it with its
    /// rules: two tables, the word, the dword the title's argument is in where it reads one (the
    /// resolve at GI Ultra reads dword 6), and the first group's number.
    fn with_the_rules(program: usize) -> Vec<UserData> {
        let mut read = vec![
            UserData { index: 4, slot: 0, root: RootType::Table, dword: 0, sparse: 4 },
            UserData { index: 5, slot: 1, root: RootType::Table, dword: 0, sparse: 5 },
            UserData { index: 6, slot: 2, root: RootType::Constants, dword: 0, sparse: 6 },
            UserData { index: 10, slot: 0, root: RootType::Other(larp_shader::emit::USER_GROUP_BASE), dword: 0, sparse: 10 },
        ];
        if DWORDS[program] != 6 {
            read.insert(
                3,
                UserData { index: DWORDS[program], slot: 2, root: RootType::Constants, dword: 1, sparse: DWORDS[program] },
            );
        }
        read
    }

    fn at(hash: &str) -> usize {
        PROGRAMS.binary_search(&hash).unwrap()
    }

    /// The programs that run raw where a texel stands for a block of pixels too: the two filters and the blur.
    const SHARED: [&str; 3] = ["63381c3250b287fa", "dce085c07b9414b6", "ff6fdf23ce0b9048"];

    fn given_while_it_takes(per_pixel: bool) -> [u32; PROGRAMS.len()] {
        PROGRAMS.map(|p| given(at(p), true, true, per_pixel))
    }

    #[test]
    fn the_programs_are_sorted_and_each_is_there_once() {
        assert!(PROGRAMS.windows(2).all(|w| w[0] < w[1]));
        assert!(
            PROGRAMS
                .iter()
                .all(|p| p.len() == 16 && p.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        );
        for resolve in [crate::rrhit::RESOLVE, crate::rrhit::ULTRA_RESOLVE] {
            assert!(PROGRAMS.contains(&resolve), "{resolve}");
        }
        assert_eq!(NAMES.len(), PROGRAMS.len());
        assert_eq!(DWORDS.len(), PROGRAMS.len());
    }

    /// Kept on the title's blend by default: the opaque resolve at GI Ultra alone, so water and
    /// glass are crisp.
    #[test]
    fn water_and_glass_are_not_kept_by_default() {
        assert_eq!(KEEP, crate::rrhit::ULTRA_RESOLVE);
        assert!(PROGRAMS.contains(&KEEP));
        for crisp in [crate::rr_layers::WATER_RESOLVE, crate::rr_layers::GLASS_RESOLVE] {
            assert!(PROGRAMS.contains(&crisp) && !KEEP.contains(crisp), "{crisp}");
        }
    }

    #[test]
    fn only_the_programs_are_given_a_word_at_their_dword() {
        for (program, p) in PROGRAMS.iter().enumerate() {
            assert_eq!(word(p, &with_the_rules(program)).map(|(dword, _)| dword), Some(DWORDS[program]), "{p}");
        }
        let user_data = with_the_rules(1);
        for other in ["34992f2b65a789a5", "63381c3250b287fb", "0000000000000000", "ffffffffffffffff", ""] {
            assert_eq!(word(other, &user_data), None, "{other}");
        }
    }

    #[test]
    fn the_word_is_always_given_and_is_0_while_ray_reconstruction_is_not_watched_for() {
        assert!(!crate::dlss::rr_active());
        for takes in [false, true] {
            upscaled(takes);
            assert_eq!(super::takes(), takes);
            for (program, p) in PROGRAMS.iter().enumerate() {
                assert_eq!(word(p, &with_the_rules(program)), Some((DWORDS[program], 0)), "{p}");
            }
        }
        upscaled(false);
        assert_eq!(RAW.load(Relaxed), 0);
        assert_eq!(FILTERED.load(Relaxed), 0);
        assert_eq!(UNREAD.load(Relaxed), 0);
    }

    #[test]
    fn a_translation_without_the_rules_is_given_none() {
        for (program, p) in PROGRAMS.iter().enumerate() {
            let mut user_data = with_the_rules(program);
            assert!(reads(&user_data, DWORDS[program]));
            user_data.retain(|u| u.index != DWORDS[program]);
            assert!(!reads(&user_data, DWORDS[program]));
            assert_eq!(word(p, &user_data), None, "{p}");
            assert_eq!(word(p, &[]), None, "{p}");
        }
        // The resolve at GI Ultra reads dword 6 itself, the title's argument, which is not the word's.
        let ultra = at(crate::rrhit::ULTRA_RESOLVE);
        let titles = with_the_rules(at(crate::rrhit::RESOLVE));
        assert!(reads(&titles, 6));
        assert_eq!(word(PROGRAMS[ultra], &titles), None);
    }

    #[test]
    fn the_rules_read_the_dword_the_word_is_written_at() {
        // The two pre-passes read the seed directly in lowering. All other programs copy user-data
        // dword n with s_mov_b32 s97, s<n>.
        let rules = include_str!("../../larp-shader/src/emit/by_hash/code.rs");
        let mut copies = Vec::new();
        for (hash, dword) in PROGRAMS.into_iter().zip(DWORDS) {
            if pre_pass(hash).is_some() {
                assert_eq!(dword, rays::DWORD);
            } else {
                copies.push(dword);
            }
        }
        assert_eq!(copies.len(), PROGRAMS.len() - 2);
        for dword in [6, 7] {
            let read = format!("0xBEE1_03{dword:02X}, //");
            assert_eq!(rules.matches(&read).count(), copies.iter().filter(|&&d| d == dword).count(), "{dword}");
        }
        assert_eq!(rules.matches("0xBEE1_03").count(), copies.len());
    }

    #[test]
    fn only_active_full_grid_opaque_pre_passes_get_a_seed() {
        for (program, hash) in PROGRAMS.into_iter().enumerate() {
            for full in [false, true] {
                for (watching, takes) in [(false, false), (false, true), (true, false), (true, true)] {
                    let flag = given(program, watching, takes, full);
                    let sent = payload(hash, flag);
                    if matches!(hash, "7168dd781ca7efb9" | "fd8393c7f4e0e3da") && watching && takes && full {
                        assert_ne!(sent & 0x8000_0000, 0);
                    } else {
                        assert_eq!(sent, flag, "{hash}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_word_is_on_only_where_ray_reconstruction_is_watched_for_and_took_the_last_frame() {
        assert_eq!(value(true, true), ON);
        assert_eq!(value(true, false), 0);
        assert_eq!(value(false, true), 0);
        assert_eq!(value(false, false), 0);
    }

    #[test]
    fn the_filters_run_raw_and_the_rest_only_where_each_pixel_has_a_reflection_of_its_own() {
        for (program, hash) in PROGRAMS.iter().enumerate() {
            let shared = SHARED.contains(hash);
            assert!(runs_raw(program, true), "{hash}");
            assert_eq!(runs_raw(program, false), shared, "{hash}");
            for per_pixel in [false, true] {
                for (watching, takes) in [(false, false), (false, true), (true, false), (true, true)] {
                    let want = if !shared && !per_pixel { 0 } else { value(watching, takes) };
                    assert_eq!(given(program, watching, takes, per_pixel), want, "{hash} {watching} {takes} {per_pixel}");
                }
            }
        }
        let shared = PROGRAMS.map(|p| if SHARED.contains(&p) { ON } else { 0 });
        assert_eq!(given_while_it_takes(false), shared);
        assert_eq!(given_while_it_takes(true), [ON; PROGRAMS.len()]);
        for resolve in [crate::rrhit::RESOLVE, crate::rrhit::ULTRA_RESOLVE] {
            assert!(!SHARED.contains(&resolve), "{resolve}");
        }
        for per_pixel in [false, true] {
            for (watching, takes) in [(false, false), (false, true), (true, false)] {
                assert_eq!(PROGRAMS.map(|p| given(at(p), watching, takes, per_pixel)), [0; PROGRAMS.len()]);
            }
        }
    }

    #[test]
    fn a_translation_that_reads_the_word_is_given_what_its_program_is_given() {
        for program in 0..PROGRAMS.len() {
            for per_pixel in [false, true] {
                for (watching, takes) in [(false, false), (false, true), (true, false), (true, true)] {
                    assert_eq!(
                        word_at(program, true, watching, takes, per_pixel),
                        Some(given(program, watching, takes, per_pixel))
                    );
                    assert_eq!(word_at(program, false, watching, takes, per_pixel), None);
                }
            }
        }
        let each: [usize; PROGRAMS.len()] = std::array::from_fn(|program| program);
        assert_eq!(each.map(|program| word_at(program, true, true, true, false)), given_while_it_takes(false).map(Some));
        assert_eq!(each.map(|program| word_at(program, true, true, true, true)), [Some(ON); PROGRAMS.len()]);
    }

    #[test]
    fn the_resolves_weight_is_the_titles_unless_each_pixel_has_a_reflection_of_its_own() {
        for resolve in [crate::rrhit::RESOLVE, crate::rrhit::ULTRA_RESOLVE].map(at) {
            for per_pixel in [false, true] {
                for (watching, takes) in [(false, false), (false, true), (true, false), (true, true)] {
                    let word = given(resolve, watching, takes, per_pixel);
                    let raw = per_pixel && watching && takes;
                    for weight in [0.25f32, 0.5, 0.75, 0.9375, 0.98] {
                        let want = if raw { 0.0 } else { weight };
                        assert_eq!(
                            f32::from_bits(weight.to_bits() >> (word & 31)),
                            want,
                            "{resolve} {watching} {takes} {per_pixel}"
                        );
                    }
                }
            }
        }
        for per_pixel in [false, true] {
            for filter in ["63381c3250b287fa", "ff6fdf23ce0b9048"].map(at) {
                assert_eq!(16u32 >> (given(filter, true, true, per_pixel) & 31), 0);
                assert_eq!(16u32 >> (given(filter, true, false, per_pixel) & 31), 16);
            }
            let blur = at("dce085c07b9414b6");
            for packed in [0u32, 3, 4, 0x8000_0001] {
                assert_ne!((packed & 4) | given(blur, true, true, per_pixel), 0);
                assert_eq!((packed & 4) | given(blur, true, false, per_pixel), packed & 4);
            }
        }
    }

    #[test]
    fn a_shift_by_the_word_empties_a_count_and_a_weight() {
        let shifted = |v: u32, word: u32| v >> (word & 31);
        for count in [0u32, 1, 2, 16, 64, 4096] {
            assert_eq!(shifted(count, ON), 0);
            assert_eq!(shifted(count, 0), count);
        }
        for weight in [0.25f32, 0.5, 0.9375, 0.98, 1.0] {
            assert_eq!(f32::from_bits(shifted(weight.to_bits(), ON)), 0.0);
            assert_eq!(f32::from_bits(shifted(weight.to_bits(), 0)), weight);
        }
    }
}
