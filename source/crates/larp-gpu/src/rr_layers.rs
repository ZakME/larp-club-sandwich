//! Water and glass for Ray Reconstruction's guides, after Foxhound's beer
//! 0.13.0 (`beer-gpu`'s `rr::guides::water` and `rr::guides::glass`), by way
//! of Fidelity's `rr/layers.rs` (GPL-3.0-or-later).
//!
//! The title draws its water and its glass after the G-buffer pass, so where
//! either stands in front of the G-buffer's surface the guides were of what
//! is behind it: a lake's bed (rough, with no hit distance of its own), the
//! room behind a window. Ray Reconstruction then smears the water's and the
//! pane's reflections away. Two of the title's programs read the layers
//! themselves, and the guide pass (`crate::rrdecode`) is to take, where
//! a layer is in front of the G-buffer's surface, the layer's normal,
//! roughness and reflectance (F0 0.02 for water, 0.04 for glass, as beer
//! has them), its depth (the reflector the specular motion starts from),
//! and its own rays' distance. Behind a reflecting pane the room's diffuse
//! albedo is darkened, as beer does, so that its edges are less likely to
//! be rebuilt over the reflection.
//!
//! - The water ray pre-pass ([`WATER_PRE_PASSES`], with its screen-space
//!   form) reads the water surface, an RGBA8 target at its table 1's dword
//!   72: an octahedral normal in 12:12 bits of red, green and blue, and the
//!   roughness, `(alpha & 63) / 63` plus a bias of the frame (the frame
//!   constants, table 0's dword 1032, at byte 0x264). It reads the water's
//!   depth at dword 24 and writes its rays' distances at dword 120 (`.x`,
//!   below 0 for a ray that left the scene). The normal's x is in the lower
//!   12 bits, as the G-buffer's (`convert.hlsl`'s `oct24`): the program's
//!   own decoding (0x338 to 0x42c) builds its tangent frame with them as x.
//!   Beer reads them as y. The water resolve ([`WATER_RESOLVE`]) reads each
//!   ray's word at its table 1's dword 40 (all ones: none; bit 29: not
//!   traced this frame).
//! - The alpha resolve ([`GLASS_RESOLVE`]) reads the glass layer at table
//!   0's dword 936, two words a pixel: an octahedral normal in 12:12 bits of
//!   the first one's three low bytes (x lower), the roughness in its top
//!   byte's low five bits as `n / 31`, and the glass's depth as the second
//!   word. It reads the glass rays' distances at its table 1's dword 16 and
//!   their words at dword 40 (a ray of this frame has bit 31 set and bit 29
//!   clear).
//!
//! Each program's views are noted where it is executed ([`noted`]): which
//! title textures and their host copies, in which render frame. The guide
//! pass reads them where the upscaler is dispatched ([`found`]), as it reads
//! the G-buffer (`crate::gbuffer`): the host copies in place, named on the
//! dispatch's list as read, and held by it until it has run. A note of this
//! render frame (`crate::frame::current`) or the one before, of the same
//! generation (bumped by each [`forget`]), is taken
//! ([`FRESH`]): threads record the programs and the dispatch in either
//! order, a frame's textures are the same objects from frame to frame, and
//! the queue runs the lists in the title's order. A texture the title has
//! released or replaced since is not taken, nor one of another format or
//! size than the guide pass reads.
//!
//! The water's roughness bias is one word of the frame constants, which the
//! card alone may hold (`crate::regions`: title memory is stale there, and
//! the CPU's read of it is refused). The pre-pass's list copies the word
//! where the card reads it, beside a ticket ([`pair_bias`], Fidelity
//! 1.7.2), and the guide pass takes it if the ticket is the one it expects.
//! The CPU's read is what it falls back to.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::descriptor::View;
use crate::host::HostList;
use crate::resource::HostTexture;

/// The water ray pre-pass and its screen-space form.
pub(crate) const WATER_PRE_PASSES: [&str; 2] = ["049459e0c78e0d50", "11276d0c8bbe180a"];
/// `CS_TemporalResolveWater`.
pub(crate) const WATER_RESOLVE: &str = "441c0b3940ddfa2d";
/// `CS_TemporalResolveAlpha`.
pub(crate) const GLASS_RESOLVE: &str = "1069ceb574bc92ca";

