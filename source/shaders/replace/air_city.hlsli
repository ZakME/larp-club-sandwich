// air_city.hlsli: the city's own light in the air between a mirror and what it shows, by the street's rule.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c); its third program (PARTS 8) runs this beside the lamps' glow (air_lamps.hlsli).
//
// The street's air (scattering_transmittance_system:CS_Gather_Classified_0 to 31, c7feccae4e01e454 and the others) is lit from below by a map of
// the city: a picture over the whole world, weaker with height. The programs that make what a reflection shows of the air do not have it: not the
// haze of the hits, not CS_RayMiss, nor the camera's sky cube it reads (CS_SkyRadianceCache_Camera_Gather). By night it is a quarter of the sky.
//
// The title's rule, for a step of the way (read in c7feccae4e01e454, 0x26c4-0x29a8; clouds in 8bbcbda6008eaa37, 0xe44-0x1590):
//     light = (map * colour + base) * (1 - (a + b z))^c * how near * a circle about a point; no phase, no shadow; none low in the ground's fog
//     adds  = light * scattering of clean air, dust, ground fog and rain (not of clouds: those only stop it) * what is let through so far
//     its steps are taken in depth (0x9a8-0x9d0), not along the look: both what adds and what stops are less by the cosine of its angle to the axis
//     the end times the exposure's second word
// The map is not in this pass' table: the host tells its slot, and the slots of the clouds' two pictures (crates/larp-gpu/src/mirror.rs, words::CITY).
//
// The sky of a miss: glass and water show the bare sky (their number is 1, crates/larp-shader/src/emit/by_hash/code.rs and the title's own), so it
// is added here. Smooth things' sky is multiplied by the title's 4.8 by night instead; the caller leaves it as it is.
//
// Needs second_ray.hlsli and air_lamps.hlsli.

static const uint CITY_PLACES = 3232u;                                              // mirror.rs, words::CITY, in bytes
static const uint CITY_CARDS = 4u;                                                  // (card_relief.hlsli, the fifth program)
static const uint CITY_LAMPS = 1u;                                                  // the bits of the fourth word: what this program is to make
static const uint CITY_GLOW = 2u;

struct City { uint map, cover, noise, asked; };
City city_told(uint word)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint4 w = WaveReadLaneFirst(words.Load4(CITY_PLACES + 16u * ((word >> 16u) & 15u)));
    City c;
    c.map = w.x;
    c.cover = w.y;
    c.noise = w.z;
    c.asked = w.w;
    return c;
}

// How thick the clouds are at `w` (world), `high`: 0 where they begin and 1 where they end. Without what the title adds near the camera
// (a third noise, and a wobble that ends at 8 km): the lowest clouds are 200 m up.
float city_clouds(Air a, City c, float3 w, float high)
{
    if (!(high > 0.0f && high < 1.0f) || c.cover == 0u || c.noise == 0u)
        return 0.0f;
    // (Its sampler goes round in x and y and has nothing beyond the ends in z; s0 goes round in all three.)
    Texture3D<float4> cover = ResourceDescriptorHeap[min(c.cover, NULL_SLOT)];
    float4 much = cover.SampleLevel(leaf_sampler, float3(w.xy * a.per + 0.5f, clamp(high, 1.0f / 32.0f, 31.0f / 32.0f)), 0.0f)
                * (saturate(16.0f * high + 0.5f) * saturate(16.5f - 16.0f * high) * saturate(32.0f * high));
    if (!any(much > 0.0f))
        return 0.0f;
    Texture3D<float4> noise = ResourceDescriptorHeap[min(c.noise, NULL_SLOT)];
    float2 per = asfloat(cbv_load4(a.fog, 0x960u).xy);
    float4 n = float4(noise.SampleLevel(leaf_sampler, w * per.x + air_words3(a.fog, 0x7b0u), 0.0f).xy,
                      noise.SampleLevel(leaf_sampler, w * per.y + air_words3(a.fog, 0x7c0u), 0.0f).xy) * 2.0f - 1.0f;
    float4 edge = asfloat(cbv_load4(a.fog, 0x950u));
    float thick = 0.0f;
    for (uint k = 0u; k < 4u; ++k)
    {
        if (!(much[k] > 0.0f))
            continue;
        uint at = 0xba0u + 0x70u * k;
        float4 low = asfloat(cbv_load4(a.fog, at)), up = asfloat(cbv_load4(a.fog, at + 16u)), more = asfloat(cbv_load4(a.fog, at + 32u));
        float4 first = asfloat(cbv_load4(a.fog, at + 48u)), second = asfloat(cbv_load4(a.fog, at + 64u));
        float4 now = lerp(low, up, saturate(high * more.w + more.z));
        float value = now.w * saturate(much[k] * more.x)
                    * ((first.x * n.x + second.x * n.y) * now.x + (first.y * n.z + second.y * n.w) * now.y + lerp(first.w, second.w, much[k]));
        value = max(value, 0.0f);
        thick = max(thick, lerp(edge.z, edge.w, saturate(abs(much[k] - value) * edge.y + edge.x)) * value);
    }
    return saturate(thick);
}

