//! The decode pass of DLSS Ray Reconstruction's guides (`crate::gbuffer`):
//! the title's G-buffer holds its albedo as sRGB, its normal as 24-bit
//! octahedral bytes beside smoothness, and its specular albedo encoded; ray
//! reconstruction takes linear albedo (no sRGB formats), world normals in
//! `[-1, 1]` with roughness in their alpha (packed) and linear specular
//! albedo integrated with the environment BRDF. A compute shader of ours, recorded on the host list just before
//! the evaluation, writes the three into textures of ours (RGBA16F, the
//! G-buffer's size), which are handed over in place of the targets. Ported
//! Ray-reconstruction decode pass: the albedo
//! copy added.
//!
//! The math is here twice: in the shader, and in Rust (test only) to check
//! it against the title's encoding as its pixel shaders do it. Keep the two
//! alike.
//!
//! Foxhound's Ray Reconstruction improvements (beer 0.13, via Fidelity's
//! `rr/convert`), each taken only where [`record_with`] is given what it
//! needs, else the pass is as before ([`record`] gives it nothing):
//! - the specular motion vectors (DLSS-RR guide 3.4.8, `GBuffer.SpecularMvec`),
//!   in the units of the title's motion vectors: the title's vector plus how
//!   far the reflection's mirror image (along the view ray, the hit distance
//!   beyond the surface, taken toward the surface as far as it is rough:
//!   Frostbite's dominant direction factor) moved on the last frame's screen
//!   from the surface. Needs the depth, the title's motion vectors at the
//!   render size and the last frame's camera (kept here, frame to frame).
//!   Curved surfaces are solved for from the depth around the pixel, and the
//!   surface and what it reflects may each move by themselves, along the view
//!   too (the last frame's distances are kept): Fidelity 1.7.2's, except that
//!   the mirror image stands at our mean of the rays' distances around, only
//!   the reflected object is found by the pixel's own ray;
//! - the water and the glass (`crate::rr_layers`): where either is in front of
//!   the G-buffer's surface its depth, normal, roughness, F0 (0.02, 0.04) and
//!   its own rays' distance are the guides', the room behind glass darkened;
//!   the water's normal and roughness are filtered over the pixel's
//!   neighbours as its ray pre-pass filters them, and a pane's motion is its
//!   own, not the room's behind it (Fidelity 1.7.2);
//! - the hit distance snapshot read in its own format, and at GI Ultra as the
//!   mirror image's view depth (`HitKind::mirror`) turned into a distance.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

/// A side of the square of pixels a thread group decodes.
const GROUP: u32 = 8;
/// Descriptor heaps in turn: one per evaluation, none rewritten while a
/// frame in flight may still read it.
const HEAPS: usize = 16;
/// Shader resource views in a heap: the three targets, the hit distance
/// snapshot, the depth, the title's motion vectors, the water's surface,
/// depth, rays' distances and words, the glass layer and its rays' distances
/// and words, the water's roughness bias copied on the card, the last
/// frame's distances.
const SRVS: u32 = 15;
/// Views in a heap: the shader resource views, then the five outputs and
/// the reflection trace's hit words and the instances' pairs of transforms
/// (`crate::rr_objects`; null views where they are not read), then this
/// frame's distances and the hit words of the frame's other traces, then
/// each trace's picture of how far what it hit moved, then the title's motion
/// blur's vectors ([`blur_motion`]).
const VIEWS: u32 = SRVS + 8 + 2 * crate::rr_objects::TRACES as u32;
/// The motion blur's vectors in the table: the last.
const BLUR_SLOT: u32 = VIEWS - SRVS - 1;
/// Root constants (`Constants` in [`SOURCE`]).
const CONSTANTS: usize = 41;

// The pass's flags (constant 2; `SOURCE`).
const HIT: u32 = 1;
const DEPTH_INVERTED: u32 = 2;
const DEPTH: u32 = 4;
/// With [`HIT`]: the snapshot holds the mirror image's view depth (GI Ultra).
const HIT_MIRROR: u32 = 8;
/// Write the specular motion vectors (set only with the depth, the motion
/// vectors at the render size and the last frame's camera).
const SPECULAR_MV: u32 = 16;
/// The last frame's distances are bound ([`Turn`]).
const HISTORY: u32 = 32;
/// With [`SPECULAR_MV`]: solve for curved surfaces and follow what moves in
/// view (`smv_curve 0` in the live controls' `switch.txt` leaves it out).
const CURVED: u32 = 64;
/// Water and glass follow what moves in them: where it is in view too, and
/// by the trace's hit words where it is not. `live/switch.txt`'s `smv_glass`:
/// 0 neither, 1 the first (as before, the default), 2 both.
const LAYER_SEEN: u32 = 128;
const LAYER_OBJECTS: u32 = 256;
/// What moves by its corners (a plant in the wind, a person) moves in water
/// and glass, and in opaque surfaces, as the trace itself worked it out at
/// the point it hit (`crate::rr_objects::motion_wanted`, `smv_sway`).
const LAYER_MOTION: u32 = 512;
const OPAQUE_MOTION: u32 = 1024;

// The layers' bits (constant 36; `SOURCE`), as Fidelity's `layer_words`.
const LAYER_WATER: u32 = 1;
const LAYER_WATER_RAYS: u32 = 2;
const LAYER_GLASS: u32 = 4;
const LAYER_GLASS_RAYS: u32 = 8;
/// With [`LAYER_WATER`]: the water's rays were made from its filtered surface
/// (`crate::rr_rays`: its pre-pass has a seed).
const WATER_FOOTPRINT: u32 = 16;

/// The state the outputs are in between passes and when handed over.
const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(
    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0,
);

const ROOT: &str = "RootConstants(num32BitConstants=41, b0), DescriptorTable(SRV(t0, numDescriptors=15), UAV(u0, numDescriptors=14))";

const SOURCE: &str = r#"
cbuffer Constants : register(b0)
{
    uint width;
    uint height;
    // HIT 1: a hit distance snapshot is bound; DEPTH_INVERTED 2: 1 near; DEPTH 4: depth is bound;
    // HIT_MIRROR 8: the snapshot holds the mirror image's view depth; SPECULAR_MV 16: write them
    uint flags;
    float near_plane;
    float far_plane;
    uint hit_width;
    uint hit_height;
    float motion_floor;         // what the title's place now less the one before is at rest at most (traced_motion)
    float3 camera_right;
    float projection_x;
    float3 camera_up;
    float projection_y;
    float3 camera_forward;
    float padding2;
    // SPECULAR_MV: the last frame's camera axes in the world, w: this frame's eye along each
    // (a point x from this frame's eye is at dot(axis, x) + w in the last frame's view).
    float4 previous_right;
    float4 previous_up;
    float4 previous_forward;
    float2 previous_projection; // the last frame's view-to-clip [0][0] and [1][1]
    float2 mv_scale;            // a motion vector's value to render pixels (MV.Scale)
    uint layers;                // the LAYER_ bits (crate::rr_layers)
    float water_bias;           // the water's roughness bias of the frame, as the CPU read it
    uint words_pitch;           // the reflection trace's hit words' texels across (0: not bound; crate::rr_objects)
    uint words_shift;           // and a pixel's texel is pixel >> words_shift
    uint bias_ticket;           // the ticket bias_marker holds once this frame's bias is there (0: none is expected)
};

#define HIT 1u
#define DEPTH_INVERTED 2u
#define DEPTH 4u
#define HIT_MIRROR 8u
#define SPECULAR_MV 16u
#define HISTORY 32u         // previous_distance_in holds the last frame's
#define CURVED 64u          // the reflections' motion on curved surfaces, and of what moves in view
#define LAYER_SEEN 128u     // water and glass follow what moves in view
#define LAYER_OBJECTS 256u  // and what moves off the screen, by the hit words
#define LAYER_MOTION 512u   // in water and glass: how far the very point a ray hit moved, by the trace (traced_motion)
#define OPAQUE_MOTION 1024u // and in the opaque surfaces' reflections
#define LAYER_WATER 1u      // water_in, water_depth_in and water_hit_in are bound
#define LAYER_WATER_RAYS 2u // with LAYER_WATER: water_rays_in too
#define LAYER_GLASS 4u      // glass_in and glass_hit_in are bound
#define LAYER_GLASS_RAYS 8u // with LAYER_GLASS: glass_rays_in too
#define WATER_FOOTPRINT 16u // with LAYER_WATER: its rays were made from the filtered surface (water_footprint)

static const float FAR = 65504.0;

Texture2D<float4> albedo_in : register(t0);
Texture2D<float4> normals_in : register(t1);
Texture2D<float4> specular_in : register(t2);
// The reflections' hit distance (`crate::rrhit`): active guide size (half at GI-High, full at GI-Ultra), signed metres in red
// (with HIT_MIRROR the mirror image's view depth, signed).
Texture2D<float4> hit_in : register(t3);
Texture2D<float> depth_in : register(t4);
// The title's motion vectors at the render size (SPECULAR_MV).
Texture2D<float4> vectors_in : register(t5);
// The water (crate::rr_layers): its surface (normal in rgb, roughness bits in alpha), depth, rays' distances and words.
Texture2D<float4> water_in : register(t6);
Texture2D<float> water_depth_in : register(t7);
Texture2D<float2> water_hit_in : register(t8);
Texture2D<uint> water_rays_in : register(t9);
// The glass: its layer (normal bits, roughness, depth), rays' distances and words.
Texture2D<uint2> glass_in : register(t10);
Texture2D<float2> glass_hit_in : register(t11);
Texture2D<uint> glass_rays_in : register(t12);
// The water's roughness bias copied on the card by its ray pre-pass's list: the copy's ticket, the bias.
Buffer<uint> bias_marker : register(t13);
// The opaque surfaces' distance along the view in the last frame (HISTORY), 0 for the sky.
Texture2D<float> previous_distance_in : register(t14);
RWTexture2D<float4> albedo_out : register(u0);
RWTexture2D<float4> normal_roughness_out : register(u1);
RWTexture2D<float4> specular_out : register(u2);
RWTexture2D<float> hit_distance_out : register(u3);
RWTexture2D<float2> specular_mv_out : register(u4);
// The reflection trace's hit words (three a texel) and the instances' pairs of transforms (crate::rr_objects):
// read only, null where words_pitch is 0.
RWStructuredBuffer<uint> hit_words : register(u5);
RWStructuredBuffer<uint> instance_pairs : register(u6);
// This frame's distance along the view, for the next (previous_distance_in).
RWTexture2D<float> distance_out : register(u7);
// As hit_words: the frame's other traces' (the opaque surfaces', the glass's and the water's, in no known order).
RWStructuredBuffer<uint> hit_words_2 : register(u8);
RWStructuredBuffer<uint> hit_words_3 : register(u9);
// How far what each trace's rays hit moved since the last frame, in the hit words' order and texels (traced_motion): read only,
// null where the trace was given no picture for it.
RWTexture2D<uint> hit_motion : register(u10);
RWTexture2D<uint> hit_motion_2 : register(u11);
RWTexture2D<uint> hit_motion_3 : register(u12);
// The title's motion vectors for its motion blur, with what glass mirrors in place of the pane's own.
RWTexture2D<float2> blur_mv_out : register(u13);

// Depth as rz: 1 at the near plane, 0 at the far one.
float rz_of(float d)
{
    return (flags & DEPTH_INVERTED) != 0u ? d : 1.0 - d;
}

// The distance along the view of rz; 0 at the far plane (the sky) and for no number.
float view_distance(float rz)
{
    bool ok = rz > 1e-6 && isfinite(rz);
    // Finite for an infinite far plane too (near/far = 0); planes come ordered from Rust.
    return ok ? near_plane / (rz + (1.0 - rz) * (near_plane / far_plane)) : 0.0;
}

float linear_depth(float d)
{
    return view_distance(rz_of(d));
}

// From the eye through the point `at` (pixels) of the screen: one along the view.
float3 ray_at(float2 at)
{
    float2 ndc = (at / float2(width, height) * 2.0 - 1.0) * float2(1.0, -1.0);
    return ndc.x / projection_x * camera_right + ndc.y / projection_y * camera_up + camera_forward;
}

// The title's 24-bit octahedral normal: green, blue, alpha bytes; 12 bits
// of u, then 12 of v, low byte first.
float3 oct24(float4 t)
{
    uint3 b = (uint3)round(saturate(t.yzw) * 255.0);
    uint u = b.x | ((b.y & 15u) << 8);
    uint v = (b.y >> 4) | (b.z << 4);
    float2 e = float2(u, v) * (2.0 / 4095.0) - 1.0;
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float f = saturate(-n.z);
    n.x += n.x >= 0.0 ? -f : f;
    n.y += n.y >= 0.0 ? -f : f;
    return normalize(n);
}

// The same 24 bits as one word (the glass's), safe for a zero vector.
float3 oct_bits(uint p)
{
    float2 e = float2(p & 0xfffu, (p >> 12) & 0xfffu) * (2.0 / 4095.0) - 1.0;
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x += n.x >= 0.0 ? -t : t;
    n.y += n.y >= 0.0 ? -t : t;
    float l = dot(n, n);
    return l > 1e-8 ? n * rsqrt(l) : float3(0.0, 0.0, 1.0);
}

float valid_sample(float value, float fallback)
{
    return isfinite(value) && value >= 0.0 ? value : fallback;
}

// Environment BRDF fit used by RR guide conversion. The input is
// the material's F0; NGX needs the view-dependent specular albedo.
float3 environment_brdf(float3 f0, float alpha, float n_dot_v)
{
    float nov = saturate(abs(n_dot_v));
    float3 x = float3(1.0, nov, nov * nov * nov);
    float3 y = float3(1.0, alpha, alpha * alpha * alpha);
    float2x2 bias_num = float2x2(0.99044, -1.28514, 1.29678, -0.755907);
    float3x3 bias_den = float3x3(1.0, 2.92338, 59.4188, 20.3225, -27.0302, 222.592, 121.563, 626.13, 316.627);
    float2x2 scale_num = float2x2(0.0365463, 3.32707, 9.0632, -9.04756);
    float3x3 scale_den = float3x3(1.0, 3.59685, -1.36772, 9.04401, -16.3174, 9.22949, 5.56589, 19.7886, -20.2123);
    float bias = dot(mul(bias_num, x.xy), y.xy) / dot(mul(bias_den, x), y);
    float scale = dot(mul(scale_num, x.xy), y.xy) / dot(mul(scale_den, float3(1.0, nov * nov, x.z)), y);
    bias *= saturate(f0.g * 50.0);
    return f0 * max(0.0, scale) + max(0.0, bias);
}

// Water or glass in front of a pixel's G-buffer surface (crate::rr_layers):
// its depth as rz, its normal, roughness and reflectance (F0).
struct Layer
{
    bool on;
    bool glass;
    float rz;
    float3 normal;
    float roughness;
    float f0;
};

// The water surface's roughness bits: alpha's low six.
uint water_mask(float4 w)
{
    return (uint)(saturate(w.a) * 255.0 + 0.5) & 63u;
}

// The water's roughness bias of the frame: the pre-pass's own word, copied on the card, where this
// frame's copy is there and is a number from -1 to 1; else as the CPU read it.
float water_frame_bias()
{
    [branch] if (bias_ticket != 0u && bias_marker[0] == bias_ticket)
    {
        uint bits = bias_marker[1];
        if ((bits & 0x7fffffffu) <= 0x3f800000u)
            return asfloat(bits);
    }
    return water_bias;
}

// The water's normal: 24 bits over red, green and blue, as the G-buffer's.
uint water_oct12(float3 rgb)
{
    uint3 b = (uint3)(saturate(rgb) * 255.0 + 0.5);
    return b.x | (b.y << 8) | (b.z << 16);
}

float2 water_coords(uint bits)
{
    return float2(bits & 4095u, bits >> 12);
}

// The water's surface over the pixel, as its ray pre-pass filters it before it makes the rays
// (Lower::water_footprint in larp-shader's lower.rs, and to be kept the same): the direction in the
// 12-bit octahedral chart, the roughness widened by the variance of the unit normals. The centre
// and every tap of a weight lie on the unfolded upper hemisphere ((1024 + 256) * sqrt(2) < 2047.5).
float3 water_unit(float2 q)
{
    float2 d = q - 2047.5;
    float3 v = float3(d, 2047.5 - abs(d.x) - abs(d.y));
    return v * rsqrt(dot(v, v));
}

// Each axis's pair of taps on its own: a pair lost at an edge gives its weight to the centre, so
// nothing pulls to one side. A read past the border is 0, which no water code is.
void water_pair(float4 a, float4 b, float alpha, float2 centre, float3 n,
                out float2 offset, out float3 first, out float second)
{
    float2 qa = water_coords(water_oct12(a.rgb));
    float2 qb = water_coords(water_oct12(b.rgb));
    float2 da = qa - centre;
    float2 db = qb - centre;
    float edge = max(dot(da, da), dot(db, db));
    float fade = saturate((65536.0 - edge) * (1.0 / 49152.0));
    float w = (a.a == alpha && b.a == alpha) ? 0.125 * fade : 0.0;
    offset = w * (da + db);
    float3 na = water_unit(qa) - n;
    float3 nb = water_unit(qb) - n;
    first = w * (na + nb);
    second = w * (dot(na, na) + dot(nb, nb));
}

void water_footprint(int2 p, float alpha, inout uint bits, inout uint code)
{
    float2 centre = water_coords(bits);
    float2 tilt = centre - 2047.5;
    [branch] if (dot(tilt, tilt) < 1048576.0)
    {
        float3 n = water_unit(centre);
        float2 oy, ox;
        float3 my, mx;
        float sy, sx;
        water_pair(water_in.Load(int3(p + int2(0, -1), 0)), water_in.Load(int3(p + int2(0, 1), 0)),
                   alpha, centre, n, oy, my, sy);
        water_pair(water_in.Load(int3(p + int2(-1, 0), 0)), water_in.Load(int3(p + int2(1, 0), 0)),
                   alpha, centre, n, ox, mx, sx);
        uint2 q = (uint2)(centre + round(oy + ox));
        bits = q.x | (q.y << 12);
        // E[|N-n|^2] - |E[N-n]|^2: opposite tilts keep the direction but still have variance. One third of
        // its strength, in units of the six-bit roughness to the fourth.
        float3 mean = my + mx;
        float variance = max(0.0, sy + sx - dot(mean, mean));
        float r2 = (float)(code * code);
        float wide = sqrt(sqrt(r2 * r2 + 5250987.0 * variance)); // 63^4 / 3
        code += (uint)round(clamp(wide - (float)code, 0.0, 2.0));
    }
}

Layer no_layer(float rz)
{
    Layer l;
    l.on = false;
    l.glass = false;
    l.rz = rz;
    l.normal = float3(0.0, 0.0, 1.0);
    l.roughness = 1.0;
    l.f0 = 0.04;
    return l;
}