/// The views, by table root parameter and dword: the water pre-passes'.
pub(crate) const WATER_SURFACE: (usize, u64) = (1, 72);
pub(crate) const WATER_DEPTH: (usize, u64) = (1, 24);
pub(crate) const WATER_DISTANCE: (usize, u64) = (1, 120);
pub(crate) const FRAME_CONSTANTS: (usize, u64) = (0, 1032);
/// The byte of the frame constants the water's roughness bias is at.
pub(crate) const BIAS_AT: u64 = 0x264;
/// Both resolves': their rays' words.
pub(crate) const RAYS: (usize, u64) = (1, 40);
/// The alpha resolve's.
pub(crate) const GLASS_LAYER: (usize, u64) = (0, 936);
pub(crate) const GLASS_DISTANCE: (usize, u64) = (1, 16);

/// The render frames a note is taken for: its own and the one after.
const FRESH: u64 = 2;

/// A title texture a program read or wrote, and its host copy then.
#[derive(Clone)]
struct Tex {
    address: usize,
    copy: Arc<HostTexture>,
}

/// The water pre-pass's views.
#[derive(Clone)]
struct WaterNote {
    surface: Tex,
    depth: Tex,
    distance: Tex,
    /// The frame's roughness bias, as title memory held it.
    bias: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BiasRead {
    /// The fed heap or upload memory: whole before the list runs.
    Stable,
    /// A copy in the card's memory that earlier work of the card may have
    /// written.
    Live,
}

/// Where the card reads the bias's word, on the pre-pass's own list only: the
/// copy of it made there keeps the guide pass clear of what is written there
/// later.
pub(crate) struct BiasSource {
    pub buffer: ID3D12Resource,
    pub offset: u64,
    pub read: BiasRead,
}

/// The slots of [`Markers`]: more than the frames in flight.
const MOST: usize = 8;

/// The biases copied on the card: two words a slot, the copy's ticket and
/// the bias. Zero at first, which no ticket is.
pub(crate) struct Markers {
    pub buffer: ID3D12Resource,
    address: u64,
}
// SAFETY: a D3D12 resource, free-threaded.
unsafe impl Send for Markers {}
// SAFETY: as above.
unsafe impl Sync for Markers {}

/// The markers, made once.
pub(crate) fn markers() -> Option<&'static Markers> {
    static MADE: OnceLock<Option<Markers>> = OnceLock::new();
    MADE.get_or_init(|| {
        let host = crate::host::host()?;
        let bytes = (MOST as u64 * 8).max(256);
        let buffer = crate::rr_objects::buffer(&host.device, bytes, "the water's roughness biases")
            .inspect_err(|e| tracing::warn!("Ray Reconstruction: the water's roughness bias is read by the CPU only: {e}"))
            .ok()?;
        // SAFETY: a plain query of a live buffer.
        let address = unsafe { buffer.GetGPUVirtualAddress() };
        Some(Markers { buffer, address })
    })
    .as_ref()
}

/// Tickets: one for each copy expected, never 0.
fn ticket() -> u32 {
    static TICKETS: AtomicU32 = AtomicU32::new(1);
    loop {
        let t = TICKETS.fetch_add(1, Relaxed);
        if t != 0 {
            return t;
        }
    }
}

/// What a copy or a guide pass is of: the render frame, the generation and
/// the water's host copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BiasKey {
    frame: u64,
    generation: u64,
    textures: [usize; 3],
}

impl BiasKey {
    fn new((frame, generation): (u64, u64), water: &WaterNote) -> Self {
        let textures = [&water.surface, &water.depth, &water.distance].map(|t| Arc::as_ptr(&t.copy) as usize);
        Self { frame, generation, textures }
    }
}

/// A slot of [`Markers`] and the ticket it is to hold. A list that names the
/// slot holds it until it has run, also where its partner never comes.
#[derive(Clone)]
struct BiasSlot {
    index: Arc<u32>,
    ticket: u32,
}

/// The pre-passes' copies and the guide passes that expect them, by key:
/// threads record the two in either order.
struct BiasBook {
    slots: Vec<Arc<u32>>,
    pending: Vec<(BiasKey, bool, BiasSlot)>,
}

impl BiasBook {
    const fn new() -> Self {
        Self { slots: Vec::new(), pending: Vec::new() }
    }

