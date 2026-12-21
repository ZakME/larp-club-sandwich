//! (local) The interface as a layer of its own for Streamline's frame generation, with a cutscene's
//! bars in it (after Fidelity 1.7.0; the bars from LarpCity #2061 by SophieTheDoe and kowalskies,
//! the layer from LarpCity #1971 by MitarKajganic).
//!
//! DLSS-G takes, beside the picture without the interface, the interface's colours weighted by their
//! alpha: `final = ui.rgb + (1 - ui.a) * picture` (Streamline's DLSS-G guide, 5.1). That is what the
//! title's interface plane holds and how [`crate::planes`] lays it over the picture. With
//! `enableUserInterfaceRecomposition` the two are interpolated apart and laid over each other in each
//! generated frame, so the HUD is not bent by what moves behind it. A cutscene's bars go into the
//! layer too, solid, and their edges stay where they are.
//!
//! Only where the interface is a plane of its own in the present and nothing of the layer's (a menu,
//! the performance read-out) is drawn over the frame: that would be missing from the generated ones.
//!
//! The bars are read off the scissors of the scene's last full-screen triangles: the title's
//! composite ([`crate::tonemap::COMPOSITE_VARIANTS`]) and what draws into the presented texture.
//! Fidelity knows them by the composite that draws there itself, which it does not at every output
//! size (at 2560x1440 it was `b30b0ce52e51bc0c`, 2026-12-21).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

use super::{INTERFACE_COMPOSITE, lock, names_all, names_any};
use crate::host::{HostList, transition};

/// The layer's format, and the state its textures are in between the lists that draw them.
pub(crate) const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
pub(crate) const STATE: D3D12_RESOURCE_STATES = crate::dlssfg::PICTURE_REST;

static REFUSED: AtomicBool = AtomicBool::new(false);

fn asked_by(raw: Option<&str>) -> bool {
    !raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// `LARP_FG_UI_ALPHA=0` leaves the layer out, as does `fg_ui 0` in the live switches.
fn asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    let set = || *ASKED.get_or_init(|| asked_by(std::env::var("LARP_FG_UI_ALPHA").ok().as_deref()));
    !REFUSED.load(Relaxed) && crate::live::switch("fg_ui").map_or_else(set, |v| v != 0)
}

/// Streamline would not take the layer: frame generation goes on without it for the run.
pub(crate) fn refuse(code: i32) {
    if !REFUSED.swap(true, Relaxed) {
        tracing::warn!(code, "frame generation: the interface's layer was refused, left out from here on");
    }
}

/// What a full-screen triangle's scissor leaves of its target's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rows {
    All,
    /// The scene's first row and the first one below it, a bar on either side.
    Between([u32; 2]),
    /// Anything else, and draws that do not agree.
    Unclear,
}

/// Bars are taken only in a pair of one height (within two rows), over the full width, of at most
/// three tenths of the picture each.
fn rows(scissors: &[RECT], [width, height]: [u32; 2]) -> Rows {
    let Some(r) = scissors.first().filter(|r| scissors.iter().all(|s| s == *r)) else {
        return Rows::Unclear;
    };
    let (width, height) = (i64::from(width), i64::from(height));
    let [left, top, right, bottom] = [r.left, r.top, r.right, r.bottom].map(i64::from);
    if left > 0 || right < width {
        return Rows::Unclear;
    }
    if top <= 0 && bottom >= height {
        return Rows::All;
    }
    let below = height - bottom;
    if top >= 1 && below >= 1 && top.abs_diff(below) <= 2 && top.max(below) * 10 <= height * 3 {
        Rows::Between([top as u32, bottom as u32])
    } else {
        Rows::Unclear
    }
}

#[derive(Clone, Copy, Debug)]
struct Draw {
    /// The presented texture's address, or [`COMPOSITE`].
    target: usize,
    size: [u32; 2],
    rows: Rows,
}

/// The title's composite where it draws into a texture that is not the presented one.
const COMPOSITE: usize = 0;
/// Draws kept at once: more are from targets given up (a resize).
const MOST: usize = 8;

