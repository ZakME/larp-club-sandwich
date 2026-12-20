//! Where the title's skin lighting changed the picture, for Ray
//! Reconstruction (`DLSSD.ScreenSpaceSubsurfaceScatteringGuide`). NVIDIA asks
//! for the brightness of the colour after the screen-space subsurface
//! scattering less its brightness before, `(r + 2g + b) / 4`, 0 where there
//! is no such material, in one half-float channel at the render size
//! (Streamline's DLSS-RR programming guide, 4.1.12).
//!
//! Ported from Fidelity's `rr/skin.rs` (Foxhound's Beer 0.13), with Beer's
//! later fix for its video memory: one ring of guides per size, three sizes
//! at most, idle rings let go, and the finished guides bounded by freshness
//! and count (Beer 0.13.2 CHANGELOG: "keeps three sets at most").
//!
//! The title adds the skin's diffuse light, blurred under the skin and
//! times its albedo, to the scene's colour with a run of tile draws (pixel
//! programs [`RESOLVES`]). The guide is that run's change of the colour:
//! - before the run's first draw, the colour's brightness is stored
//!   ([`before`]);
//! - where the run ends, the stored brightness is taken from the colour's
//!   then, in place ([`after`]): before the next other draw into the
//!   colour, a resolve draw into another, a barrier of the title's that
//!   names the colour, or where the list closes. No barrier of the title's
//!   named the colour since the run began, so it is still in the target
//!   layout its draws had it in, which the passes take it out of and back.
//! - the upscaling takes the guide of its frame, else the newest fresh one
//!   of its size ([`take`]).
//!
//! The passes run in the title's list between its draws
//! (`crate::draw::State::skin_guide`), which sets its own state again after
//! them. A frame without such draws (no skin in view) has no guide, and null
//! is bound. Only while Ray Reconstruction is active (`crate::dlss::rr_active`).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::{HostList, transition};
use crate::resource::HostTexture;

/// The pixel programs of the title's skin light resolve.
const RESOLVES: [&str; 2] = ["e070816c3b889df0", "3fda18401a281695"];

/// Whether a pipeline of these stages draws the skin light resolve: asked
/// once, where the pipeline is made.
pub(crate) fn resolves(stages: &[crate::pipeline::host::Stage]) -> bool {
    stages.iter().any(|stage| resolve(&stage.shader.hash))
}

fn resolve(hash: &str) -> bool {
    RESOLVES.contains(&hash)
}

/// Whether the guide is wanted at all: `LARP_RR_GUIDE_SKIN=0` turns it off
/// (as Beer's `BEER_RR_GUIDE_SKIN`), read once.
fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("LARP_RR_GUIDE_SKIN").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false"))
    })
}

/// Whether a run may begin now: the guide is on and Ray Reconstruction is
/// denoising (`crate::dlss::rr_active`; Fidelity's `rr::watching`).
pub(crate) fn watching() -> bool {
    enabled() && crate::dlss::rr_active()
}

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16_FLOAT;
/// The guides a ring takes in turn: one is written while the upscalings of
/// the frames before may still read others.
const RING: usize = 4;
/// Sizes with a ring of their own at once. The title draws its skin light
/// into colour textures of more than one size in a frame (the scene's at the
/// render size, one padded a few pixels wider, a mirror's): one ring per
/// size, so that taking turns between them makes nothing new. With one ring
/// for all it was made again at every change of size, up to 60 times a
/// second (Beer's video memory leak).
const MOST_SIZES: usize = 3;
/// Frames a ring may go unused before its textures go.
const IDLE_FRAMES: u64 = 600;
/// The most finished guides kept (each keeps its texture alive).
const MOST_FINISHED: usize = RING * MOST_SIZES;
/// A change of brightness no larger than this is none.
const LEAST: f32 = 1e-6;
/// A guide noted this many frames before the upscaling's, or more, is not
/// given.
const FRESH: u64 = 2;
/// The heaps of the passes' two views at most (one a run, held by the lists
/// that name it until they have run).
const MOST_HEAPS: usize = 16;
/// The state the guides rest in: read by NGX's evaluation.
const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const GROUP: u32 = 8;
/// `D3D12_BARRIER_LAYOUT_RENDER_TARGET` (`crate::barriers`' private
/// `LAYOUT_RENDER_TARGET`).
const LAYOUT_RENDER_TARGET: u32 = 2;
/// What the card's time in the passes goes under (`crate::cardzones`).
const CARD_SKIN: &str = "layer: Ray Reconstruction's skin guide";