    /// A pre-pass whose bias the card cannot be asked for: an earlier copy of
    /// the same key is not taken for it. A guide pass recorded first still
    /// waits.
    fn missing(&mut self, key: BiasKey) {
        self.pending.retain(|(k, writing, _)| !(*writing && *k == key));
    }

    /// The slot for one side of `key` (`writing`: the pre-pass's copy): the
    /// one its partner reserved, else a new one, or none where every slot is
    /// still held.
    fn pair(&mut self, key: BiasKey, writing: bool) -> Option<BiasSlot> {
        self.pending.retain(|(k, _, _)| (k.frame, k.generation) == (key.frame, key.generation));
        if let Some(i) = self.pending.iter().position(|(k, _, _)| *k == key) {
            let (_, producer, slot) = self.pending.swap_remove(i);
            if producer != writing {
                return Some(slot);
            }
            // Repeated producers record into different slots. A duplicate
            // consumer must never displace an outstanding reservation.
            if !writing {
                self.pending.push((key, false, slot));
                return None;
            }
        }
        let index = if let Some(slot) = self.slots.iter().find(|s| Arc::strong_count(s) == 1) {
            slot.clone()
        } else {
            if self.slots.len() == MOST {
                return None;
            }
            let slot = Arc::new(self.slots.len() as u32);
            self.slots.push(slot.clone());
            slot
        };
        let slot = BiasSlot { index, ticket: ticket() };
        self.pending.push((key, writing, slot.clone()));
        Some(slot)
    }
}

static BIASES: Mutex<BiasBook> = Mutex::new(BiasBook::new());

/// One side of the bias's copy for `key` on `list`: with `source`, the
/// pre-pass's, recorded here; without, the guide pass's, which reads the slot.
/// The slot and the ticket it holds once the copy is made.
fn pair_bias(list: &HostList, key: BiasKey, source: Option<BiasSource>) -> Option<(u32, u32)> {
    use crate::barriers::{Wait, wait};
    use crate::host::transition;
    let markers = markers()?;
    let slot = {
        let mut book = lock(&BIASES);
        if key.frame == 0 || key.frame != crate::frame::current() || key.generation != GENERATION.load(Relaxed) {
            return None;
        }
        book.pair(key, source.is_some())?
    };
    let (index, ticket) = (*slot.index, slot.ticket);
    list.hold(Box::new(slot));
    if let Some(src) = source {
        let offset = u64::from(index) * 8;
        let publish = D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: markers.address + offset, Value: ticket };
        let mode = D3D12_WRITEBUFFERIMMEDIATE_MODE_MARKER_OUT;
        let (rest, dst) = (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
        list.keep(&src.buffer);
        list.mark_work();
        if src.read == BiasRead::Live {
            wait(list, Wait::CopyBefore);
        }
        // SAFETY: an open list; four bytes inside each buffer, both live. The
        // ticket is written after the copy, and no binding is changed.
        unsafe {
            list.list.ResourceBarrier(&[transition(&markers.buffer, rest, dst)]);
            list.list.CopyBufferRegion(&markers.buffer, offset + 4, &src.buffer, src.offset, 4);
            list.list7.WriteBufferImmediate(1, &publish, Some(&mode));
            list.list.ResourceBarrier(&[transition(&markers.buffer, dst, rest)]);
        }
        if src.read == BiasRead::Live {
            wait(list, Wait::CopyAfter);
        }
    }
    Some((index, ticket))
}

/// The alpha resolve's views.
#[derive(Clone)]
struct GlassNote {
    layer: Tex,
    distance: Tex,
    rays: Option<Tex>,
}

/// A note and the render frame and generation it was made in.
#[derive(Clone)]
struct Noted<T> {
    frame: u64,
    generation: u64,
    of: T,
}

static WATER: Mutex<Option<Noted<WaterNote>>> = Mutex::new(None);
static WATER_RAYS: Mutex<Option<Noted<Tex>>> = Mutex::new(None);
static GLASS: Mutex<Option<Noted<GlassNote>>> = Mutex::new(None);
/// Bumped by each [`forget`]: a note made before it is never taken.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Whether the compute program `hash` is one whose views are noted here.
pub(crate) fn notes(hash: &str) -> bool {
    WATER_PRE_PASSES.contains(&hash) || hash == WATER_RESOLVE || hash == GLASS_RESOLVE
}