// The layer in front of pixel p's G-buffer surface at rz (0: the sky), if
// one is: the water where its surface is drawn and its depth is in front,
// the glass where its layer has a normal and its depth is in front; of the
// two, the nearer (the glass, as near).
Layer layer_at(int2 p, float rz)
{
    Layer l = no_layer(rz);
    int3 p3 = int3(p, 0);
    float4 w = 0.0;
    uint mask = 0u;
    [branch] if ((layers & LAYER_WATER) != 0u)
    {
        w = water_in.Load(p3);
        float wrz = rz_of(water_depth_in.Load(p3));
        mask = water_mask(w);
        if (any(w.rgb) && mask != 0u && wrz > 0.0 && wrz >= rz * 0.999)
        {
            l.on = true;
            l.rz = wrz;
            l.f0 = 0.02;
        }
    }
    [branch] if ((layers & LAYER_GLASS) != 0u)
    {
        uint2 g = glass_in.Load(p3);
        float grz = rz_of(asfloat(g.y));
        if ((g.x & 0xffffffu) != 0u && grz > 0.0 && grz >= rz * 0.999 && (!l.on || grz >= l.rz))
        {
            l.on = true;
            l.glass = true;
            l.rz = grz;
            l.normal = oct_bits(g.x & 0xffffffu);
            l.roughness = (float)((g.x >> 24) & 31u) / 31.0;
            l.f0 = 0.04;
        }
    }
    // The water's normal and roughness, only where it is the layer in front.
    [branch] if (l.on && !l.glass)
    {
        uint bits = water_oct12(w.rgb);
        [branch] if ((layers & WATER_FOOTPRINT) != 0u && mask <= 20u)
            water_footprint(p, w.a, bits, mask);
        l.normal = oct_bits(bits);
        l.roughness = saturate((float)mask / 63.0 + water_frame_bias());
    }
    return l;
}

// A layer's ray at texel t: its distance (below 0: it left the scene), and
// whether it was traced this frame with a distance: by its word where the
// words are bound (the water's: not all ones, bit 29 clear; the glass's: bit
// 31 set, bit 29 clear), else by its distance not being 0.
float layer_ray(int2 t, bool glass, out bool traced)
{
    float d;
    uint word = 0u;
    bool words;
    [branch] if (glass)
    {
        d = glass_hit_in.Load(int3(t, 0)).x;
        words = (layers & LAYER_GLASS_RAYS) != 0u;
        if (words)
            word = glass_rays_in.Load(int3(t, 0));
        traced = !words || (word & 0xa0000000u) == 0x80000000u;
    }
    else
    {
        d = water_hit_in.Load(int3(t, 0)).x;
        words = (layers & LAYER_WATER_RAYS) != 0u;
        if (words)
            word = water_rays_in.Load(int3(t, 0));
        traced = !words || (word != 0xffffffffu && (word & 0x20000000u) == 0u);
    }
    traced = traced && d != 0.0 && (asuint(d) & 0x7f800000u) != 0x7f800000u;
    return d;
}

// The 24 texels around a layer's ray texel, nearest first.
static const int2 AROUND[24] = {
    int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1),
    int2(-1, -1), int2(1, -1), int2(-1, 1), int2(1, 1),
    int2(-2, 0), int2(2, 0), int2(0, -2), int2(0, 2),
    int2(-2, -1), int2(-2, 1), int2(2, -1), int2(2, 1),
    int2(-1, -2), int2(1, -2), int2(-1, 2), int2(1, 2),
    int2(-2, -2), int2(2, -2), int2(-2, 2), int2(2, 2)
};

// A layer's rays' distance at pixel p (normal n): its texel's where its ray
// was traced this frame, else the nearest of the 24 texels around whose ray
// was, at a pixel of the layer (glass: facing within 18 degrees of n); FAR
// for a ray that left the scene, 0 for none (Beer's search). `own`: it is the pixel's own ray's.
float layer_distance(int2 p, bool glass, float3 n, out bool own)
{
    uint2 size = uint2(width, height);
    uint2 grid = uint2(0u, 0u);
    [branch] if (glass)
        glass_hit_in.GetDimensions(grid.x, grid.y);
    else
        water_hit_in.GetDimensions(grid.x, grid.y);
    grid = max(grid, uint2(1u, 1u)); // (unbound: a null view reads 0, its distance 0, none)
    int2 centre = (int2)min((uint2)p * grid / size, grid - 1u);
    // A texel's pixels across: 1 at the render size, 2 at half of it.
    int2 step = (int2)max((size + grid / 2u) / grid, uint2(1u, 1u));
    float d = layer_ray(centre, glass, own);
    [branch] if (!own)
    {
        d = 0.0;
        [loop] for (uint i = 0u; i < 24u; ++i)
        {
            int2 t = centre + AROUND[i];
            int2 q = p + AROUND[i] * step;
            if (any(t < 0) || any(t >= (int2)grid) || any(q < 0) || any(q >= (int2)size))
                continue;
            bool traced;
            float o = layer_ray(t, glass, traced);
            [branch] if (traced)
            {
                bool of_layer;
                [branch] if (glass)
                {
                    uint2 g = glass_in.Load(int3(q, 0));
                    of_layer = (g.x & 0xffffffu) != 0u && rz_of(asfloat(g.y)) > 0.0;
                    if (of_layer)
                        of_layer = dot(n, oct_bits(g.x & 0xffffffu)) > 0.95;
                }
                else
                {
                    float4 w = water_in.Load(int3(q, 0));
                    of_layer = any(w.rgb) && water_mask(w) != 0u;
                }
                if (of_layer)
                {
                    d = o;
                    break;
                }
            }
        }
    }
    return d < 0.0 ? FAR : d;
}

// Where a point (from this frame's eye, world axes) was on the last frame's
// screen had it kept its place, in pixels; false behind that frame's eye.
bool previous_pixel(float3 x, out float2 at)
{
    float z = dot(previous_forward.xyz, x) + previous_forward.w;
    bool ahead = z > 1e-4;
    float2 ndc = float2(dot(previous_right.xyz, x) + previous_right.w, dot(previous_up.xyz, x) + previous_up.w)
                 * previous_projection / max(z, 1e-4);
    at = ahead ? float2(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y) * float2(width, height) : float2(0.0, 0.0);
    return ahead;
}

// The last frame's eye, from this frame's (in the world's axes): the rows
// hold this frame's eye along the last frame's axes.
float3 previous_eye()
{
    return -(previous_right.w * previous_right.xyz + previous_up.w * previous_up.xyz
             + previous_forward.w * previous_forward.xyz);
}

// Four words of the instances' pairs from word i.
float4 pair_row(uint i)
{
    return asfloat(uint4(instance_pairs[i], instance_pairs[i + 1u], instance_pairs[i + 2u], instance_pairs[i + 3u]));
}

// In the alternate layout the trace clears the second word and can leave
// the flags intact. Never pair that word with the previous occupant's flags.
// Also skip the sentinel geometry, the invalid index and scene 0 hits.
bool regular_hit(uint record, uint marks)
{
    return record != 0u && (record & 1023u) != 1023u && (record >> 17u) != 32767u
        && (marks & 0xa0000000u) == 0x80000000u;
}

// The first of a texel's three hit words has how long its ray was, as a half.
float ray_length(uint word)
{
    return f16tof32(word & 0x7fffu);
}

// Takes the hit words of a texel of trace `of` where they are of a hit and their ray is the nearest yet to `hit` metres.
void nearer_ray(uint of, uint length_word, uint record, uint marks, float hit, inout float off, inout uint2 found)
{
    float away = abs(ray_length(length_word) - hit);
    if (regular_hit(record, marks) && away <= off)
    {
        off = away;
        found = uint2(record >> 17u, of);
    }
}

// The hit of pixel p's reflection ray, `hit` metres long: of the frame's traces (opaque, glass, water) the one whose ray at p's
// texel t is as long. The ray-tracing instance it hit, and which trace; 0xffffffff where the words are not bound or no ray is.
uint2 ray_hit(int2 p, float hit, bool layer, out uint2 t)
{
    uint2 found = uint2(0xffffffffu, 0xffffffffu);
    t = uint2(0u, 0u);
    [branch] if (words_pitch != 0u)
    {
        // (A texel past the words' rows reads 0: no hit.)
        t = (uint2)p >> words_shift;
        t.x = min(t.x, words_pitch - 1u);
        uint at = 3u * (t.y * words_pitch + t.x);
        // (A layer's distance is the trace's own, the same half as in its word: all but equal. An opaque
        // surface's comes back from the resolve, less the depth before it.)
        float off = layer ? 0.001 + 0.002 * hit : 0.05 + 0.03 * hit;
        nearer_ray(0u, hit_words[at], hit_words[at + 1u], hit_words[at + 2u], hit, off, found);
        nearer_ray(1u, hit_words_2[at], hit_words_2[at + 1u], hit_words_2[at + 2u], hit, off, found);
        nearer_ray(2u, hit_words_3[at], hit_words_3[at + 1u], hit_words_3[at + 2u], hit, off, found);
    }
    return found;
}

// How far the thing at h (from the eye) that pixel p's reflection ray hit after `hit` metres moved by itself, from its place now
// to the last frame's, as the trace worked it out at the very point: from the velocities of the hit triangle's corners (a plant in
// the wind, a person), else of its part. The title's word has its place now less the one before, in world axes: a sign and eight
// bits an axis (from bit 0, 9 and 18) and a power of two for all (from bit 27, 24 less). 0 where the trace was given no picture,
// the thing is at rest, or the move is beyond 4 m (one that was not there before has its whole place for it).
// At rest the two places can differ by their last bit (seen on a still wheel): motion_floor.
float3 traced_motion(int2 p, float3 h, float hit, bool layer)
{
    uint2 t;
    uint of = ray_hit(p, hit, layer, t).y;
    uint word = 0u;
    [branch] if (of == 0u)
        word = hit_motion[t];
    else if (of == 1u)
        word = hit_motion_2[t];
    else if (of == 2u)
        word = hit_motion_3[t];
    uint3 axes = uint3(word, word >> 9u, word >> 18u);
    float3 v = float3(axes & 0x1feu) * exp2(float(word >> 27u) - 24.0);
    v = float3((axes.x & 1u) != 0u ? -v.x : v.x, (axes.y & 1u) != 0u ? -v.y : v.y, (axes.z & 1u) != 0u ? -v.z : v.z);
    float reach = length(v);
    return reach > max(motion_floor, 2e-5 * (1.0 + length(h))) && reach <= 4.0 ? -v : float3(0.0, 0.0, 0.0);
}

// What the thing at h (from the eye) that pixel p's reflection ray hit after
// `hit` metres moved by itself, from its place now to the last frame's: the
// motion of the ray-tracing instance the hit words name at p's texel, between
// its transform now and the last frame's (crate::rr_objects; Fidelity's
// instance_motion). 0 where the words are not bound, no ray is (ray_hit), or
// the move is none or beyond 4 m.
float3 instance_motion(int2 p, float3 h, float hit, bool layer)
{
    float3 moved = float3(0.0, 0.0, 0.0);
    [branch] if (words_pitch != 0u)
    {
        uint2 t;
        uint instance = ray_hit(p, hit, layer, t).x;
        [branch] if (instance < instance_pairs[0])
        {
            uint i = 4u + 24u * instance;
            float4 n0 = pair_row(i);
            float4 n1 = pair_row(i + 4u);
            float4 n2 = pair_row(i + 8u);
            float4 b0 = pair_row(i + 12u);
            float4 b1 = pair_row(i + 16u);
            float4 b2 = pair_row(i + 20u);
            // The point in the instance's own space: the transform's inverse
            // (its rows' cofactors) of h less its translation.
            float3 c0 = cross(n1.xyz, n2.xyz);
            float volume = dot(n0.xyz, c0);
            float3 offset = h - float3(n0.w, n1.w, n2.w);
            float3 local = (c0 * offset.x + cross(n2.xyz, n0.xyz) * offset.y + cross(n0.xyz, n1.xyz) * offset.z) / volume;
            float3 was = float3(dot(b0.xyz, local) + b0.w, dot(b1.xyz, local) + b1.w, dot(b2.xyz, local) + b2.w);
            float3 step = was + previous_eye() - h;
            float reach = length(step);
            if (abs(volume) > 1e-12 && reach > 1e-4 * (1.0 + length(h)) && reach <= 4.0)
                moved = step;
        }
    }
    return moved;
}

// A motion vector the output (RG16F) can hold: `v`, else the surface's own,
// else none. Tested as bits, which no fast math leaves out: a vector that is
// no number, or overflows a half, spoils Ray Reconstruction's history around it.
float2 motion_for_rr(float2 v, float2 own)
{
    if (all((asuint(v) & 0x7fffffffu) <= asuint(FAR)))
        return v;
    return all((asuint(own) & 0x7fffffffu) <= asuint(FAR)) ? own : float2(0.0, 0.0);
}

// A pixel's opaque surface: whether it is one (not the sky), its view distance, its position from the
// eye and its normal (the G-buffer's own).
struct Surface
{
    bool ok;
    float distance;
    float3 position;
    float3 normal;
};

Surface surface_at(int2 q)
{
    Surface s;
    s.distance = linear_depth(depth_in.Load(int3(q, 0)));
    s.ok = s.distance > 0.0;
    s.position = s.distance * ray_at((float2)q + 0.5);
    s.normal = oct24(normals_in.Load(int3(q, 0)));
    return s;
}

// How surely o is on c's surface, 0 to 1: o lies on c's plane (within 3%
// of c's distance, 5 cm at least) and faces as c does.
float alike(Surface c, Surface o)
{
    float off_plane = abs(dot(c.normal, o.position - c.position));
    float on_plane = saturate(1.0 - off_plane / max(0.03 * c.distance, 0.05));
    float facing = saturate((dot(c.normal, o.normal) - 0.8) / 0.2);
    return on_plane * facing;
}

// Where a point (from the eye) is on this frame's screen, in pixels, and its distance along the view;
// false behind the eye. ray_at's inverse.
bool current_pixel(float3 x, out float2 at, out float z)
{
    z = dot(camera_forward, x);
    bool ahead = z > 1e-4;
    float2 ndc = float2(dot(camera_right, x) * projection_x, dot(camera_up, x) * projection_y) / max(z, 1e-4);
    at = ahead ? float2(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y) * float2(width, height) : float2(0.0, 0.0);
    return ahead;
}

// From the last frame's eye through the point `at` (pixels) of its screen: one along its view
// (previous_pixel's inverse).
float3 previous_eye_ray(float2 at)
{
    float2 ndc = (at / float2(width, height) * 2.0 - 1.0) * float2(1.0, -1.0);
    return ndc.x / previous_projection.x * previous_right.xyz + ndc.y / previous_projection.y * previous_up.xyz
           + previous_forward.xyz;
}

// The title's motion vector at pixel p, in render pixels; none where it is no number.
float2 motion(int2 p)
{
    float2 v = vectors_in.Load(int3(p, 0)).xy * mv_scale;
    return all((asuint(v) & 0x7fffffffu) < 0x7f800000u) ? v : float2(0.0, 0.0);
}

// The last frame's distance along its view at the point `at` (in pixels)
// of its screen, from the history: between the four texels around the
// point (the screen's last ones repeated past its edge), perspective-correct
// (1/z: exact on a plane), where all four hold one (not the sky, known)
// within 5% of each other; 0 where they do not (an edge), the point is off
// the screen or there is no last frame. `span`: the least and the most of
// the four, where the distance is not 0.
float previous_distance(float2 at, out float2 span)
{
    float z = 0.0;
    span = float2(0.0, 0.0);
    float2 a = at - 0.5;
    int2 q = int2(floor(a));
    [branch] if ((flags & HISTORY) != 0u && all(at >= 0.0) && all(at < float2(width, height)))
    {
        int2 q0 = max(q, int2(0, 0));
        int2 q1 = min(q + 1, int2(width, height) - 1);
        float4 d = float4(previous_distance_in.Load(int3(q0, 0)), previous_distance_in.Load(int3(q1.x, q0.y, 0)),
                          previous_distance_in.Load(int3(q0.x, q1.y, 0)), previous_distance_in.Load(int3(q1, 0)));
        float lo = min(min(d.x, d.y), min(d.z, d.w));
        float hi = max(max(d.x, d.y), max(d.z, d.w));
        if (lo > 0.0 && hi <= 1.05 * lo)
        {
            float2 f = a - (float2)q;
            float4 w = float4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
            z = 1.0 / dot(w, 1.0 / d);
            span = float2(lo, hi);
        }
    }
    return z;
}

// What the thing seen at a pixel moved by itself since the last frame, in the world (from its place now
// to its last one): where its motion vector (`mv`, in pixels, at the pixel's centre `centre`) leads on the
// last frame's screen, at the distance the last frame had there (previous_distance), less its place `x`
// (from the eye). 0 where that is less than a pixel across the screen and nothing along the view: x's
// distance from the last frame's eye within the span of the four texels there, give or take 0.2% and a
// centimetre. Where the last frame has no distance there, or one further from x's than a frame's motion
// (10% and 30 cm), x's own: the motion across the view alone.
float3 moved_by_itself(float2 centre, float2 mv, float3 x)
{
    float3 moved = float3(0.0, 0.0, 0.0);
    float2 still;
    [branch] if (previous_pixel(x, still))
    {
        float z = dot(previous_forward.xyz, x) + previous_forward.w;
        float2 at = centre + mv;
        float2 shown = at - still;
        float2 span;
        float d = previous_distance(at, span);
        float t = z;
        bool deep = false;
        if (d > 0.0 && abs(d - z) <= 0.1 * z + 0.3)
        {
            t = d;
            float allowance = 0.002 * z + 0.01;
            deep = z < span.x - allowance || z > span.y + allowance;
        }
        if (dot(shown, shown) > 1.0 || deep)
            moved = previous_eye() + t * previous_eye_ray(at) - x;
    }
    return moved;
}

// What the thing at h (from the eye) moved by itself, where it is in view (`seen`): on the screen, at its
// own depth. 0 where it is not.
float3 own_motion(float3 h, out bool seen)
{
    seen = false;
    float3 moved = float3(0.0, 0.0, 0.0);
    float2 at;
    float z;
    bool ahead = current_pixel(h, at, z);
    [branch] if (ahead && all(at >= 0.0) && all(at < float2(width, height)))
    {
        int2 q = int2(at);
        Surface s = surface_at(q);
        // The ray-traced scene's shapes are not the drawn ones to the centimetre (other levels of
        // detail): 3%, 10 cm at least.
        seen = s.ok && abs(s.distance - z) <= 0.03 * z + 0.1;
        [branch] if (seen)
            moved = moved_by_itself((float2)q + 0.5, motion(q), s.position);
    }
    return moved;
}

// The surface at pixel q (surface_at), where it is on the screen and c's
// (alike).
bool on_surface(int2 q, Surface c, out Surface s)
{
    s.ok = false;
    s.distance = 0.0;
    s.position = c.position;
    s.normal = c.normal;
    bool on = false;
    [branch] if (all(q >= 0) && all(q < int2(width, height)))
    {
        s = surface_at(q);
        on = s.ok && alike(c, s) > 0.5;
    }
    return on;
}

