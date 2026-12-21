//! The title's G-buffer, watched while DLSS Ray Reconstruction is the
//! upscaler (`crate::dlss`): its guides (diffuse and specular albedo,
//! normals, roughness) come from the targets of the title's opaque deferred
//! pass. Ray reconstruction guide extraction.
//!
//! The set (`known-pipelines.bin`: 5,427 opaque deferred pipelines declare
//! it) is `[29, 28, 28, 28, 34, 28]` with depth: RGBA8 sRGB, RGBA8 x3,
//! RG16F, RGBA8. Read from its pixel shaders' translations:
//!
//! - 0 (sRGB): `base * (1 - metalness)`, the diffuse albedo.
//! - 1: red smoothness (`1 - roughness`); green, blue, alpha a 24-bit
//!   octahedral world normal, 12 bits a side, low byte in green.
//! - 2: `sqrt(1 - sqrt(1 - F0))` per channel: the specular albedo, encoded.
//! - 4 (RG16F): motion vectors; 3 and 5: no guide.
//!
//! Slots 0 to 2 go through [`crate::rrdecode`] before they are handed to
//! ray reconstruction.
//!
//! Only a pass that wrote the upscaler dispatch's own motion vectors and depth
//! guides it (Fidelity's `rr/gbuffer.rs`, GPL-3.0-or-later): a pass of the same
//! formats and size that did not (a mirror's, a probe's, another view's) may be
//! of another camera, so that frame goes to Super Resolution instead. Should no
//! pass ever pair with the dispatch, the last full-size pass is taken as before
//! (`LARP_RR_PASS_MATCH=0` takes it always).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use crate::object::This;

// DXGI formats of the title's deferred pass.
const RGBA8_UNORM: u32 = 28;
const RGBA8_UNORM_SRGB: u32 = 29;
const RG16_FLOAT: u32 = 34;
/// The G-buffer's colour targets.
const COLOUR_TARGETS: usize = 6;
/// The slot of the motion vectors.
const MOTION_SLOT: usize = 4;
/// The slots the guides are read from: albedo, normals with smoothness,
/// specular.
const GUIDE_SLOTS: [usize; 3] = [0, 1, 2];

/// Frames a G-buffer seen stays good for the upscaling (its targets are the
/// same textures from frame to frame; this drops a set the title stopped
/// binding: a menu, a load).
pub(crate) const FRESH_FRAMES: u64 = 1;

/// As [`FRESH_FRAMES`], for the pass that wrote the dispatch's own motion
/// vectors and depth ([`pairs`]): it drew the picture being upscaled however
/// far the frame count has moved on. The title begins frames on another
/// thread than it records them on, so at a hitch, or the first frame out of a
/// menu, the dispatch is recorded two or more counts after its own G-buffer.
/// With one frame allowed such a dispatch went to Super Resolution and both
/// features started their history anew. (Four frames, as Vodka's `rr.rs`.)
const OWN_FRESH_FRAMES: u64 = 4;

fn parse_own_fresh_frames(raw: Option<&str>) -> u64 {
    raw.and_then(|v| v.trim().parse::<u64>().ok()).map_or(OWN_FRESH_FRAMES, |v| v.clamp(FRESH_FRAMES, OWN_FRESH_FRAMES))
}

/// `LARP_RR_FRESH_FRAMES`: 1 to [`OWN_FRESH_FRAMES`] (the default).
fn own_fresh_frames() -> u64 {
    static FRAMES: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *FRAMES.get_or_init(|| parse_own_fresh_frames(std::env::var("LARP_RR_FRESH_FRAMES").ok().as_deref()))
}

/// Whether a render target set (eight colour formats, then depth's) is the
/// title's G-buffer: RGBA8 (sRGB or not) in slots 0 to 3 and 5, RG16F in
/// slot 4, nothing in 6 and 7, with depth. Its blended decal pipelines draw
/// into six RGBA8 targets instead.
pub(crate) fn is_gbuffer(formats: &[u32; 9]) -> bool {
    let rgba8 = |f: u32| f == RGBA8_UNORM || f == RGBA8_UNORM_SRGB;
    (0..COLOUR_TARGETS).all(|s| {
        if s == MOTION_SLOT {
            formats[s] == RG16_FLOAT
        } else {
            rgba8(formats[s])
        }
    }) && formats[COLOUR_TARGETS..8].iter().all(|&f| f == 0)
        && formats[8] != 0
}

