//! The motion of what the reflections show where it is not in view, for the
//! specular motion vectors (`convert.hlsl`'s `instance_motion`): the rigid
//! motion of the ray-tracing instance a pixel's reflection ray hit, between
//! its transforms at this upscaling and at the one before. As beer 0.13.0
//! makes it (`rr/guides/object_motion.rs`). The specular motion vectors
//! follow a reflected thing that is in view by the title's own motion
//! vectors where it shows; one off the screen (a car behind the camera in a
//! shop window) or hidden behind something nearer was taken as at rest.
//!
//! - The reflection trace, `CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_WithFar`
//!   ([`TRACE`]), traces structure view [`VIEW`] and writes three words a
//!   texel of its hits into the typed buffer of its table at root parameter
//!   1, 512 bytes in ([`WORDS`]): at word 3 x (pitch x y + x), at the
//!   reflections' resolution, the second word's top 15 bits the committed
//!   hit's instance index, all set on a miss (the title's stores through
//!   `h_rwbuf_171_512`, as Fidelity's decompile of 6d7fe7745ab9c6d8 shows
//!   them; our translation of the title's code keeps them). That the third word
//!   marks a usable hit by bit 31 set and bit 29 clear, and that the
//!   instances' transforms are from the eye in world axes (so one at rest
//!   moves by the eye's step), are beer's readings, not checked here. Its
//!   binding notes the top level and the words ([`traced`]).
//! - Each build of that top level ([`built`], `crate::rt`; of either of the
//!   last two it traced, for a title that builds its frames' top levels in
//!   two places in turn) copies its instances, as the build reads them (64
//!   bytes each: the 3x4 transform, the bottom level's address at +56), into
//!   `now`.
//! - Before the guide pass ([`prepare`]), each instance is paired with the
//!   instance of the same bottom level that was nearest it at the upscaling
//!   before, after the eye's step, within 4 m (one beside its own index
//!   first, else from a hash of the bottom levels' addresses); an instance
//!   left without a pair is at rest. This upscaling's are then kept for the
//!   next.
//!
//! The title runs the trace once for each kind of surface that is there, the
//! opaque ones, the glass and the water, each into words of its own (two a
//! frame at a shop window, seen in the running game 2026-12-23). All of a
//! frame's are bound ([`TRACES`]), and the guide pass takes for a pixel the
//! ones whose ray is as long as the pixel's own: which trace is whose is not
//! said anywhere we read. (Before, the last one recorded was taken for the
//! opaque ones', and glass and water had none.)
//!
//! The words are read where the trace leaves them, as beer reads them: the
//! guide pass takes the newest of its render frame and the one before, of
//! the reflections' resolution at its render size, and each trace's once: a
//! frame without a trace of its own has none, for the last one's words name
//! other objects than its pixels reflect. (Fidelity 1.7.2 asks for the same
//! render frame instead. Here the title's next frame has mostly begun when
//! the upscaling is recorded: 22 of 2000 had words of their own number.)
//! Only while Ray Reconstruction is watched (`crate::dlss::rr_active`).
//!
//! Ported from Fidelity's `rr/objects.rs` (Foxhound's RR improvements, from
//! beer 0.13.0; GPL-3.0-or-later). Hooks: `crate::draw` ([`traced`] at the
//! trace's structure binding), `crate::rt` ([`built`] after the top-level
//! builds), the guide pass ([`prepare`], `crate::rrdecode`) and the RR
//! generation reset ([`forget`]).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;

use crate::host::HostList;

/// `CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_WithFar`.
pub(crate) const TRACE: &str = "6d7fe7745ab9c6d8";
/// The structure view of [`TRACE`] whose top level the hits name.
pub(crate) const VIEW: u32 = 1;
/// Where [`TRACE`]'s hit words are: (root slot, dwords into its table).
pub(crate) const WORDS: (usize, u64) = (1, 128);
/// And its picture of how far what each ray hit moved since the last frame ([`motion_image`]).
pub(crate) const MOTION: (usize, u64) = (1, 136);
/// And its picture of the rays' distances, a texel a ray.
pub(crate) const DISTANCE: (usize, u64) = (1, 144);

/// The instances at most: a hit word names its instance in 15 bits, all set
/// for none.
const MOST: u32 = 32767;
/// A top level's instances: the count and the build's number, then 64 bytes
/// an instance (one more than [`MOST`]: a compiler may read ahead of the
/// test that leaves it out).
const INSTANCE_BYTES: u64 = 16 + (MOST as u64 + 1) * 64;
/// The count, then two 3x4 transforms an instance: at this upscaling and at
/// the one before; behind them a dword for each instance of the upscaling
/// before (who takes it), one for each of this one's (whom it asks for), a
/// link an instance and the buckets of the bottom levels' addresses.
const HASH_BUCKETS: u64 = 65536;
const PAIR_BYTES: u64 = 16 + (MOST as u64 + 1) * (96 + 4 + 4 + 4) + HASH_BUCKETS * 4;
/// The pairs' words, as the guide pass views them.
pub(crate) const PAIR_WORDS: u32 = (PAIR_BYTES / 4) as u32;
/// The traces of a frame whose words the guide pass reads: opaque, glass, water.
pub(crate) const TRACES: usize = 3;
/// Words noted at most: of this frame and the ones before.
const NOTES: usize = 3 * TRACES;
const GROUP: u32 = 64;
const CARD_OBJECTS: &str = "layer: Ray Reconstruction's reflected objects";