// Below this (1/m, a radius of 20 m) a curvature is taken as none: the
// depth's own precision, two pixels apart, reads about that much on a plane.
static const float CURVE_FLAT = 0.05;

// The surface's normal curvature at c (1/m: above 0 where it bulges toward
// the eye) along the line through a and b (positions from the eye, on sides
// sa and sb of c: 1 or -1): the circle through c and both, its tilt at c
// free, so that a tilted normal (the normal maps' detail) cancels; exact on
// a sphere. Also the tangent direction measured (`along`, toward the side of
// 1). False where the pair spans too little.
bool circle(Surface c, float3 a, float3 b, float sa, float sb, out float k, out float3 along)
{
    float3 da = a - c.position;
    float3 db = b - c.position;
    float ha = dot(c.normal, da);
    float hb = dot(c.normal, db);
    float3 la = da - ha * c.normal;
    float3 lb = db - hb * c.normal;
    float ta = sa * length(la);
    float tb = sb * length(lb);
    float span = dot(da, da) * tb - dot(db, db) * ta;
    along = sa * la + sb * lb;
    bool spans = abs(span) > 0.01 * max(dot(da, da), dot(db, db)) * max(abs(ta), abs(tb));
    k = spans ? -2.0 * (ha * tb - hb * ta) / span : 0.0;
    return spans;
}

// The surface's normal curvature at pixel p (c) along the screen direction
// d (circle): from its depth two pixels to each side, else one, else one
// and two to one side (a silhouette, the screen's edge), where they are on
// c's surface; not from its normals, which carry the normal maps' detail (a
// rippled puddle is flat to it). False where it could not be measured.
bool directional(int2 p, Surface c, int2 d, out float k, out float3 along)
{
    k = 0.0;
    along = float3(0.0, 0.0, 0.0);
    Surface s2p;
    Surface s2m;
    bool b2p = on_surface(p + 2 * d, c, s2p);
    bool b2m = on_surface(p - 2 * d, c, s2m);
    // The pair, and their sides.
    float3 a = s2p.position;
    float3 b = s2m.position;
    float2 sides = float2(1.0, -1.0);
    bool paired = b2p && b2m;
    [branch] if (!paired)
    {
        Surface s1p;
        Surface s1m;
        bool b1p = on_surface(p + d, c, s1p);
        bool b1m = on_surface(p - d, c, s1m);
        paired = true;
        if (b1p && b1m)
        {
            a = s1p.position;
            b = s1m.position;
        }
        else if (b2p && b1p)
        {
            a = s1p.position;
            b = s2p.position;
            sides = float2(1.0, 1.0);
        }
        else if (b2m && b1m)
        {
            a = s1m.position;
            b = s2m.position;
            sides = float2(-1.0, -1.0);
        }
        else
            paired = false;
    }
    bool measured = false;
    if (paired)
        measured = circle(c, a, b, sides.x, sides.y, k, along);
    return measured;
}

// The surface around a pixel, for the mirror image's solve: a quadric,
// its height off the tangent plane -(L u^2 + 2 M u v + N v^2) / 2 at
// u t1 + v t2 (lmn: L, M, N), each principal curvature brought CURVE_FLAT
// nearer 0; and its normal curvatures across and down (`across`), each for
// the other where one is missing, 0 where both are.
struct Shape
{
    float3 t1;
    float3 t2;
    float3 lmn;
    float2 across;
};

// The surface around pixel p (c), from its normal curvatures across, down
// and along both diagonals (directional): least squares where three or
// more span the three terms, else L and N alone (two directions), else a
// sphere's (their mean).
Shape shape_at(int2 p, Surface c)
{
    Shape s;
    s.t1 = float3(0.0, 0.0, 0.0);
    bool based = false;
    float3x3 ata = (float3x3)0;
    float3 atk = float3(0.0, 0.0, 0.0);
    float rows = 0.0;
    float sum = 0.0;
    float2 across = float2(0.0, 0.0);
    bool2 got = bool2(false, false);
    [loop] for (int i = 0; i < 4; ++i)
    {
        int2 d = i == 0 ? int2(1, 0) : (i == 1 ? int2(0, 1) : (i == 2 ? int2(1, 1) : int2(1, -1)));
        float k;
        float3 along;
        bool measured = directional(p, c, d, k, along);
        if (i == 0)
        {
            across.x = k;
            got.x = measured;
        }
        else if (i == 1)
        {
            across.y = k;
            got.y = measured;
        }
        if (measured)
        {
            float3 t = along - dot(along, c.normal) * c.normal;
            if (!based)
            {
                s.t1 = t * rsqrt(max(dot(t, t), 1e-30));
                based = true;
            }
            float3 t2 = cross(c.normal, s.t1);
            float u = dot(t, s.t1);
            float v = dot(t, t2);
            float3 a = float3(u * u, 2.0 * u * v, v * v) / max(u * u + v * v, 1e-30);
            ata += float3x3(a * a.x, a * a.y, a * a.z);
            atk += a * k;
            rows += 1.0;
            sum += k;
        }
    }
    if (!got.x)
        across.x = got.y ? across.y : 0.0;
    if (!got.y)
        across.y = across.x;
    s.across = across;
    s.t2 = cross(c.normal, s.t1);
    float mean = rows > 0.0 ? sum / rows : 0.0;
    float3 lmn = float3(mean, 0.0, mean);
    float whole = determinant(ata);
    float two = ata[0][0] * ata[2][2] - ata[0][2] * ata[0][2];
    if (rows >= 3.0 && whole > 1e-4)
        lmn = float3(determinant(float3x3(atk, ata[1], ata[2])), determinant(float3x3(ata[0], atk, ata[2])),
                     determinant(float3x3(ata[0], ata[1], atk))) / whole;
    else if (rows >= 2.0 && two > 0.04)
        lmn = float3(ata[2][2] * atk.x - ata[0][2] * atk.z, 0.0, ata[0][0] * atk.z - ata[0][2] * atk.x) / two;
    // Each principal curvature CURVE_FLAT nearer 0, about the same axes.
    float middle = 0.5 * (lmn.x + lmn.z);
    float half_gap = 0.5 * (lmn.x - lmn.z);
    float radius = sqrt(half_gap * half_gap + lmn.y * lmn.y);
    float2 w = float2(middle + radius, middle - radius);
    w = sign(w) * max(abs(w) - CURVE_FLAT, 0.0);
    float2 turn = radius > 1e-8 ? float2(half_gap, lmn.y) / max(radius, 1e-8) : float2(1.0, 0.0);
    float m = 0.5 * (w.x + w.y);
    float h = 0.5 * (w.x - w.y);
    s.lmn = float3(m + h * turn.x, h * turn.y, m - h * turn.x);
    return s;
}

// A plane through c's point: a layer's surface (layer_at), whose neighbours'
// depths are of the surfaces behind it.
Shape flat_shape(Surface c)
{
    Shape s;
    float3 t = abs(c.normal.x) < 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0);
    t -= dot(t, c.normal) * c.normal;
    s.t1 = t * rsqrt(max(dot(t, t), 1e-30));
    s.t2 = cross(c.normal, s.t1);
    s.lmn = float3(0.0, 0.0, 0.0);
    s.across = float2(0.0, 0.0);
    return s;
}

// How far behind the surface the mirror image of a point `hit` metres in
// front of it stands, on a surface of curvature k (thin mirror: 1/hit -
// 1/image = -2k): `hit` on a plane, nearer on a bulge, farther in a hollow,
// at most twice `hit` (nearer the focus a hollow mirror turns the image).
float image_distance(float hit, float k)
{
    k = sign(k) * max(abs(k) - CURVE_FLAT, 0.0);
    return hit / max(1.0 + 2.0 * k * hit, 0.5);
}

// The solve's residual at the point `at` (in pixels) of the last frame's
// screen: from that frame's eye (`o`, from c's point, where the surface was
// then), along its ray through `at` to the surface's quadric (shape_at,
// about c's point, its normal there n), reflected there: what of `target`
// (from c's point) is off that reflected ray (`e`). False where the ray
// misses the quadric's plane or meets it behind the eye.
bool residual(float2 at, float3 o, float3 n, Shape s, float3 target, out float3 e)
{
    float3 d = normalize(previous_eye_ray(at));
    float dn = dot(d, n);
    float on = dot(o, n);
    bool meets = abs(dn) > 1e-6;
    float t = meets ? -on / dn : 0.0;
    [unroll] for (int i = 0; i < 3; ++i)
    {
        float3 y = o + t * d;
        float2 uv = float2(dot(y, s.t1), dot(y, s.t2));
        float h = -0.5 * (s.lmn.x * uv.x * uv.x + 2.0 * s.lmn.y * uv.x * uv.y + s.lmn.z * uv.y * uv.y);
        t = meets ? (h - on) / dn : 0.0;
    }
    float3 y = o + t * d;
    float2 uv = float2(dot(y, s.t1), dot(y, s.t2));
    float2 g = float2(s.lmn.x * uv.x + s.lmn.y * uv.y, s.lmn.y * uv.x + s.lmn.z * uv.y);
    float3 r = reflect(d, normalize(n + g.x * s.t1 + g.y * s.t2));
    float3 w = target - y;
    e = w - dot(w, r) * r;
    return meets && t > 0.0;
}

// The specular motion vector at pixel p, in the units of the title's motion vectors (Fidelity 1.7.2's
// specular_motion): its own vector there plus how far what it mirrors moved on the last frame's screen from
// the surface itself. The reflected thing is `hit` metres along the reflected ray, taken toward the surface
// as far as it is rough (Frostbite's specular dominant direction factor). On a plane its mirror image is
// projected; on a curved surface (shape_at: car bodies) Gauss-Newton steps find the point of the last
// frame's screen whose ray reflected into it. Both the surface and the thing may have moved by themselves:
// the thing by the trace's word (traced_motion), else
// by the title's vectors where they are in view, else by the ray-tracing instance `own_hit` names (the
// distance of this pixel's own ray of this frame, 0 for none).
// The title's vector where that is not known (no surface, behind the last eye). The title's vector at a
// `pane` is of the room behind it, on another depth: the pane's own point is taken instead, as if it kept
// its place (none behind the last eye). Without CURVED: a flat mirror, and instances' motion only.
// `traced`: the trace's word may say how the thing moved.
float2 specular_motion(int2 p, float z, float3 ray, float3 n, bool layer, bool pane, float roughness, float hit, float own_hit, bool traced)
{
    float2 centre = (float2)p + 0.5;
    float2 mv;
    [branch] if (pane)
    {
        float2 at;
        bool ahead = previous_pixel(z * ray, at);
        mv = ahead ? (at - centre) / mv_scale : float2(0.0, 0.0);
    }
    else
        mv = vectors_in.Load(int3(p, 0)).xy;
    mv = motion_for_rr(mv, float2(0.0, 0.0));
    float alpha = roughness * roughness;
    float smooth = saturate(1.0 - alpha);
    float follow = smooth * (sqrt(smooth) + alpha);
    float2 r = mv;
    [branch] if (z > 0.0 && follow > 0.0 && hit > 0.0)
    {
        bool curved = (flags & CURVED) != 0u;
        float3 dir = normalize(ray);
        Surface c;
        c.ok = true;
        c.distance = z;
        c.position = z * ray;
        c.normal = n;
        Shape shape;
        [branch] if (curved && !layer)
            shape = shape_at(p, c);
        else
            shape = flat_shape(c);
        // (A layer has no measured motion of its own: the vectors may be of what is behind it.)
        float3 surface = float3(0.0, 0.0, 0.0);
        [branch] if (curved && !layer)
            surface = moved_by_itself(centre, mv * mv_scale, c.position);
        // A distance borrowed from the rays around can place the mirror image, but names no object.
        float3 thing = float3(0.0, 0.0, 0.0);
        [branch] if (own_hit > 0.0 && own_hit < FAR && roughness < 0.5 && dot(n, dir) < 0.0)
        {
            float3 h = c.position + reflect(dir, n) * own_hit;
            bool seen = false;
            // (The trace's own word first, where there is one: of the point it hit, however little it moved.)
            [branch] if (traced && (flags & (layer ? LAYER_MOTION : OPAQUE_MOTION)) != 0u)
            {
                thing = traced_motion(p, h, own_hit, layer);
                seen = any(thing != 0.0);
            }
            [branch] if (!seen && curved && (!layer || (flags & LAYER_SEEN) != 0u))
                thing = own_motion(h, seen);
            [branch] if (!seen && (!layer || (flags & LAYER_OBJECTS) != 0u))
                thing = instance_motion(p, h, own_hit, layer);
        }
        float3 relative = thing - surface;
        float3 was = c.position + surface;
        float3 o = previous_eye() - was;
        float3 target = follow * (reflect(dir, n) * hit + relative);
        // Every place on the last frame's screen is taken from where the surface was (`from`), and the
        // title's vector added: what the vector holds beyond the camera's motion stays in.
        float2 from;
        bool known = previous_pixel(was, from);
        float2 beyond = float2(0.0, 0.0);
        bool planar = false;
        [branch] if (known && all(shape.lmn == 0.0))
        {
            // The eye's ray to the mirror image meets the plane where the reflection was seen: both the
            // eye and the thing on the same side of it, and not at a grazing angle.
            float3 image = reflect(target, n);
            float3 d = image - o;
            float dn = dot(d, n);
            float2 projected;
            bool ahead = previous_pixel(was + image, projected);
            planar = ahead && dot(o, n) * dot(target, n) > 0.0 && dn * dn > 1e-8 * dot(d, d);
            if (planar)
                beyond = projected - from;
        }
        [branch] if (known && !planar)
        {
            // The first guess: the mirror image at the distance the curvature across and down gives it.
            float3 mirrored = relative - 2.0 * dot(relative, n) * n;
            float2 image = float2(image_distance(hit, shape.across.x), image_distance(hit, shape.across.y));
            float2 to_x;
            float2 to_y;
            bool both = previous_pixel(was + follow * (dir * image.x + mirrored * (image.x / hit)), to_x);
            both = previous_pixel(was + follow * (dir * image.y + mirrored * (image.y / hit)), to_y) && both;
            [branch] if (both)
            {
                float2 guess = float2(to_x.x, to_y.y);
                float2 at = guess;
                float2 step = float2(0.0, 0.0);
                bool steady = true;
                [loop] for (int i = 0; i < 3 && steady; ++i)
                {
                    // The residual there, and half a pixel across and down.
                    float3 e;
                    float3 ex;
                    float3 ey;
                    bool meets = residual(at, o, n, shape, target, e);
                    meets = residual(at + float2(0.5, 0.0), o, n, shape, target, ex) && meets;
                    meets = residual(at + float2(0.0, 0.5), o, n, shape, target, ey) && meets;
                    float3 jx = 2.0 * (ex - e);
                    float3 jy = 2.0 * (ey - e);
                    float xx = dot(jx, jx);
                    float xy = dot(jx, jy);
                    float yy = dot(jy, jy);
                    float det = xx * yy - xy * xy;
                    float2 g = float2(dot(jx, e), dot(jy, e));
                    steady = meets && det > 1e-6 * (xx + yy) * (xx + yy);
                    step = steady ? -float2(yy * g.x - xy * g.y, xx * g.y - xy * g.x) / det : float2(0.0, 0.0);
                    steady = steady && dot(step, step) <= 64.0 * 64.0;
                    at += steady ? step : float2(0.0, 0.0);
                }
                // Settled: its last step under half a pixel; else the guess.
                bool solved = steady && dot(step, step) <= 0.25;
                beyond = (solved ? at : guess) - from;
            }
        }
        r = motion_for_rr(mv + beyond / mv_scale, mv);
    }
    return r;
}

#ifdef RR_TOKSVIG
// (local) Fidelity's Toksvig filter of the opaque guides (its rr/convert.hlsl `toksvig_guides`, adapted there
// from the plane-aware Toksvig filter of larp-huang 0.60.5; GPL-3.0-or-later): where the normals of a glossy
// surface vary from pixel to pixel (small shiny things, fine bumps), the guide normal goes toward their mean
// and the guide roughness is broadened by their spread, so Ray Reconstruction does not take each pixel's
// own sharp highlight for detail: that is the shimmer on dumbbells and hats. Never makes a pixel glossier.
// The four axial taps, then the four diagonal ones.
static const int2 TOKSVIG_AROUND[8] = {
    int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1),
    int2(-1, -1), int2(1, -1), int2(-1, 1), int2(1, 1)
};

void toksvig_guides(int2 p, float rz, inout float3 n, inout float roughness)
{
    float z = view_distance(rz);
    float3 ray = ray_at((float2)p + 0.5);
    float3 centre = z * ray;
    float tolerance = max(0.025, 0.015 * z);
    // Accumulate normal differences from the centre, whose weight is two.
    float3 delta_n = 0.0;
    float total = 2.0;
    [unroll] for (uint i = 0u; i < 8u; ++i)
    {
        int2 q = p + TOKSVIG_AROUND[i];
        if (any(q < 0) || q.x >= (int)width || q.y >= (int)height)
            continue;
        float depth = rz_of(depth_in[q]);
        if (!(depth > 0.0) || !(depth <= 1.0))
            continue;
        // Compare distance from the surface plane, not Z alone. At grazing
        // angles adjacent road pixels can be far apart along the view.
        float3 other = view_distance(depth) * ray_at((float2)q + 0.5);
        float plane_weight = saturate(1.0 - abs(dot(n, other - centre)) / tolerance);
        float4 nr = normals_in[q];
        if (!all(isfinite(nr)) || any(nr < 0.0) || !any(nr))
            continue;
        float3 normal = oct24(nr);
        float other_r = saturate(1.0 - nr.x);
        float dr = other_r - roughness;
        float facing = saturate((dot(n, normal) - 0.72) / 0.28);
        // Reject sharp changes in finish, even when two materials lie flat.
        float material = saturate((0.25 - abs(dr)) / 0.18);
        float weight = plane_weight * facing * material * (i < 4u ? 1.0 : 0.70710678);
        delta_n += weight * (normal - n);
        total += weight;
    }
    float3 mean_n = n + delta_n / total;
    float len = length(mean_n);
    float3 axis = mean_n / max(len, 1e-4);
    float variance = saturate((1.0 - len) / max(len, 0.25));
    // The neighbours' roughness only gates their normals: the centre's own is broadened by the spread of
    // the accepted normals, so a fine detail does not take the finish around it (Fidelity 1.7.0).
    float broadened = sqrt(saturate(roughness * roughness + 0.15 * max(variance - 0.01, 0.0)));
    float grazing = saturate((0.85 - abs(dot(axis, normalize(ray)))) / 0.55);
    float amount = RR_TOKSVIG * saturate((0.65 - roughness) / 0.20)
                 * max(0.96 * grazing, 0.85 * saturate(14.0 * variance));
    // Never make a rough pixel glossier. Keep an unchanged normal exact.
    if (amount > 0.0 && any(delta_n != 0.0))
        n = normalize(lerp(n, axis, amount));
    roughness = lerp(roughness, max(roughness, broadened), amount);
}
#endif