/// Whether a G-buffer seen at frame `seen` of `size` can guide an upscaling
/// at frame `now` of a `render`-sized scene.
pub(crate) fn usable(
    seen: u64,
    now: u64,
    size: [u32; 2],
    render: [u32; 2],
) -> Result<(), &'static str> {
    usable_within(seen, now, size, render, FRESH_FRAMES)
}

/// [`usable`] with the most frames old it may be given.
fn usable_within(seen: u64, now: u64, size: [u32; 2], render: [u32; 2], most: u64) -> Result<(), &'static str> {
    if now.saturating_sub(seen) > most {
        return Err("no G-buffer bound in the last frames");
    }
    if size[0] < render[0] || size[1] < render[1] {
        return Err("the G-buffer is smaller than the scene");
    }
    Ok(())
}

/// Each guide is read over the active render rectangle.
pub(crate) fn guides_cover(sizes: [Option<[u64; 2]>; 3], render: [u32; 2]) -> bool {
    sizes.into_iter().all(|size| {
        size.is_some_and(|[width, height]| width >= u64::from(render[0]) && height >= u64::from(render[1]))
    })
}

/// Binds are watched (ray reconstruction was asked for and can run).
static WATCHING: AtomicBool = AtomicBool::new(false);

pub(crate) fn watch(on: bool) {
    WATCHING.store(on, Relaxed);
}

/// Whether render target binds are to be shown to [`targets_bound`].
pub(crate) fn watching() -> bool {
    WATCHING.load(Relaxed)
}

/// The last G-buffer bound: the title resources in the guide slots, whether
/// the albedo target was bound sRGB, its size and the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    slots: [usize; 3],
    albedo_srgb: bool,
    size: [u32; 2],
    frame: u64,
    /// The motion vector and depth textures the pass wrote (title resources).
    vectors: usize,
    depth: usize,
}

/// The passes of the G-buffer's formats last seen, oldest first: the scene's own and
/// any others of its formats (a mirror's, a probe's).
static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());
/// How many passes of other sizes, vectors or depth are kept.
const KEPT: usize = 4;
/// The motion vectors and depth of the pass last taken (0: none yet).
static TAKEN: Mutex<(usize, usize)> = Mutex::new((0, 0));
/// Dispatches a pass paired with, and dispatches looked at.
static PAIRED: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Frames given to Super Resolution because this frame's pass was another camera's.
static OTHER_CAMERA: AtomicU64 = AtomicU64::new(0);
/// Dispatches looked at with no pairing before the old choice is taken instead.
const PAIRING_GRACE: u64 = 600;

fn pass_match_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_RR_PASS_MATCH").map_or(true, |v| v.trim() != "0"))
}

/// Whether a pass that wrote `seen` (motion vectors, depth) drew the frame of a dispatch
/// of `dispatch`: the same textures, or the dispatch's are placed over them (`alias`).
fn pairs(seen: (usize, usize), dispatch: (usize, usize), alias: (Option<usize>, Option<usize>)) -> bool {
    let one = |seen: usize, named: usize, alias: Option<usize>| seen != 0 && (seen == named || alias == Some(seen));
    one(seen.0, dispatch.0, alias.0) && one(seen.1, dispatch.1, alias.1)
}