/// The size of the title texture `view` names, where it has a host copy.
pub(crate) fn texture_size(view: &View) -> Option<[u32; 2]> {
    // SAFETY: a plain query of a live texture.
    texture_of(view).map(|texture| size(&unsafe { texture.GetDesc() }))
}

/// The host texture a view shows, where one is made.
pub(crate) fn texture_of(view: &View) -> Option<ID3D12Resource> {
    let (View::Shader(address, _) | View::Unordered(address, _, _)) = view else { return None };
    let copy = host_copy_alive(*address)?;
    Some(copy.texture.clone())
}

/// After an execution of `hash` on `list`, one of [`notes`]': its views, as
/// `view` gives what a table root parameter's dword names; `source`: where
/// the card reads the water's roughness bias, for a pre-pass.
pub(crate) fn noted(
    list: &HostList,
    hash: &str,
    source: Option<BiasSource>,
    view: impl Fn((usize, u64)) -> Option<View>,
) {
    // The title texture a view names and its host copy, which the program's
    // use of it made.
    let tex = |at| {
        let address = match view(at) {
            Some(View::Shader(resource, _) | View::Unordered(resource, _, _)) => resource,
            _ => return None,
        };
        let copy = crate::resource::host_copy_made(address as crate::object::This)?;
        Some(Tex { address, copy })
    };
    if WATER_PRE_PASSES.contains(&hash) {
        let (Some(surface), Some(depth), Some(distance)) = (tex(WATER_SURFACE), tex(WATER_DEPTH), tex(WATER_DISTANCE))
        else {
            unnoted(hash, &view, &[WATER_SURFACE, WATER_DEPTH, WATER_DISTANCE]);
            return;
        };
        let water = WaterNote { surface, depth, distance, bias: bias(&view) };
        let bias = water.bias;
        let note = now(water);
        let key = BiasKey::new((note.frame, note.generation), &note.of);
        let read = source.as_ref().map(|s| s.read);
        let on_card = match source {
            Some(s) => pair_bias(list, key, Some(s)).is_some(),
            None => {
                lock(&BIASES).missing(key);
                false
            }
        };
        if lock(&WATER).replace(note).is_none() {
            tracing::info!(
                hash,
                ?bias,
                on_card,
                ?read,
                "Ray Reconstruction: the water's layer noted at its ray pre-pass"
            );
        }
    } else if hash == WATER_RESOLVE {
        if let Some(rays) = tex(RAYS) {
            *lock(&WATER_RAYS) = Some(now(rays));
        }
    } else if hash == GLASS_RESOLVE {
        let (Some(layer), Some(distance)) = (tex(GLASS_LAYER), tex(GLASS_DISTANCE)) else {
            unnoted(hash, &view, &[GLASS_LAYER, GLASS_DISTANCE]);
            return;
        };
        if lock(&GLASS).replace(now(GlassNote { layer, distance, rays: tex(RAYS) })).is_none() {
            tracing::info!(hash, "Ray Reconstruction: the glass layer noted at the alpha resolve");
        }
    }
}

/// Says once for each of the four programs what its views at `at` were,
/// where one of them was not a title texture with a host copy.
fn unnoted(hash: &str, view: &impl Fn((usize, u64)) -> Option<View>, at: &[(usize, u64)]) {
    static SAID: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];
    let Some(i) = WATER_PRE_PASSES.into_iter().chain([WATER_RESOLVE, GLASS_RESOLVE]).position(|h| h == hash) else {
        return;
    };
    if SAID[i].swap(true, Relaxed) {
        return;
    }
    let kinds: Vec<&str> = at
        .iter()
        .map(|&at| match view(at) {
            Some(View::Shader(..)) => "shader",
            Some(View::Unordered(..)) => "unordered",
            Some(View::Placed(..)) => "placed",
            Some(_) => "other",
            None => "none",
        })
        .collect();
    tracing::info!(hash, ?at, ?kinds, "Ray Reconstruction: a layer's views not noted: not title textures with host copies (said once)");
}

/// `of`, noted in this render frame and generation.
fn now<T>(of: T) -> Noted<T> {
    Noted { frame: crate::frame::current(), generation: GENERATION.load(Relaxed), of }
}