const SOURCE: &str = r"
cbuffer Constants : register(b0) {
    float3 eye_step;
    uint count_or_history;
};
ByteAddressBuffer built : register(t0);
RWStructuredBuffer<uint> now : register(u0);
RWStructuredBuffer<uint> before : register(u1);
RWStructuredBuffer<uint> pairs : register(u2);
// Dwords at byte addresses (multiples of 4).
#define LD(b, a) b[(a) >> 2]
#define LD2(b, a) uint2(b[(a) >> 2], b[((a) >> 2) + 1])
#define LD4(b, a) uint4(b[(a) >> 2], b[((a) >> 2) + 1], b[((a) >> 2) + 2], b[((a) >> 2) + 3])
#define ST(b, a, v) b[(a) >> 2] = (v)
#define ST2(b, a, v) { uint2 st_v = (v); uint st_a = (a) >> 2; b[st_a] = st_v.x; b[st_a + 1] = st_v.y; }
#define ST4(b, a, v) { uint4 st_v = (v); uint st_a = (a) >> 2; b[st_a] = st_v.x; b[st_a + 1] = st_v.y; b[st_a + 2] = st_v.z; b[st_a + 3] = st_v.w; }
static const uint MOST = 32767;
static const int NEAR = 4;
// An instance that moved farther between two upscalings is another one.
static const float REACH = 4.0;
static const uint HASH_BUCKETS = 65536;
static const uint HASH_MASK = HASH_BUCKETS - 1;
static const uint TAKERS = 16 + 96 * 32768;
static const uint ASKED = TAKERS + 4 * 32768;
static const uint NEXT = ASKED + 4 * 32768;
static const uint HEADS = NEXT + 4 * 32768;

uint blas_bucket(uint2 blas) {
    uint h = blas.x ^ (blas.y * 0x9e3779b9u);
    h ^= h >> 16;
    h *= 0x7feb352du;
    h ^= h >> 15;
    return h & HASH_MASK;
}

// A build of the traced top level: its count_or_history instances, as the
// build reads them.
[numthreads(64, 1, 1)]
void take(uint3 id : SV_DispatchThreadID) {
    uint count = min(count_or_history, MOST);
    if (id.x == 0) {
        ST2(now, 0, uint2(count, LD(now, 4) + 1));
    }
    if (id.x >= count) {
        return;
    }
    uint from = 64 * min(id.x, count - 1);
    for (uint part = 0; part < 64; part += 16) {
        ST4(now, 16 + 64 * id.x + part, built.Load4(from + part));
    }
}

// How far instance `other` of the upscaling before was from `at`, after
// the eye's step: REACH where it is of another bottom level.
float distance_to(uint2 blas, float3 at, uint other) {
    uint4 name = LD4(before, 16 + 64 * other + 48);
    float3 was = float3(asfloat(LD(before, 16 + 64 * other + 12)), asfloat(LD(before, 16 + 64 * other + 28)),
        asfloat(LD(before, 16 + 64 * other + 44)));
    return any(name.zw != blas) ? REACH : length(at - was - eye_step);
}

// Each instance asks for the instance of its bottom level that was nearest
// it at the upscaling before; an instance of the upscaling before goes to
// the nearest that asks for it. count_or_history: whether the one before is
// the upscaling just before.
[numthreads(64, 1, 1)]
void ask(uint3 id : SV_DispatchThreadID) {
    uint2 head = LD2(now, 0);
    uint2 old = LD2(before, 0);
    if (id.x >= min(head.x, MOST)) {
        return;
    }
    uint at = 16 + 64 * id.x;
    uint2 blas = LD4(now, at + 48).zw;
    float3 place = float3(asfloat(LD(now, at + 12)), asfloat(LD(now, at + 28)), asfloat(LD(now, at + 44)));
    float best = REACH;
    uint found = MOST;
    if (count_or_history != 0 && old.y != head.y && any(blas != 0)) {
        uint last = min(old.x, MOST);
        int first = max(0, int(id.x) - NEAR);
        int end = min(int(last), int(id.x) + NEAR + 1);
        for (int near = first; near < end; ++near) {
            float d = distance_to(blas, place, near);
            if (d < best) {
                best = d;
                found = near;
            }
        }
        // (One at rest is found beside its own index; one that moved or
        // shifted in the array, in the bucket of its bottom level.)
        if (best > 0.002) {
            uint entry = LD(pairs, HEADS + 4 * blas_bucket(blas));
            for (uint step = 0; step < 512 && entry != 0; ++step) {
                uint other = entry - 1;
                float d = distance_to(blas, place, other);
                if (d < best) {
                    best = d;
                    found = other;
                }
                entry = LD(pairs, NEXT + 4 * other);
            }
        }
    }
    uint millimetres = uint(best * 1000.0);
    ST(pairs, ASKED + 4 * id.x, (millimetres << 15) | found);
    if (found != MOST) {
        uint ignored;
        InterlockedMin(pairs[(TAKERS + 4 * found) >> 2], (millimetres << 15) | id.x, ignored);
    }
}