fn remember(draws: &mut Vec<Draw>, draw: Draw) {
    if let Some(before) = draws.iter_mut().find(|d| (d.target, d.size) == (draw.target, draw.size)) {
        if before.rows != draw.rows {
            before.rows = Rows::Unclear;
        }
        return;
    }
    if draws.len() == MOST {
        draws.remove(0);
    }
    draws.push(draw);
}

/// The draws of the lists submitted since their target's last present.
static SUBMITTED: Mutex<Vec<Draw>> = Mutex::new(Vec::new());

/// The scene's last draws a list recorded, the frame's once it is submitted.
#[derive(Default)]
pub(crate) struct SceneDraws(OnceLock<Mutex<Vec<Draw>>>);

impl SceneDraws {
    fn note(&self, draw: Draw) {
        remember(&mut lock(self.0.get_or_init(Mutex::default)), draw);
    }

    pub(crate) fn clear(&self) {
        if let Some(draws) = self.0.get() {
            lock(draws).clear();
        }
    }

    pub(crate) fn submit(&self) {
        let Some(draws) = self.0.get() else { return };
        let mut draws = lock(draws);
        if !draws.is_empty() {
            let mut submitted = lock(&SUBMITTED);
            draws.drain(..).for_each(|draw| remember(&mut submitted, draw));
        }
    }
}

/// A triangle of the pipeline of `hashes` is about to draw into `target`, `shown` if that is a
/// texture the title presents.
pub(super) fn note<'a>(
    list: &HostList,
    target: &ID3D12Resource,
    shown: Option<usize>,
    hashes: impl Iterator<Item = &'a str> + Clone,
    scissors: &[RECT],
) {
    let target_key = match shown {
        // The interface's composite says nothing of the scene.
        Some(_) if names_all(hashes.clone(), &INTERFACE_COMPOSITE) => return,
        Some(at) => at,
        None if names_any(hashes, crate::tonemap::COMPOSITE_VARIANTS) => COMPOSITE,
        None => return,
    };
    // SAFETY: a live texture.
    let desc = unsafe { target.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    list.scene.note(Draw { target: target_key, size, rows: rows(scissors, size) });
}

/// The bars as the draw into the presented texture has them, else the composite's where that draw
/// covers all of it.
fn between(last: Option<Rows>, composite: Option<Rows>) -> Option<[u32; 2]> {
    match (last, composite) {
        (Some(Rows::Between(rows)), _) | (None | Some(Rows::All), Some(Rows::Between(rows))) => Some(rows),
        _ => None,
    }
}

fn take_from(draws: &mut Vec<Draw>, shown: usize, size: [u32; 2]) -> [Option<Rows>; 2] {
    let of = |draws: &[Draw], target| draws.iter().find(|d| d.target == target && d.size == size).map(|d| d.rows);
    let found = [of(draws, shown), of(draws, COMPOSITE)];
    draws.retain(|d| d.target != shown && d.target != COMPOSITE);
    found
}

/// The rows of the scene in the frame about to be presented from texture `shown` of `size`, where a
/// cutscene shows it between bars. Once a present: the frame's draws are taken with it.
pub(super) fn take_bars(shown: usize, size: [u32; 2]) -> Option<[u32; 2]> {
    let [last, composite] = take_from(&mut lock(&SUBMITTED), shown, size);
    let bars = between(last, composite);
    // Each change of kind, so a log says which draw has the bars (or that none does).
    static SAID: Mutex<([Option<std::mem::Discriminant<Rows>>; 2], u32)> = Mutex::new(([None; 2], 0));
    let kinds = [last, composite].map(|r| r.as_ref().map(std::mem::discriminant));
    let mut said = lock(&SAID);
    if said.0 != kinds && said.1 < 24 {
        *said = (kinds, said.1 + 1);
        tracing::info!(?last, ?composite, ?bars, ?size, "frame generation: the rows the scene's last draws cover");
    }
    bars
}

struct Ring {
    size: [u32; 2],
    textures: Vec<Arc<ID3D12Resource>>,
}

static RING: Mutex<Option<Ring>> = Mutex::new(None);
/// As many as the copies without the interface have under Streamline: the two are held alike.
const TEXTURES: usize = 5;
/// Of either, when those are all in use: a frame without one turns the recomposition off and on.
pub(super) const MOST_TEXTURES: usize = 8;

pub(super) fn vram_bytes() -> u64 {
    lock(&RING).as_ref().map_or(0, |r| bytes(r.size, r.textures.len()))
}

fn bytes([width, height]: [u32; 2], textures: usize) -> u64 {
    u64::from(width) * u64::from(height) * 4 * textures as u64
}

/// The first of `textures` from `id` on that nothing but they holds.
pub(super) fn free(textures: &[Arc<ID3D12Resource>], id: u64) -> Option<Arc<ID3D12Resource>> {
    let from = id as usize % textures.len().max(1);
    let (before, on) = textures.split_at(from);
    on.iter().chain(before).find(|t| Arc::strong_count(t) == 1).cloned()
}

fn made([width, height]: [u32; 2]) -> Option<Arc<ID3D12Resource>> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(width),
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    crate::dlssfg::texture(&desc, STATE).map(Arc::new)
}