[RootSignature(LARP_RR_ROOT)]
[numthreads(8, 8, 1)]
void larp_rr_decode(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= width || id.y >= height)
        return;
    bool smv = (flags & SPECULAR_MV) != 0u;
    bool has_depth = (flags & DEPTH) != 0u;
    float raw_depth = has_depth ? depth_in[id.xy] : 0.0;
    float3 alb = albedo_in[id.xy].rgb;
    float4 t = normals_in[id.xy];
    float3 s = specular_in[id.xy].rgb;
    bool clear = !any(alb) && !any(t) && !any(s);
    // Water or glass in front of the G-buffer's surface or the sky: the pixel's surface is the layer's.
    Layer layer = no_layer(0.0);
    [branch] if (has_depth && (layers & (LAYER_WATER | LAYER_GLASS)) != 0u)
        layer = layer_at(int2(id.xy), rz_of(raw_depth));
    // The motion blur's: the title's as they are, but in glass (below).
    blur_mv_out[id.xy] = vectors_in.Load(int3(id.xy, 0)).xy;
    // For the next frame's motion: the opaque surface's, a layer or not.
    distance_out[id.xy] = has_depth ? linear_depth(raw_depth) : 0.0;
    if (clear && !layer.on)
    {
        // A clear texel has no surface. Use neutral diffuse albedo and no
        // specular or normal guide, also when these textures were used last frame.
        albedo_out[id.xy] = float4(0.5, 0.5, 0.5, 1.0);
        normal_roughness_out[id.xy] = 0.0;
        specular_out[id.xy] = float4(0.0, 0.0, 0.0, 1.0);
        hit_distance_out[id.xy] = 64.0;
        // Nothing reflects there: the sky's own motion.
        if (smv)
            specular_mv_out[id.xy] = motion_for_rr(vectors_in.Load(int3(id.xy, 0)).xy, float2(0.0, 0.0));
        return;
    }
    alb = float3(valid_sample(alb.x, 0.0), valid_sample(alb.y, 0.0), valid_sample(alb.z, 0.0));
    if (!all(isfinite(t)) || any(t < 0.0))
        t = float4(0.0, 0.0, 8.0 / 255.0, 128.0 / 255.0); // Rough surface, normal near +Z.
    float3 normal = oct24(t);
    float rough = saturate(1.0 - t.x); // Red holds smoothness.
    s = saturate(float3(valid_sample(s.x, 0.0), valid_sample(s.y, 0.0), valid_sample(s.z, 0.0)));
    float3 squared = s * s;
    float3 f0 = squared * (2.0 - squared);
    if (layer.on)
    {
        normal = layer.normal;
        rough = layer.roughness;
        f0 = (float3)layer.f0;
        // Over the sky, the sky's albedo.
        if (clear)
            alb = float3(0.5, 0.5, 0.5);
    }
    // The specular motion takes the surface as it is, not as the filter below broadens it.
    float3 own_normal = normal;
    float own_rough = rough;
#ifdef RR_TOKSVIG
    // (local) Opaque surfaces only, and only glossy ones (Fidelity's test).
    [branch] if (has_depth && !layer.on && rough < 0.65)
        toksvig_guides(int2(id.xy), rz_of(raw_depth), normal, rough);
#endif
    float3 view_ray = ray_at(float2(id.xy) + 0.5);
    float3 ray = normalize(view_ray);
    float3 specular = environment_brdf(f0, rough * rough, dot(normal, -ray));
    // Behind a reflecting pane the room's diffuse albedo darkened (beer), so that Ray
    // Reconstruction is less likely to rebuild the room's edges over the reflection.
    if (layer.glass)
    {
        float fresnel = saturate(max(specular.r, max(specular.g, specular.b)));
        alb *= saturate(1.0 - saturate(fresnel * 2.5 + 0.35 * (1.0 - rough)));
    }
    albedo_out[id.xy] = float4(alb, 1.0);
    normal_roughness_out[id.xy] = float4(normal, rough);
    specular_out[id.xy] = float4(specular, 1.0);

    // The hit distance (after rickestrickster/larp's `DLSSD.SpecularHitDistance` fill, GPL-3.0): rough
    // surfaces (roughness 0.48 and up) hold a steady 64 m, so wide stochastic rays shimmer no history away;
    // glossy ones take a 5x5 harmonic mean of the active hit-distance snapshot around them, neighbours on another
    // depth left out (a linear-depth step over 4 %), faded in from 0.48 to 0.36. A layer takes its own rays'
    // distance, faded alike. The specular motion vectors take the mean unfaded (FAR beyond 64 m or unknown).
    float hit = 64.0;
    float mirror_hit = 0.0;
    float own_hit = 0.0; // this pixel's own ray's of this frame, 0 for none
    float zc = has_depth ? linear_depth(raw_depth) : 0.0;
    [branch] if (layer.on)
    {
        bool own;
        float d = layer_distance(int2(id.xy), layer.glass, normal, own);
        if (d > 0.0)
        {
            hit = lerp(64.0, clamp(d, 0.12, 64.0), saturate((0.48 - rough) / 0.12));
            mirror_hit = d;
            own_hit = own ? d : 0.0;
        }
        zc = view_distance(layer.rz);
    }
    else if ((flags & HIT) != 0u && (rough < 0.48 || smv) && hit_width > 0u && hit_height > 0u)
    {
        bool mirror = (flags & HIT_MIRROR) != 0u;
        int2 hit_max = int2(int(hit_width) - 1, int(hit_height) - 1);
        int2 full_max = int2(int(width) - 1, int(height) - 1);
        float2 uv = (float2(id.xy) + 0.5) / float2(width, height);
        int2 hc = clamp(int2(floor(uv * float2(hit_width, hit_height))), int2(0, 0), hit_max);
        float eps = zc > 0.0 ? max(zc * 0.04, 0.08) : 1e9;
        // A ray's own distance is stored below 0, one taken from the rays around it above.
        float centre_hit = hit_in.Load(int3(hc, 0)).x;
        if (isfinite(centre_hit) && centre_hit < 0.0)
        {
            own_hit = -centre_hit;
            if (own_hit < FAR && mirror)
                own_hit = zc > 0.0 ? max(own_hit - zc, 0.0) : 0.0;
        }
        float inv_sum = 0.0;
        float w_sum = 0.0;
        [unroll] for (int dy = -2; dy <= 2; ++dy)
        {
            [unroll] for (int dx = -2; dx <= 2; ++dx)
            {
                int2 q = clamp(hc + int2(dx, dy), int2(0, 0), hit_max);
                float raw = hit_in.Load(int3(q, 0)).x;
                float d = abs(raw);
                if (!isfinite(raw) || d <= 0.001)
                    continue;
                float w = (dx == 0 && dy == 0) ? 3.0 : 1.0 / (1.0 + 0.5 * float(dx * dx + dy * dy));
                bool tested = has_depth && zc > 0.0 && (dx != 0 || dy != 0);
                [branch] if (tested || mirror)
                {
                    int2 dq = clamp(int2(((2u * uint2(q) + 1u) * uint2(width, height) - 1u) / (2u * uint2(hit_width, hit_height))), int2(0, 0), full_max);
                    float zq = has_depth ? linear_depth(depth_in.Load(int3(dq, 0))) : 0.0;
                    if (tested && (zq <= 0.0 || abs(zq - zc) > eps))
                        continue;
                    // The full-grid resolve: the surface's view depth plus the ray's length, so the hit distance
                    // is what is left without the depth. Times the view ray's length per unit of depth, as it
                    // was here, came out too long toward the screen's edges (Fidelity 1.7.0's mirror_distance,
                    // measured there against the trace's own ray length).
                    [branch] if (mirror)
                    {
                        if (d >= FAR)
                            d = FAR;
                        else if (zq > 0.0)
                            d = d - zq;
                        else
                            d = 0.0;
                        if (!(d > 1e-3))
                            continue;
                    }
                }
                inv_sum += w / clamp(d, 0.12, 64.0);
                w_sum += w;
            }
        }
        if (inv_sum > 0.0)
        {
            float mean = clamp(w_sum / inv_sum, 0.12, 64.0);
            if (rough < 0.48)
                hit = lerp(64.0, mean, saturate((0.48 - rough) / 0.12));
            mirror_hit = mean >= 63.9 ? FAR : mean;
        }
    }
    hit_distance_out[id.xy] = hit;
    [branch] if (smv)
    {
        bool pane = layer.glass && layer.rz != rz_of(raw_depth);
        // (One call in a loop: the function written out twice would double the time its compiling takes.)
        uint calls = layer.glass && (flags & LAYER_MOTION) != 0u ? 2u : 1u;
        float2 mirrored = float2(0.0, 0.0);
        [loop] for (uint call = 0u; call < calls; ++call)
        {
            mirrored = specular_motion(int2(id.xy), zc, view_ray, own_normal, layer.on, pane, own_rough,
                                       mirror_hit > 0.0 ? mirror_hit : FAR, own_hit, call == 0u);
            [branch] if (call == 0u)
                specular_mv_out[id.xy] = mirrored;
        }
        // The blur without what the trace's word says: it runs over the finished picture, where a pane also shows
        // the room behind it and what sticks on it, and would drag them along with a car that passes in it.
        if (layer.glass)
            blur_mv_out[id.xy] = mirrored;
    }
}
"#;

fn source() -> String {
    let toksvig = toksvig_strength();
    let define = if toksvig > 0.0 { format!("#define RR_TOKSVIG {toksvig:.4}\n") } else { String::new() };
    format!("#define LARP_RR_ROOT \"{ROOT}\"\n{define}{SOURCE}")
}

/// (local, from Fidelity's `rr/convert.rs`) `LARP_RR_TOKSVIG`: the strength of the Toksvig filter of
/// the opaque guides (`toksvig_guides` in [`SOURCE`]): unset, `on` or `true` 1, `off` or `false` 0
/// (the filter is left out of the pass), else a number held to 0..1. One strength a process.
fn toksvig_strength() -> f32 {
    static STRENGTH: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STRENGTH.get_or_init(|| toksvig_strength_of(&std::env::var("LARP_RR_TOKSVIG").unwrap_or_default()))
}

fn toksvig_strength_of(value: &str) -> f32 {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "on" | "true" => 1.0,
        "off" | "false" => 0.0,
        word => match word.parse::<f32>() {
            Ok(x) if x.is_finite() => x.clamp(0.0, 1.0),
            _ => {
                tracing::warn!("RR: invalid LARP_RR_TOKSVIG, using 1.0");
                1.0
            }
        },
    }
}

/// The compiled pass.
struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

/// The pass once it is made; the first ask starts making it on a thread of
/// its own (until then the upscaling falls back to Super Resolution), and a
/// pass that fails to make stays absent (said once).
static MADE: OnceLock<Option<Pass>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);

fn pass() -> Option<&'static Pass> {
    if let Some(made) = MADE.get() {
        return made.as_ref();
    }
    if !STARTED.swap(true, Ordering::AcqRel) {
        let spawned = std::thread::Builder::new()
            .name("larp-rr-decode-compile".into())
            .spawn(|| {
                let _ = MADE.set(make());
            });
        if spawned.is_err() {
            let _ = MADE.set(None);
        }
    }
    None
}

/// Starts making the pass (the upscaler was set to ray reconstruction).
pub(crate) fn prepare() {
    let _ = pass();
}

/// Whether the pass is made.
pub(crate) fn ready() -> bool {
    pass().is_some()
}

/// Whether background compilation finished and permanently failed.
pub(crate) fn failed() -> bool {
    MADE.get().is_some_and(Option::is_none)
}

/// Retires cached RR decode output textures through the host GPU fence when
/// the last upscaler context is destroyed (reclaiming up to ~215 MiB at 4K).
pub(crate) fn clear() {
    if let Some(old) = OUTPUTS.lock().unwrap_or_else(|e| e.into_inner()).take() {
        crate::host::retire(old);
    }
    forget_camera();
    // (Lists that read ours hold it.)
    *BLUR.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn make() -> Option<Pass> {
    let host = crate::host::host()?;
    let code = match crate::host::compile(&source(), s!("larp_rr_decode"), s!("cs_5_1")) {
        Ok(code) => code,
        Err(e) => {
            tracing::warn!(error = %e, "DLSS Ray Reconstruction: the guide decode shader did not compile");
            return None;
        }
    };
    // SAFETY: the code's own bytes, the root signature inside it; plain creations.
    let made = unsafe {
        host.device
            .CreateRootSignature::<ID3D12RootSignature>(0, &code)
            .and_then(|root| {
                let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                };
                let pso = host
                    .device
                    .CreateComputePipelineState::<ID3D12PipelineState>(&desc)?;
                Ok(Pass { root, pso })
            })
    };
    match made {
        Ok(pass) => {
            tracing::info!("DLSS Ray Reconstruction: the guide decode pass is made");
            Some(pass)
        }
        Err(e) => {
            tracing::warn!(error = %e, "DLSS Ray Reconstruction: the guide decode pass was not made");
            None
        }
    }
}

/// Our outputs at a size: albedo, normals with roughness, specular albedo.
/// Every list that names them holds a share until it has run.
pub(crate) struct Outputs {
    size: [u32; 2],
    pub albedo: ID3D12Resource,
    pub normal_roughness: ID3D12Resource,
    pub specular: ID3D12Resource,
    /// The reflections' hit distance in metres (R16F; `DLSSD.SpecularHitDistance`, `crate::rrhit`).
    pub hit_distance: ID3D12Resource,
    /// The specular motion vectors (RG16F, in the title's motion vectors'
    /// units; `GBuffer.SpecularMvec`), written only where
    /// [`Recorded::specular_mv`] says so.
    pub specular_mv: ID3D12Resource,
    /// The title's motion vectors for its motion blur (RG16F), in glass those of what it mirrors ([`blur_motion`]).
    blur_mv: ID3D12Resource,
    /// The surfaces' distance along the view (R32F), this frame's and the
    /// last one's by turns, and whose turn it is.
    distances: [ID3D12Resource; 2],
    turn: Mutex<Turn>,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Outputs {}
// SAFETY: as above.
unsafe impl Sync for Outputs {}

/// Which of the two distance textures a frame writes, and whether the other
/// holds the frame before's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turn {
    frame: u64,
    write: usize,
    follows: bool,
}

impl Turn {
    /// The turn of a pass in render frame `frame`: a second one in a frame
    /// writes and reads what the first did. Frame 0 is not counted: nothing
    /// is known of the one before.
    fn next(self, frame: u64) -> Self {
        if frame > 0 && frame == self.frame {
            return self;
        }
        let follows = self.frame > 0 && self.frame.checked_add(1) == Some(frame);
        Self { frame, write: 1 - self.write, follows }
    }
}

static OUTPUTS: Mutex<Option<Arc<Outputs>>> = Mutex::new(None);

/// The title's `CS_MotionBlurDownSampleWithVBD`, the first program of its motion blur, and where it reads the motion
/// vectors: root table 1, dword 8 (t74).
pub(crate) const BLUR_PROGRAM: &str = "51e19585b4753814";
pub(crate) const BLUR_VECTORS: (usize, u32) = (1, 8);

/// The motion vectors the pass read last, and ours made from them.
struct Blur {
    frame: u64,
    title: ID3D12Resource,
    ours: ID3D12Resource,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Blur {}

static BLUR: Mutex<Option<Blur>> = Mutex::new(None);

/// The vectors for the title's motion blur in place of `title`, which has at glass the pane's own (the title draws them
/// in: `PS_AlphaVelocityDepthResolve`): what a pane mirrors was blurred as if painted on it, and what moves in it by
/// itself not at all. Ours have the mirrored thing's there. Only for the picture the guide pass read, this frame or
/// the last (the blur's list may be recorded before the pass's; it runs after). `blur_glass 0` in the live folder's
/// `switch.txt` leaves the title's.
pub(crate) fn blur_motion(title: &ID3D12Resource) -> Option<ID3D12Resource> {
    if crate::live::switch("blur_glass") == Some(0) {
        return None;
    }
    let blur = BLUR.lock().unwrap_or_else(|e| e.into_inner());
    let blur = blur.as_ref().filter(|b| crate::frame::current().saturating_sub(b.frame) <= 1)?;
    // The blur's program reads by shares of the whole picture: one of another size (the title's with room to spare around
    // the render size) would be read in the wrong places.
    // SAFETY: plain queries of live textures.
    let [of_title, of_ours] = [title, &blur.ours].map(|t| unsafe { t.GetDesc() });
    let (same, fits) = (blur.title == *title, of_title.Width == of_ours.Width && of_title.Height == of_ours.Height);
    static SAID: [std::sync::atomic::AtomicBool; 4] = [const { std::sync::atomic::AtomicBool::new(false) }; 4];
    if !SAID[usize::from(same) * 2 + usize::from(fits)].swap(true, Ordering::Relaxed) {
        tracing::info!(same, fits, "Ray Reconstruction: vectors of ours for the motion blur, where `same` and `fits` (said once each way)");
    }
    (same && fits).then(|| blur.ours.clone())
}

/// The blur's list was given ours (`crate::draw`): said once.
pub(crate) fn blur_given() {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        tracing::info!("Ray Reconstruction: the motion blur reads our vectors (said once)");
    }
}
struct Heaps(Vec<ID3D12DescriptorHeap>);
// SAFETY: as above.
unsafe impl Send for Heaps {}
static HEAP_LIST: Mutex<Heaps> = Mutex::new(Heaps(Vec::new()));
static NEXT_HEAP: AtomicUsize = AtomicUsize::new(0);

fn output(device: &ID3D12Device, size: [u32; 2]) -> Result<ID3D12Resource, &'static str> {
    output_as(device, size, DXGI_FORMAT_R16G16B16A16_FLOAT)
}

fn output_as(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Result<ID3D12Resource, &'static str> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe {
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, READ, None, &mut made)
    }
    .map_err(|_| "no texture for the decoded guides")?;
    let made = made.ok_or("no texture for the decoded guides")?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
    Ok(made)
}

/// A G-buffer target's format as the pass views it: its bytes as they are,
/// or decoded from sRGB for `srgb` (the albedo bound sRGB).
fn view_format(format: DXGI_FORMAT, srgb: bool) -> DXGI_FORMAT {
    match format {
        // (A UNORM texture cannot be viewed sRGB, nor bound so.)
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB if srgb => {
            DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        }
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => {
            DXGI_FORMAT_R8G8B8A8_UNORM
        }
        other => other,
    }
}

/// The title's motion vectors as the specular motion vectors take them: the
/// dispatch's texture (its host copy, readable: `dlss::input_resource`), its
/// `MV.Scale` (a value's render pixels) and whether it is at the output's
/// size (`FFX_DISPLAY_RESOLUTION_MV`: then none are made).
pub(crate) struct Vectors<'a> {
    pub texture: &'a ID3D12Resource,
    pub scale: [f32; 2],
    pub at_output: bool,
}

/// What [`record_with`] may also take; each part absent leaves the pass as
/// [`record`] runs it.
#[derive(Default)]
pub(crate) struct Extra<'a> {
    /// For the specular motion vectors.
    pub vectors: Option<Vectors<'a>>,
    /// The water and the glass of this dispatch (`crate::rr_layers::found`).
    pub layers: Option<&'a crate::rr_layers::Found>,
    /// The upscaler's history restarts this frame (a cut): no last camera.
    pub reset: bool,
}

