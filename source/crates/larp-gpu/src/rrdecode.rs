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
//!   render size and the last frame's camera (kept here, frame to frame);
//!   a flat mirror only (Fidelity's curvature, Gauss-Newton solve, history and
//!   reflected-instance motion are not ported);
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
/// and words, the water's roughness bias copied on the card.
const SRVS: u32 = 14;
/// Views in a heap: the shader resource views, then the five outputs and
/// the reflection trace's hit words and the instances' pairs of transforms
/// (`crate::rr_objects`; null views where they are not read).
const VIEWS: u32 = SRVS + 7;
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

const ROOT: &str = "RootConstants(num32BitConstants=41, b0), DescriptorTable(SRV(t0, numDescriptors=14), UAV(u0, numDescriptors=7))";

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
    uint padding;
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
RWTexture2D<float4> albedo_out : register(u0);
RWTexture2D<float4> normal_roughness_out : register(u1);
RWTexture2D<float4> specular_out : register(u2);
RWTexture2D<float> hit_distance_out : register(u3);
RWTexture2D<float2> specular_mv_out : register(u4);
// The reflection trace's hit words (three a texel) and the instances' pairs of transforms (crate::rr_objects):
// read only, null where words_pitch is 0.
RWStructuredBuffer<uint> hit_words : register(u5);
RWStructuredBuffer<uint> instance_pairs : register(u6);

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
// for a ray that left the scene, 0 for none (Beer's search).
float layer_distance(int2 p, bool glass, float3 n)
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
    bool own;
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

// What the thing at h (from the eye) that pixel p's reflection ray hit moved
// by itself, from its place now to the last frame's: the motion of the
// ray-tracing instance the trace's hit words name at p's texel, between its
// transform now and the last frame's (crate::rr_objects; Fidelity's
// instance_motion). 0 where the words are not bound, the ray hit nothing, or
// the move is none or beyond 4 m.
float3 instance_motion(int2 p, float3 h)
{
    float3 moved = float3(0.0, 0.0, 0.0);
    [branch] if (words_pitch != 0u)
    {
        // (A texel past the words' rows reads 0: no hit.)
        uint2 t = (uint2)p >> words_shift;
        uint at = 3u * (t.y * words_pitch + min(t.x, words_pitch - 1u));
        uint instance = hit_words[at + 1u] >> 17;
        uint marks = hit_words[at + 2u];
        [branch] if ((marks & 0xa0000000u) == 0x80000000u && instance < instance_pairs[0])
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

// The specular motion vector at pixel p, in the units of the title's motion
// vectors: its own vector there plus how far the reflection's mirror image
// (on the view ray `ray`, one along the view, `hit` metres beyond the surface
// at view distance z, taken toward the surface as far as it is rough:
// Frostbite's specular dominant direction factor) moved on the last frame's
// screen from the surface itself; where the reflected thing is a moving
// ray-tracing instance (not under a layer: `plane`), with its motion mirrored
// across the surface (normal n). A flat mirror; the title's vector where
// that is not known (no surface, behind the last eye). The title's vector at
// a `pane` is of the room behind it, on another depth: the pane's own point
// is taken instead, as if it kept its place (none behind the last eye).
float2 specular_motion(int2 p, float z, float3 ray, float3 n, bool layer, bool pane, float roughness, float hit)
{
    float2 mv;
    [branch] if (pane)
    {
        float2 was;
        bool ahead = previous_pixel(z * ray, was);
        mv = ahead ? (was - ((float2)p + 0.5)) / mv_scale : float2(0.0, 0.0);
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
        float3 surface = z * ray;
        float3 dir = normalize(ray);
        float3 mirrored = float3(0.0, 0.0, 0.0);
        [branch] if (!layer && hit < FAR && roughness < 0.5 && dot(n, dir) < 0.0)
        {
            float3 thing = instance_motion(p, surface + reflect(dir, n) * hit);
            mirrored = thing - 2.0 * dot(thing, n) * n;
        }
        float3 image = surface + follow * (dir * min(hit, FAR) + mirrored);
        float2 from;
        float2 to;
        bool known = previous_pixel(surface, from);
        known = previous_pixel(image, to) && known;
        if (known)
            r = motion_for_rr(mv + (to - from) / mv_scale, mv);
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
    float zc = has_depth ? linear_depth(raw_depth) : 0.0;
    [branch] if (layer.on)
    {
        float d = layer_distance(int2(id.xy), layer.glass, normal);
        if (d > 0.0)
        {
            hit = lerp(64.0, clamp(d, 0.12, 64.0), saturate((0.48 - rough) / 0.12));
            mirror_hit = d;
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
        specular_mv_out[id.xy] = specular_motion(int2(id.xy), zc, view_ray, normal, layer.on, pane, rough, mirror_hit > 0.0 ? mirror_hit : FAR);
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
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Outputs {}
// SAFETY: as above.
unsafe impl Sync for Outputs {}

static OUTPUTS: Mutex<Option<Arc<Outputs>>> = Mutex::new(None);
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
    let flags = (u32::from(has_hit) * HIT)
        | (u32::from(depth_inverted) * DEPTH_INVERTED)
        | (u32::from(depth.is_some()) * DEPTH)
        | (u32::from(mirror) * HIT_MIRROR)
        | (u32::from(specular_mv) * SPECULAR_MV);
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
    ];
    let out_formats = [
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16_FLOAT,
        DXGI_FORMAT_R16G16_FLOAT,
    ];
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
        for (i, (out, format)) in outs.iter().zip(out_formats).enumerate() {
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
                at(SRVS as usize + i),
            );
        }
        // u5 the hit words, u6 the pairs: words of structured buffers (a
        // null view of one word where not read). The words' host copy is a
        // buffer the title's trace writes, in a state a UAV reads
        // (`crate::shadow`); the pairs rest as UAVs (`crate::rr_objects`).
        let words_view = objects.as_ref().map(|b| (&b.words.0, b.words.1, b.words.2));
        let pairs_view = objects.as_ref().map(|b| (&b.pairs, 0u64, crate::rr_objects::PAIR_WORDS));
        for (i, buffer) in [(SRVS as usize + 5, words_view), (SRVS as usize + 6, pairs_view)] {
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
        let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, READ, uav)));
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(size[0].div_ceil(GROUP), size[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&outs.map(|o| crate::host::transition(o, uav, READ)));
    }
    list.hold(Box::new(outputs.clone()));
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
            "bias_marker",
        ];
        assert_eq!(inputs.len(), SRVS as usize);
        for (n, input) in inputs.iter().enumerate() {
            assert!(SOURCE.contains(&format!("{input} : register(t{n});")), "{input}");
        }
        let outputs = [
            "albedo_out", "normal_roughness_out", "specular_out", "hit_distance_out", "specular_mv_out", "hit_words",
            "instance_pairs",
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
}
