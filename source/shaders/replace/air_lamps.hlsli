// air_lamps.hlsli: the lamps' glow in the air between a mirror and what it shows, by the street's rule.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c), whose third program (PARTS 8) runs this and nothing else.
//
// In the street a march of its own makes that glow (scattering_transmittance_system:CS_GatherRaymarchedLocalLightsClassified16 and 18,
// 6697dff15287e544 and b461734931c923ed): for every lamp of a tile of the picture it walks the part of the way inside the lamp's reach, and
// what it finds goes to a small picture that the haze is laid over the street with. The programs that light a reflection's hits, and the one
// for its misses, have the haze of sky and sun and nothing of the lamps. By night that is most of the haze from 15 to 90 m.
//
// The title's rule, for a point of the way (read in the listing of 6697dff15287e544):
//     light  = colour * power * radius^2 / distance^2 (a spot: of the point pushed off the lamp, + radius^2), its reach out of the HIGH half of its word
//              +124, its cone, its pipe, its planes, its fade: as on a surface (second_lights.hlsli), but no cosine, no 1/pi, no table of how large it looks
//     phase  = (1 - g^2) / (4 pi (1 + g^2 - 2 g c)^1.5), g the air's (by what of it scatters) times 1 - the lamp's own part (+52, from bit 25, 127ths)
//     adds   = light * phase * scattering * shadow * pictures * what the air lets through on the way to the mirror
//     along the way in DEPTH (0x16d4-0x16e4, 0x279c, 0x4b4c: its steps are taken along the camera's axis, not along the look), so what a look off the
//     middle adds is less by the cosine of its angle to the axis. The camera in the mirror has the same looks, so here it is the eye's.
// Lamps with bit 17 are out of it. Lamps for indoors (bit 20) shine in the street's air only inside the title's volumes of rooms, which this table
// does not have: out as well. So are rectangles (type 3). The shadow is the shadow map, by the square of its strength.
//
// The street takes 2 to 32 steps a lamp and its picture has 1/4 of the pixels each way. Here each pixel has two points by chance, without a bias:
//   1. The wave's lanes share the lamps out and keep those whose ball reaches the wave's rays (its `tile`).
//   2. For each of those, one point of its own on the part of the way inside its ball and its cone, equal in the angle the lamp sees.
//   3. One lamp of them by its light there; for this one the air, the shadow map and the pictures. Twice.
// What comes out has the unit of what the hit programs store (their light times the exposure's second word) and goes to a picture of its own
// behind the answers (`Told::air`), where they add it to their end (crates/larp-shader, `air_lamps`).
//
// Needs second_ray.hlsli and second_lights.hlsli.

static uint2 pass_picture = 0u;                                                     // second_head's, set by main: one for all lanes

#ifndef AIR_ONCE
#define AIR_ONCE(x) WaveReadLaneFirst(x)
#endif
static const float AIR_FOUR_PI = 0.0795774715f;

struct AirAt { float3 scatter, stops; float g; };

struct Air
{
    uint atm, fog, table_, ground, rain;
    Same shape, place;
    float3 camera;
    // What air_at asks of the day's tables at every point: one for all lanes and points of a run, read once.
    float4 b4, c4, e0, tall, low, high;
    float2 middle, kinds;
    float below, per, foggy;
    float3 even;
};

float3 air_words3(uint e, uint off) { return asfloat(cbv_load4(e, off).xyz); }
float air_word(uint e, uint off) { return asfloat(cbv_load4(e, off).x); }

Air air_told(uint globals, float3 camera)
{
    Air a;
    a.atm = table_entry(globals, 0x1000u);
    a.fog = table_entry(globals, 0x1080u);
    a.table_ = table_entry(globals, 0x8a0u);
    a.ground = table_entry(globals, 0x7c0u);
    a.rain = table_entry(globals, 0x880u);
    a.shape = same_of(table_entry(globals, 0x320u));
    a.place = same_of(table_entry(globals, 0x380u));
    a.camera = camera;
    a.b4 = asfloat(AIR_ONCE(cbv_load4(a.atm, 0xb4u)));
    a.c4 = asfloat(AIR_ONCE(cbv_load4(a.atm, 0xc0u)));
    a.e0 = asfloat(AIR_ONCE(cbv_load4(a.atm, 0xe0u)));
    a.tall = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x3e0u)));
    a.low = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x420u)));
    a.high = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x430u)));
    a.middle = asfloat(AIR_ONCE(same_words2(a.shape, 0x258u)));
    a.kinds = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x480u)).xy);
    a.below = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x918u)).x);
    a.per = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x3f0u)).x);
    a.foggy = asfloat(AIR_ONCE(same_word(a.place, 0x6dcu)));
    a.even = asfloat(AIR_ONCE(cbv_load4(a.fog, 0x380u)).xyz);
    return a;
}