/// What a recorded pass made.
pub(crate) struct Recorded {
    pub outputs: Arc<Outputs>,
    /// A hit distance snapshot was read (`DLSSD.SpecularHitDistance` may be bound).
    pub has_hit: bool,
    /// The specular motion vectors were written (`GBuffer.SpecularMvec` may be bound).
    pub specular_mv: bool,
}

/// Records the decode of `inputs` (host textures of the albedo, normals and
/// specular targets, in a state a compute shader reads) into `list` for a
/// `size` scene. Leaves the list's heaps, root signature and pipeline
/// changed: the caller restores the title's state. The outputs are in
/// [`READ`] and held by `list`. As before Foxhound's improvements: no
/// specular motion vectors, no layers (see [`record_with`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    list: &crate::host::HostList,
    inputs: [&ID3D12Resource; 3],
    albedo_srgb: bool,
    size: [u32; 2],
    depth: Option<&ID3D12Resource>,
    planes: [f32; 2],
    depth_inverted: bool,
    camera: &[[[f32; 4]; 4]; 2],
) -> Result<(Arc<Outputs>, bool), &'static str> {
    record_with(list, inputs, albedo_srgb, size, depth, planes, depth_inverted, camera, &Extra::default())
        .map(|r| (r.outputs, r.has_hit))
}

/// Evaluations given the specular motion vectors, and those that asked for
/// them (motion vectors given) without (for the log).
static SPECULAR_MV_MADE: AtomicU64 = AtomicU64::new(0);
static SPECULAR_MV_MISSED: AtomicU64 = AtomicU64::new(0);

/// As [`record`], with what `extra` gives: the specular motion vectors
/// (with the motion vectors, the depth and this frame's camera and the last
/// one's), the water and glass layers, the snapshot's kind.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_with(
    list: &crate::host::HostList,
    inputs: [&ID3D12Resource; 3],
    albedo_srgb: bool,
    size: [u32; 2],
    depth: Option<&ID3D12Resource>,
    planes: [f32; 2],
    depth_inverted: bool,
    camera: &[[[f32; 4]; 4]; 2],
    extra: &Extra<'_>,
) -> Result<Recorded, &'static str> {
    let pass = pass().ok_or("the guide decode pass is not made (yet)")?;
    let host = crate::host::host().ok_or("no host device")?;
    let device = &host.device;
    let outputs = {
        let mut slot = OUTPUTS.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref().filter(|o| o.size == size) {
            Some(o) => o.clone(),
            None => {
                let made = Arc::new(Outputs {
                    size,
                    albedo: output(device, size)?,
                    normal_roughness: output(device, size)?,
                    specular: output(device, size)?,
                    hit_distance: output_as(device, size, DXGI_FORMAT_R16_FLOAT)?,
                    specular_mv: output_as(device, size, DXGI_FORMAT_R16G16_FLOAT)?,
                    blur_mv: output_as(device, size, DXGI_FORMAT_R16G16_FLOAT)?,
                    distances: [
                        output_as(device, size, DXGI_FORMAT_R32_FLOAT)?,
                        output_as(device, size, DXGI_FORMAT_R32_FLOAT)?,
                    ],
                    turn: Mutex::new(Turn::default()),
                });
                // The old ones go once the lists that named them have run.
                *slot = Some(made.clone());
                made
            }
        }
    };
    let heap = {
        let mut heaps = HEAP_LIST.lock().unwrap_or_else(|e| e.into_inner());
        while heaps.0.len() < HEAPS {
            // SAFETY: plain creation.
            let made = unsafe {
                device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: VIEWS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
            };
            heaps
                .0
                .push(made.map_err(|_| "no descriptor heap for the guide decode")?);
        }
        heaps.0[NEXT_HEAP.fetch_add(1, Ordering::Relaxed) % HEAPS].clone()
    };
    // The reflections' hit distance (`crate::rrhit`), newest snapshot, and the depth it is filtered by.
    let hit = crate::rrhit::newest().filter(|h| h.size[0] > 0 && h.size[1] > 0);
    let has_hit = hit.is_some();
    // GI Ultra: the mirror image's view depth at each pixel (`crate::rrhit::Kind`), read a texel a pixel.
    let mirror = hit.as_ref().is_some_and(|h| matches!(h.kind, crate::rrhit::Kind::MirrorDepth));
    let hit_size = hit.as_ref().map_or([0, 0], |h| {
        if mirror { [h.size[0].min(size[0]), h.size[1].min(size[1])] } else { h.size }
    });
    let hit_format = hit.as_ref().map_or(DXGI_FORMAT_R16G16B16A16_FLOAT, |h| h.format);
    let depth_format = depth.and_then(|d| {
        // SAFETY: a live texture's description.
        let desc = unsafe { d.GetDesc() };
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
            || desc.DepthOrArraySize != 1
            || desc.SampleDesc.Count != 1
            || (desc.Flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE) != D3D12_RESOURCE_FLAG_NONE
            || desc.Width < u64::from(size[0])
            || desc.Height < size[1]
        {
            return None;
        }
        depth_view_format(desc.Format)
    });
    // The title can pass its two planes reversed along with its depth (Amelo32/larp's fix).
    let ordered_planes = depth_planes(planes);
    let depth = depth.filter(|_| depth_format.is_some() && ordered_planes.is_some());
    let [near, far] = ordered_planes.unwrap_or([1.0, 1.0]);
    // The last frame's camera: kept every frame whatever else is given.
    let previous = previous_camera(crate::frame::current(), camera, extra.reset);
    // The motion vectors at the render size, readable, with a usable scale.
    let vectors = extra.vectors.as_ref().and_then(|v| {
        let scale = v.scale.map(|s| if s == 0.0 { 1.0 } else { s });
        if v.at_output || !scale.iter().all(|s| s.is_finite()) {
            return None;
        }
        // SAFETY: a live texture's description.
        let desc = unsafe { v.texture.GetDesc() };
        let fits = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && desc.SampleDesc.Count == 1
            && desc.Width >= u64::from(size[0])
            && desc.Height >= size[1];
        let format = vectors_view_format(desc.Format).filter(|_| fits)?;
        Some((v.texture, format, scale))
    });
    let previous_words = previous.and_then(|before| previous_constants(camera, &before));
    let specular_mv = specular_motion(depth.is_some(), vectors.is_some(), previous_words.is_some());
    if extra.vectors.is_some() {
        let counter = if specular_mv { &SPECULAR_MV_MADE } else { &SPECULAR_MV_MISSED };
        let n = counter.fetch_add(1, Ordering::Relaxed);
        if n == 0 {
            tracing::info!(
                made = specular_mv,
                depth = depth.is_some(),
                vectors = vectors.is_some(),
                last_camera = previous_words.is_some(),
                "DLSS Ray Reconstruction: specular motion vectors (GBuffer.SpecularMvec) {} (said once each way)",
                if specular_mv { "made" } else { "not made this frame" }
            );
        }
    }
    let layers = extra.layers;
    let water = layers.and_then(|l| l.water.as_ref());
    let glass = layers.and_then(|l| l.glass.as_ref());
    // The layers are read only with the depth (`layer_at` compares theirs with it).
    let (water, glass) = if depth.is_some() { (water, glass) } else { (None, None) };
    let turn = {
        let mut turn = outputs.turn.lock().unwrap_or_else(|e| e.into_inner());
        *turn = turn.next(crate::frame::current());
        *turn
    };
    let (distance, last_distance) = (&outputs.distances[turn.write], &outputs.distances[1 - turn.write]);
    let curved = specular_mv && crate::live::switch("smv_curve") != Some(0);
    let flags = (u32::from(has_hit) * HIT)
        | (u32::from(depth_inverted) * DEPTH_INVERTED)
        | (u32::from(depth.is_some()) * DEPTH)
        | (u32::from(mirror) * HIT_MIRROR)
        | (u32::from(specular_mv) * SPECULAR_MV)
        | (u32::from(turn.follows && !extra.reset) * HISTORY)
        | (u32::from(curved) * CURVED)
        | match crate::live::switch("smv_glass").unwrap_or(1) {
            0 => 0,
            1 => LAYER_SEEN,
            _ => LAYER_SEEN | LAYER_OBJECTS,
        }
        | motion_flags(crate::rr_objects::motion_wanted());
    let mut words = [0u32; CONSTANTS];
    words[..7].copy_from_slice(&[
        size[0],
        size[1],
        flags,
        near.to_bits(),
        far.to_bits(),
        hit_size[0],
        hit_size[1],
    ]);
    words[7] = motion_floor(&eye_of(&camera[0])).to_bits();
    words[8..20].copy_from_slice(&camera_constants(camera));
    if specular_mv && let (Some(rows), Some((_, _, scale))) = (previous_words, vectors) {
        words[20..34].copy_from_slice(&rows);
        words[34..36].copy_from_slice(&scale.map(f32::to_bits));
    }
    words[36..38].copy_from_slice(&layer_words(
        water.map(|w| (w.rays.is_some(), w.bias)),
        glass.map(|g| g.rays.is_some()),
        crate::rr_rays::water_seeded(),
    ));
    // The water's roughness bias copied on the card (`crate::rr_layers::markers`).
    let bias = water.and_then(|w| w.capture).and_then(|c| crate::rr_layers::markers().map(|m| (c, &m.buffer)));
    words[40] = bias.map_or(0, |((_, ticket), _)| ticket);
    // The reflected objects' motion, for the specular motion vectors: its
    // passes run here, ahead of the pass (they set the list's compute
    // bindings: ours are set after).
    let objects = specular_mv
        .then(|| {
            let step = previous.map(|before| eye_step(camera, &before));
            crate::rr_objects::prepare(list, size, crate::frame::current(), crate::rr_core::generation(), step)
        })
        .flatten();
    words[38..40].copy_from_slice(&objects.as_ref().map_or([0, 0], |b| [b.pitch, b.shift]));
    let outs = [
        &outputs.albedo,
        &outputs.normal_roughness,
        &outputs.specular,
        &outputs.hit_distance,
        &outputs.specular_mv,
        distance,
        &outputs.blur_mv,
    ];
    let out_formats = [
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16_FLOAT,
        DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R16G16_FLOAT,
    ];
    // Where each is in the table: the two buffers are u5 and u6.
    let out_slots = [0, 1, 2, 3, 4, 7, BLUR_SLOT as usize];
    let l = &list.list;
    // SAFETY: an open list; views of live textures (or null views, which
    // read zero) in a heap no frame in flight reads (taken in turn); the
    // outputs go from READ to unordered access and back around the dispatch.
    unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
            as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: cpu.ptr + i * step,
        };
        for (i, input) in inputs.iter().enumerate() {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: view_format(input.GetDesc().Format, i == 0 && albedo_srgb),
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV {
                        MipLevels: 1,
                        ..Default::default()
                    },
                },
            };
            device.CreateShaderResourceView(Some(*input), Some(&desc), at(i));
        }
        let srv = |format: DXGI_FORMAT| D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        let view = |resource: Option<&ID3D12Resource>, format: DXGI_FORMAT, i: usize| {
            device.CreateShaderResourceView(resource, Some(&srv(format)), at(i));
        };
        // t3 the hit distance snapshot, t4 the depth, t5 the motion vectors.
        view(hit.as_ref().map(|h| &h.texture), hit_format, 3);
        view(depth, depth_format.unwrap_or(DXGI_FORMAT_R32_FLOAT), 4);
        view(vectors.map(|(t, _, _)| t), vectors.map_or(DXGI_FORMAT_R16G16_FLOAT, |(_, f, _)| f), 5);
        // t6-t12 the layers (held by the list: `crate::rr_layers::found`).
        view(water.map(|w| &w.surface), DXGI_FORMAT_R8G8B8A8_UNORM, 6);
        view(water.map(|w| &w.depth), water.map_or(DXGI_FORMAT_R32_FLOAT, |w| w.depth_format), 7);
        view(water.map(|w| &w.distance), DXGI_FORMAT_R16G16_FLOAT, 8);
        view(water.and_then(|w| w.rays.as_ref()), DXGI_FORMAT_R32_UINT, 9);
        view(glass.map(|g| &g.layer), DXGI_FORMAT_R32G32_UINT, 10);
        view(glass.map(|g| &g.distance), DXGI_FORMAT_R16G16_FLOAT, 11);
        view(glass.and_then(|g| g.rays.as_ref()), DXGI_FORMAT_R32_UINT, 12);
        // t13 the water's roughness bias: its slot's two words.
        let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_UINT,
            ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_SRV {
                    FirstElement: bias.map_or(0, |((index, _), _)| 2 * u64::from(index)),
                    NumElements: 2,
                    StructureByteStride: 0,
                    Flags: D3D12_BUFFER_SRV_FLAG_NONE,
                },
            },
        };
        device.CreateShaderResourceView(bias.map(|(_, buffer)| buffer), Some(&desc), at(13));
        // t14 the last frame's distances (read only with HISTORY).
        view(Some(last_distance), DXGI_FORMAT_R32_FLOAT, 14);
        for ((out, format), slot) in outs.iter().zip(out_formats).zip(out_slots) {
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_UAV {
                        MipSlice: 0,
                        PlaneSlice: 0,
                    },
                },
            };
            device.CreateUnorderedAccessView(
                Some(*out),
                None::<&ID3D12Resource>,
                Some(&desc),
                at(SRVS as usize + slot),
            );
        }
        // u5 the hit words, u6 the pairs: words of structured buffers (a
        // null view of one word where not read). The words' host copy is a
        // buffer the title's trace writes, in a state a UAV reads
        // (`crate::shadow`); the pairs rest as UAVs (`crate::rr_objects`).
        let words_view = |k: usize| objects.as_ref().and_then(|b| b.words.get(k)).map(|(b, first, count)| (b, *first, *count));
        let pairs_view = objects.as_ref().map(|b| (&b.pairs, 0u64, crate::rr_objects::PAIR_WORDS));
        // (u8 and u9: the frame's other traces' words.)
        for (slot, buffer) in [(5, words_view(0)), (6, pairs_view), (8, words_view(1)), (9, words_view(2))] {
            let i = SRVS as usize + slot;
            let (first, count) = buffer.map_or((0, 1), |(_, first, count)| (first, count));
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_UAV {
                        FirstElement: first,
                        NumElements: count,
                        StructureByteStride: 4,
                        CounterOffsetInBytes: 0,
                        Flags: D3D12_BUFFER_UAV_FLAG_NONE,
                    },
                },
            };
            device.CreateUnorderedAccessView(buffer.map(|(b, ..)| b), None::<&ID3D12Resource>, Some(&desc), at(i));
        }
        // u10 to u12 how far what each trace hit moved, resting as UAVs (null where it was not asked).
        for k in 0..crate::rr_objects::TRACES {
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_R32_UINT,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            let motion = objects.as_ref().and_then(|b| b.motions.get(k)?.as_ref());
            device.CreateUnorderedAccessView(motion, None::<&ID3D12Resource>, Some(&desc), at(SRVS as usize + 10 + k));
        }
        let motions = objects.as_ref().map_or(&[][..], |b| &b.motions);
        crate::rr_objects::settle(list, motions);
        let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, READ, uav)));
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(size[0].div_ceil(GROUP), size[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, uav, READ)));
        crate::rr_objects::settle(list, motions);
    }
    list.hold(Box::new(outputs.clone()));
    *BLUR.lock().unwrap_or_else(|e| e.into_inner()) = vectors
        .filter(|_| specular_mv)
        .map(|(title, ..)| Blur { frame: crate::frame::current(), title: title.clone(), ours: outputs.blur_mv.clone() });
    if let Some(hit) = hit {
        list.keep(&hit.texture);
        list.hold(Box::new(hit.lease));
    }
    if let Some(objects) = objects {
        list.keep(&objects.pairs);
    }
    Ok(Recorded { outputs, has_hit, specular_mv })
}

/// Whether the pass can write the specular motion vectors: the depth, the
/// title's motion vectors at the render size and the last frame's camera
/// (Fidelity's `specular_motion` also asks for the hit distance: here a
/// pixel without one takes the mirror image at FAR, the camera's turn).
fn specular_motion(depth: bool, vectors: bool, last_camera: bool) -> bool {
    depth && vectors && last_camera
}

/// The layers' constants (36 and 37): their bits and the water's roughness
/// bias (Fidelity's `layer_words`). `water`: whether its rays' words are
/// bound, and the bias; `glass`: whether its rays' words are; `seeded`:
/// whether the water's pre-pass had a seed, so it filtered its surface.
fn layer_words(water: Option<(bool, f32)>, glass: Option<bool>, seeded: bool) -> [u32; 2] {
    let bits = [
        (water.is_some(), LAYER_WATER),
        (water.is_some_and(|(rays, _)| rays), LAYER_WATER_RAYS),
        (glass.is_some(), LAYER_GLASS),
        (glass == Some(true), LAYER_GLASS_RAYS),
        (water.is_some() && seeded, WATER_FOOTPRINT),
    ];
    let bits = bits.iter().filter(|(on, _)| *on).fold(0, |all, (_, bit)| all | bit);
    [bits, water.map_or(0.0f32, |(_, bias)| bias).to_bits()]
}

/// The flags of `smv_sway`'s value ([`crate::rr_objects::motion_wanted`]).
fn motion_flags(wanted: u32) -> u32 {
    match wanted {
        0 => 0,
        1 => LAYER_MOTION,
        _ => LAYER_MOTION | OPAQUE_MOTION,
    }
}

/// A motion vector texture's format as the pass reads it.
fn vectors_view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format {
        DXGI_FORMAT_R16G16_TYPELESS | DXGI_FORMAT_R16G16_FLOAT => DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R32G32_TYPELESS | DXGI_FORMAT_R32G32_FLOAT => DXGI_FORMAT_R32G32_FLOAT,
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R32G32B32A32_TYPELESS | DXGI_FORMAT_R32G32B32A32_FLOAT => DXGI_FORMAT_R32G32B32A32_FLOAT,
        _ => return None,
    })
}

type Camera = [[[f32; 4]; 4]; 2];

/// This frame's camera and the last frame's, as the pass saw them.
struct Cameras {
    frame: u64,
    now: Camera,
    before: Option<(u64, Camera)>,
}

static CAMERAS: Mutex<Option<Cameras>> = Mutex::new(None);

