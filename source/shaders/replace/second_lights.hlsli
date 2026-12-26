// second_lights.hlsli: the lamps' light on what a second ray meets (second_ray.hlsli). Without it a wall in a mirror's mirror has at night
// the light probes alone, where the title's own hit programs give it the street lamps around it.
//
// The rules are the title's, as CS_ResolveVBuffer_Voxels (84e42abb9ee56d29, 0xa80-0x2fe4) has them for a point that is on no screen. That
// program is of this pass' module, so its table is ours too. The hit programs (d43289c11944a7a1, 0xb0xx-0xfc10) have the same lights at other
// places of their table; what only they ask is the room (0xcee8-0xcff4) and the object's own part (0xcc00-0xcc7c).
//
//   +0x500  a grid of six boxes around the camera, each twice as wide as the one before: eight words a cell. A bit by light, from bit 8 of
//           the first word; its bits 0 to 6 say which of the other seven are not 0. At most 248 lights.
//   +0x3c0  the lights, 512 bytes each, from the camera
//   +0x420  their colours, four floats
//   +0x0    their shadow maps, 136 bytes each
//   +0xb20  how much of a ball of light a surface sees: by the cosine and by how large the ball looks
//
// Left out: rectangles (type 3), and lights under water (bit 18), of which the streets have none by night.
//
// Needs what second_ray.hlsli needs, and its Around and Room. In the .interface file: `reads` lines for the five, samplers 2 to 4.

SamplerComparisonState lamp_shadow : register(s2, space0);
SamplerState lamp_border : register(s3, space0);
SamplerState lamp_clamp : register(s4, space0);

#if PARTS & 24
static float2 lamp_sides = 0.0f;                                                    // (lamp_walls.hlsli: how much of the light the surface sees from before it and from behind)
#endif

#include "lamp_probe.hlsli"

struct Lamps { Same lights, colours, shadows, objects; uint lut, shares, object, kind; Room room; float3 p, n, world; };

float2 lamp_halves(uint w) { return f16tof32(uint2(w, w >> 16u)); }
float3 lamp_axis(uint2 w) { float3 v = float3(lamp_halves(w.x), f16tof32(w.y)); return v * rsqrt(max(dot(v, v), 1e-12f)); }
float3 lamp_bytes(uint w) { return float3(w & 255u, (w >> 8u) & 255u, (w >> 16u) & 255u) / 255.0f; }

// 1 where the light's shadow map has nothing before the point (0x1ad8-0x1d60). `s`: the entry's first four words.
float lamp_open(Same shadows, uint at, uint4 s, float3 p)
{
    uint4 w16 = same_words4(shadows, at + 16u), w32 = same_words4(shadows, at + 32u), w48 = same_words4(shadows, at + 48u);
    float2 depth = asfloat(uint2(same_word(shadows, at + 92u), same_word(shadows, at + 100u)));
    float3 q = p + asfloat(w48.yzw);
    float3 c = float3(dot(asfloat(w16.xyz), q), dot(asfloat(uint3(w16.w, w32.xy)), q), dot(asfloat(uint3(w32.zw, w48.x)), q));
    float ref = depth.x * length(q) - depth.y;
    uint slot = sun_leaf_slot(s.y);
    if ((s.x & 3u) == 3u)
    {
        Texture2D<float> one = ResourceDescriptorHeap[NonUniformResourceIndex(slot)];
        return one.SampleCmpLevelZero(lamp_shadow, float2(-0.5f, 0.5f) * (c.xy / c.z) + 0.5f, ref);
    }
    // a cube's six sides, or three pairs of them, as the slices of a list
    float3 d = -c, m = abs(d);
    uint face;
    float2 uv;
    float major;
    if (m.z >= m.x && m.z >= m.y) { face = d.z < 0.0f ? 5u : 4u; major = m.z; uv = float2(d.z < 0.0f ? -d.x : d.x, -d.y); }
    else if (m.y >= m.x)          { face = d.y < 0.0f ? 3u : 2u; major = m.y; uv = float2(d.x, d.y < 0.0f ? -d.z : d.z); }
    else                          { face = d.x < 0.0f ? 1u : 0u; major = m.x; uv = float2(d.x < 0.0f ? d.z : -d.z, -d.y); }
    Texture2DArray<float> sides = ResourceDescriptorHeap[NonUniformResourceIndex(slot)];
    return sides.SampleCmpLevelZero(lamp_shadow, float3(uv / (2.0f * major) + 0.5f, float(face >> ((s.x >> 6u) & 1u))), ref);
}

