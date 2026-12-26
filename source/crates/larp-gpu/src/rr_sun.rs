//! The title's own sun shadow denoising while Ray Reconstruction takes the
//! frames.
//!
//! The title denoises its ray-traced sun shadow before the lighting reads it:
//! the programs that trace it keep a mean of each pixel's last results, the
//! passes after them blur it by a width those programs write for each 8 x 8
//! block, and in a block whose flags ask for it every frame's rays take the
//! same slice of the title's noise, for the blur to smooth. Ray
//! Reconstruction is a denoiser of its own and is given the finished frame,
//! so it gets a shadow another denoiser has already been over: what that one
//! blurred is gone, and its history lags behind a mean that already lags
//! (NVIDIA's DLSS-RR guide, 3.5: it "allows turning off other denoising
//! passes" and expects the samples).
//!
//! So while Ray Reconstruction takes the frames, the programs that trace
//! every pixel of their tiles each frame ([`PROGRAMS`]: the
//! `RTShadowTrace32TemporalHQ` and `RTShadowTrace32HQ` replacements in their
//! four forms, and the two tiled half-rate ones, which run the code of their
//! full-rate siblings) keep this frame's result alone, write no blur width
//! and take the frame's slice of the noise in every block
//! (`shaders/replace/sun_rr.hlsli`). They are told by a word in their user
//! data ([`DWORD`]), which the draw state writes where it fills a program's
//! user data (`crate::draw`, `State::bind_stages`): [`ON`] while the last upscaler
//! dispatch was Ray Reconstruction's, 0 while it was Super Resolution's; with
//! Ray Reconstruction not asked for nothing is written ([`word`]).
//!
//! The programs of the lower ray rates (`_OneOver2RPP`, `_OneOver4RPP`,
//! `_OneOver8RPP`) trace one pixel in two, four or eight each frame and fill
//! the others from their history, so what they store is not a sample of this
//! frame. Without their mean and blur (the fourth version of this) those
//! pixels stood still on the ground and showed one ray spread over several
//! pixels on whatever moved. The passes that sort the screen's tiles by rate
//! give every traced tile the class of the fullest rate instead, with Ray
//! Reconstruction or without it (their rules in `larp_shader`'s
//! `emit/by_hash/code.rs`). Which program takes that class is the title's
//! choice on the CPU: at the settings of a run of December 15 (DLSS Ultra
//! Quality) it was `RTShadowTrace32TemporalHQ_OneOver2RPP_Tiled`, and none of
//! the full-rate programs ran. So while Ray Reconstruction denoises, that
//! program and its far-only form run the code of their full-rate siblings,
//! two of the sibling's groups in each of theirs
//! (`shaders/replace/ffd9788ba9fec033.compute.rr.hlsl`, a second pipeline of
//! the program bound only then: `crate::shader_replace::rr_variant`,
//! `crate::pipeline::host`'s `rr_strip_sibling`), and are listed. Without Ray
//! Reconstruction they run their own half-rate code, at no extra cost.
//! The other ten keep the title's denoising, for a tile that still reaches
//! one of them.
//!
//! The word follows the last upscaler dispatch recorded, so a frame Super
//! Resolution takes back has its sun shadow unblurred once.
//!
//! The title's noise, which picks the point of the sun's disc a pixel's ray
//! goes toward, is a 128 x 128 pattern over the screen in 8 slices, one a
//! frame in turn: one pattern for the whole screen, which comes round every
//! 8 frames, in step with Ray Reconstruction's 32 jitter phases or more
//! (`crate::dlss`'s jitter phase floor). NVIDIA's DLSS-RR guide (version 08, 3.5) asks
//! for samples with minimal correlation over space and time, from a hash of
//! good quality, and no pattern shared across the screen. So with the word
//! the programs are given a seed, in the next dword ([`SEED_DWORD`]): the
//! count of upscaler dispatches, which `sun_rr_noise` hashes with each
//! pixel's x and y (xxHash32) into the texel of the title's table the
//! pixel's ray takes, a new draw for each pixel and frame. The header also
//! turns a pixel's own point round the disc for its three extra rays,
//! where `sun_supersample.hlsli` would take its neighbours' points.
//!
//! Not known, the game not being run here: how the picture looks.
//!
//! From Fidelity's `rr/sun.rs` (GPL-3.0-or-later). "Watched for" here is
//! `crate::dlss::rr_active`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::descriptor::stage::Hold;
use crate::mirror::Seen;