/// A texture for the layer that nothing holds, from `id` on; made at the first ask of a size, where
/// the card has room (looked at again every few seconds).
fn texture(size: [u32; 2], id: u64) -> Option<Arc<ID3D12Resource>> {
    let mut slot = lock(&RING);
    if slot.as_ref().is_none_or(|r| r.size != size) {
        static AGAIN_AT: AtomicU64 = AtomicU64::new(0);
        let now = crate::frame::current();
        if now < AGAIN_AT.load(Relaxed) {
            return None;
        }
        AGAIN_AT.store(now + 240, Relaxed);
        let bytes = bytes(size, TEXTURES);
        if !crate::cardmem::may_grow(bytes) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| tracing::info!(bytes, "frame generation: no room on the card for the interface's layer yet"));
            return None;
        }
        let textures = (0..TEXTURES).map(|_| made(size)).collect::<Option<Vec<_>>>()?;
        AGAIN_AT.store(0, Relaxed);
        *slot = Some(Ring { size, textures });
    }
    let textures = &mut slot.as_mut()?.textures;
    free(textures, id).or_else(|| {
        let more = (textures.len() < MOST_TEXTURES).then(|| made(size)).flatten()?;
        textures.push(more.clone());
        Some(more)
    })
}

/// Draws the layer into `into` (in [`STATE`], as it is left): the bars of `picture` (a copy's
/// destination, as it is left; of `size`), then the interface's `planes`, readable by pixel shaders,
/// over them.
fn draw<'a>(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    into: &ID3D12Resource,
    size: [u32; 2],
    picture: &ID3D12Resource,
    bars: Option<[u32; 2]>,
    planes: impl Iterator<Item = (&'a ID3D12Resource, DXGI_FORMAT)>,
) -> bool {
    const FILLED: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_DEST;
    const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
    let mut drawn = true;
    // SAFETY: an open list; live textures of ours in the states they rest in, put back into them.
    unsafe {
        list.ResourceBarrier(&[transition(into, STATE, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        list.ClearRenderTargetView(host.rtv(0, Some(into), None), &[0.0; 4], None);
        if let Some(bars) = bars {
            list.ResourceBarrier(&[transition(picture, FILLED, READ)]);
            drawn &= crate::planes::record_bars(host, list, into, size, FORMAT, picture, picture.GetDesc().Format, bars);
            list.ResourceBarrier(&[transition(picture, READ, FILLED)]);
        }
        for (plane, viewed) in planes {
            drawn &= crate::planes::record(host, list, into, size, FORMAT, plane, viewed, true);
        }
        list.ResourceBarrier(&[transition(into, D3D12_RESOURCE_STATE_RENDER_TARGET, STATE)]);
    }
    drawn
}

/// Records the layer for the frame whose picture without the interface is the copy `picture` that
/// `list` recorded as `id`; none where it is not asked for or there is no texture for it. The caller
/// keeps it until the list has run ([`super::sent`]).
pub(super) fn record<'a>(
    host: &crate::host::Host,
    list: &HostList,
    id: u64,
    picture: &ID3D12Resource,
    size: [u32; 2],
    bars: Option<[u32; 2]>,
    planes: impl Iterator<Item = (&'a ID3D12Resource, DXGI_FORMAT)>,
) -> Option<Arc<ID3D12Resource>> {
    if !asked() || crate::hdr::hdr_active() {
        return None;
    }
    let into = texture(size, id)?;
    let drawn = draw(host, &list.list, &into, size, picture, bars, planes);
    static FIRST: [std::sync::Once; 2] = [const { std::sync::Once::new() }; 2];
    if drawn {
        FIRST[usize::from(bars.is_some())].call_once(|| {
            tracing::info!(?size, ?bars, "frame generation: the interface is given as a layer of its own (first time, and first with bars)");
        });
    }
    drawn.then_some(into)
}

/// Frames in a row that have the layer before frame generation is asked again to lay it over the
/// generated ones: each change of that is a `slDLSSGSetOptions`.
const RUN: u32 = 8;

/// Whether frame generation, `on` or not and asked to lay the layer over its frames or not
/// (`applied`), is to do so for a frame that has a `layer` or has none.
pub(crate) fn recomposed(on: bool, applied: bool, run: &mut u32, layer: bool) -> bool {
    *run = if layer { run.saturating_add(1) } else { 0 };
    layer && (!on || applied || *run >= RUN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [2560, 1440];
    const SCENE: RECT = RECT { left: 0, top: 180, right: 2560, bottom: 1260 };

    #[test]
    fn only_a_pair_of_bars_over_the_full_width_is_taken() {
        let whole = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        for (rect, want) in [
            (SCENE, Rows::Between([180, 1260])),
            (RECT { top: 178, ..SCENE }, Rows::Between([178, 1260])),
            (RECT { top: 177, ..SCENE }, Rows::Unclear),
            (whole, Rows::All),
            (RECT { right: 16384, bottom: 16384, ..whole }, Rows::All),
            (RECT { left: 1, ..SCENE }, Rows::Unclear),
            (RECT { right: 2559, ..SCENE }, Rows::Unclear),
            (RECT { top: 1, ..whole }, Rows::Unclear),
            (RECT { top: 440, bottom: 1000, ..whole }, Rows::Unclear),
            (RECT { top: 700, bottom: 700, ..whole }, Rows::Unclear),
        ] {
            assert_eq!(rows(&[rect], SIZE), want, "{rect:?}");
        }
        assert_eq!(rows(&[], SIZE), Rows::Unclear);
        assert_eq!(rows(&[SCENE, SCENE], SIZE), Rows::Between([180, 1260]));
        assert_eq!(rows(&[SCENE, whole], SIZE), Rows::Unclear);
    }

    #[test]
    fn the_bars_are_the_last_draws_or_the_composites_behind_one_that_covers_all() {
        let (bars, other) = (Rows::Between([180, 1260]), Rows::Between([90, 1350]));
        assert_eq!(between(Some(bars), None), Some([180, 1260]));
        assert_eq!(between(Some(bars), Some(Rows::All)), Some([180, 1260]));
        assert_eq!(between(Some(bars), Some(other)), Some([180, 1260]));
        assert_eq!(between(Some(Rows::All), Some(bars)), Some([180, 1260]));
        assert_eq!(between(None, Some(bars)), Some([180, 1260]));
        assert_eq!(between(Some(Rows::Unclear), Some(bars)), None);
        assert_eq!(between(Some(Rows::All), Some(Rows::Unclear)), None);
        assert_eq!(between(Some(Rows::All), Some(Rows::All)), None);
        assert_eq!(between(None, None), None);
    }

    #[test]
    fn a_frames_draws_are_taken_once_and_ones_that_disagree_count_as_unclear() {
        let draw = |target, rows| Draw { target, size: SIZE, rows };
        let bars = Rows::Between([180, 1260]);
        let mut draws = Vec::new();
        for d in [draw(7, Rows::All), draw(COMPOSITE, bars), draw(9, bars), draw(9, Rows::All), draw(7, Rows::All)] {
            remember(&mut draws, d);
        }
        // A composite for a target of another size is not this picture's.
        remember(&mut draws, Draw { size: [512, 512], ..draw(COMPOSITE, Rows::All) });
        assert_eq!(take_from(&mut draws, 7, SIZE), [Some(Rows::All), Some(bars)]);
        assert_eq!(take_from(&mut draws, 7, SIZE), [None, None]);
        assert_eq!(take_from(&mut draws, 9, SIZE), [Some(Rows::Unclear), None]);
        assert!(draws.is_empty());
        (1..=MOST + 3).for_each(|target| remember(&mut draws, draw(target, bars)));
        assert_eq!(draws.len(), MOST);
        assert!(draws.iter().all(|d| d.target > 3));
        // What a list recorded counts only once it is submitted.
        let list = SceneDraws::default();
        list.clear();
        list.note(draw(1, bars));
        list.clear();
        assert!(lock(list.0.get().unwrap()).is_empty());
    }

    #[test]
    fn a_layer_that_comes_and_goes_is_laid_over_again_only_after_a_run() {
        let mut run = 0;
        // With frame generation off, the first frame that turns it on already has it.
        assert!(recomposed(false, false, &mut run, true));
        run = 0;
        for _ in 1..RUN {
            assert!(!recomposed(true, false, &mut run, true));
        }
        assert!(recomposed(true, false, &mut run, true));
        assert!(recomposed(true, true, &mut run, true));
        assert!(!recomposed(true, true, &mut run, false));
        assert!(!recomposed(true, false, &mut run, true));
        assert!(!recomposed(false, false, &mut run, false));
    }

    #[test]
    fn a_texture_that_something_still_holds_is_passed_over() {
        if crate::host::host().is_none() {
            eprintln!("skip: no D3D12 device");
            return;
        }
        let textures: Vec<_> = (0..3).map(|_| made([64, 36]).expect("a texture")).collect();
        let at = |t: Option<Arc<ID3D12Resource>>| t.and_then(|t| textures.iter().position(|o| Arc::ptr_eq(o, &t)));
        assert_eq!([3, 4, 5].map(|id| at(free(&textures, id))), [Some(0), Some(1), Some(2)]);
        let held = [textures[1].clone(), textures[2].clone()];
        assert_eq!(at(free(&textures, 4)), Some(0));
        let last = textures[0].clone();
        assert_eq!(at(free(&textures, 4)), None);
        drop((held, last));
        assert_eq!(at(free(&textures, 4)), Some(1));
        assert!(free(&[], 4).is_none());
    }

    #[test]
    fn the_layer_is_on_unless_it_is_turned_off() {
        for on in [None, Some(""), Some("1"), Some("auto")] {
            assert!(asked_by(on), "{on:?}");
        }
        for off in ["0", " OFF ", "false", "no"] {
            assert!(!asked_by(Some(off)), "{off}");
        }
    }

    /// The rule Streamline holds the two to: `ui.rgb + (1 - ui.a) * picture` is the frame shown.
    #[test]
    fn the_layer_over_the_picture_is_the_frame_with_and_without_bars() {
        const W: usize = 96;
        const H: usize = 54;
        let Some(host) = crate::host::host() else {
            eprintln!("skip: no D3D12 device");
            return;
        };
        let size = [W as u32, H as u32];
        // A picture with an alpha of nothing, and an interface of clear, half clear and solid parts,
        // its colours weighted by their alpha.
        let picture = |x: usize, y: usize| [(x * 2) as u8, (y * 4) as u8, 90, 0];
        let interface = |x: usize, y: usize| match (x / 8 + y / 6) % 3 {
            0 => [0, 0, 0, 0],
            1 => [100, 20, (y * 2) as u8, 128],
            _ => [250, 240, 10, 255],
        };
        let texture = |state, flags| {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: W as u64,
                Height: H as u32,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: flags,
                ..Default::default()
            };
            crate::dlssfg::texture(&desc, state).expect("a texture")
        };
        const DEST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_DEST;
        const SOURCE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_SOURCE;
        const TARGET: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
        for bars in [None, Some([7, 47])] {
            let scene = texture(DEST, D3D12_RESOURCE_FLAG_NONE);
            let plane = texture(DEST, D3D12_RESOURCE_FLAG_NONE);
            let shown = texture(DEST, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            let layer = texture(STATE, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            let list = host.new_list().expect("a list");
            list.mark_work();
            let fill = |into: &ID3D12Resource, texel: &dyn Fn(usize, usize) -> [u8; 4]| {
                let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
                let mut total = 0u64;
                // SAFETY: a live texture, an upload buffer of the size asked for, an open list.
                unsafe {
                    host.device.GetCopyableFootprints(&into.GetDesc(), 0, 1, 0, Some(&mut footprint), None, None, Some(&mut total));
                    let (upload, at) = list.upload(host, total).expect("an upload buffer");
                    for (y, x) in (0..H).flat_map(|y| (0..W).map(move |x| (y, x))) {
                        let offset = footprint.Offset as usize + y * footprint.Footprint.RowPitch as usize + x * 4;
                        at.add(offset).cast::<[u8; 4]>().write_unaligned(texel(x, y));
                    }
                    let to = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::transmute_copy(into),
                        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                    };
                    let from = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: std::mem::transmute_copy(&upload),
                        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
                    };
                    list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                }
            };
            fill(&scene, &picture);
            fill(&shown, &picture);
            fill(&plane, &interface);
            let snaps = {
                let cmd = &list.list;
                // SAFETY: an open list, live textures in the states given.
                unsafe {
                    cmd.ResourceBarrier(&[
                        transition(&plane, DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
                        transition(&shown, DEST, TARGET),
                    ]);
                    assert!(crate::planes::record(host, cmd, &shown, size, FORMAT, &plane, FORMAT, true));
                    assert!(draw(host, cmd, &layer, size, &scene, bars, std::iter::once((&plane, FORMAT))));
                    cmd.ResourceBarrier(&[transition(&shown, TARGET, SOURCE)]);
                    [&shown, &layer].map(|t| crate::capture::read_back(&host.device, cmd, t).expect("a read back"))
                }
            };
            list.close();
            host.execute(&[&list]);
            // SAFETY: a live device; the buffers were filled by the list that has run.
            unsafe { host.device.GetDeviceRemovedReason() }.expect("device removed");
            let [shown, layer] = snaps.map(|(buffer, footprint)| {
                let mut at = std::ptr::null_mut();
                unsafe { buffer.Map(0, None, Some(&mut at)) }.expect("mapped");
                let texel = |x: usize, y: usize| unsafe {
                    let offset = footprint.Offset as usize + y * footprint.Footprint.RowPitch as usize + x * 4;
                    at.cast::<u8>().add(offset).cast::<[u8; 4]>().read_unaligned()
                };
                (0..H).map(|y| (0..W).map(|x| texel(x, y)).collect::<Vec<_>>()).collect::<Vec<_>>()
            });
            for (y, x) in (0..H).flat_map(|y| (0..W).map(move |x| (y, x))) {
                let (ui, under) = (layer[y][x], picture(x, y));
                let in_bar = bars.is_some_and(|[top, end]| !(top as usize..end as usize).contains(&y));
                if in_bar {
                    assert_eq!(ui[3], 255, "a bar is solid at {x},{y}");
                } else {
                    assert_eq!(ui, interface(x, y), "the interface as it is at {x},{y}");
                }
                for c in 0..3 {
                    let laid = f32::from(ui[c]) + (1.0 - f32::from(ui[3]) / 255.0) * f32::from(under[c]);
                    assert!((laid - f32::from(shown[y][x][c])).abs() <= 1.0, "{bars:?} at {x},{y}: {ui:?} over {under:?}, shown {:?}", shown[y][x]);
                }
            }
        }
    }
}