// The city's light in the air at `p` (from the camera), `way` from the mirror.
float3 city_light(Air a, City c, float3 p, float way)
{
    float3 w = p + a.camera;
    float4 fall = asfloat(cbv_load4(a.fog, 0x894u)), fit = asfloat(cbv_load4(a.fog, 0x8b0u)), near = asfloat(cbv_load4(a.fog, 0x8c0u));
    float4 round = asfloat(cbv_load4(a.fog, 0x8d0u));
    float left = saturate(1.0f - (fall.x + fall.y * w.z));
    if (!(left > 0.0f))
        return 0.0f;
    if (w.z < a.foggy)                                  // low in the ground's fog, where its map has any
    {
        float4 fits = asfloat(cbv_load4(a.fog, 0x210u));
        float2 shift = asfloat(cbv_load4(a.fog, 0x220u).xy);
        Texture2D<float4> ground = ResourceDescriptorHeap[min(a.ground, NULL_SLOT)];
        if (w.z < ground.SampleLevel(lamp_border, float2(fits.x * w.x + shift.x, 1.0f - shift.y - fits.y * w.y), 0.0f).y - air_word(a.fog, 0xb30u))
            return 0.0f;
    }
    Texture2D<float4> map = ResourceDescriptorHeap[min(c.map, NULL_SLOT)];
    float level = max(0.0f, log2(max(w.z, 1e-6f) / air_word(a.fog, 0x8a8u)) + 1.0f + air_word(a.fog, 0x94cu));
    float3 light = map.SampleLevel(lamp_border, fit.zw * w.xy + fit.xy, level).xyz * air_words3(a.fog, 0x880u) + air_words3(a.fog, 0xb44u);
    light *= pow(left, fall.z) * lerp(near.z, near.w, saturate(way * near.x + near.y));
    if (round.z != -1.0f)
    {
        float s = saturate((round.z * length(w.xy - round.xy) - round.w) / (1.0f - round.w));
        light *= s * s * (3.0f - 2.0f * s) + 1e-4f;
    }
    return light;
}

#ifndef CITY_STEPS
#define CITY_STEPS 24u                                                              // for ways over 400 m
#endif
static const float CITY_FAR = 50000.0f;                                             // how deep the street's march goes

// `surface`: the mirror, from the camera; `dir`, `t`: the ray it sent and how far that went; `slant`: the cosine above. `draw`: 0 to 1.
float3 city_glow(Told told, City c, uint globals, float3 surface, float3 dir, float t, float slant, float draw)
{
    Air air = air_told(globals, told.camera);

    // No further than where the light ends in height.
    float4 fall = asfloat(cbv_load4(air.fog, 0x894u));
    float2 clouds = air.tall.xz;
    float below = air.below, top = fall.y > 0.0f ? (1.0f - fall.x) / fall.y : 1e9f, start = surface.z + told.camera.z;
    t = min(t, CITY_FAR / slant);
    if (dir.z > 0.0f)
        t = min(t, max(top - start, 0.0f) / dir.z);
    else if (dir.z < 0.0f)                                                          // (a miss that looks down shows the ground's picture)
        t = min(t, max(start, 0.0f) / -dir.z);
    if (!(t > 0.0f))
        return 0.0f;
    uint steps = t < 60.0f ? 2u : t < 400.0f ? 4u : CITY_STEPS;
    float3 through = 1.0f, glow = 0.0f;
    float from = 0.0f;
    for (uint i = 0u; i < steps; ++i)
    {
        float e = float(i + 1u) / float(steps), to = t * e * e, way = lerp(from, to, draw);
        float3 p = surface + dir * way;
        AirAt here = air_at(air, p, way);
        float3 w = p + told.camera;
        float high = (length(float3(w.xy - air.middle, w.z + below)) - below - clouds.x) * clouds.y;
        float3 stops = here.stops + air_words3(air.fog, 0x3b0u) * city_clouds(air, c, w, high);
        float3 passes = exp(-stops * ((to - from) * slant));
        float3 adds = here.scatter * city_light(air, c, p, way);
        glow += through * adds * (1.0f - passes) / max(stops, 1e-9f);
        through *= passes;
        from = to;
        if (!(max(through.x, max(through.y, through.z)) > 0.001f))
            break;
    }
    return glow;
}

// The pixel's part into its picture (Told::air), on top of what the lamps left there in the same run (air_lamps.hlsli).
void air_city(Told told, City c, uint globals, uint sizes, uint kind, uint tag, uint2 at, float3 eye, float3 surface, float3 dir, float t, uint hash)
{
    uint2 picture = pass_picture;
    if (told.air == 0u || c.map == 0u || kind > 2u || at.x >= picture.x || at.y >= picture.y)
        return;
    float3 glow = city_glow(told, c, globals, surface, dir, t, rsqrt(max(dot(eye, eye), 1.0f)), (float(hash >> 8u & 0xffffu) + 0.5f) / 65536.0f)
                * asfloat(same_word(same_of(table_entry(globals, 0x2c0u)), 4u));
    if (!(max(glow.x, max(glow.y, glow.z)) > 0.0f))
        return;
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint place = told.air + 8u * ((kind * picture.y + at.y) * picture.x + at.x);
    if ((c.asked & CITY_LAMPS) != 0u)
    {
        uint2 was = answers.Load2(place);
        if (was.y >> 16u == tag)
            glow += f16tof32(uint3(was.x & 0xffffu, was.x >> 16u, was.y & 0xffffu));
    }
    if (!(dot(glow, 1.0f) < 65504.0f))
        return;
    uint3 h = f32tof16(glow);
    answers.Store2(place, uint2(h.x | h.y << 16u, h.z | tag << 16u));
}