/// The programs, sorted: `RTShadowTrace32TemporalHQ` and `RTShadowTrace32HQ`
/// in their plain, `_Tiled`, `FarOnly` and `_TiledFarOnly` forms, and
/// `RTShadowTrace32TemporalHQ_OneOver2RPP_Tiled` and `_TiledFarOnly`
/// (ffd9788ba9fec033, a41f0b553a07e79d), which run the code of
/// `RTShadowTrace32TemporalHQ_Tiled` and `_TiledFarOnly`; each
/// `shaders/replace/<hash>.compute.hlsl`.
pub(crate) const PROGRAMS: [&str; 10] = [
    "1250dc0656b3c091",
    "43ce3255529b200a",
    "534b3645dd344ab2",
    "813783478ebb80e6",
    "881646f629ed5b13",
    "a41f0b553a07e79d",
    "b1e1f8b58b12a8bb",
    "e9c39e7efe3c508d",
    "fb515ca95d694c18",
    "ffd9788ba9fec033",
];

/// (local) The reflections' own sun shadow pass (`CS_RaytraceShadows_Mixed`), whose replacement sends
/// each ray to a point of the sun's disc as the programs above do. Apart from [`PROGRAMS`], which are the
/// direct view's; dwords 0 to 3 are free in it too (its first is 4).
pub(crate) const REFLECTED: &str = crate::mirror::PASS;

/// The user-data dword the word is written at. None of the programs reads
/// dwords 0 to 3 (their first is 4, a view table), so the dword is theirs to
/// leave and ours to fill; a dword a program does not list is 0.
pub(crate) const DWORD: usize = 0;

/// The word while Ray Reconstruction takes the frames: `SUN_RR_ON` of
/// `sun_rr.hlsli`. Not 1: only this value turns the change on.
pub(crate) const ON: u32 = 0x5252_3173;

/// The user-data dword the frame's seed is written at, beside the word's:
/// none of the programs reads it either. The seed is the count of upscaler
/// dispatches, a new value each frame.
pub(crate) const SEED_DWORD: usize = 1;

/// (local) [`REFLECTED`] alone: the user-data dword of [`cards`].
pub(crate) const CARDS_DWORD: usize = 3;
/// (local) In the first table of each of [`PROGRAMS`]: the list of where a far plant's cards towards the sun lie in
/// their picture (32 bytes each). The reflections' tables do not have it.
pub(crate) const CARDS_TABLE: usize = 0;
pub(crate) const CARDS_LIST: usize = 0x2a0 / 32;
/// The frame it was told in, its slot of the view heap, and the view there: the reflections' pass is recorded before the sun's
/// programs, so it reads the slot told in the frame before, and nothing else keeps the view that long.
static CARDS: Mutex<Option<Told<Hold>>> = Mutex::new(None);
type Told<H> = (u32, u32, H);
/// The frames after which it is not taken any more.
const CARDS_LAST: u32 = 2;

/// (local) The user-data dword of the programs' test word (`sun_live_word` of `sun_leaf_alpha.hlsli`).
pub(crate) const TEST_DWORD: usize = 2;

/// (local) One of [`PROGRAMS`] is bound with `list` for the list of far plants' cards. One that cannot be held is not told.
pub(crate) fn set_cards(list: Seen<Hold>) {
    crate::mirror::note(3, &list);
    let mut told = CARDS.lock().unwrap_or_else(|e| e.into_inner());
    let frame = FRAMES.load(Relaxed);
    *told = match list {
        Seen::Held(slot, hold) => Some((frame, slot, hold)),
        _ => None,
    };
}