// Each instance with the transform of its partner; without one, as an
// instance at rest.
[numthreads(64, 1, 1)]
void pair(uint3 id : SV_DispatchThreadID) {
    uint count = min(LD(now, 0), MOST);
    if (id.x == 0) {
        ST(pairs, 0, count);
    }
    if (id.x >= count) {
        return;
    }
    uint at = 16 + 64 * id.x;
    float4 rows[3] = { asfloat(LD4(now, at)), asfloat(LD4(now, at + 16)), asfloat(LD4(now, at + 32)) };
    uint asked = LD(pairs, ASKED + 4 * id.x);
    uint found = asked & MOST;
    if (found != MOST && (LD(pairs, TAKERS + 4 * found) & MOST) != id.x) {
        found = MOST;
    }
    uint out_at = 16 + 96 * id.x;
    for (uint r = 0; r < 3; ++r) {
        ST4(pairs, out_at + 16 * r, asuint(rows[r]));
        float4 was = asfloat(LD4(before, 16 + 64 * (found != MOST ? found : id.x) + 16 * r));
        if (found == MOST) {
            was = float4(rows[r].xyz, rows[r].w - eye_step[r]);
        }
        ST4(pairs, out_at + 48 + 16 * r, asuint(was));
    }
}

// Clears the buckets and the partners' claims ahead of keep.
[numthreads(64, 1, 1)]
void reset(uint3 id : SV_DispatchThreadID) {
    if (id.x < HASH_BUCKETS / 4) {
        ST4(pairs, HEADS + 16 * id.x, uint4(0, 0, 0, 0));
    }
    if (id.x < (MOST + 1) / 4) {
        ST4(pairs, TAKERS + 16 * id.x, uint4(0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff));
    }
}

// This upscaling's instances, for the next, in buckets by bottom level.
[numthreads(64, 1, 1)]
void keep(uint3 id : SV_DispatchThreadID) {
    uint2 head = LD2(now, 0);
    if (id.x == 0) {
        ST2(before, 0, head);
    }
    if (id.x >= min(head.x, MOST)) {
        return;
    }
    uint at = 16 + 64 * id.x;
    for (uint part = 0; part < 64; part += 16) {
        ST4(before, at + part, LD4(now, at + part));
    }
    uint2 blas = LD4(now, at + 48).zw;
    if (any(blas != 0)) {
        uint prev;
        InterlockedExchange(pairs[(HEADS + 4 * blas_bucket(blas)) >> 2], id.x + 1, prev);
        ST(pairs, NEXT + 4 * id.x, prev);
    }
}
";

/// [`SOURCE`]'s entries, in [`Store::stages`]' order.
const ENTRIES: [&str; 5] = ["take", "ask", "pair", "reset", "keep"];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The first time `flag` is set.
fn first(flag: &AtomicBool) -> bool {
    !flag.swap(true, Relaxed)
}

/// The passes and their buffers, made once. The buffers rest in common and
/// are only ever unordered access (a buffer's promotion), the passes in
/// order by barriers.
struct Store {
    /// `take`'s: the constants, the build's instances (t0), `now` (u0).
    take_root: ID3D12RootSignature,
    /// The others': the constants, `now`, `before` and `pairs` (u0-u2).
    root: ID3D12RootSignature,
    /// [`ENTRIES`]' pipelines.
    stages: [ID3D12PipelineState; 5],
    now: ID3D12Resource,
    before: ID3D12Resource,
    pairs: ID3D12Resource,
}

fn store() -> Option<&'static Store> {
    static STORE: OnceLock<Option<Store>> = OnceLock::new();
    STORE
        .get_or_init(|| {
            let made = make()
                .inspect_err(|why| tracing::warn!("Ray Reconstruction: no motion for reflected objects: {why}"))
                .ok()?;
            tracing::info!(
                megabytes = (2 * INSTANCE_BYTES + PAIR_BYTES) >> 20,
                "Ray Reconstruction: buffers for the reflected objects' transforms made"
            );
            Some(made)
        })
        .as_ref()
}