/// The frame constants' title bytes (address, size), if they hold the bias.
pub(crate) fn frame_constants(view: &impl Fn((usize, u64)) -> Option<View>) -> Option<(u64, u64)> {
    let (address, size) = match view(FRAME_CONSTANTS)? {
        View::Constant(address, size) => (address, u64::from(size)),
        other => crate::descriptor::host::buffer_range(&other)?,
    };
    address.checked_add(size)?;
    (address != 0 && size >= BIAS_AT + 4).then_some((address, size))
}

/// The water's roughness bias of the frame, from the frame constants' bytes
/// in title memory; none where the card holds them (`crate::regions`: the
/// title's memory is stale there).
fn bias(view: &impl Fn((usize, u64)) -> Option<View>) -> Option<f32> {
    let (address, _) = frame_constants(view)?;
    let at = usize::try_from(address + BIAS_AT).ok()?;
    if crate::regions::touches_taken(at, 4) {
        return None;
    }
    let mut bytes = [0u8; 4];
    crate::host::read_into(at as *const u8, &mut bytes).then(|| f32::from_le_bytes(bytes))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The title's frame reset, or the upscaler context made or destroyed (where
/// `crate::rrhit::invalidate` is called): no note is taken again.
pub(crate) fn forget() {
    GENERATION.fetch_add(1, Relaxed);
    lock(&BIASES).pending.clear();
    *lock(&WATER) = None;
    *lock(&WATER_RAYS) = None;
    *lock(&GLASS) = None;
}

/// The water's textures for a dispatch, made readable on its list.
pub(crate) struct Water {
    pub surface: ID3D12Resource,
    pub depth: ID3D12Resource,
    /// The format the depth is read in.
    pub depth_format: DXGI_FORMAT,
    pub distance: ID3D12Resource,
    /// The rays' words, of the distances' size.
    pub rays: Option<ID3D12Resource>,
    /// The frame's roughness bias as the CPU read it: 0 where it was not
    /// read or is not a number from -1 to 1.
    pub bias: f32,
    /// The bias copied on the card: its slot of [`markers`] and the ticket
    /// there once it is.
    pub capture: Option<(u32, u32)>,
}

/// The glass's textures for a dispatch, made readable on its list.
pub(crate) struct Glass {
    pub layer: ID3D12Resource,
    pub distance: ID3D12Resource,
    /// The rays' words, of the distances' size.
    pub rays: Option<ID3D12Resource>,
}

/// What a dispatch has of the two layers.
pub(crate) struct Found {
    pub water: Option<Water>,
    pub glass: Option<Glass>,
}

/// Whether a note of render frame `noted` (and generation) is taken at
/// frame `now`.
fn fresh(noted: (u64, u64), now: (u64, u64)) -> bool {
    noted.1 == now.1 && noted.0 <= now.0 && now.0 - noted.0 < FRESH
}

/// The layers' textures for a dispatch of the render size `render` on
/// `list`, recorded in render frame `frame` (`crate::frame::current()`):
/// named on the list as read, their host copies held by it.
pub(crate) fn found(list: &HostList, frame: u64, render: [u32; 2]) -> Found {
    let now = (frame, GENERATION.load(Relaxed));
    // The textures carry over from the frame before, its bias does not.
    let water = noted_at(&WATER, now).map(|mut n| {
        if n.frame != frame {
            n.of.bias = None;
        }
        n.of
    });
    let rays = taken(&WATER_RAYS, now);
    let glass = taken(&GLASS, now);
    let mut held = Vec::new();
    let water = water.and_then(|n| said(water_found(list, now, &n, rays.as_ref(), render, &mut held), "water"));
    let glass = glass.and_then(|n| said(glass_found(list, &n, render, &mut held), "glass"));
    if !held.is_empty() {
        list.hold(Box::new(held));
    }
    Found { water, glass }
}

/// The note `m` holds if it is taken at `now` ([`fresh`]). One older than
/// that is dropped, and the host copies it holds with it.
fn taken<T: Clone>(m: &Mutex<Option<Noted<T>>>, now: (u64, u64)) -> Option<T> {
    noted_at(m, now).map(|n| n.of)
}

/// As [`taken`], with the frame it was noted in.
fn noted_at<T: Clone>(m: &Mutex<Option<Noted<T>>>, now: (u64, u64)) -> Option<Noted<T>> {
    let mut note = lock(m);
    let n = note.as_ref()?;
    let (taken, older) = (fresh((n.frame, n.generation), now), (n.generation, n.frame) < (now.1, now.0));
    if taken {
        return Some(n.clone());
    }
    if older {
        *note = None;
    }
    None
}

/// `found`, or why not, said once for each `what`.
fn said<T>(found: Result<T, String>, what: &str) -> Option<T> {
    static WATER_SAID: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    static GLASS_SAID: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let said = if what == "water" { &WATER_SAID } else { &GLASS_SAID };
    match found {
        Ok(found) => {
            if !said[0].swap(true, Relaxed) {
                tracing::info!("Ray Reconstruction: the {what} guides are given where the {what} is in front");
            }
            Some(found)
        }
        Err(why) => {
            if !said[1].swap(true, Relaxed) {
                tracing::info!("Ray Reconstruction: the {what} guides are not given: {why} (said once)");
            }
            None
        }
    }
}

/// The host copy of `tex` if the title's texture is still alive and the
/// same, named on `list` as read by a shader outside the pixel stage, as an
/// upscaler's inputs are, and held into `held`.
fn take(
    list: &HostList,
    tex: &Tex,
    what: &str,
    held: &mut Vec<Arc<HostTexture>>,
) -> Result<(ID3D12Resource, D3D12_RESOURCE_DESC), String> {
    const NON_PIXEL_SHADER_RESOURCE: u32 = 0x40;
    match host_copy_alive(tex.address) {
        Some(copy) if Arc::ptr_eq(&copy, &tex.copy) => {}
        _ => return Err(format!("the {what} was released or replaced")),
    }
    list.uses(tex.address as crate::object::This, &tex.copy, NON_PIXEL_SHADER_RESOURCE);
    held.push(tex.copy.clone());
    // SAFETY: a plain query of a live texture.
    let desc = unsafe { tex.copy.texture.GetDesc() };
    Ok((tex.copy.texture.clone(), desc))
}

/// A format the guide pass reads the water's depth in (its first plane), if
/// it knows the texture's (Fidelity's `rr::convert::depth_format`).
pub(crate) fn depth_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => Some(DXGI_FORMAT_R32_FLOAT),
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32G8X24_TYPELESS => Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS),
        DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_R24G8_TYPELESS => Some(DXGI_FORMAT_R24_UNORM_X8_TYPELESS),
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM => Some(DXGI_FORMAT_R16_UNORM),
        _ => None,
    }
}