/// The two passes: 4 constants; t0 the title's colour, u0 the guide.
const SOURCE: &str = r"
cbuffer Constants : register(b0) {
    uint width;
    uint height;
    // 0: the colour's brightness is stored; 1: the stored one is taken from
    // the colour's now.
    uint after;
    float least;
};
Texture2D<float4> colour : register(t0);
RWTexture2D<float> guide : register(u0);

// Tested on its bits: the compiler may fold isfinite away.
bool finite_bits(float x) {
    return (asuint(x) & 0x7f800000u) != 0x7f800000u;
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    float3 c = colour[id.xy].rgb;
    // NVIDIA's luminance for the guide.
    float brightness = (c.r + 2.0 * c.g + c.b) * 0.25;
    brightness = finite_bits(brightness) ? clamp(brightness, -65504.0, 65504.0) : 0.0;
    if (after == 0u) {
        guide[id.xy] = brightness;
        return;
    }
    // As the half float holds it, so that a pixel the skin light left alone
    // gives 0; a half float's step of it is none too.
    float stored = guide[id.xy];
    float change = f16tof32(f32tof16(brightness)) - stored;
    float none = max(least, abs(stored) * (1.0 / 1024.0));
    guide[id.xy] = (finite_bits(change) && abs(change) > none) ? change : 0.0;
}
";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The first time `flag` is set.
fn first(flag: &AtomicBool) -> bool {
    !flag.swap(true, Relaxed)
}

/// The frame the guides are told apart by: the same counter the G-buffer
/// and the hit distance go by (`crate::gbuffer`, `crate::rrhit`).
fn now() -> u64 {
    crate::frame::current()
}

/// A title texture's host copy, if the texture is still alive (Fidelity's
/// `resource::host_copy_alive`): looked up under the texture table's lock,
/// which a texture leaves before it is freed. (`host_copy_made` with
/// make = false takes no other table lock.)
fn host_copy_alive(address: usize) -> Option<Arc<HostTexture>> {
    let table = crate::resource::lock_texture_table();
    if !table.contains(&address) {
        return None;
    }
    let made = crate::resource::host_copy_made(address as crate::object::This);
    drop(table);
    made
}