fn make() -> Result<Store, String> {
    let host = crate::host::host().ok_or("no host device")?;
    let device = &host.device;
    let uav = |register| crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, register);
    let take_root = crate::host::root_signature_from_params(
        device,
        &[
            crate::host::root_param_constants(0, 4),
            crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
            uav(0),
        ],
    )
    .map_err(|e| format!("a root signature ({e})"))?;
    let root = crate::host::root_signature_from_params(
        device,
        &[crate::host::root_param_constants(0, 4), uav(0), uav(1), uav(2)],
    )
    .map_err(|e| format!("a root signature ({e})"))?;
    let mut stages = Vec::with_capacity(ENTRIES.len());
    for (i, entry) in ENTRIES.into_iter().enumerate() {
        let name = std::ffi::CString::new(entry).map_err(|e| e.to_string())?;
        let code = crate::host::compile(SOURCE, windows::core::PCSTR(name.as_ptr().cast()), windows::core::s!("cs_5_1"))
            .map_err(|e| format!("{entry} did not compile ({e})"))?;
        let root = if i == 0 { &take_root } else { &root };
        // SAFETY: the description points at the live code and root signature
        // through the call.
        let pipeline: ID3D12PipelineState = unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        }
        .map_err(|e| format!("{entry}'s pipeline ({e})"))?;
        stages.push(pipeline);
    }
    let buffer = |bytes, what| buffer(device, bytes, what);
    Ok(Store {
        take_root,
        root,
        stages: stages.try_into().map_err(|_| "pipelines".to_owned())?,
        now: buffer(INSTANCE_BYTES, "the reflected objects' instances")?,
        before: buffer(INSTANCE_BYTES, "the reflected objects' instances before")?,
        pairs: buffer(PAIR_BYTES, "the reflected objects' transforms")?,
    })
}

/// A buffer of `bytes` on the card for unordered access, resting in common
/// (as Fidelity's `convert::buffer` makes its buffers: only ever unordered
/// access, by a buffer's promotion).
pub(crate) fn buffer(device: &ID3D12Device, bytes: u64, what: &str) -> Result<ID3D12Resource, String> {
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made) }
        .map_err(|e| format!("{what} ({bytes} bytes) could not be made ({e})"))?;
    let made = made.ok_or_else(|| format!("{what} ({bytes} bytes) could not be made"))?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    Ok(made)
}

/// A UAV barrier of `resource`, which the barrier borrows.
fn settled(resource: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                // SAFETY: a borrowed pointer, not released by the barrier
                // (as `crate::host::transition`).
                pResource: unsafe { std::mem::transmute_copy(resource) },
            }),
        },
    }
}

/// Words noted this many render frames before the upscaling's, or more, are
/// not read.
const FRESH: u64 = 2;

/// The host addresses of the top levels [`TRACE`] traced last, the newest
/// first: two, for a title that builds the frames' top levels in turn in
/// two places (a build comes before the trace of its frame).
static TRACED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
/// The builds of it taken ([`built`]).
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// The render frame and generation of the last [`prepare`]: `before` holds
/// that upscaling's instances.
static KEPT: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// Hit words [`TRACE`] wrote: the host copy, their first word in it and
/// their count, and when.
struct Words {
    buffer: ID3D12Resource,
    first: u64,
    count: u64,
    at: Note,
    /// The picture of ours the trace wrote the motion of what it hit in ([`motion_image`]), if it was given one.
    motion: Option<ID3D12Resource>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    /// The order they were noted in.
    seq: u64,
    frame: u64,
    generation: u64,
}

/// The newest last, [`NOTES`] at most.
static NOTED: Mutex<Vec<Words>> = Mutex::new(Vec::new());
static SEQ: AtomicU64 = AtomicU64::new(0);

/// Forgets the words noted (a new generation).
pub(crate) fn forget() {
    lock(&NOTED).clear();
    lock(&IMAGES).clear();
}

/// Whether the motion of what sways or walks is given to Ray Reconstruction, from `live/switch.txt`'s `smv_sway`: 0 not, 1 in
/// glass and water (the default: without it leaves in a pane lag behind the wind), 2 in opaque surfaces' reflections too.
///
/// A plant in the wind and a person moving are one ray-tracing instance whose corners move: its transform says nothing of it. The
/// reflection trace works out how far the very point it hit moved, from the corners' own velocities (or the part's), but for the
/// opaque surfaces' rays only: for glass and water it is jumped over and its picture is a dummy of one texel. `larp-shader`'s
/// `by_hash/code.rs` takes the jump out; here the trace is given a picture of ours to write it in ([`motion_image`]), which the
/// guide pass reads beside the hit words (`rrdecode.rs`'s `traced_motion`).
///
/// Not everything has such velocities (seen in the part records): bushes and low plants, far people and the far plants' squares have none,
/// and stay as at 0. The title's motion blur never gets the trace's word: one vector a pixel, it would smear the room and what
/// sticks on the pane along with a passing car.
pub(crate) fn motion_wanted() -> u32 {
    crate::live::switch("smv_sway").map_or(1, |v| u32::try_from(v).unwrap_or(0).min(2))
}