/// Drops the cameras kept (the upscaler contexts went: `clear`).
fn forget_camera() {
    *CAMERAS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Whether a world-to-view matrix is a camera's: finite, not the identity
/// the dispatch's projection-only stand-in has (`dlss::rr_camera_matrices`).
fn real_camera(to_view: &[[f32; 4]; 4]) -> bool {
    let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    to_view.iter().flatten().all(|v| v.is_finite()) && *to_view != identity
}

/// Keeps `camera` as frame `frame`'s and gives the last frame's: none after
/// a reset (`reset`), a frame without one, a frame skipped, or where the
/// render thread's frames are not counted (frame 0). A second pass in a
/// frame gets the same last camera.
fn previous_camera(frame: u64, camera: &Camera, reset: bool) -> Option<Camera> {
    let mut slot = CAMERAS.lock().unwrap_or_else(|e| e.into_inner());
    let real = real_camera(&camera[0]);
    if !real || reset {
        *slot = real.then(|| Cameras { frame, now: *camera, before: None });
        return None;
    }
    match slot.as_mut() {
        Some(c) if c.frame == frame => c.now = *camera,
        Some(c) => {
            let before = Some((c.frame, c.now));
            *c = Cameras { frame, now: *camera, before };
        }
        None => *slot = Some(Cameras { frame, now: *camera, before: None }),
    }
    slot.as_ref()
        .and_then(|c| c.before)
        .filter(|(f, _)| frame > 0 && f.checked_add(1) == Some(frame))
        .map(|(_, m)| m)
}

/// A world-to-view matrix's eye in the world, in double precision: the
/// rotation's columns are the axes; the fourth row is minus the eye along each.
fn eye_of(m: &[[f32; 4]; 4]) -> [f64; 3] {
    let axis = |j: usize| [0, 1, 2].map(|i| f64::from(m[i][j]));
    let t = [0, 1, 2].map(|j| f64::from(m[3][j]));
    let a = [axis(0), axis(1), axis(2)];
    [0, 1, 2].map(|k| -(t[0] * a[0][k] + t[1] * a[1][k] + t[2] * a[2][k]))
}

/// The least the trace's word must say for a thing to have moved ([`SOURCE`]'s `traced_motion`): two steps of a single-precision
/// number at the world's places around `eye`, which the title subtracts from each other (a step is 0.12 mm at 1,500 m, 0.5 mm at 7,400 m).
fn motion_floor(eye: &[f64; 3]) -> f32 {
    let far = eye.iter().fold(1.0f64, |most, v| most.max(v.abs())).min(65536.0) as f32;
    2.0 * (f32::from_bits(far.to_bits() + 1) - far)
}

/// Where the last frame's eye is from this one's, in world axes
/// (`crate::rr_objects::prepare`'s `eye_step`; the shader's `previous_eye`).
fn eye_step(now: &Camera, before: &Camera) -> [f32; 3] {
    let (here, there) = (eye_of(&now[0]), eye_of(&before[0]));
    [0, 1, 2].map(|k| (there[k] - here[k]) as f32)
}

/// The last frame's camera for the pass (constants 20 to 33): its right, up
/// and forward axes in the world, each with this frame's eye along it from
/// the last one's (in double precision: the world's translations are large),
/// then its view-to-clip `[0][0]` and `[1][1]`. None where it is no camera.
fn previous_constants(now: &Camera, before: &Camera) -> Option<[u32; 14]> {
    // The rotation's columns are the axes.
    let axes = |m: &[[f32; 4]; 4]| -> [[f64; 3]; 3] {
        [0, 1, 2].map(|j| [0, 1, 2].map(|i| f64::from(m[i][j])))
    };
    let (here, there) = (eye_of(&now[0]), eye_of(&before[0]));
    let step = [0, 1, 2].map(|k| here[k] - there[k]);
    let a = axes(&before[0]);
    let mut words = [0u32; 14];
    for (j, axis) in a.iter().enumerate() {
        let along = axis[0] * step[0] + axis[1] * step[1] + axis[2] * step[2];
        let row = [axis[0], axis[1], axis[2], along].map(|v| v as f32);
        words[4 * j..4 * j + 4].copy_from_slice(&row.map(f32::to_bits));
    }
    let projection = [before[1][0][0], before[1][1][1]];
    words[12..14].copy_from_slice(&projection.map(f32::to_bits));
    let finite = words.iter().all(|w| f32::from_bits(*w).is_finite());
    (finite && projection.iter().all(|&p| p > 0.0)).then_some(words)
}

/// The rotation of the row-vector world-to-view matrix is orthonormal.
/// Its columns are the camera's right, up and forward vectors in world space.
/// The near and far planes in order, if both are usable (positive, not NaN, distinct).
fn depth_planes(planes: [f32; 2]) -> Option<[f32; 2]> {
    if planes.iter().any(|&p| p.is_nan() || p <= 0.0) {
        return None;
    }
    let [a, b] = planes;
    let (near, far) = (a.min(b), a.max(b));
    (near < far).then_some([near, far])
}

fn camera_constants([to_view, to_clip]: &[[[f32; 4]; 4]; 2]) -> [u32; 12] {
    [
        to_view[0][0], to_view[1][0], to_view[2][0], to_clip[0][0],
        to_view[0][1], to_view[1][1], to_view[2][1], to_clip[1][1],
        to_view[0][2], to_view[1][2], to_view[2][2], 0.0,
    ].map(f32::to_bits)
}

/// A depth texture's format as a compute shader reads its depth.
fn depth_view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format {
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_D24_UNORM_S8_UINT => DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
        DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_UNORM => DXGI_FORMAT_R16_UNORM,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decode shader (the hit distance fill included) compiles as the pass makes it.
    #[test]
    fn the_decode_shader_compiles() {
        if let Err(e) = crate::host::compile(&source(), s!("larp_rr_decode"), s!("cs_5_1")) {
            panic!("{e}");
        }
    }

    #[test]
    fn decode_camera_constants_use_world_axes_and_clip_scale() {
        let to_view = [
            [0.0, 0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [12.0, 34.0, 56.0, 1.0],
        ];
        let mut to_clip = [[0.0; 4]; 4];
        to_clip[0][0] = 1.25;
        to_clip[1][1] = 2.5;
        assert_eq!(
            camera_constants(&[to_view, to_clip]).map(f32::from_bits),
            [0.0, -1.0, 0.0, 1.25, 0.0, 0.0, 1.0, 2.5, 1.0, 0.0, 0.0, 0.0],
        );
    }

    /// The shader's normal decode, in Rust.
    fn oct24(t: [f32; 4]) -> [f32; 3] {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let (b0, b1, b2) = (byte(t[1]), byte(t[2]), byte(t[3]));
        let u = b0 | ((b1 & 15) << 8);
        let v = (b1 >> 4) | (b2 << 4);
        let (mut x, mut y) = (
            u as f32 * (2.0 / 4095.0) - 1.0,
            v as f32 * (2.0 / 4095.0) - 1.0,
        );
        let z = 1.0 - x.abs() - y.abs();
        let f = (-z).clamp(0.0, 1.0);
        x += if x >= 0.0 { -f } else { f };
        y += if y >= 0.0 { -f } else { f };
        let l = (x * x + y * y + z * z).sqrt();
        [x / l, y / l, z / l]
    }

    /// Rust mirror of the shader's active-guide coordinate mapping (`hc`) and depth tap (`dq`).
    fn hit_sample_coord(pixel: [u32; 2], full: [u32; 2], hit: [u32; 2]) -> [u32; 2] {
        let hit_max = [hit[0].saturating_sub(1), hit[1].saturating_sub(1)];
        let map = |p: u32, f: u32, h: u32, m: u32| {
            let uv = (p as f32 + 0.5) / (f as f32);
            ((uv * (h as f32)).floor() as i32).clamp(0, m as i32) as u32
        };
        [
            map(pixel[0], full[0], hit[0], hit_max[0]),
            map(pixel[1], full[1], hit[1], hit_max[1]),
        ]
    }

    fn depth_tap_coord(q: [u32; 2], full: [u32; 2], hit: [u32; 2]) -> [u32; 2] {
        let full_max = [full[0].saturating_sub(1), full[1].saturating_sub(1)];
        let map = |qi: u32, f: u32, h: u32, m: u32| {
            (((2u64 * u64::from(qi) + 1) * u64::from(f) - 1) / (2 * u64::from(h))).min(u64::from(m)) as u32
        };
        [
            map(q[0], full[0], hit[0], full_max[0]),
            map(q[1], full[1], hit[1], full_max[1]),
        ]
    }

    #[test]
    fn hit_guide_uv_mapping_covers_half_res_full_res_and_all_four_quadrants() {
        // Legacy half-res (GI-High): matches `id.xy >> 1` and `q * 2` identically across all 4 quadrants.
        let full = [1920, 1080];
        let half = [960, 540];
        for px in [0, 1, 479, 480, 959, 960, 1440, 1918, 1919] {
            for py in [0, 1, 269, 270, 539, 540, 810, 1078, 1079] {
                let hc = hit_sample_coord([px, py], full, half);
                assert_eq!(hc, [px >> 1, py >> 1], "half-res mismatch at ({px},{py})");
                assert_eq!(depth_tap_coord(hc, full, half), [hc[0] * 2, hc[1] * 2]);
            }
        }
        // Full-res (GI-Ultra): exact 1:1 mapping in all four quadrants (TL, TR, BL, BR).
        for &(full_res, q_points) in &[
            ([1920, 1080], [(100, 100), (1800, 100), (100, 980), (1800, 980), (1919, 1079)]),
            ([2688, 1560], [(10, 10), (2600, 10), (10, 1500), (2600, 1500), (2687, 1559)]),
            ([3840, 2160], [(0, 0), (3839, 0), (0, 2159), (3839, 2159), (2500, 1500)]),
        ] {
            for (px, py) in q_points {
                let hc = hit_sample_coord([px, py], full_res, full_res);
                assert_eq!(hc, [px, py], "full-res quadrant mismatch at ({px},{py})");
                assert_eq!(depth_tap_coord(hc, full_res, full_res), [px, py]);
            }
        }
        // P1-1 odd-resolution round-trip invariant: every guide texel q must map to a full-res
        // depth pixel dq whose forward hit_sample_coord(dq) maps right back to q (0 mismatches).
        for &(fw, fh, hw, hh) in &[
            (1920u32, 1080u32, 960u32, 540u32),
            (1919, 1079, 959, 539),
            (1919, 1079, 960, 540),
            (2689, 1561, 1344, 780),
            (2688, 1560, 2688, 1560),
            (3840, 2160, 3840, 2160),
        ] {
            for qx in 0..hw {
                let dq = depth_tap_coord([qx, 0], [fw, fh], [hw, hh]);
                assert_eq!(hit_sample_coord(dq, [fw, fh], [hw, hh])[0], qx, "roundtrip X failed for {fw}/{hw} at qx={qx}");
            }
            for qy in 0..hh {
                let dq = depth_tap_coord([0, qy], [fw, fh], [hw, hh]);
                assert_eq!(hit_sample_coord(dq, [fw, fh], [hw, hh])[1], qy, "roundtrip Y failed for {fh}/{hh} at qy={qy}");
            }
        }
    }

    /// The shader's specular decode of one channel.
    fn specular(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let a = 1.0 - t * t;
        1.0 - a * a
    }

    /// The title's encoding of a unit normal: octahedral, 12 bits an axis
    /// (`2047.5 * o + 2047.5`, truncated), as UNORM green, blue, alpha.
    fn title_oct24(n: [f32; 3]) -> [f32; 4] {
        let l1 = n[0].abs() + n[1].abs() + n[2].abs();
        let (x, y, z) = (n[0] / l1, n[1] / l1, n[2] / l1);
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        let (ox, oy) = if z >= 0.0 {
            (x, y)
        } else {
            ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y))
        };
        let bits = (2047.5 * ox + 2047.5) as u32 | ((2047.5 * oy + 2047.5) as u32) << 12;
        let byte = |shift: u32| ((bits >> shift) & 255) as f32 / 255.0;
        [0.0, byte(0), byte(8), byte(16)]
    }

    #[test]
    fn the_title_normals_come_back() {
        let n = 4000;
        let mut worst = 0.0f32;
        for i in 0..n {
            let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - z * z).sqrt();
            let phi = i as f32 * 2.399_963;
            let d = [r * phi.cos(), r * phi.sin(), z];
            let back = oct24(title_oct24(d));
            let dot = (d[0] * back[0] + d[1] * back[1] + d[2] * back[2]).clamp(-1.0, 1.0);
            worst = worst.max(dot.acos());
        }
        // 12 bits an axis, truncated: within a fifth of a degree.
        assert!(worst < 0.003, "worst {worst} rad");
        assert!(oct24(title_oct24([0.0, 0.0, 1.0]))[2] > 0.9999);
        assert!(oct24(title_oct24([0.0, 0.0, -1.0]))[2] < -0.9999);
        // A cleared target decodes to a unit normal (straight down).
        assert!(oct24([0.0; 4])[2] < -0.9999);
    }

    #[test]
    fn specular_albedo_comes_back() {
        for i in 0..=100 {
            let f0 = i as f32 / 100.0;
            let stored = (1.0 - (1.0 - f0).sqrt()).sqrt();
            assert!((specular(stored) - f0).abs() < 1e-5, "{f0}");
        }
    }

    #[test]
    fn the_shader_matches_and_views_decode_srgb_albedo_only() {
        let s = source();
        assert!(s.contains(&format!("#define LARP_RR_ROOT \"{ROOT}\"")));
        assert!(
            s.contains("2.0 / 4095.0")
                && s.contains("(b.y & 15u) << 8")
                && s.contains("(b.z << 4)")
        );
        assert!(s.contains(&format!("[numthreads({GROUP}, {GROUP}, 1)]")));
        assert_eq!(
            view_format(DXGI_FORMAT_R8G8B8A8_TYPELESS, true),
            DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        );
        assert_eq!(
            view_format(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, false),
            DXGI_FORMAT_R8G8B8A8_UNORM
        );
        assert_eq!(
            view_format(DXGI_FORMAT_R8G8B8A8_TYPELESS, false),
            DXGI_FORMAT_R8G8B8A8_UNORM
        );
        assert_eq!(
            view_format(DXGI_FORMAT_R8G8B8A8_UNORM, true),
            DXGI_FORMAT_R8G8B8A8_UNORM
        );
    }

    #[test]
    fn the_flags_layers_and_views_are_the_shaders() {
        for (name, value) in [
            ("HIT", HIT),
            ("DEPTH_INVERTED", DEPTH_INVERTED),
            ("DEPTH", DEPTH),
            ("HIT_MIRROR", HIT_MIRROR),
            ("SPECULAR_MV", SPECULAR_MV),
            ("HISTORY", HISTORY),
            ("CURVED", CURVED),
            ("LAYER_SEEN", LAYER_SEEN),
            ("LAYER_OBJECTS", LAYER_OBJECTS),
            ("LAYER_MOTION", LAYER_MOTION),
            ("OPAQUE_MOTION", OPAQUE_MOTION),
            ("LAYER_WATER", LAYER_WATER),
            ("LAYER_WATER_RAYS", LAYER_WATER_RAYS),
            ("LAYER_GLASS", LAYER_GLASS),
            ("LAYER_GLASS_RAYS", LAYER_GLASS_RAYS),
            ("WATER_FOOTPRINT", WATER_FOOTPRINT),
        ] {
            assert!(SOURCE.contains(&format!("#define {name} {value}u")), "{name}");
        }
        assert!(ROOT.contains(&format!("num32BitConstants={CONSTANTS}")));
        assert!(ROOT.contains(&format!("SRV(t0, numDescriptors={SRVS})")));
        assert!(ROOT.contains(&format!("UAV(u0, numDescriptors={})", VIEWS - SRVS)));
        let inputs = [
            "albedo_in", "normals_in", "specular_in", "hit_in", "depth_in", "vectors_in", "water_in",
            "water_depth_in", "water_hit_in", "water_rays_in", "glass_in", "glass_hit_in", "glass_rays_in",
            "bias_marker", "previous_distance_in",
        ];
        assert_eq!(inputs.len(), SRVS as usize);
        for (n, input) in inputs.iter().enumerate() {
            assert!(SOURCE.contains(&format!("{input} : register(t{n});")), "{input}");
        }
        let outputs = [
            "albedo_out", "normal_roughness_out", "specular_out", "hit_distance_out", "specular_mv_out", "hit_words",
            "instance_pairs", "distance_out", "hit_words_2", "hit_words_3", "hit_motion", "hit_motion_2", "hit_motion_3",
            "blur_mv_out",
        ];
        assert_eq!(outputs.len(), (VIEWS - SRVS) as usize);
        for (n, output) in outputs.iter().enumerate() {
            assert!(SOURCE.contains(&format!("{output} : register(u{n});")), "{output}");
        }
    }

    #[test]
    fn the_layers_bits_say_which_layers_and_words_are_bound() {
        assert_eq!(layer_words(None, None, true), [0, 0]);
        assert_eq!(layer_words(Some((true, 0.25)), None, false), [LAYER_WATER | LAYER_WATER_RAYS, 0.25f32.to_bits()]);
        assert_eq!(
            layer_words(Some((true, 0.25)), Some(true), true),
            [LAYER_WATER | LAYER_WATER_RAYS | LAYER_GLASS | LAYER_GLASS_RAYS | WATER_FOOTPRINT, 0.25f32.to_bits()]
        );
        assert_eq!(
            layer_words(Some((false, -0.5)), Some(true), false),
            [LAYER_WATER | LAYER_GLASS | LAYER_GLASS_RAYS, (-0.5f32).to_bits()]
        );
        assert_eq!(layer_words(None, Some(false), true), [LAYER_GLASS, 0]);
    }

    /// A world-to-view matrix (row vectors) of an eye at `eye` with the
    /// world's axes, and a view-to-clip of the given scales.
    fn camera_at(eye: [f32; 3]) -> Camera {
        let mut to_view = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        to_view[3] = [-eye[0], -eye[1], -eye[2], 1.0];
        let mut to_clip = [[0.0; 4]; 4];
        to_clip[0][0] = 1.25;
        to_clip[1][1] = 2.5;
        [to_view, to_clip]
    }

    #[test]
    fn the_last_camera_is_given_from_this_eye() {
        // The eye moved 2 m along x and 1 m up since the last frame.
        let rows = previous_constants(&camera_at([1002.0, 1.0, 0.0]), &camera_at([1000.0, 0.0, 0.0])).unwrap();
        let f = rows.map(f32::from_bits);
        assert_eq!(f[..4], [1.0, 0.0, 0.0, 2.0]);
        assert_eq!(f[4..8], [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(f[8..12], [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(f[12..], [1.25, 2.5]);
        // The last eye from this one: back 2 m along x and 1 m down.
        assert_eq!(eye_step(&camera_at([1002.0, 1.0, 0.0]), &camera_at([1000.0, 0.0, 0.0])), [-2.0, -1.0, 0.0]);
        // No projection: none.
        let mut flat = camera_at([0.0; 3]);
        flat[1] = [[0.0; 4]; 4];
        assert!(previous_constants(&camera_at([0.0; 3]), &flat).is_none());
    }

    #[test]
    fn the_distances_are_read_only_from_the_frame_before() {
        let a = Turn::default().next(10);
        assert!(!a.follows, "the first frame");
        let b = a.next(11);
        assert!(b.follows && b.write != a.write);
        assert_eq!(b.next(11), b, "a second pass in the frame");
        assert!(!b.next(13).follows, "a frame skipped");
        assert!(!Turn::default().next(1).follows, "nothing before the first");
        assert!(!b.next(0).follows && !b.next(0).next(0).follows, "frames not counted");
    }

    #[test]
    fn the_last_camera_is_the_frame_before_only() {
        forget_camera();
        let (a, b, c) = (camera_at([1.0, 0.0, 0.0]), camera_at([2.0, 0.0, 0.0]), camera_at([3.0, 0.0, 0.0]));
        assert!(previous_camera(10, &a, false).is_none(), "the first frame");
        assert_eq!(previous_camera(11, &b, false), Some(a));
        assert_eq!(previous_camera(11, &b, false), Some(a), "a second pass in the frame");
        assert!(previous_camera(13, &c, false).is_none(), "a frame skipped");
        assert_eq!(previous_camera(14, &a, false), Some(c));
        assert!(previous_camera(15, &b, true).is_none(), "a reset");
        assert_eq!(previous_camera(16, &c, false), Some(b));
        // The dispatch's projection-only stand-in is no camera.
        let mut stand_in = camera_at([0.0; 3]);
        stand_in[0][3] = [0.0, 0.0, 0.0, 1.0];
        assert!(!real_camera(&stand_in[0]));
        assert!(previous_camera(17, &stand_in, false).is_none());
        assert!(previous_camera(18, &a, false).is_none(), "nothing kept from a stand-in");
        // Frames not counted: never.
        forget_camera();
        assert!(previous_camera(0, &a, false).is_none());
        assert!(previous_camera(0, &b, false).is_none());
        forget_camera();
    }

    #[test]
    fn the_specular_motion_vectors_are_made_only_with_everything_they_take() {
        assert!(specular_motion(true, true, true));
        assert!(!specular_motion(false, true, true), "no depth");
        assert!(!specular_motion(true, false, true), "no motion vectors at the render size");
        assert!(!specular_motion(true, true, false), "no last camera (a reset, a cut, the first frame)");
        assert_eq!(vectors_view_format(DXGI_FORMAT_R16G16_TYPELESS), Some(DXGI_FORMAT_R16G16_FLOAT));
        assert_eq!(vectors_view_format(DXGI_FORMAT_R8G8_UNORM), None);
    }

    /// The render size the pass is run at in the tests below.
    const SIDE: u32 = 32;

    /// What a test's scene gives the pass, `SIDE` x `SIDE` of each: smooth everywhere, half the screen 1 at 1 m.
    struct Scene {
        depth: Vec<f32>,
        normals: Vec<[f32; 4]>,
        /// Below 0: the pixel's own ray's.
        hits: Vec<[f32; 4]>,
        /// The title's motion vectors, in pixels.
        vectors: Vec<[f32; 4]>,
        previous: Vec<f32>,
        /// Where the eye was in the last frame, from this frame's.
        eye: [f32; 3],
        flags: u32,
        /// The glass layer: its two words, its rays' distances and words.
        glass: Option<Glass>,
        /// Three hit words a texel, for each trace, and the instances' pairs.
        traces: Vec<Vec<u32>>,
        /// The traces' own words of how far what they hit moved, in their order.
        motions: Vec<Vec<u32>>,
        pairs: Vec<u32>,
        /// The least move that is one ([`motion_floor`]).
        floor: f32,
        /// Read the motion blur's vectors back, not the specular ones.
        blur: bool,
    }

    struct Glass {
        layer: Vec<[u32; 2]>,
        hits: Vec<[f32; 4]>,
        rays: Vec<u32>,
    }

    const NEAR: f32 = 0.1;
    const FAR_PLANE: f32 = 1000.0;

    fn stored_depth(z: f64) -> f32 {
        let k = f64::from(NEAR / FAR_PLANE);
        ((f64::from(NEAR) / z - k) / (1.0 - k)) as f32
    }

    /// Runs the pass on the software adapter and reads the specular motion vectors back.
    #[cfg(windows)]
    fn run_pass(scene: &Scene) -> Vec<[f32; 2]> {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Dxgi::*;
        const ROW: u32 = 512; // SIDE texels of 16 bytes
        let n = (SIDE * SIDE) as usize;
        let code = crate::host::compile(&source(), s!("larp_rr_decode"), s!("cs_5_1")).unwrap();
        // SAFETY: a device, list and resources of the test's own, alive until the fence is passed; each copy is within
        // its buffer, each texture in the state its use takes.
        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let adapter: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device = device.unwrap();
            let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).unwrap();
            let pso: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
                .unwrap();
            let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).unwrap();
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).unwrap();
            let make = |heap, desc: &D3D12_RESOURCE_DESC, state| {
                let mut made: Option<ID3D12Resource> = None;
                let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made).unwrap();
                made.unwrap()
            };
            let one = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
            let buffer = |heap, state| {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: u64::from(ROW * SIDE),
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: one,
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let made = make(heap, &desc, state);
                let mut data = std::ptr::null_mut();
                made.Map(0, None, Some(&mut data)).unwrap();
                (made, data.cast::<u8>())
            };
            let texture = |format, flags, state| {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: u64::from(SIDE),
                    Height: SIDE,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: format,
                    SampleDesc: one,
                    Flags: flags,
                    ..Default::default()
                };
                make(D3D12_HEAP_TYPE_DEFAULT, &desc, state)
            };
            let whole = |t: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(t),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let rows = |b: &ID3D12Resource, format| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(b),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: SIDE, Height: SIDE, Depth: 1, RowPitch: ROW },
                    },
                },
            };
            let heap: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: VIEWS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .unwrap();
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
            let at = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i as usize * step };
            let mut kept = Vec::new();

            let four = DXGI_FORMAT_R32G32B32A32_FLOAT;
            let flat = |v: &[[f32; 4]]| v.iter().flatten().copied().collect::<Vec<f32>>();
            let grey = vec![0.5f32; 4 * n];
            // (Words go up as the floats of the same bits, only copied.)
            let bits = |v: &[u32]| v.iter().map(|w| f32::from_bits(*w)).collect::<Vec<f32>>();
            let mut inputs: Vec<(u32, DXGI_FORMAT, Vec<f32>)> = vec![
                (0, four, grey.clone()),
                (1, four, flat(&scene.normals)),
                (2, four, grey),
                (3, four, flat(&scene.hits)),
                (4, DXGI_FORMAT_R32_FLOAT, scene.depth.clone()),
                (5, four, flat(&scene.vectors)),
                (14, DXGI_FORMAT_R32_FLOAT, scene.previous.clone()),
            ];
            if let Some(g) = &scene.glass {
                inputs.push((10, DXGI_FORMAT_R32G32_UINT, bits(&g.layer.concat())));
                inputs.push((11, four, flat(&g.hits)));
                inputs.push((12, DXGI_FORMAT_R32_UINT, bits(&g.rays)));
            }
            for slot in 0..SRVS {
                let (format, view) = match slot {
                    9 | 12 => (DXGI_FORMAT_R32_UINT, D3D12_SRV_DIMENSION_TEXTURE2D),
                    10 => (DXGI_FORMAT_R32G32_UINT, D3D12_SRV_DIMENSION_TEXTURE2D),
                    13 => (DXGI_FORMAT_R32_UINT, D3D12_SRV_DIMENSION_BUFFER),
                    4 | 7 | 14 => (DXGI_FORMAT_R32_FLOAT, D3D12_SRV_DIMENSION_TEXTURE2D),
                    _ => (four, D3D12_SRV_DIMENSION_TEXTURE2D),
                };
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: view,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: if view == D3D12_SRV_DIMENSION_BUFFER {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D12_BUFFER_SRV { NumElements: 2, ..Default::default() } }
                    } else {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } }
                    },
                };
                let made = inputs.iter().find(|i| i.0 == slot).map(|(_, format, texels)| {
                    let t = texture(*format, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
                    let (up, data) = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
                    for (y, row) in texels.chunks(texels.len() / SIDE as usize).enumerate() {
                        let to = data.add(y * ROW as usize);
                        std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), to, std::mem::size_of_val(row));
                    }
                    list.CopyTextureRegion(&whole(&t), 0, 0, 0, &rows(&up, *format), None);
                    list.ResourceBarrier(&[crate::host::transition(&t, D3D12_RESOURCE_STATE_COPY_DEST, READ)]);
                    kept.push(up);
                    t
                });
                device.CreateShaderResourceView(made.as_ref(), Some(&desc), at(slot));
                kept.extend(made);
            }
            let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
            let mut motion = None;
            for slot in 0..VIEWS - SRVS {
                let words = [5, 6, 8, 9].contains(&slot);
                let of: &[u32] = match slot {
                    5 => scene.traces.first().map_or(&[], |t| t),
                    8 => scene.traces.get(1).map_or(&[], |t| t),
                    9 => scene.traces.get(2).map_or(&[], |t| t),
                    6 => &scene.pairs,
                    _ => &[],
                };
                let format = match slot {
                    3 | 7 => DXGI_FORMAT_R32_FLOAT,
                    4 | BLUR_SLOT => DXGI_FORMAT_R32G32_FLOAT,
                    5 | 6 | 8 | 9 => DXGI_FORMAT_UNKNOWN,
                    10.. => DXGI_FORMAT_R32_UINT,
                    _ => four,
                };
                let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: format,
                    ViewDimension: if words { D3D12_UAV_DIMENSION_BUFFER } else { D3D12_UAV_DIMENSION_TEXTURE2D },
                    Anonymous: if words {
                        D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                            Buffer: D3D12_BUFFER_UAV { NumElements: of.len().max(1) as u32, StructureByteStride: 4, ..Default::default() },
                        }
                    } else {
                        D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() }
                    },
                };
                let made = if words {
                    (!of.is_empty()).then(|| {
                        let desc = |flags| D3D12_RESOURCE_DESC {
                            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                            Width: std::mem::size_of_val(of) as u64,
                            Height: 1,
                            DepthOrArraySize: 1,
                            MipLevels: 1,
                            SampleDesc: one,
                            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                            Flags: flags,
                            ..Default::default()
                        };
                        let up = make(D3D12_HEAP_TYPE_UPLOAD, &desc(D3D12_RESOURCE_FLAG_NONE), D3D12_RESOURCE_STATE_GENERIC_READ);
                        let mut data = std::ptr::null_mut();
                        up.Map(0, None, Some(&mut data)).unwrap();
                        std::ptr::copy_nonoverlapping(of.as_ptr(), data.cast::<u32>(), of.len());
                        let made =
                            make(D3D12_HEAP_TYPE_DEFAULT, &desc(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS), D3D12_RESOURCE_STATE_COMMON);
                        list.CopyResource(&made, &up);
                        list.ResourceBarrier(&[crate::host::transition(&made, D3D12_RESOURCE_STATE_COPY_DEST, uav)]);
                        kept.push(up);
                        made
                    })
                } else if slot >= 10 && slot != BLUR_SLOT {
                    scene.motions.get(slot as usize - 10).map(|texels| {
                        let t = texture(format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_DEST);
                        let (up, data) = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
                        for (y, row) in texels.chunks(SIDE as usize).enumerate() {
                            std::ptr::copy_nonoverlapping(row.as_ptr().cast(), data.add(y * ROW as usize), 4 * row.len());
                        }
                        list.CopyTextureRegion(&whole(&t), 0, 0, 0, &rows(&up, format), None);
                        list.ResourceBarrier(&[crate::host::transition(&t, D3D12_RESOURCE_STATE_COPY_DEST, uav)]);
                        kept.push(up);
                        t
                    })
                } else {
                    Some(texture(format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, uav))
                };
                device.CreateUnorderedAccessView(made.as_ref(), None::<&ID3D12Resource>, Some(&desc), at(SRVS + slot));
                if slot == if scene.blur { BLUR_SLOT } else { 4 } {
                    motion = made.clone();
                }
                kept.extend(made);
            }

            let looks = |eye: [f32; 3]| -> Camera {
                let mut view = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
                for k in 0..3 {
                    view[3][k] = -eye[k];
                }
                let mut clip = [[0.0; 4]; 4];
                clip[0][0] = 1.0;
                clip[1][1] = 1.0;
                [view, clip]
            };
            let now = looks([0.0; 3]);
            let mut words = [0u32; CONSTANTS];
            let flags = HIT | DEPTH_INVERTED | DEPTH | SPECULAR_MV | scene.flags;
            words[..7].copy_from_slice(&[SIDE, SIDE, flags, NEAR.to_bits(), FAR_PLANE.to_bits(), SIDE, SIDE]);
            words[7] = scene.floor.to_bits();
            words[8..20].copy_from_slice(&camera_constants(&now));
            words[20..34].copy_from_slice(&previous_constants(&now, &looks(scene.eye)).unwrap());
            words[34..36].copy_from_slice(&[1.0f32.to_bits(); 2]);
            words[36..38].copy_from_slice(&layer_words(None, scene.glass.as_ref().map(|_| true), false));
            words[38] = if scene.traces.is_empty() { 0 } else { SIDE };
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            list.SetComputeRootSignature(&root);
            list.SetPipelineState(&pso);
            list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
            list.Dispatch(SIDE.div_ceil(GROUP), SIDE.div_ceil(GROUP), 1);
            let motion = motion.unwrap();
            let (back, data) = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            list.ResourceBarrier(&[crate::host::transition(&motion, uav, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&rows(&back, DXGI_FORMAT_R32G32_FLOAT), 0, 0, 0, &whole(&motion), None);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&list).unwrap())]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            // (No event: the call returns when the fence is there.)
            fence.SetEventOnCompletion(1, windows::Win32::Foundation::HANDLE::default()).unwrap();
            device.GetDeviceRemovedReason().unwrap();
            (0..n)
                .map(|i| {
                    let row = data.add((i / SIDE as usize) * ROW as usize).cast::<[f32; 2]>();
                    row.add(i % SIDE as usize).read_unaligned()
                })
                .collect()
        }
    }

    type V = [f64; 3];
    fn plus(a: V, b: V, k: f64) -> V {
        [0, 1, 2].map(|i| a[i] + k * b[i])
    }
    fn dot(a: V, b: V) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn unit(a: V) -> V {
        a.map(|v| v / dot(a, a).sqrt())
    }
    fn mirrored(d: V, n: V) -> V {
        plus(d, n, -2.0 * dot(d, n))
    }
    /// The ray one along the view through `at` (pixels), and the pixel a point (from the eye) is at.
    fn ray(at: [f64; 2]) -> V {
        let half = f64::from(SIDE) / 2.0;
        [at[0] / half - 1.0, 1.0 - at[1] / half, 1.0]
    }
    fn pixel(x: V) -> [f64; 2] {
        let half = f64::from(SIDE) / 2.0;
        [(1.0 + x[0] / x[2]) * half, (1.0 - x[1] / x[2]) * half]
    }
    fn centre(i: usize) -> [f64; 2] {
        [i % SIDE as usize, i / SIDE as usize].map(|v| v as f64 + 0.5)
    }
    fn packed(n: V) -> [f32; 4] {
        let mut t = title_oct24(n.map(|v| v as f32));
        t[0] = 1.0; // smooth
        t
    }
    fn farthest(got: &[[f32; 2]], want: &[Option<[f64; 2]>]) -> f64 {
        let off = |(g, w): (&[f32; 2], &Option<[f64; 2]>)| w.map(|w| (f64::from(g[0]) - w[0]).hypot(f64::from(g[1]) - w[1]));
        got.iter().zip(want).filter_map(off).fold(0.0, f64::max)
    }

    /// A flat mirror 5 m ahead, everything seen in it 4 m off; the last frame had the mirror at `before`.
    fn wall(eye: V, before: f64, flags: u32) -> (Scene, Vec<Option<[f64; 2]>>) {
        let n = (SIDE * SIDE) as usize;
        let mut scene = Scene {
            depth: vec![stored_depth(5.0); n],
            normals: vec![packed([0.0, 0.0, -1.0]); n],
            hits: vec![[-4.0, 0.0, 0.0, 0.0]; n],
            vectors: Vec::new(),
            previous: vec![(before - eye[2]) as f32; n],
            eye: eye.map(|v| v as f32),
            flags,
            glass: None,
            traces: Vec::new(),
            motions: Vec::new(),
            pairs: Vec::new(),
            floor: 0.0,
            blur: false,
        };
        let mut want = Vec::new();
        for i in 0..n {
            let r = ray(centre(i));
            let place = r.map(|v| 5.0 * v);
            // The mirror comes along each ray: its pixels do not move by that.
            let was = r.map(|v| before * v);
            let from = pixel(plus(was, eye, -1.0));
            let thing = plus(place, mirrored(unit(r), [0.0, 0.0, -1.0]), 4.0);
            let image = [thing[0], thing[1], 2.0 * before - thing[2]];
            let to = pixel(plus(image, eye, -1.0));
            let c = centre(i);
            scene.vectors.push([(from[0] - c[0]) as f32, (from[1] - c[1]) as f32, 0.0, 0.0]);
            want.push(Some([to[0] - c[0], to[1] - c[1]]));
        }
        (scene, want)
    }

    #[cfg(windows)]
    #[test]
    fn a_flat_mirrors_reflection_moves_as_its_mirror_image() {
        for flags in [HISTORY | CURVED, CURVED, 0] {
            let (scene, want) = wall([-0.5, 0.2, -0.1], 5.0, flags);
            let off = farthest(&run_pass(&scene), &want);
            assert!(off < 0.01, "flags {flags}: {off} pixels off");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_mirror_that_comes_nearer_moves_its_reflection() {
        let (scene, want) = wall([0.0; 3], 5.5, HISTORY | CURVED);
        let off = farthest(&run_pass(&scene), &want);
        assert!(off < 0.02, "{off} pixels off");
        // Without the last frame's distances nothing tells that it came: this scene is a test of them.
        let (scene, want) = wall([0.0; 3], 5.5, CURVED);
        assert!(farthest(&run_pass(&scene), &want) > 0.2);
    }

    /// A mirror ball: where in the last frame each reflected point was seen is found here by search, with no
    /// curvature or first guess in it.
    #[cfg(windows)]
    #[test]
    fn a_mirror_balls_reflection_is_found_where_it_was() {
        const BALL: V = [0.0, 0.0, 5.0];
        const RADIUS: f64 = 2.0;
        let eye: V = [-0.3, 0.1, 0.0];
        let meets = |from: V, d: V| {
            let o = plus(from, BALL, -1.0);
            let d = unit(d);
            let b = dot(o, d);
            let inside = b * b - dot(o, o) + RADIUS * RADIUS;
            (inside > 0.0).then(|| plus(from, d, -b - inside.sqrt()))
        };
        let normal = |x: V| unit(plus(x, BALL, -1.0));
        let n = (SIDE * SIDE) as usize;
        let mut scene = Scene {
            depth: vec![0.0; n],
            normals: vec![packed([0.0, 0.0, -1.0]); n],
            hits: vec![[-3.0, 0.0, 0.0, 0.0]; n],
            vectors: vec![[0.0; 4]; n],
            previous: vec![0.0; n],
            eye: eye.map(|v| v as f32),
            flags: HISTORY | CURVED,
            glass: None,
            traces: Vec::new(),
            motions: Vec::new(),
            pairs: Vec::new(),
            floor: 0.0,
            blur: false,
        };
        let mut want = vec![None; n];
        for i in 0..n {
            let c = centre(i);
            if let Some(x) = meets(eye, ray(c)) {
                scene.previous[i] = (x[2] - eye[2]) as f32;
            }
            let Some(x) = meets([0.0; 3], ray(c)) else { continue };
            scene.depth[i] = stored_depth(x[2]);
            scene.normals[i] = packed(normal(x));
            let from = pixel(plus(x, eye, -1.0));
            scene.vectors[i] = [(from[0] - c[0]) as f32, (from[1] - c[1]) as f32, 0.0, 0.0];
            // Not the rim, where two pixels to a side leave the ball.
            if (x[0].hypot(x[1])) > 0.6 * RADIUS {
                continue;
            }
            let thing = plus(x, mirrored(unit(ray(c)), normal(x)), 3.0);
            let miss = |at: [f64; 2]| {
                let d = ray(at);
                let Some(y) = meets(eye, d) else { return f64::MAX };
                let to = plus(thing, y, -1.0);
                1.0 - dot(unit(to), mirrored(unit(d), normal(y)))
            };
            // A pattern search from the pixel itself.
            let (mut at, mut size) = (c, 2.0);
            while size > 1e-6 {
                let near = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].map(|k| [at[0] + size * k[0], at[1] + size * k[1]]);
                let best = near.into_iter().min_by(|a, b| miss(*a).total_cmp(&miss(*b))).unwrap();
                if miss(best) < miss(at) { at = best } else { size /= 2.0 }
            }
            assert!(miss(at) < 1e-8, "the search settled");
            want[i] = Some([at[0] - c[0], at[1] - c[1]]);
        }
        assert!(want.iter().flatten().count() > 40);
        let solved = farthest(&run_pass(&scene), &want);
        scene.flags = 0;
        let as_flat = farthest(&run_pass(&scene), &want);
        eprintln!("ball: {solved:.4} pixels off at most, {as_flat:.4} taken as flat");
        assert!(solved < 0.05, "{solved} pixels off");
        assert!(as_flat > 5.0 * solved, "{as_flat} as a flat mirror: this scene is a test of the curve");
    }

    /// Mirrors on the left turn the view to the right, where the thing seen in them moves by itself.
    #[cfg(windows)]
    #[test]
    fn a_reflected_thing_in_view_moves_its_reflection() {
        let n = (SIDE * SIDE) as usize;
        let left = |i: usize| i % (SIDE as usize) < 10;
        let mut scene = Scene {
            depth: vec![stored_depth(5.0); n],
            normals: vec![packed([0.0, 0.0, -1.0]); n],
            hits: vec![[-5.0, 0.0, 0.0, 0.0]; n],
            vectors: vec![[0.0; 4]; n],
            previous: vec![5.0; n],
            eye: [0.0; 3],
            flags: HISTORY | CURVED,
            glass: None,
            traces: Vec::new(),
            motions: Vec::new(),
            pairs: Vec::new(),
            floor: 0.0,
            blur: false,
        };
        let mut want = vec![None; n];
        for i in 0..n {
            if !left(i) {
                scene.vectors[i][1] = 2.0; // 2 pixels lower in the last frame
                continue;
            }
            let c = centre(i);
            let d = unit(ray(c));
            let normal = unit(plus([1.0, 0.0, 0.0], d, -1.0)); // the reflected ray is along x: it stays 5 m ahead
            scene.normals[i] = packed(normal);
            let place = ray(c).map(|v| 5.0 * v);
            let lower = 2.0 * 5.0 / (f64::from(SIDE) / 2.0);
            let image = mirrored([5.0, -lower, 0.0], normal);
            let to = pixel(plus(place, image, 1.0));
            want[i] = Some([to[0] - c[0], to[1] - c[1]]);
        }
        let off = farthest(&run_pass(&scene), &want);
        assert!(off < 0.05, "{off} pixels off");
        scene.flags = 0;
        assert!(farthest(&run_pass(&scene), &want) > 0.5, "this scene is a test of it");
    }

    /// A pane 5 m ahead of a room's wall at 9 m; a thing behind the eye, 4 m from the pane, went 0.5 m across since the last
    /// frame. The glass's rays hit it (instance 1); the opaque trace's words at the same pixels name another, as far off that
    /// its rays are not the glass's (instance 0, which moved the other way).
    #[cfg(windows)]
    #[test]
    fn a_thing_off_the_screen_moves_its_reflection_in_glass() {
        let n = (SIDE * SIDE) as usize;
        let normal = [0.0, 0.0, -1.0];
        let t = packed(normal).map(|v| (v * 255.0).round() as u32);
        // (`oct24`: smoothness, then the 24 bits' bytes; the glass has them in the low three.)
        let bits = t[1] | t[2] << 8 | t[3] << 16;
        let rays: Vec<f64> = (0..n).map(|i| 4.0 * dot(ray(centre(i)), ray(centre(i))).sqrt()).collect();
        let half = |v: f64| {
            let bits = (v as f32).to_bits();
            ((bits >> 13) - (112 << 10)) & 0x7fff
        };
        let trace = |instance: u32, of: &dyn Fn(usize) -> f64| -> Vec<u32> {
            (0..n).flat_map(|i| [half(of(i)), instance << 17 | 5, 0x8000_0000]).collect()
        };
        let still = [[1.0f32, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let pair = |was: f32| {
            let mut before = still;
            before[0][3] = was;
            still.concat().into_iter().chain(before.concat()).map(f32::to_bits).collect::<Vec<u32>>()
        };
        let mut scene = Scene {
            depth: vec![stored_depth(9.0); n],
            normals: vec![packed(normal); n],
            hits: vec![[-3.0, 0.0, 0.0, 0.0]; n],
            vectors: vec![[0.0; 4]; n],
            previous: vec![9.0; n],
            eye: [0.0; 3],
            flags: HISTORY | CURVED | LAYER_SEEN | LAYER_OBJECTS,
            glass: Some(Glass {
                layer: vec![[bits, stored_depth(5.0).to_bits()]; n],
                hits: rays.iter().map(|d| [*d as f32, 0.0, 0.0, 0.0]).collect(),
                rays: vec![0x8000_0000; n],
            }),
            traces: vec![trace(0, &|_| 3.0), trace(1, &|i| rays[i])],
            motions: Vec::new(),
            pairs: [vec![2, 0, 0, 0], pair(0.5), pair(-0.5)].concat(),
            floor: 0.0,
            blur: false,
        };
        let mut want = vec![None; n];
        for i in 0..n {
            let c = centre(i);
            let place = ray(c).map(|v| 5.0 * v);
            let image = plus(plus(place, unit(ray(c)), rays[i]), [-0.5, 0.0, 0.0], 1.0);
            let to = pixel(image);
            want[i] = Some([to[0] - c[0], to[1] - c[1]]);
        }
        let off = farthest(&run_pass(&scene), &want);
        eprintln!("glass: {off:.4} pixels off at most");
        assert!(off < 0.05, "{off} pixels off");
        // The motion blur gets the same in glass, and the title's own where there is none.
        scene.blur = true;
        assert!(farthest(&run_pass(&scene), &want) < 0.05, "the blur's in glass");
        let glass = scene.glass.take();
        scene.vectors = vec![[3.0, -2.0, 0.0, 0.0]; n];
        assert!(run_pass(&scene).iter().all(|m| *m == [3.0, -2.0]), "the blur's without glass");
        scene.vectors = vec![[0.0; 4]; n];
        scene.glass = glass;
        scene.blur = false;
        // With the glass's part switched off: at rest.
        scene.flags &= !LAYER_OBJECTS;
        assert!(run_pass(&scene).iter().all(|m| m[0].abs() < 0.01 && m[1].abs() < 0.01), "switched off");
        scene.flags |= LAYER_OBJECTS;
        // Whichever was recorded last.
        scene.traces.reverse();
        assert!(farthest(&run_pass(&scene), &want) < 0.05);
        // Without the glass's own trace: at rest, not the other thing's motion.
        scene.traces.truncate(2);
        scene.traces.remove(0);
        let rest = run_pass(&scene);
        assert!(rest.iter().all(|m| m[0].abs() < 0.01 && m[1].abs() < 0.01), "at rest");
        // Nor where the other trace's ray is nearly as long (2%): the glass's own distance is its word's.
        scene.traces = vec![trace(0, &|i| 1.02 * rays[i])];
        let rest = run_pass(&scene);
        assert!(rest.iter().all(|m| m[0].abs() < 0.01 && m[1].abs() < 0.01), "at rest beside a ray nearly as long");
    }

    /// `v` (metres a frame, place now less place before) as the title packs it.
    fn velocity_word(v: [f32; 3]) -> u32 {
        let most = v.iter().fold(0.0f32, |m, a| m.max(a.abs()));
        if most == 0.0 {
            return 0;
        }
        // (The smallest power of two that leaves eight bits, the lowest of the nine being the sign's.)
        let power = (0..32).find(|e| most * (24.0 - *e as f32).exp2() < 511.0).unwrap();
        let axis = |a: f32| ((a.abs() * (24.0 - power as f32).exp2()) as u32 & 0x1fe) | u32::from(a < 0.0);
        axis(v[0]) | axis(v[1]) << 9 | axis(v[2]) << 18 | power << 27
    }

    /// As above, but what the glass's rays hit has an instance at rest: only its corners moved (a leaf in the wind), and the
    /// trace's word at each texel says how far.
    #[cfg(windows)]
    #[test]
    fn a_swaying_thing_moves_its_reflection_in_glass() {
        let n = (SIDE * SIDE) as usize;
        let normal = [0.0, 0.0, -1.0];
        let t = packed(normal).map(|v| (v * 255.0).round() as u32);
        let bits = t[1] | t[2] << 8 | t[3] << 16;
        let rays: Vec<f64> = (0..n).map(|i| 4.0 * dot(ray(centre(i)), ray(centre(i))).sqrt()).collect();
        let half = |v: f64| (((v as f32).to_bits() >> 13) - (112 << 10)) & 0x7fff;
        let trace = |instance: u32, of: &dyn Fn(usize) -> f64| -> Vec<u32> {
            (0..n).flat_map(|i| [half(of(i)), instance << 17 | 5, 0x8000_0000]).collect()
        };
        let still = [[1.0f32, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let rest: Vec<u32> = still.concat().into_iter().chain(still.concat()).map(f32::to_bits).collect();
        // Another way at every other texel, as leaves go.
        let sways = |i: usize, by: f32| if i % 2 == 0 { [by, 0.5 * by, 0.0] } else { [-by, 0.0, 0.25 * by] };
        let words = |by: f32| (0..n).map(|i| velocity_word(sways(i, by))).collect::<Vec<u32>>();
        let want = |by: f32| -> Vec<Option<[f64; 2]>> {
            let of = |i: usize| {
                let c = centre(i);
                let v = sways(i, by).map(f64::from);
                // Back to where it was; its mirror image goes the other way in depth.
                let image = plus(plus(ray(c).map(|v| 5.0 * v), unit(ray(c)), rays[i]), [-v[0], -v[1], v[2]], 1.0);
                let to = pixel(image);
                Some([to[0] - c[0], to[1] - c[1]])
            };
            (0..n).map(of).collect()
        };
        let mut scene = Scene {
            depth: vec![stored_depth(9.0); n],
            normals: vec![packed(normal); n],
            hits: vec![[-3.0, 0.0, 0.0, 0.0]; n],
            vectors: vec![[0.0; 4]; n],
            previous: vec![9.0; n],
            eye: [0.0; 3],
            flags: HISTORY | CURVED | LAYER_SEEN | LAYER_MOTION,
            glass: Some(Glass {
                layer: vec![[bits, stored_depth(5.0).to_bits()]; n],
                hits: rays.iter().map(|d| [*d as f32, 0.0, 0.0, 0.0]).collect(),
                rays: vec![0x8000_0000; n],
            }),
            traces: vec![trace(0, &|_| 3.0), trace(1, &|i| rays[i])],
            // (The opaque trace's own words are of another thing.)
            motions: vec![vec![velocity_word([1.0, 1.0, 1.0]); n], words(0.4)],
            pairs: [vec![2, 0, 0, 0], rest.clone(), rest].concat(),
            floor: 0.0,
            blur: false,
        };
        let still = |scene: &Scene| run_pass(scene).iter().all(|m| m[0].abs() < 0.01 && m[1].abs() < 0.01);
        let off = farthest(&run_pass(&scene), &want(0.4));
        eprintln!("sway in glass: {off:.4} pixels off at most");
        assert!(off < 0.05, "{off} pixels off");
        // Whichever was recorded last.
        scene.traces.reverse();
        scene.motions.reverse();
        assert!(farthest(&run_pass(&scene), &want(0.4)) < 0.05, "the other order");
        // Less than a pixel a frame, as leaves mostly go: followed all the same.
        scene.motions[0] = words(0.05);
        let small = run_pass(&scene);
        assert!(farthest(&small, &want(0.05)) < 0.01, "a small move");
        assert!(small.iter().any(|m| m[0].abs() > 0.05), "a small move is one");
        // The motion blur's vectors leave it out.
        scene.motions[0] = words(0.4);
        scene.blur = true;
        assert!(still(&scene), "the blur");
        scene.blur = false;
        assert!(farthest(&run_pass(&scene), &want(0.4)) < 0.05, "Ray Reconstruction's beside it");
        scene.motions[0] = words(0.05);
        // Below what the places' last bit makes: at rest.
        scene.floor = 0.1;
        assert!(still(&scene), "the last bit");
        scene.floor = 0.0;
        // Switched off, at rest, not there before (its whole place for a move), and with no picture given: at rest.
        scene.flags &= !LAYER_MOTION;
        assert!(still(&scene), "switched off");
        scene.flags |= LAYER_MOTION;
        scene.motions[0] = vec![0; n];
        assert!(still(&scene), "at rest");
        scene.motions[0] = vec![velocity_word([-384.0, 1560.0, 24.0]); n];
        assert!(still(&scene), "not there before");
        scene.motions.clear();
        assert!(still(&scene), "no picture");
    }

    #[cfg(windows)]
    #[test]
    fn the_blur_is_what_it_was_without_the_traces_words() {
        let n = (SIDE * SIDE) as usize;
        let normal = [0.0, 0.0, -1.0];
        let t = packed(normal).map(|v| (v * 255.0).round() as u32);
        let bits = t[1] | t[2] << 8 | t[3] << 16;
        let rays: Vec<f64> = (0..n).map(|i| 4.0 * dot(ray(centre(i)), ray(centre(i))).sqrt()).collect();
        let half = |v: f64| (((v as f32).to_bits() >> 13) - (112 << 10)) & 0x7fff;
        let row = |x: f32| vec![vec![1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], vec![1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]]
            .concat().into_iter().map(f32::to_bits).collect::<Vec<u32>>();
        for layers in [LAYER_SEEN, LAYER_SEEN | LAYER_OBJECTS] {
            let mut scene = Scene {
                depth: vec![stored_depth(9.0); n],
                normals: vec![packed(normal); n],
                hits: vec![[-3.0, 0.0, 0.0, 0.0]; n],
                vectors: (0..n).map(|i| [(i % 7) as f32 - 3.0, (i % 5) as f32, 0.0, 0.0]).collect(),
                previous: vec![9.0; n],
                eye: [0.12, -0.03, 0.2],
                flags: HISTORY | CURVED | layers,
                // glass on the left half only
                glass: Some(Glass {
                    layer: (0..n).map(|i| if i % 32 < 16 { [bits, stored_depth(5.0).to_bits()] } else { [0, 0] }).collect(),
                    hits: rays.iter().map(|d| [*d as f32, 0.0, 0.0, 0.0]).collect(),
                    rays: vec![0x8000_0000; n],
                }),
                traces: vec![(0..n).flat_map(|i| [half(rays[i]), 1 << 17 | 5, 0x8000_0000]).collect()],
                motions: vec![(0..n).map(|i| velocity_word([0.3, (i % 9) as f32 * 0.1, -0.2])).collect()],
                pairs: [vec![2, 0, 0, 0], row(0.25), row(-0.5)].concat(),
                floor: 0.0,
                blur: true,
            };
            let mut both = |blur: bool| {
                scene.blur = blur;
                scene.flags &= !LAYER_MOTION;
                let off = run_pass(&scene);
                scene.flags |= LAYER_MOTION;
                (off, run_pass(&scene))
            };
            let same = |(a, b): &(Vec<[f32; 2]>, Vec<[f32; 2]>)| a.iter().zip(b).filter(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)).count();
            let (blur, rr) = (both(true), both(false));
            eprintln!("layers {layers:x}: blur the same at {} of {n}, Ray Reconstruction's at {}", same(&blur), same(&rr));
            let apart = |(a, b): &(Vec<[f32; 2]>, Vec<[f32; 2]>)| a.iter().zip(b).map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs())).fold(0.0f32, f32::max);
            for i in [5usize, 6, 200, 500] { eprintln!("  {i}: blur off {:?} on {:?}, RR off {:?} on {:?}", blur.0[i], blur.1[i], rr.0[i], rr.1[i]); }
            eprintln!("  farthest apart: blur {} RR {}", apart(&blur), apart(&rr));
            assert!(apart(&blur) < 0.01, "apart");
            assert!(same(&rr) < n * 3 / 4 && same(&rr) >= n / 2 - 64);
            assert!(blur.0.iter().any(|m| m[0].abs() > 0.5));
        }
    }

    #[test]
    fn the_least_motion_grows_with_the_place() {
        let floor = |v: f64| motion_floor(&[3.0, -v, 70.0]);
        assert_eq!(floor(1511.0), 2.0f32.powi(-12));
        assert_eq!(floor(7373.0), 2.0f32.powi(-10));
        assert!(floor(0.0) > 0.0 && motion_floor(&[f64::INFINITY; 3]).is_finite() && motion_floor(&[f64::NAN; 3]).is_finite());
    }

    /// The same for an opaque mirror: only with its own flag.
    #[cfg(windows)]
    #[test]
    fn a_swaying_thing_moves_its_reflection_in_an_opaque_mirror() {
        let n = (SIDE * SIDE) as usize;
        let (mut scene, _) = wall([0.0; 3], 5.0, HISTORY | CURVED | LAYER_MOTION);
        let length = (((4.0f32).to_bits() >> 13) - (112 << 10)) & 0x7fff;
        scene.traces = vec![(0..n).flat_map(|_| [length, 5, 0x8000_0000]).collect()];
        scene.motions = vec![vec![velocity_word([0.25, 0.0, 0.0]); n]];
        scene.pairs = vec![0; 4];
        assert!(run_pass(&scene).iter().all(|m| m[0].abs() < 0.01 && m[1].abs() < 0.01), "the layers' flag only");
        scene.flags |= OPAQUE_MOTION;
        let want: Vec<_> = (0..n)
            .map(|i| {
                let c = centre(i);
                let to = pixel(plus(plus(ray(c).map(|v| 5.0 * v), unit(ray(c)), 4.0), [-0.25, 0.0, 0.0], 1.0));
                Some([to[0] - c[0], to[1] - c[1]])
            })
            .collect();
        let off = farthest(&run_pass(&scene), &want);
        assert!(off < 0.05, "{off} pixels off");
    }
}