/// The root signature and pipeline, made once.
struct Pass {
    root: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = (|| {
            let code = crate::host::compile(SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1"))
                .map_err(|e| format!("its pass did not compile ({e})"))?;
            let ranges = [
                D3D12_DESCRIPTOR_RANGE {
                    RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                    NumDescriptors: 1,
                    BaseShaderRegister: 0,
                    RegisterSpace: 0,
                    OffsetInDescriptorsFromTableStart: 0,
                },
                D3D12_DESCRIPTOR_RANGE {
                    RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                    NumDescriptors: 1,
                    BaseShaderRegister: 0,
                    RegisterSpace: 0,
                    OffsetInDescriptorsFromTableStart: 1,
                },
            ];
            let params = [
                crate::host::root_param_constants(0, 4),
                D3D12_ROOT_PARAMETER {
                    ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                    Anonymous: D3D12_ROOT_PARAMETER_0 {
                        DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                            NumDescriptorRanges: ranges.len() as u32,
                            pDescriptorRanges: ranges.as_ptr(),
                        },
                    },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
                },
            ];
            let root = crate::host::root_signature_from_params(device, &params)
                .map_err(|e| format!("its root signature ({e})"))?;
            // SAFETY: the description points at the live code and root
            // signature through the call.
            let pipeline = unsafe {
                device.CreateComputePipelineState::<ID3D12PipelineState>(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
            }
            .map_err(|e| format!("its pipeline ({e})"))?;
            Ok(Pass { root, pipeline })
        })();
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction: the skin guide's pass was not made: {why}; there is no skin guide");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A shader-visible heap of a run's two views (the colour, its guide), held
/// by every list that names it.
struct Heap {
    heap: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
}
// SAFETY: D3D12 objects are free-threaded; the views are written only while
// no run or list holds the heap.
unsafe impl Send for Heap {}
// SAFETY: as above.
unsafe impl Sync for Heap {}

static HEAPS: Mutex<Vec<Arc<Heap>>> = Mutex::new(Vec::new());

/// A heap no run or list holds (its views may be written), or a new one.
fn heap(device: &ID3D12Device) -> Result<Arc<Heap>, String> {
    let mut heaps = lock(&HEAPS);
    if let Some(idle) = heaps.iter().find(|h| Arc::strong_count(h) == 1) {
        return Ok(idle.clone());
    }
    if heaps.len() >= MOST_HEAPS {
        return Err(format!("all {MOST_HEAPS} of its heaps are still in use"));
    }
    // SAFETY: plain creation and queries of a heap.
    let made = unsafe {
        let heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 2,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
            .map_err(|e| format!("its heap could not be made ({e})"))?;
        Heap {
            cpu: heap.GetCPUDescriptorHandleForHeapStart().ptr,
            gpu: heap.GetGPUDescriptorHandleForHeapStart().ptr,
            heap,
        }
    };
    let made = Arc::new(made);
    heaps.push(made.clone());
    Ok(made)
}

/// A ring of `T` (a texture) at one size.
struct Ring<T> {
    size: [u32; 2],
    items: Vec<T>,
    next: usize,
    /// The frame it was last used in.
    used: u64,
}

/// The rings by size: at most [`MOST_SIZES`], the one unused longest going
/// first, and none kept past [`IDLE_FRAMES`] unused (Beer 0.13.2's fix).
struct Rings<T> {
    rings: Vec<Ring<T>>,
}

impl<T: Clone> Rings<T> {
    const fn new() -> Self {
        Self { rings: Vec::new() }
    }

    /// The next item of the ring of `size` at frame `now`, the ring made by
    /// `make` where there is none. Whether one was made comes back too.
    fn next<E>(&mut self, size: [u32; 2], now: u64, make: impl FnOnce() -> Result<Vec<T>, E>) -> Result<(T, bool), E> {
        self.rings.retain(|r| r.size == size || now.saturating_sub(r.used) <= IDLE_FRAMES);
        let made = if self.rings.iter().any(|r| r.size == size) {
            false
        } else {
            let items = make()?;
            if self.rings.len() >= MOST_SIZES
                && let Some(oldest) = self.rings.iter().enumerate().min_by_key(|(_, r)| r.used).map(|(i, _)| i)
            {
                self.rings.swap_remove(oldest);
            }
            self.rings.push(Ring { size, items, next: 0, used: now });
            true
        };
        let ring = self.rings.iter_mut().find(|r| r.size == size).expect("the ring of this size is there");
        ring.used = now;
        ring.next = (ring.next + 1) % ring.items.len().max(1);
        Ok((ring.items[ring.next].clone(), made))
    }

    fn clear(&mut self) {
        self.rings.clear();
    }
}

/// The skin guide's textures.
struct Textures(Rings<ID3D12Resource>);
// SAFETY: D3D12 resources are free-threaded; reached under the lock.
unsafe impl Send for Textures {}

static TEXTURES: Mutex<Textures> = Mutex::new(Textures(Rings::new()));

/// A committed R16F guide of ours at `size`, resting in [`REST`].
fn make_guide(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, REST, None, &mut made) }
        .map_err(|e| format!("the skin guide ({}x{} R16F) could not be made ({e})", size[0], size[1]))?;
    let made = made.ok_or_else(|| "the skin guide was not made".to_owned())?;
    // (As `crate::rrdecode`'s guides are counted.)
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
    Ok(made)
}

/// The next guide of the ring of `size`. Its note goes: it is a new run's
/// now.
fn next_guide(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, String> {
    let guide = {
        let mut rings = lock(&TEXTURES);
        let (guide, made) = rings.0.next(size, now(), || (0..RING).map(|_| make_guide(device, size)).collect())?;
        if made {
            tracing::info!(
                size = format_args!("{}x{}", size[0], size[1]),
                rings = rings.0.rings.len(),
                "Ray Reconstruction: skin guides made ({RING} R16F)"
            );
        }
        guide
    };
    lock(&FINISHED).retain(|f| f.guide != guide);
    Ok(guide)
}

/// The format a shader reads the title's colour in, by its host texture's.
fn view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => Some(DXGI_FORMAT_R16G16B16A16_FLOAT),
        DXGI_FORMAT_R32G32B32A32_TYPELESS | DXGI_FORMAT_R32G32B32A32_FLOAT => Some(DXGI_FORMAT_R32G32B32A32_FLOAT),
        DXGI_FORMAT_R11G11B10_FLOAT => Some(DXGI_FORMAT_R11G11B10_FLOAT),
        _ => None,
    }
}