// The light of one lamp on the point: over pi, without the box' gain.
float3 lamp_light(Lamps l, uint number)
{
    uint at = 512u * number;
#if defined(SPLIT) && (SPLIT & 8)                                              // (the others stay as they are, to the byte)
    // A ball or a spot that does not reach here, and one that lights nothing of this kind: known by two reads.
    uint4 w0 = same_words4(l.lights, at), w16 = same_words4(l.lights, at + 16u);
    if (w16.z >> 30u != 2u)
    {
        float3 way = asfloat(w0.xyz) - l.p;
        float r = f16tof32(w0.w) * max(dot(way, way), 1e-8f);
        if (!(saturate(1.0f - r * r) > 0.0f) || w16.z >> 30u == 3u || (w16.z & 0x40000u) != 0u || (w16.z & (l.kind == 1u ? 0x4000000u : 0x20000u)) != 0u)
            return 0.0f;
    }
    uint4 w32 = same_words4(l.lights, at + 32u);
#else
    uint4 w0 = same_words4(l.lights, at), w16 = same_words4(l.lights, at + 16u), w32 = same_words4(l.lights, at + 32u);
#endif
    uint flags = w16.z, type = flags >> 30u;
    float3 axis = lamp_axis(w16.yz);                                                // where it shines, or a tube's length
    float2 size = lamp_halves(w32.w);                                               // radius, length
    float3 middle = asfloat(w0.xyz) - l.p, to = middle;
    if (type == 2u)                                                                 // a tube: from its nearest point
    {
        float3 along = axis * size.y, from = middle - 0.5f * along;
        to = from + along * saturate(-dot(from, along) / max(dot(along, along), 1e-12f));
    }
    float d2 = max(dot(to, to), 1e-8f);
    float reach = f16tof32(w0.w) * d2, window = saturate(1.0f - reach * reach);
    if (!(window > 0.0f) || type == 3u || (flags & 0x40000u) != 0u || (flags & (l.kind == 1u ? 0x4000000u : 0x20000u)) != 0u)
        return 0.0f;
    float3 dir = to * rsqrt(d2);
    float r2 = size.x * size.x, ratio, much = window * window;

    // What a spot is besides a ball: its cone, and the pipe it sits in (0x1ed8-0x20a8).
    uint2 w64 = same_words2(l.lights, at + 64u);
    float push = float(w64.x >> 24u) / 255.0f, along = -dot(to, axis);
    float3 pushed = to + push * axis;
    if (type == 1u)
    {
        float2 cone = lamp_halves(w16.w), edge = lamp_halves(w64.y), bore = lamp_halves(same_word(l.lights, at + 92u));
        float a = saturate(saturate(-dot(axis, dir)) * cone.x + cone.y), a2 = a * a;
        much *= a * (a - a2 + a2 * a2 * (3.0f - 2.0f * a2));
        float g = saturate(max(0.0f, along - bore.y) * bore.x);
        float x = saturate(length(along * axis + to) * (g * g * (3.0f - 2.0f * g) * (edge.x - edge.y) + edge.y));
        much *= 1.0f - x * x * (3.0f - 2.0f * x);
        ratio = r2 / lamp_probe_off(dot(pushed, pushed) + r2);
    }
    else
        ratio = r2 / lamp_probe_off(d2);
    if (!(much > 0.0f))
        return 0.0f;

    // What it is told to light: things indoors or outdoors, the inside of its planes (0x18d8-0x1a60).
    if ((l.shares & 0x200000u) != 0u && (flags & 0xc00000u) != 0u)
    {
        // (the hit programs ask a list of theirs for kinds 0 and 1, which is not in this table: 0, as the voxels have it)
        float part = l.kind > 1u && l.object != NO_OBJECT ? asfloat(same_word(l.objects, 68u * l.object + 8u)) : 0.0f;
        much *= (flags & 0x800000u) != 0u ? 1.0f - part : part;
    }
    if ((flags & 0x100000u) != 0u)
        much *= l.room.fade;
    if ((flags & 0x200000u) != 0u)
        much *= 1.0f - l.room.fade;
    uint4 w48 = same_words4(l.lights, at + 48u);
    if ((flags & 0x1000000u) != 0u)
    {
        float inside = 1.0f;
        for (uint k = 0u, planes = min(w48.w >> 24u, 8u); k < planes && inside > 0.0f; ++k)
        {
            float4 plane = asfloat(same_words4(l.lights, at + 160u + 32u * k));
            float s = saturate(plane.w - dot(middle, plane.xyz));
            inside *= s * s;
        }
        much *= (flags & 0x8000000u) != 0u ? 1.0f - inside : inside;
    }
    much *= f16tof32((w16.x >> 17u) & 0x7fe0u) * lamp_probe_fade(size.x);           // (its fade)
    much *= saturate(d2 * f16tof32(w48.w) + asfloat(w48.z));                        // (not right at it)
    if (!(much > 0.0f))
        return 0.0f;

    // Its shadow, and whether it shines into another room: only if it has one that is whole (d43289c11944a7a1, 0xcee8-0xcff4).
    uint shadow = (w16.x >> 9u) & 0x1ffu;
    uint4 w96 = same_words4(l.lights, at + 96u), cast = 0u;
    float strength = float(w96.x >> 24u) / 255.0f;
    if (shadow != 0x1ffu)
        cast = same_words4(l.shadows, 136u * shadow);
    uint its = w96.z >> 16u;
    bool plain = its == 0u || its == ROOM_BY_FADE || its == ROOM_ITS_OWN;
    if (l.room.id != ROOM_ALL && its != l.room.id && !(l.room.id == ROOM_ITS_OWN && plain)
        && ((w96.w & 0x2000000u) != 0u || shadow == 0x1ffu || !(strength > 0.99f) || (cast.x & 0x80u) == 0u))
        return 0.0f;
    if (shadow != 0x1ffu)
        much *= 1.0f - (1.0f - lamp_open(l.shadows, 136u * shadow, cast, l.world)) * strength * strength;
    if (!(much > 0.0f))
        return 0.0f;

    float facing = dot(l.n, dir);
    Texture2D<float4> seen = ResourceDescriptorHeap[min(l.lut, NULL_SLOT)];
#if PARTS & 24
    lamp_sides = seen.SampleLevel(clamp_sampler, float2(0.5f + (facing < 0.0f ? -0.5f : 0.5f) * sqrt(abs(facing)), sqrt(saturate(0.010101f * rsqrt(ratio) - 0.010101f))), 0.0f).xy;
    much *= ratio * asfloat(same_word(l.lights, at + 88u));
#else
    much *= ratio * asfloat(same_word(l.lights, at + 88u))
          * seen.SampleLevel(clamp_sampler, float2(0.5f + (facing < 0.0f ? -0.5f : 0.5f) * sqrt(abs(facing)), sqrt(saturate(0.010101f * rsqrt(ratio) - 0.010101f))), 0.0f).x;
#endif
    if (!(much > 0.0f))
        return 0.0f;

    // Its colour, and the two pictures it shines through.
    float4 colour = asfloat(same_words4(l.colours, 16u * (w16.x & 0x1ffu)));
    float3 light = colour.xyz * colour.w;
    uint picture = w48.x & 0xffffffu, second = same_word(l.lights, at + 76u) & 0xffffffu;
    if (picture != 0u || second != 0u)
    {
        float3 up = lamp_axis(w32.xy), across = cross(axis, up);
        float4 fits = float4(lamp_halves(same_word(l.lights, at + 112u)), lamp_halves(w32.z));
        float3 turned = type == 1u ? 0.0f : to + (type == 2u ? float(w48.x >> 24u) / 255.0f * (middle - to) : 0.0f);
        turned = float3(dot(across, turned), -dot(up, turned), dot(axis, turned));
        if (picture != 0u)
        {
            float3 c;
            uint slot = sun_leaf_slot(picture);
            if (type == 1u)
            {
                float2 uv = float2(dot(across, dir), -dot(up, dir)) * fits.xy * (0.5f * fits.z / (fits.w * dot(axis, dir))) + 0.5f;
                c = sun_leaf_tex(NonUniformResourceIndex(slot)).SampleLevel(lamp_border, uv, 0.0f).xyz;
            }
            else
            {
                TextureCube<float4> round = ResourceDescriptorHeap[NonUniformResourceIndex(slot)];
                c = round.SampleLevel(clamp_sampler, turned, 0.0f).xyz;
            }
            if ((w64.x & 0xffffffu) != 0u)
                c = c.x * saturate(1.0f - c.y + lamp_bytes(w64.x));
            light *= lerp(c, 1.0f, saturate(f16tof32(w48.y) * d2 + asfloat(w96.y)));
        }
        if (second != 0u)
        {
            float3 c;
            uint slot = sun_leaf_slot(second);
            if (type == 1u)
            {
                uint2 w116 = same_words2(l.lights, at + 116u);
                float2 scale = lamp_halves(w116.x), begin = lamp_halves(w116.y);
                float on = along - push;
                float2 uv = begin + float2(-dot(across, pushed), dot(up, pushed)) * scale / (1.0f + on);
                c = sun_leaf_tex(NonUniformResourceIndex(slot)).SampleLevel(lamp_clamp, uv, float((w16.x >> 18u) & 15u) * saturate(f16tof32(same_word(l.lights, at + 80u)) * on)).xyz;
            }
            else
            {
                TextureCube<float4> round = ResourceDescriptorHeap[NonUniformResourceIndex(slot)];
                c = round.SampleLevel(clamp_sampler, turned, 40.0f * size.x).xyz;
            }
            light *= 1.0f + float((same_word(l.lights, at + 84u) >> 9u) & 255u) / 255.0f * (c - 1.0f);
        }
    }
    return light * (much * ONE_OVER_PI);
}