/// The host copy of the title texture at `address` if the texture is still
/// alive (in the texture table) and its copy is made, without making it
/// (Fidelity's `crate::resource::host_copy_alive`). The table is held over
/// the lookup, so the texture is not freed under it; `host_copy_made` takes
/// no table lock where it makes nothing.
fn host_copy_alive(address: usize) -> Option<Arc<HostTexture>> {
    let table = crate::resource::lock_texture_table();
    if !table.contains(&address) {
        return None;
    }
    let copy = crate::resource::host_copy_made(address as crate::object::This);
    drop(table);
    copy
}

fn size(desc: &D3D12_RESOURCE_DESC) -> [u32; 2] {
    [desc.Width as u32, desc.Height]
}

/// Whether a texture of `size` holds the layer's rays for the render size
/// `render`: at most one a pixel.
fn rays_fit(size: [u32; 2], render: [u32; 2]) -> bool {
    size.iter().all(|&n| n > 0) && size[0] <= render[0] && size[1] <= render[1]
}

/// The format a distance texture is read in: `.x` of two half floats.
fn distance_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    matches!(format, DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R16G16_TYPELESS).then_some(DXGI_FORMAT_R16G16_FLOAT)
}

/// Whether a texture of rays' words, of `desc`, goes with distances of
/// `size`.
fn rays_match(desc: &D3D12_RESOURCE_DESC, size: [u32; 2]) -> bool {
    matches!(desc.Format, DXGI_FORMAT_R32_UINT | DXGI_FORMAT_R32_TYPELESS) && self::size(desc) == size
}