// The air at `p` (from the camera), `way` from the mirror: as the hit programs have it (their haze) and the title's march.
AirAt air_at(Air a, float3 p, float way)
{
    float3 w = p + a.camera;
    float below = a.below;
    float r = length(float3(w.xy - a.middle, w.z + below)), h = r - below;

    // The clean air and its dust: a table by height, times how much of it today and how far off.
    float4 b4 = a.b4, c4 = a.c4, e0 = a.e0;
    float t = saturate(e0.x * way), k = b4.y, c = b4.z;
    float gain = k > t ? k * t / (c * (k - t) + t) : (t - 1.0f) * (1.0f - k) / ((1.000001f - t) - c * (k - t)) + 1.0f;
    float much = ((c4.y - c4.x) * saturate(r * e0.y + e0.z) + c4.x) * ((b4.x - 1.0f) * saturate(gain) + 1.0f);
    Texture2D<float4> heights = ResourceDescriptorHeap[min(a.table_, NULL_SLOT)];
    float u = sqrt(saturate(0.00025f * h));
    AirAt o;
    o.scatter = heights.SampleLevel(clamp_sampler, float2(u, 0.375f), 0.0f).xyz * much;
    o.stops = heights.SampleLevel(clamp_sampler, float2(u, 0.625f), 0.0f).xyz * much;
    float2 kinds = a.kinds;
    float all = max(o.scatter.x, max(o.scatter.y, o.scatter.z)), g = kinds.x * all;

    // The fog on the ground, below its map's height.
    if (w.z < a.foggy)
    {
        float4 fit = asfloat(cbv_load4(a.fog, 0x210u));                              // (scale; the next row has the shift)
        float2 shift = asfloat(cbv_load4(a.fog, 0x220u).xy);
        Texture2D<float4> map = ResourceDescriptorHeap[min(a.ground, NULL_SLOT)];
        float4 here = map.SampleLevel(lamp_border, float2(fit.x * w.x + shift.x, 1.0f - shift.y - fit.y * w.y), 0.0f);
        float fog = saturate((here.x - w.z) / (1e-7f + air_word(a.fog, 0xa7cu))) * here.z;
        float3 s = air_words3(a.fog, 0x330u) * fog;
        o.scatter += s;
        o.stops += air_words3(a.fog, 0x390u) * fog;
        float most = max(s.x, max(s.y, s.z));
        all += most;
        g += kinds.y * most;
    }

    // The rain, where its map has some.
    float4 tall = a.tall;
    float2 blown = asfloat(cbv_load4(a.fog, 0x848u).xy) * saturate(1.0f - h / tall.x);
    float per = a.per;
    Texture2D<float4> wet = ResourceDescriptorHeap[min(a.rain, NULL_SLOT)];
    float there = wet.SampleLevel(leaf_sampler, (w.xy + blown) * per + 0.5f, 0.0f).x;
    if (there > 0.0f)
    {
        float rain = saturate(1.0f - 20.0f * (saturate((h - tall.x) * tall.z) - (air_word(a.fog, 0x83cu) - 0.05f))) * there * air_word(a.fog, 0xa9cu);
        float3 s = air_words3(a.fog, 0x340u) * rain;
        o.scatter += s;
        o.stops += air_words3(a.fog, 0x3a0u) * rain;
        float most = max(s.x, max(s.y, s.z));
        all += most;
        g += kinds.y * most;
    }

    // Two layers of even fog that the hit programs have and the title's march has not: they stop light here and add none.
    float4 low = a.low, high = a.high;
    float2 left = saturate(1.0f - (h - float2(low.x, high.x)) * float2(low.y, high.y));
    left *= left * left;
    o.stops += a.even * (low.z * left.x + high.z * left.y);

    o.g = all > 0.0f ? g / all : 0.0f;
    return o;
}