// All lamps' light on `p` (from the camera), whose normal is `n`; `kind`: the two last bits of its record.
float3 second_lamps(Around a, uint globals, Room room, uint object, uint kind, float3 p, float3 n)
{
    float3 q = p - asfloat(same_words3(a.shape, 0x6dcu));
    uint count = same_word(a.shape, 0x6ecu);
    float3 fit = asfloat(same_words3(a.shape, 0x6f8u));                             // half the last box' width, the gain, the boxes' scale
    uint box = uint(max(0.0f, log2(max(fit.z * max(abs(q.x), max(abs(q.y), abs(q.z))), 1e-6f))));
    if (box > 5u || count - 1u > 127u || !(fit.y > 0.0f))
        return 0.0f;
    uint3 cell = min(uint3(max(0.0f, float(count) * (q / (0.03125f * fit.x * float(1u << box)) * 0.5f + 0.5f))), count - 1u);
    uint at = 32u * (((box * count + cell.x) * count + cell.y) * count + cell.z);
    Same grid = same_of(table_entry(globals, 0x500u));
    uint first = same_word(grid, at);
    if ((first & 0xffffff7fu) == 0u)
        return 0.0f;

    Lamps l;
    l.lights = same_of(table_entry(globals, 0x3c0u));
    l.colours = same_of(table_entry(globals, 0x420u));
    l.shadows = same_of(table_entry(globals, 0x0u));
    l.objects = same_of(table_entry(globals, 0x20u));
    l.lut = table_entry(globals, 0xb20u);
    l.shares = same_word(same_of(table_entry(globals, 0x380u)), 0x70cu);
    l.object = object;
    l.kind = kind;
    l.room = room;
    l.p = p;
    l.n = n;
    l.world = p + asfloat(same_words3(a.shape, 0xdcu));
    float3 light = 0.0f;
#if defined(SPLIT) && (SPLIT & 8)
    // One lamp at a time for the whole wave, in the order each lane has them.
    for (uint k = 0u; k < 8u; ++k)
    {
        uint own = k == 0u ? first & 0xffffff00u : (first >> (k - 1u) & 1u) != 0u ? same_word(grid, at + 4u * k) : 0u;
        for (uint bits = WaveActiveBitOr(own); bits != 0u; bits &= bits - 1u)
        {
            uint bit = firstbitlow(bits);
            if ((own >> bit & 1u) != 0u)
                light += lamp_light(l, 32u * k + bit - 8u);
        }
    }
#else
    for (uint k = 0u; k < 8u; ++k)
    {
        uint bits = k == 0u ? first & 0xffffff00u : (first >> (k - 1u) & 1u) != 0u ? same_word(grid, at + 4u * k) : 0u;
        for (; bits != 0u; bits &= bits - 1u)
            light += lamp_light(l, 32u * k + firstbitlow(bits) - 8u);
    }
#endif
    return light * fit.y;
}