fn water_found(
    list: &HostList,
    now: (u64, u64),
    note: &WaterNote,
    rays: Option<&Tex>,
    render: [u32; 2],
    held: &mut Vec<Arc<HostTexture>>,
) -> Result<Water, String> {
    let (surface, of_surface) = take(list, &note.surface, "water surface", held)?;
    let (depth, of_depth) = take(list, &note.depth, "water's depth", held)?;
    let (distance, of_distance) = take(list, &note.distance, "water rays' distances", held)?;
    if !matches!(of_surface.Format, DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_TYPELESS) {
        return Err(format!("the water surface's format is {}, not RGBA8", of_surface.Format.0));
    }
    let depth_format = depth_format(of_depth.Format)
        .ok_or_else(|| format!("the water's depth format is {}", of_depth.Format.0))?;
    if size(&of_surface) != render || size(&of_depth) != render {
        return Err(format!(
            "the water surface is {:?} and its depth {:?}, not the render size {render:?}",
            size(&of_surface),
            size(&of_depth)
        ));
    }
    if distance_format(of_distance.Format).is_none() || !rays_fit(size(&of_distance), render) {
        return Err(format!(
            "the water rays' distances are {:?} of format {}, not RG16F at most the render size",
            size(&of_distance),
            of_distance.Format.0
        ));
    }
    let rays = rays
        .and_then(|r| take(list, r, "water rays' words", held).ok())
        .filter(|(_, d)| rays_match(d, size(&of_distance)))
        .map(|(t, _)| t);
    let bias = note.bias.filter(|b| b.is_finite() && b.abs() <= 1.0).unwrap_or(0.0);
    let capture = pair_bias(list, BiasKey::new(now, note), None);
    Ok(Water { surface, depth, depth_format, distance, rays, bias, capture })
}