// What the air between the mirror and the point `way` along lets through: as the hit programs cut their way, 200 m and the rest, each by its middle.
float3 air_through(Air a, float3 surface, float3 dir, float way)
{
    float first = min(way, 200.0f);
    float3 stops = air_at(a, surface + dir * (0.5f * first), 0.5f * first).stops * first;
    if (way > 200.0f)
        stops += air_at(a, surface + dir * (0.5f * (way + 200.0f)), 0.5f * (way + 200.0f)).stops * (way - 200.0f);
    return exp(-stops);
}

float air_phase(float g, float c) { return AIR_FOUR_PI * (1.0f - g * g) * pow(max(1.0f + g * g - 2.0f * g * c, 1e-6f), -1.5f); }

// One lamp's light at `p` over its colour, without shadow and pictures; `dir`: the way to it.
float air_lamp(Same lights, uint at, float3 p, out float3 dir)
{
    uint4 w0 = same_words4(lights, at), w16 = same_words4(lights, at + 16u), w48 = same_words4(lights, at + 48u);
    uint type = w16.z >> 30u;
    float3 axis = lamp_axis(w16.yz);
    float2 size = lamp_halves(same_word(lights, at + 44u));
    float3 middle = asfloat(w0.xyz) - p, to = middle;
    if (type == 2u)
    {
        float3 along = axis * size.y, from = middle - 0.5f * along;
        to = from + along * saturate(-dot(from, along) / max(dot(along, along), 1e-12f));
    }
    float d2 = max(dot(to, to), 1e-8f), reach = f16tof32(same_word(lights, at + 124u) >> 16u) * d2, window = saturate(1.0f - reach * reach);
    dir = to * rsqrt(d2);
    float r2 = size.x * size.x, much = window * window, ratio = r2 / d2;
    if (!(much > 0.0f))
        return 0.0f;
    if (type == 1u)
    {
        uint2 w64 = same_words2(lights, at + 64u);
        float along = -dot(to, axis);
        float3 pushed = to + float(w64.x >> 24u) / 255.0f * axis;
        float2 cone = lamp_halves(w16.w), edge = lamp_halves(w64.y), bore = lamp_halves(same_word(lights, at + 92u));
        float a = saturate(saturate(-dot(axis, dir)) * cone.x + cone.y), a2 = a * a;
        much *= a * (a - a2 + a2 * a2 * (3.0f - 2.0f * a2));
        float g = saturate(max(0.0f, along - bore.y) * bore.x);
        float x = saturate(length(along * axis + to) * (g * g * (3.0f - 2.0f * g) * (edge.x - edge.y) + edge.y));
        much *= 1.0f - x * x * (3.0f - 2.0f * x);
        ratio = r2 / (dot(pushed, pushed) + r2);
    }
    if ((w16.z & 0x1000000u) != 0u)
    {
        float inside = 1.0f;
        for (uint k = 0u, planes = min(w48.w >> 24u, 8u); k < planes && inside > 0.0f; ++k)
        {
            float4 plane = asfloat(same_words4(lights, at + 160u + 32u * k));
            float s = saturate(plane.w - dot(middle, plane.xyz));
            inside *= s * s;
        }
        much *= (w16.z & 0x8000000u) != 0u ? 1.0f - inside : inside;
    }
    much *= f16tof32((w16.x >> 17u) & 0x7fe0u) * saturate(d2 * f16tof32(w48.w) + asfloat(w48.z));
    return much * ratio * asfloat(same_word(lights, at + 88u));
}