/// Of the passes `seen`, the one a dispatch of `render` at frame `now` takes, by index.
/// `Ok(None)`: none paired, though a fresh one of the size was seen (another camera's).
/// A paired one may be `own_fresh` frames old, any other [`FRESH_FRAMES`].
fn pick(
    seen: &[Seen],
    now: u64,
    render: [u32; 2],
    paired: impl Fn(&Seen) -> bool,
    legacy: bool,
    own_fresh: u64,
) -> Result<Option<usize>, &'static str> {
    if !legacy
        && let Some((at, _)) = seen
            .iter()
            .enumerate()
            .filter(|(_, s)| usable_within(s.frame, now, s.size, render, own_fresh).is_ok() && paired(s))
            .min_by_key(|(_, s)| (now - s.frame.min(now), u64::from(s.size[0]) * u64::from(s.size[1])))
    {
        return Ok(Some(at));
    }
    let fresh: Vec<(usize, &Seen)> =
        seen.iter().enumerate().filter(|(_, s)| usable(s.frame, now, s.size, render).is_ok()).collect();
    if legacy {
        // As before: the most recent of the largest size.
        return fresh
            .iter()
            .max_by_key(|(_, s)| (u64::from(s.size[0]) * u64::from(s.size[1]), s.frame))
            .map(|(at, _)| Some(*at))
            .ok_or_else(|| match seen.last() {
                None => "no G-buffer bound yet",
                Some(s) => usable(s.frame, now, s.size, render).err().unwrap_or("no G-buffer bound in the last frames"),
            });
    }
    if fresh.is_empty() {
        return Err(match seen.iter().max_by_key(|s| s.frame) {
            None => "no G-buffer bound yet",
            Some(s) => usable(s.frame, now, s.size, render).err().unwrap_or("no G-buffer bound in the last frames"),
        });
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) static WATCH_TEST_LOCK: Mutex<()> = Mutex::new(());

/// Render targets were bound (`crate::draw`): `formats` as [`is_gbuffer`]
/// takes them, `slots` the title's resources in the colour slots (0 where
/// none). Kept if they are the G-buffer.
pub(crate) fn targets_bound(formats: &[u32; 9], slots: &[usize; 8], depth: usize) {
    if !watching() || !is_gbuffer(formats) {
        return;
    }
    let Some(first) = crate::resource::host_resource(slots[0] as This) else {
        return;
    };
    // SAFETY: a live texture.
    let desc = unsafe { first.GetDesc() };
    let seen = Seen {
        slots: GUIDE_SLOTS.map(|s| slots[s]),
        albedo_srgb: formats[0] == RGBA8_UNORM_SRGB,
        size: [desc.Width as u32, desc.Height],
        frame: crate::frame::current(),
        vectors: slots[MOTION_SLOT],
        depth,
    };
    let mut all = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if all.is_empty() {
        tracing::info!(size = ?seen.size, ?formats, "DLSS Ray Reconstruction: the title's G-buffer found (its guides come from it)");
    }
    // A smaller pass seen while a larger one is current is kept apart: it guides only a
    // dispatch whose vectors and depth it wrote.
    if all.iter().any(|k| {
        (seen.size[0] < k.size[0] || seen.size[1] < k.size[1]) && seen.frame.saturating_sub(k.frame) < REPLACED_AFTER
    }) {
        SMALLER_PASSED.fetch_add(1, Relaxed);
    }
    let taken = *TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    if taken == (0, 0) || taken == (seen.vectors, seen.depth) {
        for (target, &resource) in GUIDE_TARGETS.iter().zip(&seen.slots) {
            target.store(resource, Relaxed);
        }
    }
    all.retain(|k| (k.size, k.vectors, k.depth) != (seen.size, seen.vectors, seen.depth));
    all.push(seen);
    if all.len() > KEPT {
        all.remove(0);
    }
}

/// Forgets the G-buffer seen: at the title's frame reset and when its upscaler context goes, the
/// targets are made again (a stale one kept ray reconstruction off).
pub(crate) fn clear() {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    for target in &GUIDE_TARGETS {
        target.store(0, Relaxed);
    }
    seen.clear();
    *TAKEN.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0);
}

static GUIDE_TARGETS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// The guide slot title resource `resource` is bound to in the G-buffer kept, while binds are watched.
pub(crate) fn guide_slot(resource: usize) -> Option<usize> {
    if resource == 0 || !watching() {
        return None;
    }
    GUIDE_TARGETS.iter().position(|target| target.load(Relaxed) == resource)
}