/// Whether a trace with `texels` rays whose own picture for the motion is `title` big is given one of ours, at `wanted`
/// ([`motion_wanted`]): the glass's and the water's (a dummy, or none known), the opaque surfaces' only at 2.
pub(crate) fn takes_ours(wanted: u32, title: Option<[u32; 2]>, texels: [u32; 2]) -> bool {
    let whole = title.is_some_and(|t| t[0] >= texels[0] && t[1] >= texels[1]);
    texels[0] > 1 && texels[1] > 1 && (wanted >= 2 || wanted == 1 && !whole)
}

/// A picture of ours for the motion of what a trace's rays hit: of the trace that writes its hit words at `first` of `buffer`. It
/// rests in unordered access and lives as its words do: written by the same dispatches, read by the same guide pass.
struct Image {
    buffer: ID3D12Resource,
    first: u64,
    size: [u32; 2],
    image: ID3D12Resource,
}

/// The one used last at the end, [`TRACES`] at most (a list that uses one holds it).
static IMAGES: Mutex<Vec<Image>> = Mutex::new(Vec::new());

/// Pictures made in a run at most ([`motion_image`]).
const MOST_MADE: u64 = 64;

/// Our picture of `size` for the trace whose hit words are the view `words`.
pub(crate) fn motion_image(words: &crate::descriptor::View, size: [u32; 2]) -> Option<ID3D12Resource> {
    let (copy, address, _) = crate::descriptor::host::buffer_copy(words)?;
    let start = copy.offset_in(address).filter(|at| at % 4 == 0)? / 4;
    let mut images = lock(&IMAGES);
    if let Some(i) = images.iter().position(|i| i.first == start && i.size == size && i.buffer == copy.buffer) {
        let found = images.remove(i);
        let image = found.image.clone();
        images.push(found);
        return Some(image);
    }
    static FAILED: AtomicBool = AtomicBool::new(false);
    if FAILED.load(Relaxed) {
        return None;
    }
    // (Words that move about would have a picture made every frame: a hitch each. A changed size or a new game makes a few.)
    static MADE: AtomicU64 = AtomicU64::new(0);
    if MADE.fetch_add(1, Relaxed) >= MOST_MADE {
        FAILED.store(true, Relaxed);
        tracing::warn!("Ray Reconstruction: no motion for what sways in reflections: its hit words keep moving");
        return None;
    }
    let host = crate::host::host()?;
    let image = picture(&host.device, size)
        .inspect_err(|why| {
            FAILED.store(true, Relaxed);
            tracing::warn!("Ray Reconstruction: no motion for what sways in reflections: {why}");
        })
        .ok()?;
    static SEEN: AtomicBool = AtomicBool::new(false);
    if first(&SEEN) {
        tracing::info!(
            width = size[0],
            height = size[1],
            "Ray Reconstruction: the reflection trace of glass writes how far what it hit moved (said once)"
        );
    }
    // (Of the words' old size, or used longest ago.)
    images.retain(|i| i.first != start || i.buffer != copy.buffer);
    if images.len() >= TRACES {
        images.remove(0);
    }
    images.push(Image { buffer: copy.buffer.clone(), first: start, size, image: image.clone() });
    Some(image)
}

fn picture(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, String> {
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_UINT, DXGI_SAMPLE_DESC};
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R32_UINT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let state = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }
        .map_err(|e| format!("a picture of {}x{} could not be made ({e})", size[0], size[1]))?;
    let made = made.ok_or("a picture could not be made")?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    Ok(made)
}

/// The UAV barriers of `motions`, before the guide pass reads them (their traces have written) and after it (the next ones do).
pub(crate) fn settle(list: &HostList, motions: &[Option<ID3D12Resource>]) {
    let barriers: Vec<_> = motions.iter().flatten().map(settled).collect();
    if !barriers.is_empty() {
        // SAFETY: an open list, which holds the pictures.
        unsafe { list.list.ResourceBarrier(&barriers) };
    }
}