/// The slot out of `told` ([`CARDS`]) at `frame`; 0 with none of late, and the cards then throw no shadow in reflections.
fn cards<H>(told: &Option<Told<H>>, frame: u32) -> u32 {
    told.as_ref().filter(|t| frame.wrapping_sub(t.0) <= CARDS_LAST).map_or(0, |t| t.1)
}

/// The last upscaler dispatch was Ray Reconstruction's.
static TAKES: AtomicBool = AtomicBool::new(false);
/// Upscaler dispatches recorded, one a frame: the frame's seed.
static FRAMES: AtomicU32 = AtomicU32::new(0);
/// Executions of the programs given [`ON`], and given 0 while Ray
/// Reconstruction was watched for.
pub(crate) static RAW: AtomicU64 = AtomicU64::new(0);
pub(crate) static DENOISED: AtomicU64 = AtomicU64::new(0);

/// An upscaler dispatch was recorded: by Ray Reconstruction, or by Super
/// Resolution in its place.
pub(crate) fn upscaled(by_ray_reconstruction: bool) {
    TAKES.store(by_ray_reconstruction, Relaxed);
    FRAMES.fetch_add(1, Relaxed);
    // (local) A list no one takes any more is let go.
    let mut told = CARDS.lock().unwrap_or_else(|e| e.into_inner());
    if cards(&told, FRAMES.load(Relaxed)) == 0 {
        *told = None;
    }
}

/// Whether the last upscaler dispatch was Ray Reconstruction's (also read
/// by `crate::rr_rays`).
pub(crate) fn takes() -> bool {
    TAKES.load(Relaxed)
}

/// Whether `hash` is one of [`PROGRAMS`] or [`REFLECTED`] (the draw state keeps them off its
/// fast bind, which would leave dwords 0 and 1 as first filled).
pub(crate) fn is_program(hash: &str) -> bool {
    hash == REFLECTED || PROGRAMS.binary_search(&hash).is_ok()
}

/// The word for a frame: [`ON`] where Ray Reconstruction took the last one.
fn value(takes: bool) -> u32 {
    if takes { ON } else { 0 }
}

/// For an execution of the compute program `hash`: the user-data dwords to
/// write and their values, the word and the frame's seed (0 with a word of
/// 0), if Ray Reconstruction is watched for (`crate::dlss::rr_active`) and
/// the program is one of
/// [`PROGRAMS`], or it is [`REFLECTED`], which also takes the list of cards. Otherwise nothing is written, and the program finds the
/// dwords as it always did, 0.
/// (local) `LARP_RR_SUN=0`: the programs are always given 0, so with Ray Reconstruction on they keep the
/// title's averaging and blur (for comparing the raw sun shadow against it).
fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_RR_SUN").map_or(true, |v| v.trim() != "0"))
}