/// Whether a title entry taking a guide target to the undefined layout keeps the host layout: no discard flag
/// and host memory of its own, so ray reconstruction still samples the guide written this frame.
pub(crate) fn keeps_guide_layout(layout: [u32; 2], flags: u32, guide: bool, pooled: bool, aliased: bool) -> bool {
    const UNDEFINED: u32 = u32::MAX;
    const DISCARD: u32 = 1;
    guide && !pooled && !aliased && flags & DISCARD == 0 && layout[0] != UNDEFINED && layout[1] == UNDEFINED
}

static GUIDES_PLANNED: AtomicU64 = AtomicU64::new(u64::MAX);

pub(crate) fn guides_planned() {
    GUIDES_PLANNED.store(crate::frame::current(), Relaxed);
}

static GUIDE_DISCARDS: AtomicU64 = AtomicU64::new(0);

/// Logs, rate limited, a title entry taking the target of guide `slot` to the undefined layout.
pub(crate) fn guide_discarded(slot: usize, layout: [u32; 2], kept: bool, list: u64) {
    let seen = GUIDE_DISCARDS.fetch_add(1, Relaxed);
    if seen < 8 || seen % 4096 == 0 {
        let frame = crate::frame::current();
        tracing::info!(
            slot,
            ?layout,
            kept,
            list,
            frame,
            planned_this_frame = GUIDES_PLANNED.load(Relaxed) == frame,
            seen = seen + 1,
            "DLSS Ray Reconstruction: the title took a guide target to the undefined layout"
        );
    }
}

/// Frames the largest G-buffer seen is kept over smaller ones ([`targets_bound`]).
const REPLACED_AFTER: u64 = 2;

/// Smaller G-buffer binds passed over for the scene's own ([`targets_bound`]).
static SMALLER_PASSED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The G-buffer targets the guides come from.
pub(crate) struct Guides {
    /// Title resources: albedo, normals with smoothness, specular.
    pub targets: [This; 3],
    /// The albedo target was bound sRGB (read through an sRGB view).
    pub albedo_srgb: bool,
}

/// Dispatches whose own G-buffer pass was more than [`FRESH_FRAMES`] old.
static LATE_OWN: AtomicU64 = AtomicU64::new(0);

/// Says, rate limited, how old the dispatch's own pass was where it was not
/// bound in this frame or the last, and whether it was taken.
fn note_age(seen: &[Seen], now: u64, paired: impl Fn(&Seen) -> bool, taken: bool) {
    let Some(age) = seen.iter().filter(|s| paired(s)).map(|s| now.saturating_sub(s.frame)).min() else { return };
    if age <= FRESH_FRAMES {
        return;
    }
    let late = LATE_OWN.fetch_add(1, Relaxed) + 1;
    if late <= 32 || late.is_power_of_two() {
        tracing::info!(
            frames_old = age,
            taken,
            late,
            "DLSS Ray Reconstruction: the dispatch's own G-buffer pass was bound more than a frame ago (LARP_RR_FRESH_FRAMES)"
        );
    }
}