/// [`TRACE`] is bound with its structure view [`VIEW`] at the host top level
/// `top_level`, and `words` the view of its table at [`WORDS`]; `motion`:
/// the picture of ours bound at [`MOTION`], if one is.
pub(crate) fn traced(top_level: u64, words: &crate::descriptor::View, motion: Option<ID3D12Resource>) {
    if top_level == 0 {
        return;
    }
    let newest = TRACED[0].swap(top_level, Relaxed);
    if newest != top_level {
        TRACED[1].store(newest, Relaxed);
    }
    static SEEN: AtomicBool = AtomicBool::new(false);
    if first(&SEEN) {
        tracing::info!(
            "Ray Reconstruction: the reflection trace is seen; the builds of its top level are followed for the \
             motion of reflected objects (said once)"
        );
    }
    let Some((copy, address, len)) = crate::descriptor::host::buffer_copy(words) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if first(&SAID) {
            tracing::info!("Ray Reconstruction: the reflection trace's hit words have no host copy (said once)");
        }
        return;
    };
    let bytes = len.min(copy.left(address));
    let Some(offset) = copy.offset_in(address).filter(|at| at % 4 == 0 && bytes >= 12) else { return };
    let at = Note { seq: SEQ.fetch_add(1, Relaxed) + 1, frame: crate::frame::current(), generation: crate::rr_core::generation() };
    let words = Words { buffer: copy.buffer.clone(), first: offset / 4, count: bytes / 4, at, motion };
    let mut noted = lock(&NOTED);
    // (The same words again in one frame: the later trace's.)
    noted.retain(|n| {
        n.at.frame != at.frame || n.at.generation != at.generation || n.first != words.first || n.buffer != words.buffer
    });
    if noted.len() >= NOTES {
        noted.remove(0);
    }
    noted.push(words);
}

/// A build of the top level at host address `top_level` is recorded on
/// `list`, of `count` instances at card address `instances`, which the
/// build has read as a shader resource. Whether a pass of ours was recorded
/// (the list's compute bindings are then ours).
pub(crate) fn built(list: &HostList, top_level: u64, instances: u64, count: u32) -> bool {
    let traced = TRACED.iter().any(|t| t.load(Relaxed) == top_level);
    if top_level == 0 || instances == 0 || count == 0 || !traced || !crate::dlss::rr_active() {
        return false;
    }
    let Some(store) = store() else { return false };
    let words = [0, 0, 0, count.min(MOST)];
    // SAFETY: an open list; the store lives as long as the process, the
    // instances as long as the build's (the list holds them).
    unsafe {
        list.list.SetComputeRootSignature(&store.take_root);
        list.list.SetPipelineState(&store.stages[0]);
        list.list.SetComputeRoot32BitConstants(0, 4, words.as_ptr().cast(), 0);
        list.list.SetComputeRootShaderResourceView(1, instances);
        list.list.SetComputeRootUnorderedAccessView(2, store.now.GetGPUVirtualAddress());
        list.list.ResourceBarrier(&[settled(&store.now)]);
        list.list.Dispatch(count.min(MOST).div_ceil(GROUP), 1, 1);
        list.list.ResourceBarrier(&[settled(&store.now)]);
    }
    if TAKEN.fetch_add(1, Relaxed) == 0 {
        tracing::info!(count, "Ray Reconstruction: the instances of the traced top level are taken at its build");
    }
    true
}

/// What the guide pass reads for the motion of reflected objects: views of
/// the hit words and the pairs of transforms (`convert.hlsl`'s `hit_words`,
/// `instance_pairs`).
pub(crate) struct Bound {
    /// The host copies of the hit words, their first word and their count: one for each trace.
    pub(crate) words: Vec<(ID3D12Resource, u64, u32)>,
    /// How far what each trace's rays hit moved, where it was given a picture for it: in the words' order.
    pub(crate) motions: Vec<Option<ID3D12Resource>>,
    pub(crate) pairs: ID3D12Resource,
    /// The words' texels across, and a pixel's texel is `pixel >> shift`.
    pub(crate) pitch: u32,
    pub(crate) shift: u32,
}

/// The texels across of [`TRACE`]'s hit words, `words` of them, at the
/// reflections' `shift` for `render`: where they are three a texel of the
/// render size at that shift, rounded up or down.
fn pitch(words: u64, render: [u32; 2], shift: u32) -> Option<u32> {
    let up = |n: u32| n.div_ceil(1 << shift);
    let down = |n: u32| n >> shift;
    [[up(render[0]), up(render[1])], [down(render[0]), down(render[1])]]
        .into_iter()
        .find(|t| t[0] > 0 && t[1] > 0 && u64::from(t[0]) * u64::from(t[1]) * 3 == words)
        .map(|t| t[0])
}

/// The words an upscaling in render frame `frame` of `generation` reads, of
/// `notes`, the newest first: those of its generation, noted in its frame or
/// the [`FRESH`] - 1 before (none of a later frame), if no upscaling has read
/// the newest (`used`, the last one's). (`same`: whether two are of the same
/// words: then the newest only. The title's frames write the same two or three
/// buffers in turn, so a trace of the frame before stands for the one that is
/// not recorded yet.)
fn pick(notes: &[Note], frame: u64, generation: u64, used: u64, same: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut fresh: Vec<usize> = (0..notes.len())
        .filter(|&i| notes[i].generation == generation && notes[i].frame <= frame && frame - notes[i].frame < FRESH)
        .collect();
    fresh.sort_by_key(|&i| std::cmp::Reverse(notes[i].seq));
    if fresh.first().is_none_or(|&i| notes[i].seq <= used) {
        return Vec::new();
    }
    let mut picked: Vec<usize> = Vec::with_capacity(TRACES);
    for i in fresh {
        if picked.len() < TRACES && !picked.iter().any(|&p| same(p, i)) {
            picked.push(i);
        }
    }
    picked
}