/// (local) `staged`: whether the program is bound with the view heap that has the staged views, which the list of cards is one of.
pub(crate) fn words(hash: &str, staged: bool) -> Option<[(usize, u32); 4]> {
    let reflected = hash == REFLECTED;
    if !is_program(hash) || !reflected && !crate::dlss::rr_active() {
        return None;
    }
    // (local) `rr_sun 0|1` in the live folder's `switch.txt` overrides `LARP_RR_SUN` while the game runs.
    let on = crate::live::switch("rr_sun").map_or_else(wanted, |v| v != 0);
    // (TAKES stays as it was when another upscaler takes over)
    let word = value(crate::dlss::rr_active() && TAKES.load(Relaxed) && on);
    let seed = if word == ON { FRAMES.load(Relaxed) } else { 0 };
    if word == ON {
        RAW.fetch_add(1, Relaxed);
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                "Ray Reconstruction: raw sun shadow: the sun shadow programs that trace every pixel \
                 run without the title's averaging and blur, each pixel's noise and rays its own each \
                 frame, while Ray Reconstruction takes the frames (shaders/replace/sun_rr.hlsli, version 5)"
            );
        }
    } else {
        DENOISED.fetch_add(1, Relaxed);
    }
    // (local) `sun_dbg <n>` in switch.txt: the programs' test word (sun_leaf_alpha.hlsli, sun_live_word), 0 without.
    let test = crate::live::switch("sun_dbg").map_or(0, |v| v as u32);
    let list = if reflected && staged {
        // (The frame is read with the lock held: who lets the list go comes after this list went live.)
        let told = CARDS.lock().unwrap_or_else(|e| e.into_inner());
        cards(&told, FRAMES.load(Relaxed))
    } else {
        0
    };
    Some([(DWORD, word), (SEED_DWORD, seed), (TEST_DWORD, test), (CARDS_DWORD, list)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_are_sorted_and_each_is_there_once() {
        // `word` finds a program by binary search.
        assert!(PROGRAMS.windows(2).all(|w| w[0] < w[1]));
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        assert!(PROGRAMS.iter().all(|p| p.len() == 16 && p.bytes().all(hex)));
    }

    /// (local) The reflections' pass gets the same dwords, so it must be off the fast bind too, and it is not one
    /// of the direct view's.
    #[test]
    fn the_reflections_pass_takes_the_dwords_too() {
        assert!(is_program(REFLECTED));
        assert!(PROGRAMS.binary_search(&REFLECTED).is_err());
    }

    #[test]
    fn an_old_list_of_cards_is_not_taken() {
        let told = Some((1000, 77, ()));
        assert_eq!([1000, 1002, 1003, 5].map(|frame| cards(&told, frame)), [77, 77, 0, 0]);
        assert_eq!(cards::<()>(&None, 0), 0);
        // The count of frames goes round.
        assert_eq!(cards(&Some((u32::MAX, 77, ())), 1), 77);
    }

    #[test]
    fn only_the_programs_that_trace_every_pixel_are_listed() {
        let listed = |p: &str| PROGRAMS.binary_search(&p).is_ok();
        // The two tiled half-rate programs run their full-rate siblings' code.
        assert!(listed("ffd9788ba9fec033") && listed("a41f0b553a07e79d"));
        // The other ten of the lower rates keep the title's denoising: no word is written for them.
        for p in [
            "221925bf9ed4e06e",
            "22f3f0f74693bff9",
            "693d1d787d4a22eb",
            "7ec122fc9eedf367",
            "9701445db7a7e2f9",
            "9ad3577822ed8af2",
            "a96bb7e19625fc8d",
            "c2d3fdeffa839418",
            "d50c03da6d935d87",
            "f656e96a62bb116b",
        ] {
            assert!(!listed(p), "{p}");
        }
        // The reflections' programs, one hash before and one after them all.
        for p in crate::rr_raw::PROGRAMS {
            assert!(!listed(p), "{p}");
        }
        assert!(!listed("0000000000000000"));
        assert!(!listed("ffffffffffffffff"));
        assert!(!listed(""));
    }

    #[test]
    fn nothing_is_written_while_ray_reconstruction_is_not_watched_for() {
        // No test turns Ray Reconstruction on, so every program runs as before: its user data is
        // left as it is.
        assert!(!crate::dlss::rr_active());
        for p in PROGRAMS {
            assert_eq!(words(p, true), None, "{p}");
        }
    }

    #[test]
    fn the_word_is_on_only_where_ray_reconstruction_took_the_last_frame() {
        assert_eq!(value(true), ON);
        assert_eq!(value(false), 0);
        // Not a value a dword left alone would hold by chance: not 0, not 1, not a float's 1.0.
        assert!(ON != 0 && ON != 1 && ON != 1.0f32.to_bits());
        // The seed's dword is the next one, not the word's.
        assert_eq!((DWORD, SEED_DWORD), (0, 1));
    }
}