/// The guides for a `render`-sized scene upscaled from the motion vectors and depth
/// `dispatch` (title resources); why not if there are none.
pub(crate) fn guides(render: [u32; 2], dispatch: (usize, usize)) -> Result<Guides, &'static str> {
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let asked = ASKED.fetch_add(1, Relaxed) + 1;
    let legacy = !pass_match_on() || (PAIRED.load(Relaxed) == 0 && asked > PAIRING_GRACE);
    if legacy && pass_match_on() && asked == PAIRING_GRACE + 1 {
        tracing::warn!(
            dispatch = format_args!("{:#x} {:#x}", dispatch.0, dispatch.1),
            passes = ?seen.iter().map(|s| (s.size, format!("{:#x} {:#x}", s.vectors, s.depth))).collect::<Vec<_>>(),
            "DLSS Ray Reconstruction: no G-buffer pass ever wrote the dispatch's motion vectors and depth; the last \
             full-size pass guides it, as before"
        );
    }
    let alias = (
        crate::resource::alias_of(dispatch.0 as This).map(|t| t as usize),
        crate::resource::alias_of(dispatch.1 as This).map(|t| t as usize),
    );
    let now = crate::frame::current();
    let paired = |s: &Seen| pairs((s.vectors, s.depth), dispatch, alias);
    let picked = pick(&seen, now, render, paired, legacy, own_fresh_frames());
    if !legacy {
        note_age(&seen, now, paired, matches!(picked, Ok(Some(_))));
    }
    let at = picked?;
    let Some(at) = at else {
        let n = OTHER_CAMERA.fetch_add(1, Relaxed);
        if n == 0 || n.is_power_of_two() && n >= 64 {
            tracing::info!(
                frames = n + 1,
                "DLSS Ray Reconstruction: this frame's G-buffer pass did not write the dispatch's motion vectors and \
                 depth (its camera may be another); Super Resolution upscales it"
            );
        }
        return Err("the G-buffer pass of this frame is of another camera");
    };
    let pass = seen[at];
    if !legacy {
        if PAIRED.fetch_add(1, Relaxed) == 0 {
            tracing::info!(size = ?pass.size, "DLSS Ray Reconstruction: guides taken only from the pass that drew the frame's depth and motion");
        }
        let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
        if *taken != (pass.vectors, pass.depth) {
            *taken = (pass.vectors, pass.depth);
            for (target, &resource) in GUIDE_TARGETS.iter().zip(&pass.slots) {
                target.store(resource, Relaxed);
            }
        }
    }
    let targets = pass.slots.map(|s| s as This);
    // The title may have let a target go since (a slot is a resource noted
    // up to [`FRESH_FRAMES`] ago).
    if targets.iter().any(|&t| !crate::resource::is_resource(t)) {
        return Err("a G-buffer target of a guide is gone");
    }
    Ok(Guides {
        targets,
        albedo_srgb: pass.albedo_srgb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guide_must_cover_both_render_dimensions() {
        let render = [2560, 1440];
        let full = Some([2560, 1440]);
        assert!(guides_cover([full; 3], render));
        assert!(!guides_cover([full, Some([2559, 1440]), full], render));
        assert!(!guides_cover([full, full, Some([2560, 1439])], render));
        assert!(!guides_cover([full, full, None], render));
    }

    #[test]
    fn the_gbuffer_is_recognised() {
        let mut f = [29, 28, 28, 28, 34, 28, 0, 0, 45];
        assert!(is_gbuffer(&f));
        f[0] = 28;
        assert!(is_gbuffer(&f));
        // Without depth, a seventh target, RG16F last, the decals' six
        // RGBA8, the lit scene's targets: not it.
        assert!(!is_gbuffer(&[29, 28, 28, 28, 34, 28, 0, 0, 0]));
        assert!(!is_gbuffer(&[29, 28, 28, 28, 34, 28, 28, 0, 45]));
        assert!(!is_gbuffer(&[28, 28, 28, 28, 28, 34, 0, 0, 45]));
        assert!(!is_gbuffer(&[29, 28, 28, 28, 28, 28, 0, 0, 45]));
        assert!(!is_gbuffer(&[10, 42, 0, 0, 0, 0, 0, 0, 45]));
    }

    #[test]
    fn only_a_guide_with_memory_of_its_own_keeps_its_layout_over_a_title_undefined_entry() {
        let undefined = u32::MAX;
        assert!(keeps_guide_layout([1, undefined], 0, true, false, false));
        assert!(keeps_guide_layout([2, undefined], 0, true, false, false));
        assert!(!keeps_guide_layout([1, undefined], 1, true, false, false));
        assert!(!keeps_guide_layout([1, undefined], 0, false, false, false));
        assert!(!keeps_guide_layout([1, undefined], 0, true, true, false));
        assert!(!keeps_guide_layout([1, undefined], 0, true, false, true));
        assert!(!keeps_guide_layout([undefined, undefined], 0, true, false, false));
        assert!(!keeps_guide_layout([undefined, 2], 0, true, false, false));
        assert!(!keeps_guide_layout([1, 2], 0, true, false, false));
    }

    fn pass(size: [u32; 2], frame: u64, vectors: usize, depth: usize) -> Seen {
        Seen { slots: [1, 2, 3], albedo_srgb: true, size, frame, vectors, depth }
    }

    #[test]
    fn only_the_pass_that_wrote_the_dispatch_vectors_and_depth_guides() {
        let main = pass([1707, 960], 10, 0xa0, 0xb0);
        let mirror = pass([1707, 960], 10, 0xc0, 0xd0);
        let paired = |s: &Seen| pairs((s.vectors, s.depth), (0xa0, 0xb0), (None, None));
        // The mirror drawn after the scene's own pass does not take its place.
        assert_eq!(pick(&[main, mirror], 10, [1707, 960], paired, false, 4), Ok(Some(0)));
        // Only another camera's pass this frame: Super Resolution.
        assert_eq!(pick(&[mirror], 10, [1707, 960], paired, false, 4), Ok(None));
        // The old choice: the most recent of the largest.
        assert_eq!(pick(&[main, mirror], 10, [1707, 960], paired, true, 4), Ok(Some(1)));
        // A pass placed under the dispatch's textures pairs.
        assert!(pairs((0xa0, 0xb0), (0xe0, 0xb0), (Some(0xa0), None)));
        assert!(!pairs((0, 0xb0), (0, 0xb0), (None, None)));
        // Stale or too small: why not.
        assert!(pick(&[pass([1707, 960], 5, 0xa0, 0xb0)], 10, [1707, 960], paired, false, 4).is_err());
        assert!(pick(&[pass([1280, 720], 10, 0xa0, 0xb0)], 10, [1707, 960], paired, false, 4).is_err());
        assert!(pick(&[], 10, [1707, 960], paired, false, 4).is_err());
    }

    #[test]
    fn the_dispatchs_own_pass_guides_it_a_few_frames_on_and_no_other_does() {
        let render = [1707, 960];
        let paired = |s: &Seen| pairs((s.vectors, s.depth), (0xa0, 0xb0), (None, None));
        for (age, taken) in [(0, true), (1, true), (2, true), (4, true), (5, false)] {
            let own = [pass(render, 100 - age, 0xa0, 0xb0)];
            assert_eq!(pick(&own, 100, render, paired, false, 4) == Ok(Some(0)), taken, "{age}");
            // LARP_RR_FRESH_FRAMES=1: as before.
            assert_eq!(pick(&own, 100, render, paired, false, 1) == Ok(Some(0)), age <= 1, "{age}");
        }
        // Another camera's pass, and the old choice, keep to a frame.
        assert!(pick(&[pass(render, 98, 0xc0, 0xd0)], 100, render, paired, false, 4).is_err());
        assert!(pick(&[pass(render, 98, 0xa0, 0xb0)], 100, render, paired, true, 4).is_err());
        // The scene's own, two frames on, before a mirror's of this frame.
        let both = [pass(render, 100, 0xc0, 0xd0), pass(render, 98, 0xa0, 0xb0)];
        assert_eq!(pick(&both, 100, render, paired, false, 4), Ok(Some(1)));
    }

    #[test]
    fn the_own_pass_age_setting_stays_within_its_range() {
        for (raw, frames) in [(None, 4), (Some(""), 4), (Some("x"), 4), (Some("1"), 1), (Some(" 2 "), 2), (Some("0"), 1), (Some("900"), 4)] {
            assert_eq!(parse_own_fresh_frames(raw), frames, "{raw:?}");
        }
    }

    #[test]
    fn a_gbuffer_guides_while_fresh_and_large_enough() {
        assert!(usable(100, 100, [1707, 960], [1707, 960]).is_ok());
        assert!(usable(100, 100 + FRESH_FRAMES, [2560, 1440], [1707, 960]).is_ok());
        assert!(usable(100, 101 + FRESH_FRAMES, [2560, 1440], [1707, 960]).is_err());
        assert!(usable(100, 100, [1280, 720], [1707, 960]).is_err());
    }
}