fn glass_found(list: &HostList, note: &GlassNote, render: [u32; 2], held: &mut Vec<Arc<HostTexture>>) -> Result<Glass, String> {
    let (layer, of_layer) = take(list, &note.layer, "glass layer", held)?;
    let (distance, of_distance) = take(list, &note.distance, "glass rays' distances", held)?;
    if !matches!(of_layer.Format, DXGI_FORMAT_R32G32_UINT | DXGI_FORMAT_R32G32_TYPELESS) || size(&of_layer) != render {
        return Err(format!(
            "the glass layer is {:?} of format {}, not RG32_UINT at the render size {render:?}",
            size(&of_layer),
            of_layer.Format.0
        ));
    }
    if distance_format(of_distance.Format).is_none() || !rays_fit(size(&of_distance), render) {
        return Err(format!(
            "the glass rays' distances are {:?} of format {}, not RG16F at most the render size",
            size(&of_distance),
            of_distance.Format.0
        ));
    }
    let rays = note
        .rays
        .as_ref()
        .and_then(|r| take(list, r, "glass rays' words", held).ok())
        .filter(|(_, d)| rays_match(d, size(&of_distance)))
        .map(|(t, _)| t);
    Ok(Glass { layer, distance, rays })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_bias_pairs_only_the_same_frames_views_in_either_order() {
        let key = BiasKey { frame: 17, generation: 9, textures: [2, 3, 4] };
        for producer in [true, false] {
            for other in [
                BiasKey { generation: 10, ..key },
                BiasKey { frame: 18, ..key },
                BiasKey { textures: [7, 3, 4], ..key },
                BiasKey { textures: [2, 8, 4], ..key },
                BiasKey { textures: [2, 3, 9], ..key },
                key,
            ] {
                let mut book = BiasBook::new();
                let a = book.pair(key, producer).unwrap();
                let b = book.pair(other, !producer).unwrap();
                assert_ne!(a.ticket, 0);
                assert_eq!(a.ticket == b.ticket, other == key);
                assert_eq!(Arc::ptr_eq(&a.index, &b.index), other == key);
            }
        }
    }

    #[test]
    fn bias_reservations_cannot_recycle_a_live_slot() {
        let mut book = BiasBook::new();
        let key = |frame| BiasKey { frame, generation: 1, textures: [2, 3, 4] };
        let mut held = Vec::new();
        for i in 0..MOST {
            let k = key(i as u64 + 1);
            let a = book.pair(k, false).unwrap();
            assert!(book.pair(k, false).is_none());
            let b = book.pair(k, true).unwrap();
            assert_eq!(a.ticket, b.ticket);
            assert_eq!(*a.index as usize, i);
            held.push(a);
        }
        let k = key(100);
        assert!(book.pair(k, true).is_none());
        let old_ticket = held.pop().unwrap().ticket;
        assert_ne!(book.pair(k, true).unwrap().ticket, old_ticket);
    }

    #[test]
    fn absent_bias_cancels_only_an_unmatched_producer() {
        let key = BiasKey { frame: 7, generation: 4, textures: [1, 2, 3] };
        let mut book = BiasBook::new();
        let old = book.pair(key, true).unwrap();
        book.missing(key);
        let waiting = book.pair(key, false).unwrap();
        assert_ne!(waiting.ticket, old.ticket);
        book.missing(key);
        assert_eq!(book.pair(key, true).unwrap().ticket, waiting.ticket);
    }

    #[test]
    fn the_frame_constants_must_reach_the_bias() {
        let at = |view: Option<View>| frame_constants(&move |_| view.clone());
        assert_eq!(at(Some(View::Constant(0x1000, 0x268))), Some((0x1000, 0x268)));
        assert_eq!(at(Some(View::Constant(0x1000, 0x264))), None);
        assert_eq!(at(Some(View::Constant(0, 0x1000))), None);
        assert_eq!(at(Some(View::Constant(u64::MAX - 4, 0x268))), None);
        assert_eq!(at(None), None);
    }

    #[test]
    fn a_note_is_taken_for_its_frame_and_the_one_after_in_its_generation() {
        for (noted, now, taken) in [
            ((10, 2), (10, 2), true),
            ((10, 2), (11, 2), true),
            ((10, 2), (12, 2), false),
            ((10, 2), (9, 2), false),
            ((10, 2), (10, 3), false),
            ((10, 3), (11, 2), false),
        ] {
            assert_eq!(fresh(noted, now), taken, "{noted:?} at {now:?}");
        }
        // A note of a later frame is kept for it; an older one is dropped.
        let note = Mutex::new(Some(Noted { frame: 10, generation: 2, of: 7u32 }));
        assert_eq!(taken(&note, (9, 2)), None);
        assert_eq!(taken(&note, (11, 2)), Some(7));
        assert_eq!(taken(&note, (12, 2)), None);
        assert!(lock(&note).is_none());
    }

    #[test]
    fn the_programs_noted_are_the_two_water_pre_passes_and_the_two_resolves() {
        for hash in WATER_PRE_PASSES.into_iter().chain([WATER_RESOLVE, GLASS_RESOLVE]) {
            assert!(notes(hash), "{hash}");
        }
        // The opaque resolve is the hit distance's (`crate::rrhit`), not these.
        assert!(!notes(crate::rrhit::RESOLVE));
        assert!(!notes(crate::rrhit::ULTRA_RESOLVE));
        // The raw reflections give the two resolves their word (`crate::rr_raw`).
        for hash in [WATER_RESOLVE, GLASS_RESOLVE] {
            assert!(crate::rr_raw::PROGRAMS.contains(&hash), "{hash}");
        }
    }

    #[test]
    fn the_distances_are_read_at_most_one_a_pixel_with_their_words_beside_them() {
        let render = [3840, 2160];
        assert!(rays_fit(render, render));
        assert!(rays_fit([1920, 1080], render));
        assert!(!rays_fit([3841, 2160], render));
        assert!(!rays_fit([0, 1080], render));
        assert_eq!(distance_format(DXGI_FORMAT_R16G16_TYPELESS), Some(DXGI_FORMAT_R16G16_FLOAT));
        assert_eq!(distance_format(DXGI_FORMAT_R16G16B16A16_FLOAT), None);
        let words = D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R32_UINT, Width: 1920, Height: 1080, ..Default::default() };
        assert!(rays_match(&words, [1920, 1080]));
        assert!(!rays_match(&words, [3840, 2160]));
        assert!(!rays_match(&D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R32_FLOAT, ..words }, [1920, 1080]));
    }

    #[test]
    fn the_water_depth_is_read_in_its_first_plane() {
        assert_eq!(depth_format(DXGI_FORMAT_D32_FLOAT), Some(DXGI_FORMAT_R32_FLOAT));
        assert_eq!(depth_format(DXGI_FORMAT_R32G8X24_TYPELESS), Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS));
        assert_eq!(depth_format(DXGI_FORMAT_R8G8B8A8_UNORM), None);
    }
}