/// Records, on `list`, the pairs of transforms for the upscaling of `render`
/// in render frame `frame` of `generation`, and keeps its instances for the
/// next. `eye_step`: where the last frame's eye is from this one's, in world
/// axes, where the last frame's camera is known. What the guide pass reads,
/// where the motion of reflected objects is known.
pub(crate) fn prepare(
    list: &HostList,
    render: [u32; 2],
    frame: u64,
    generation: u64,
    eye_step: Option<[f32; 3]>,
) -> Option<Bound> {
    if TAKEN.load(Relaxed) == 0 {
        return None;
    }
    let store = store()?;
    let history = {
        let mut kept = lock(&KEPT);
        let follows = *kept == Some((frame.wrapping_sub(1), generation));
        *kept = Some((frame, generation));
        follows && eye_step.is_some()
    };
    let words = history.then(|| words(render, frame, generation)).flatten();
    let step = eye_step.unwrap_or_default();
    let constants = [step[0].to_bits(), step[1].to_bits(), step[2].to_bits(), u32::from(history)];
    let buffers = [&store.now, &store.before, &store.pairs];
    let settle = buffers.map(settled);
    let groups = (MOST + 1).div_ceil(GROUP);
    let reset_groups = (HASH_BUCKETS as u32 / 4).div_ceil(GROUP);
    crate::cardzones::own(list, CARD_OBJECTS);
    // SAFETY: an open list; the store lives as long as the process.
    unsafe {
        let l = &list.list;
        l.SetComputeRootSignature(&store.root);
        l.SetComputeRoot32BitConstants(0, 4, constants.as_ptr().cast(), 0);
        for (i, buffer) in buffers.into_iter().enumerate() {
            l.SetComputeRootUnorderedAccessView(1 + i as u32, buffer.GetGPUVirtualAddress());
        }
        let passes: &[(usize, u32)] = if words.is_some() {
            &[(1, groups), (2, groups), (3, reset_groups), (4, groups)]
        } else {
            &[(3, reset_groups), (4, groups)]
        };
        for &(stage, count) in passes {
            l.ResourceBarrier(&settle);
            l.SetPipelineState(&store.stages[stage]);
            l.Dispatch(count, 1, 1);
        }
        l.ResourceBarrier(&settle);
    }
    let (words, motions, pitch, shift) = words?;
    for (buffer, ..) in &words {
        list.keep(buffer);
    }
    for motion in motions.iter().flatten() {
        list.keep(motion);
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if first(&SAID) {
        tracing::info!(
            pitch,
            shift,
            traces = words.len(),
            "Ray Reconstruction: the specular motion follows reflected objects off the screen (said once)"
        );
    }
    Some(Bound { words, motions, pairs: store.pairs.clone(), pitch, shift })
}

/// The reflections' resolution shift: 0 at GI Ultra (traced at the screen's
/// resolution), 1 below (Fidelity's `super::reflections()`; ours is the tier
/// `crate::rrhit::full_res_reflections` is told of).
fn reflection_shift() -> u32 {
    if crate::rrhit::full_res_reflections() { 0 } else { 1 }
}

/// The words an upscaling of `render` in render frame `frame` of
/// `generation` reads, if noted, with their pitch and the reflections'
/// shift.
#[expect(clippy::type_complexity, reason = "one caller takes it apart")]
fn words(render: [u32; 2], frame: u64, generation: u64) -> Option<(Vec<(ID3D12Resource, u64, u32)>, Vec<Option<ID3D12Resource>>, u32, u32)> {
    let shift = reflection_shift();
    let noted = lock(&NOTED);
    let notes: Vec<Note> = noted.iter().map(|n| n.at).collect();
    static USED: AtomicU64 = AtomicU64::new(0);
    let own = pick(&notes, frame, generation, USED.load(Relaxed), |a, b| {
        noted[a].buffer == noted[b].buffer && noted[a].first == noted[b].first
    });
    // How often an upscaling has a trace of its own, said once: without one the objects are at rest.
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static OWN: AtomicU64 = AtomicU64::new(0);
    if let Some(&i) = own.first() {
        USED.store(notes[i].seq, Relaxed);
        OWN.fetch_add(1, Relaxed);
    }
    if ASKED.fetch_add(1, Relaxed) + 1 == 2000 {
        let with = OWN.load(Relaxed);
        tracing::info!(with, "Ray Reconstruction: of 2000 upscalings, those with a reflection trace of their own (said once)");
    }
    let n = &noted[*own.first()?];
    let Some(across) = own.iter().find_map(|&i| pitch(noted[i].count, render, shift)) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if first(&SAID) {
            tracing::info!(
                words = n.count,
                render = format_args!("{}x{}", render[0], render[1]),
                shift,
                "Ray Reconstruction: the reflection trace's hit words are not three a texel of the reflections; \
                 reflected objects off the screen are taken as at rest (said once)"
            );
        }
        return None;
    };
    let read: (Vec<_>, Vec<_>) = own
        .iter()
        .map(|&i| &noted[i])
        .filter(|n| pitch(n.count, render, shift) == Some(across))
        .filter_map(|n| Some(((n.buffer.clone(), n.first, u32::try_from(n.count).ok()?), n.motion.clone())))
        .unzip();
    Some((read.0, read.1, across, shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_three_a_texel_of_the_reflections() {
        // Traced at the render size, and at half of it, rounded either way.
        assert_eq!(pitch(3 * 1920 * 1080, [1920, 1080], 0), Some(1920));
        assert_eq!(pitch(3 * 960 * 540, [1920, 1080], 1), Some(960));
        assert_eq!(pitch(3 * 1720 * 720, [3439, 1439], 1), Some(1720));
        assert_eq!(pitch(3 * 1719 * 719, [3439, 1439], 1), Some(1719));
        // Another size, or not whole texels: none.
        assert_eq!(pitch(3 * 960 * 540, [1920, 1080], 0), None);
        assert_eq!(pitch(3 * 1920 * 1080 + 1, [1920, 1080], 0), None);
        assert_eq!(pitch(0, [0, 0], 0), None);
    }

    #[test]
    fn glass_and_water_are_given_a_picture_for_the_motion() {
        let (dummy, whole) = (Some([1, 1]), Some([2560, 1440]));
        let texels = [2560, 1440];
        // Off: none. 1: where the title's is a dummy. 2: the opaque surfaces' trace too.
        assert!(![dummy, whole, None].iter().any(|t| takes_ours(0, *t, texels)));
        assert_eq!([dummy, whole, None].map(|t| takes_ours(1, t, texels)), [true, false, true]);
        assert!([dummy, whole, None].iter().all(|t| takes_ours(2, *t, texels)));
        // No rays to speak of.
        assert!(!takes_ours(2, dummy, [1, 1]));
    }

    fn note(seq: u64, frame: u64, generation: u64) -> Note {
        Note { seq, frame, generation }
    }

    #[test]
    fn an_upscaling_reads_the_newest_fresh_words_and_each_once() {
        let notes = [note(1, 9, 1), note(2, 10, 1), note(3, 11, 1)];
        let same = |_: usize, _: usize| true;
        assert_eq!(pick(&notes, 10, 1, 0, same), [1]);
        // The title's next frame has begun: the frame before's; none of a later one.
        assert_eq!(pick(&notes[..2], 11, 1, 1, same), [1]);
        assert!(pick(&notes[2..], 10, 1, 0, same).is_empty());
        // No trace since the last upscaling: none, nor an older one's.
        assert!(pick(&notes[..2], 11, 1, 2, same).is_empty());
        // Stale, or of another generation: none.
        assert!(pick(&notes, 13, 1, 0, same).is_empty());
        assert!(pick(&notes, 10, 2, 0, same).is_empty());
    }

    #[test]
    fn every_trace_of_a_frame_is_read() {
        // Two traces a frame, each into its own words (even and odd); of the last frame only the first is recorded.
        let notes = [note(1, 9, 1), note(2, 9, 1), note(3, 10, 1), note(4, 10, 1), note(5, 11, 1)];
        let same = |a: usize, b: usize| a % 2 == b % 2;
        assert_eq!(pick(&notes[..4], 10, 1, 2, same), [3, 2]);
        assert_eq!(pick(&notes, 11, 1, 4, same), [4, 3]);
        // More words than are bound: the newest.
        let more: Vec<Note> = (1..=5).map(|seq| note(seq, 10, 1)).collect();
        assert_eq!(pick(&more, 10, 1, 0, |a, b| a == b), [4, 3, 2]);
    }

    #[cfg(windows)]
    #[test]
    fn the_passes_compile() {
        for entry in ENTRIES {
            let name = std::ffi::CString::new(entry).expect("an entry name");
            let entry_name = windows::core::PCSTR(name.as_ptr().cast());
            let code = crate::host::compile(SOURCE, entry_name, windows::core::s!("cs_5_1"))
                .unwrap_or_else(|e| panic!("{entry}: {e}"));
            assert!(!code.is_empty(), "{entry}");
        }
    }
}