// The pictures a lamp shines through (lamp_light, second_lights.hlsli).
float3 air_pictures(Same lights, uint at, float3 p, float3 dir)
{
    uint4 w48 = same_words4(lights, at + 48u), w64 = same_words4(lights, at + 64u);
    uint picture = w48.x & 0xffffffu, second = w64.w & 0xffffffu;
    float3 light = 1.0f;
    if (picture == 0u && second == 0u)
        return light;
    uint4 w16 = same_words4(lights, at + 16u), w32 = same_words4(lights, at + 32u);
    uint type = w16.z >> 30u;
    float3 axis = lamp_axis(w16.yz), up = lamp_axis(w32.xy), across = cross(axis, up);
    float2 size = lamp_halves(w32.w);
    float3 middle = asfloat(same_words3(lights, at)) - p, to = middle;
    if (type == 2u)
    {
        float3 along = axis * size.y, from = middle - 0.5f * along;
        to = from + along * saturate(-dot(from, along) / max(dot(along, along), 1e-12f));
    }
    float d2 = max(dot(to, to), 1e-8f);
    float3 turned = to + (type == 2u ? float(w48.x >> 24u) / 255.0f * (middle - to) : 0.0f);
    turned = float3(dot(across, turned), -dot(up, turned), dot(axis, turned));
    if (picture != 0u)
    {
        float3 c;
        uint slot = sun_leaf_slot(picture);
        if (type == 1u)
        {
            float4 fits = float4(lamp_halves(same_word(lights, at + 112u)), lamp_halves(w32.z));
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
        light *= lerp(c, 1.0f, saturate(f16tof32(w48.y) * d2 + asfloat(same_word(lights, at + 100u))));
    }
    if (second != 0u)
    {
        float3 c;
        uint slot = sun_leaf_slot(second);
        if (type == 1u)
        {
            float push = float(w64.x >> 24u) / 255.0f, on = -dot(to, axis) - push;
            float3 pushed = to + push * axis;
            uint2 w116 = same_words2(lights, at + 116u);
            float2 uv = lamp_halves(w116.y) + float2(-dot(across, pushed), dot(up, pushed)) * lamp_halves(w116.x) / (1.0f + on);
            c = sun_leaf_tex(NonUniformResourceIndex(slot)).SampleLevel(lamp_clamp, uv, float((w16.x >> 18u) & 15u) * saturate(f16tof32(same_word(lights, at + 80u)) * on)).xyz;
        }
        else
        {
            TextureCube<float4> round = ResourceDescriptorHeap[NonUniformResourceIndex(slot)];
            c = round.SampleLevel(clamp_sampler, turned, 40.0f * size.x).xyz;
        }
        light *= 1.0f + float((same_word(lights, at + 84u) >> 9u) & 255u) / 255.0f * (c - 1.0f);
    }
    return light;
}

// The part of the way inside the lamp's ball and, for a spot, its cone: `from` the mirror, x to y; none where y <= x.
float2 air_part(Same lights, uint at, uint4 w0, uint4 w16, float3 surface, float3 dir, float t)
{
    float reach = f16tof32(same_word(lights, at + 124u) >> 16u);
    float3 c = asfloat(w0.xyz) - surface;
    uint type = w16.z >> 30u;
    float r = rsqrt(max(reach, 1e-12f)) + (type == 2u ? 0.5f * lamp_halves(same_word(lights, at + 44u)).y : 0.0f);
    float b = dot(c, dir);
    float3 off = c - b * dir;
    float q = r * r - dot(off, off);
    if (!(q > 0.0f))
        return 0.0f;
    q = sqrt(q);
    float2 part = float2(max(b - q, 0.0f), min(b + q, t));
    float2 cone = lamp_halves(w16.w);
    float edge = cone.x > 0.0f ? -cone.y / cone.x : 0.0f;                            // (the cosine where the cone ends)
    if (type != 1u || !(edge > 0.0f) || part.y <= part.x)
        return part;
    float3 axis = lamp_axis(w16.yz);
    float da = dot(dir, axis), ma = -dot(c, axis), e2 = edge * edge;
    float A = da * da - e2, B = da * ma + e2 * b, C = ma * ma - e2 * dot(c, c), root = B * B - A * C;
    if (A < 0.0f)
    {
        if (!(root > 0.0f) || ma - da * B / A <= 0.0f)
            return 0.0f;
        root = sqrt(root);
        part = float2(max(part.x, (-B + root) / A), min(part.y, (-B - root) / A));
    }
    else if (root > 0.0f && A > 1e-9f)
    {
        root = sqrt(root);
        if (da > 0.0f)
            part.x = max(part.x, (-B + root) / A);
        else
            part.y = min(part.y, (-B - root) / A);
    }
    return part;
}

// `surface`: the mirror, from the camera; `dir`, `t`: the ray it sent and how far that went. `hash`: draws of its own.
float3 air_glow(Told told, uint globals, bool near_asked, float slope, float3 surface, float3 dir, float t, uint hash)
{
    Same shape = same_of(table_entry(globals, 0x320u)), lights = same_of(table_entry(globals, 0x3c0u));
    Same colours = same_of(table_entry(globals, 0x420u)), shadows = same_of(table_entry(globals, 0x0u));

    // The wave's rays as one cone from one ball, and the lamps whose balls it meets: every lane looks at some of them.
    float rays = float(WaveActiveCountBits(true));
    float3 start = WaveActiveSum(surface) / rays, axis = WaveActiveSum(dir);
    float wide = WaveActiveMax(length(surface - start)), size = length(axis);
    axis /= max(size, 1e-6f);
    float cosine = size > 1e-3f ? WaveActiveMin(dot(axis, dir)) : -1.0f, sine = sqrt(saturate(1.0f - cosine * cosine)), most = WaveActiveMax(t);
    uint count = min(same_word(shape, 0x6f0u), LAMPS_ALL);                               // how many lamps there are (at most 248)
    uint4 low = 0u, high = 0u;
    RWByteAddressBuffer listed = ResourceDescriptorHeap[MIRROR_SLOT];
    uint list = lamp_list();
    for (uint i = WavePrefixCountBits(true), step = WaveActiveCountBits(true); i < count; i += step)
    {
        uint4 its = listed.Load4(list + 16u * i);                                   // (lamp_reach.hlsli, `lamp_list`)
        if (its.w == 0u)
            continue;
        float r = asfloat(its.w & 0x7fffffffu) + wide + (its.w >> 31u != 0u ? 0.5f * lamp_halves(same_word(lights, 512u * i + 44u)).y : 0.0f);
        float3 to = asfloat(its.xyz) - start;
        float along = dot(to, axis), side = length(to - along * axis);
        if (along > most + r || (cosine > 0.0f && (along < -r || side * cosine - along * sine > r)))
            continue;
        if (i < 128u)
            low[i >> 5u] |= 1u << (i & 31u);
        else
            high[(i >> 5u) - 4u] |= 1u << (i & 31u);
    }
    low = WaveActiveBitOr(low);
    high = WaveActiveBitOr(high);

    // Each lamp its own point; two of them are taken, by their light.
    float all = 0.0f;
    uint2 taken = 0xffffffffu;
    float2 ways = 0.0f, chances = float2((float(hash & 0xffffu) + 0.5f) / 65536.0f, (float(hash >> 16u) + 0.5f) / 65536.0f), whole = 1.0f;
    uint draw = hash;
    for (uint k = 0u; k < 8u; ++k)
        for (uint bits = WaveReadLaneFirst(k < 4u ? low[k] : high[k - 4u]); bits != 0u; bits &= bits - 1u)
        {
            uint number = 32u * k + firstbitlow(bits), at = 512u * number;
            uint4 w0 = same_words4(lights, at), w16 = same_words4(lights, at + 16u);
            float2 part = air_part(lights, at, w0, w16, surface, dir, t);
            draw = draw * 0x19660du + 0x3c6ef35fu;
            if (!(part.y > part.x))
                continue;
            float3 c = asfloat(w0.xyz) - surface;
            float b = dot(c, dir), h = length(c - b * dir) + 0.05f;                 // (never right through it: the lamp has a size)
            float2 ends = atan((part - b) / h);
            float a = lerp(ends.x, ends.y, (float((draw >> 8u) & 0xffffu) + 0.5f) / 65536.0f), tangent = tan(a);
            float way = clamp(b + h * tangent, part.x, part.y), wideness = (ends.y - ends.x) * h * (1.0f + tangent * tangent);  // (1 over how likely)
            float3 to;
            float light = air_lamp(lights, at, surface + dir * way, to);
            if (!(light > 0.0f))
                continue;
            float4 colour = asfloat(same_words4(colours, 16u * (w16.x & 0x1ffu)));
            uint own = same_word(lights, at + 52u) >> 25u;
            light *= wideness * colour.w * dot(colour.xyz, float3(0.2126f, 0.7152f, 0.0722f)) * air_phase(0.5f * (1.0f - float(own) / 127.0f), dot(dir, to));
            if ((same_word(lights, at + 48u) & 0xffffffu) != 0u)                    // (behind a picture: about as bright as that is, +134)
                light *= 0.1f + 0.9f * saturate(f16tof32(same_word(lights, at + 132u) >> 16u));
            if (!(light > 0.0f))
                continue;
            all += light;
            float mine = light / all;
            for (uint n = 0u; n < 2u; ++n)
            {
                bool take = chances[n] < mine;                                      // (one draw for all, as lamps_left)
                chances[n] = take ? chances[n] / mine : (chances[n] - mine) / max(1.0f - mine, 1e-6f);
                if (take)
                {
                    taken[n] = number;
                    ways[n] = way;
                    whole[n] = wideness / light;
                }
            }
        }
    if (taken.x == 0xffffffffu && taken.y == 0xffffffffu)
        return 0.0f;

    Air air = air_told(globals, told.camera);
    float3 glow = 0.0f, moved = asfloat(same_words3(shape, 0xdcu));
#if PARTS & 8
    AirHeld held = air_hold_none(near_asked, hash);                                 // (lamps with no shadow map: air_walls.hlsli)
#endif
    for (uint n = 0u; n < 2u; ++n)
    {
        if (taken[n] == 0xffffffffu)
            continue;
        uint at = 512u * taken[n], first = same_word(lights, at + 16u), shadow = (first >> 9u) & 0x1ffu;
        float3 p = surface + dir * ways[n], to;
        float light = air_lamp(lights, at, p, to) * whole[n];
        if (shadow != 0x1ffu)
        {
            float strength = float(same_word(lights, at + 96u) >> 24u) / 255.0f;
            light *= 1.0f - (1.0f - lamp_open(shadows, 136u * shadow, same_words4(shadows, 136u * shadow), p + moved)) * strength * strength;
        }
        if (!(light > 0.0f))
            continue;
        AirAt here = air_at(air, p, ways[n]);
        float4 colour = asfloat(same_words4(colours, 16u * (first & 0x1ffu)));
        float3 adds = colour.xyz * colour.w * air_pictures(lights, at, p, to) * here.scatter * air_through(air, surface, dir, ways[n])
                    * (light * air_phase(here.g * (1.0f - float(same_word(lights, at + 52u) >> 25u) / 127.0f), dot(dir, to)));
#if PARTS & 8
        if (air_hold(held, lights, taken[n], p, adds))
            continue;
#endif
        glow += adds;
    }
#if PARTS & 8
    glow += air_held(held, globals, lights, surface, slope);
#endif
    return glow * (0.5f * all);
}

// The pixel's glow into its picture (Told::air), with the run's tag as an answer has it (second_ray.hlsli).
// `eye`: the camera's look at the mirror, one deep.
void air_lamps(Told told, uint globals, uint sizes, uint kind, uint tag, uint2 at, bool near_asked, float3 eye, float3 surface, float3 dir, float t, uint hash)
{
    uint2 picture = pass_picture;
    if (told.air == 0u || kind > 2u || at.x >= picture.x || at.y >= picture.y)
        return;
    float slope = asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x);
    float3 glow = air_glow(told, globals, near_asked, slope, surface, dir, t, hash) * (asfloat(same_word(same_of(table_entry(globals, 0x2c0u)), 4u)) * rsqrt(max(dot(eye, eye), 1.0f)));
    if (!(max(glow.x, max(glow.y, glow.z)) > 0.0f) || !(dot(glow, 1.0f) < 65504.0f))
        return;
    uint3 h = f32tof16(glow);
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    answers.Store2(told.air + 8u * ((kind * picture.y + at.y) * picture.x + at.x), uint2(h.x | h.y << 16u, h.z | tag << 16u));
}