/// Runs under way in any list ([`Run`]).
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// Whether a list has a run under way: the title's barriers and list closes
/// look for a run's end only then.
pub(crate) fn running() -> bool {
    RUNS.load(Relaxed) != 0
}

/// A run of the skin light's draws under way in a list: the colour's
/// brightness stored in `guide`, waiting for the run's end.
pub(crate) struct Run {
    /// The title's colour texture the run draws into.
    pub(crate) target: usize,
    colour: Arc<HostTexture>,
    guide: ID3D12Resource,
    heap: Arc<Heap>,
    size: [u32; 2],
    frame: u64,
}
// SAFETY: free-threaded D3D12 objects, a host texture's shared copy and
// plain numbers; the draw state that holds it moves between threads.
unsafe impl Send for Run {}
// SAFETY: as above; nothing in it is changed through a shared reference.
unsafe impl Sync for Run {}

impl Drop for Run {
    fn drop(&mut self) {
        RUNS.fetch_sub(1, Relaxed);
    }
}

/// What a list holds for a pass until it has run.
struct Held(#[allow(dead_code)] Arc<Heap>, #[allow(dead_code)] Arc<HostTexture>);
// SAFETY: as [`Run`].
unsafe impl Send for Held {}

/// Records one of the two passes into `list`: the colour's brightness into
/// the guide (`after` false), or the guide taken from it (`after` true).
/// Nothing is recorded where it fails.
fn record(list: &HostList, run: &Run, after: bool) -> Result<(), String> {
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    let words = [run.size[0], run.size[1], u32::from(after), LEAST.to_bits()];
    // Subresource 0 (no mip count: an index) from the target layout to a
    // shader read and back.
    let [read, back] = crate::barriers::around(
        &run.colour.texture,
        [0, 0, 0, 0, 0, 0],
        LAYOUT_RENDER_TARGET,
        crate::barriers::ACCESS_SHADER_RESOURCE,
    );
    list.keep(&run.guide);
    list.keep(&pass.root);
    list.keep(&pass.pipeline);
    list.hold(Box::new(Held(run.heap.clone(), run.colour.clone())));
    list.mark_work();
    crate::cardzones::own(list, CARD_SKIN);
    // SAFETY: an open list; our heap, root signature, pipeline and guide,
    // and the title's colour, alive through the list's run (held and kept
    // above). The colour is in the target layout the title's draws had it
    // in (the caller's word), taken to a read layout and back; the guide
    // rests in REST in every list.
    unsafe {
        crate::barriers::record_textures(&list.list, &[read]);
        list.list.ResourceBarrier(&[transition(&run.guide, REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        list.list.SetDescriptorHeaps(&[Some(run.heap.heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pipeline);
        list.list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: run.heap.gpu });
        list.list.Dispatch(run.size[0].div_ceil(GROUP), run.size[1].div_ceil(GROUP), 1);
        list.list.ResourceBarrier(&[transition(&run.guide, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, REST)]);
        crate::barriers::record_textures(&list.list, &[back]);
    }
    Ok(())
}

/// Before the first draw of a run into the title's colour `target`, which
/// the draw's targets have in the target layout: its brightness stored, the
/// list's state then the pass's. `None` where it could not be (said once).
pub(crate) fn before(list: &HostList, target: usize) -> Option<Run> {
    if !enabled() {
        return None;
    }
    let begun = (|| {
        let device = &crate::host::host().ok_or("no host device")?.device;
        let colour = host_copy_alive(target).ok_or("the colour has no host copy")?;
        // SAFETY: a live texture.
        let desc = unsafe { colour.texture.GetDesc() };
        let view = view_format(desc.Format).ok_or_else(|| format!("the colour's format {} is not one it reads", desc.Format.0))?;
        if colour.shape() != [1, 1, 1] || desc.SampleDesc.Count != 1 {
            return Err(format!(
                "the colour has {:?} mips, slices and planes and {} samples",
                colour.shape(),
                desc.SampleDesc.Count
            ));
        }
        let size = [desc.Width as u32, desc.Height];
        let guide = next_guide(device, size)?;
        let heap = heap(device)?;
        // SAFETY: views of live textures into a heap no list holds.
        unsafe {
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: view,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
                },
            };
            let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: FORMAT,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            device.CreateShaderResourceView(
                Some(&colour.texture),
                Some(&srv),
                D3D12_CPU_DESCRIPTOR_HANDLE { ptr: heap.cpu },
            );
            device.CreateUnorderedAccessView(
                Some(&guide),
                None::<&ID3D12Resource>,
                Some(&uav),
                D3D12_CPU_DESCRIPTOR_HANDLE { ptr: heap.cpu + step },
            );
        }
        RUNS.fetch_add(1, Relaxed);
        let run = Run { target, colour, guide, heap, size, frame: now() };
        record(list, &run, false)?;
        Ok::<_, String>(run)
    })();
    static SAID: AtomicBool = AtomicBool::new(false);
    match begun {
        Ok(run) => Some(run),
        Err(why) => {
            if first(&SAID) {
                tracing::warn!("Ray Reconstruction: no skin guide: {why} (said once)");
            }
            None
        }
    }
}

/// Where the run ends, its colour in the target layout still: the stored
/// brightness taken from the colour's, and the guide noted for the
/// upscaling. True if the pass was recorded (the list's state is then its
/// own).
pub(crate) fn after(list: &HostList, run: Run) -> bool {
    let finished = match host_copy_alive(run.target) {
        Some(alive) if Arc::ptr_eq(&alive, &run.colour) => record(list, &run, true),
        _ => Err("the colour's host copy is gone".to_owned()),
    };
    if let Err(why) = finished {
        static SAID: AtomicBool = AtomicBool::new(false);
        if first(&SAID) {
            tracing::warn!("Ray Reconstruction: a skin guide is left unfinished: {why} (said once)");
        }
        return false;
    }
    let at = Note { seq: SEQ.fetch_add(1, Relaxed) + 1, frame: run.frame, size: run.size };
    {
        let mut finished = lock(&FINISHED);
        finished.retain(|f| f.guide != run.guide);
        finished.push(Finished { at, guide: run.guide.clone() });
        trim(&mut finished, |f| f.at, now());
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if first(&SAID) {
        tracing::info!(
            size = format_args!("{}x{}", at.size[0], at.size[1]),
            "Ray Reconstruction: the skin light's change is taken for the skin guide (said once)"
        );
    }
    true
}

/// What tells the finished guides apart.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    /// The order they were finished in.
    seq: u64,
    frame: u64,
    size: [u32; 2],
}

struct Finished {
    at: Note,
    guide: ID3D12Resource,
}
// SAFETY: a free-threaded D3D12 resource and plain numbers.
unsafe impl Send for Finished {}

/// The finished guides, the newest last: those still fresh, at most
/// [`MOST_FINISHED`] ([`trim`]).
static FINISHED: Mutex<Vec<Finished>> = Mutex::new(Vec::new());
static SEQ: AtomicU64 = AtomicU64::new(0);

/// Drops from `finished` (the newest last) the guides no upscaling can take
/// any more at frame `now`, then the oldest past [`MOST_FINISHED`]. A guide
/// kept here keeps its texture alive (also one of a ring let go), so this
/// is what bounds the guide's memory.
fn trim<T>(finished: &mut Vec<T>, note: impl Fn(&T) -> Note, now: u64) {
    finished.retain(|f| now.saturating_sub(note(f).frame) < FRESH);
    let extra = finished.len().saturating_sub(MOST_FINISHED);
    finished.drain(..extra);
}

/// The guide an upscaling of `render` at frame `frame` takes, of `notes`:
/// of its size, noted in its frame or the [`FRESH`] - 1 before (none of a
/// later frame: its passes may run after the upscaling); of these its own
/// frame's, else the newest.
fn pick(notes: &[Note], render: [u32; 2], frame: u64) -> Option<usize> {
    notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.size == render && n.frame <= frame && frame - n.frame < FRESH)
        .max_by_key(|(_, n)| (n.frame == frame, n.seq))
        .map(|(i, _)| i)
}

/// The guide for an upscaling of `render` recorded into `list`: kept by the
/// list, in the state NGX reads it in. `None` (bind null) where the frame
/// drew no skin light at that size.
pub(crate) fn take(list: &HostList, render: [u32; 2]) -> Option<ID3D12Resource> {
    if !enabled() {
        return None;
    }
    let guide = {
        let finished = lock(&FINISHED);
        let notes: Vec<Note> = finished.iter().map(|f| f.at).collect();
        finished[pick(&notes, render, now())?].guide.clone()
    };
    list.keep(&guide);
    static SAID: AtomicBool = AtomicBool::new(false);
    if first(&SAID) {
        tracing::info!("Ray Reconstruction: the skin guide is given (said once)");
    }
    Some(guide)
}

/// Nothing seen before holds (frame reset, Ray Reconstruction torn down):
/// the notes go, and the guides once the lists that named them have run.
pub(crate) fn forget() {
    lock(&FINISHED).clear();
    lock(&TEXTURES).0.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(seq: u64, frame: u64, size: [u32; 2]) -> Note {
        Note { seq, frame, size }
    }

    #[test]
    fn the_upscaling_takes_its_own_frames_guide_of_its_size() {
        let render = [1712, 960];
        let notes = [note(1, 9, render), note(2, 10, render), note(3, 10, [856, 480]), note(4, 9, render)];
        assert_eq!(pick(&notes, render, 10), Some(1));
        assert_eq!(pick(&[notes[0], notes[3]], render, 10), Some(1));
        assert_eq!(pick(&notes, [856, 480], 10), Some(2));
        assert_eq!(pick(&notes, [640, 360], 10), None);
    }

    #[test]
    fn a_stale_or_later_guide_is_not_given() {
        let render = [1712, 960];
        let notes = [note(1, 3, render)];
        assert_eq!(pick(&notes, render, 3 + FRESH - 1), Some(0));
        assert_eq!(pick(&notes, render, 3 + FRESH), None);
        assert_eq!(pick(&notes, render, 2), None);
    }

    #[test]
    fn the_resolves_and_their_colours_are_known() {
        assert!(RESOLVES.iter().all(|hash| resolve(hash)));
        assert!(!resolve("441c0b3940ddfa2d"));
        assert_eq!(view_format(DXGI_FORMAT_R16G16B16A16_TYPELESS), Some(DXGI_FORMAT_R16G16B16A16_FLOAT));
        assert_eq!(view_format(DXGI_FORMAT_R11G11B10_FLOAT), Some(DXGI_FORMAT_R11G11B10_FLOAT));
        assert_eq!(view_format(DXGI_FORMAT_R8G8B8A8_UNORM), None);
    }

    fn ring_of(made: &mut u32) -> impl FnOnce() -> Result<Vec<u32>, ()> + '_ {
        move || {
            *made += 1;
            Ok((0..RING as u32).map(|i| *made * 100 + i).collect())
        }
    }

    #[test]
    fn sizes_taking_turns_make_one_ring_each() {
        let mut rings = Rings::new();
        let mut made = 0;
        for frame in 0..10_000 {
            let size = if frame % 2 == 0 { [2224, 1248] } else { [2240, 1248] };
            rings.next(size, frame, ring_of(&mut made)).unwrap();
        }
        assert_eq!(made, 2);
        assert_eq!(rings.rings.len(), 2);
    }

    #[test]
    fn rings_are_at_most_three_and_the_longest_unused_goes() {
        let mut rings = Rings::new();
        let mut made = 0;
        for (frame, size) in [[1, 1], [2, 2], [3, 3]].into_iter().enumerate() {
            rings.next(size, frame as u64, ring_of(&mut made)).unwrap();
        }
        rings.next([1, 1], 3, ring_of(&mut made)).unwrap();
        rings.next([4, 4], 4, ring_of(&mut made)).unwrap();
        let mut sizes: Vec<_> = rings.rings.iter().map(|r| r.size).collect();
        sizes.sort();
        assert_eq!(sizes, [[1, 1], [3, 3], [4, 4]]);
        assert_eq!(made, 4);
    }

    #[test]
    fn an_idle_ring_goes() {
        let mut rings = Rings::new();
        let mut made = 0;
        rings.next([1, 1], 0, ring_of(&mut made)).unwrap();
        rings.next([2, 2], IDLE_FRAMES + 1, ring_of(&mut made)).unwrap();
        assert_eq!(rings.rings.iter().map(|r| r.size).collect::<Vec<_>>(), [[2, 2]]);
    }

    #[test]
    fn finished_guides_are_bounded() {
        let mut finished = Vec::new();
        for frame in 0..10_000u64 {
            for size in [[2224, 1248], [2240, 1248], [1024, 1024]] {
                finished.push(note(frame * 3, frame, size));
                trim(&mut finished, |n| *n, frame);
            }
        }
        assert!(finished.len() <= MOST_FINISHED);
        let mut one = vec![note(1, 0, [1, 1])];
        trim(&mut one, |n| *n, FRESH);
        assert!(one.is_empty());
    }
}
