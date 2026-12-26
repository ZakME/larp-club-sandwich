// lamp_back.hlsli: the street's far lamps on the OTHER side of a leaf, a cloth or a lamp's own lens. Part of far_lamps.hlsli (0873f80dd84a3c5c,
// PARTS 8), which has the light from before.
//
// The title's rule (PSSpotLight 2e1e02b1a49c1a86, 0x1530-0x159c and 0x1950-0x19cc; the hit programs have it for the lamps of their list), over the
// surface's colour and the lamp's light at the point:
//     E    = 2^((c^2 .0914 - .0962) / max(1e-4, .2 T)), c = clamp(2 T)                        T: how much it lets through
//     back = seen.y * .25 E (E^2 + 3) / pi * (1 - .8284 h) * P * (2 + (1 - g^2) / (1 + g^2 + 2 g v.l)^1.5), h = clamp(2 T - 1), g = .9 h
//     P    = (1 - .5 (1 - clamp(n.l))^5) (1 - .5 (1 - |n.v|)^5)
// seen.y: the second number of the title's picture of how much of a small ball of light a surface sees, by sign(n.l) sqrt|n.l|: about -n.l, and a
// little for a lamp just before it. T is known to the hit program alone (crates/larp-shader, near_ray), so all without it is left there:
// the sum of seen.y P / pi, and one v.l for all lamps: the one at which the last factor with g = .9 comes out as the sum's own brightness. That is
// exact for one lamp, for T of .5 or less (g is 0) and for T = 1 (g is .9).
//
// A shadow ray of its own, to one lamp taken by this light, by the same rules as from before, but from the lamp's side of the surface.

// The hit programs that know a T (their number, 9 bits): those with the curve above in their code.
static const uint BACK_KNOWN[12] = { 0xc343bacdu, 0xe1d58cfbu, 0xdb6e7d2fu, 0x83e9d3f6u, 0x2b79b1f4u, 0x5a3faa7bu, 0xdbef49dbu, 0xbca31dd7u, 0x2fd08e5du, 0xdaffafe7u, 0xfccbbcf7u, 0x00000193u };
bool back_known(uint number) { return number < 384u && (BACK_KNOWN[number >> 5u] >> (number & 31u) & 1u) != 0u; }

static const float BACK_SCALE = 1.0f / 16.0f;           // the halves hold the light times this (near_ray.rs, BACK_SCALE)

struct Back { float4 open, shut; float3 best; float reach, total, chance, side; };     // xyz light, w its brightness times the last factor
static Back back_all = (Back)0;

// By the sine-less cosine n.l, as the title samples it for a ball as small as its lamps are (PSSpotLight 0x14e4-0x1580: 1e-5 m).
float back_seen(uint globals, float facing)
{
    Texture2D<float4> seen = ResourceDescriptorHeap[min(table_entry(globals, 0xb20u), NULL_SLOT)];
    return seen.SampleLevel(clamp_sampler, float2(0.5f + (facing < 0.0f ? -0.5f : 0.5f) * sqrt(abs(facing)), 1.0f), 0.0f).y;
}

// One lamp more. `light`: its light at the point over its colour, `colour`: that, `to`: the way to it, `shadowed`: whether it throws a shadow.
void back_add(float light, float3 colour, float3 n, float3 dir, float3 to, float reach, bool shadowed)
{
    if (!(light > 0.0f))
        return;
    float facing = dot(n, normalize(to)), a = 1.0f - saturate(dot(n, back_from)), v = 1.0f - saturate(abs(dot(n, dir))), a2 = a * a, v2 = v * v;
    float3 of = colour * (light * ONE_OVER_PI * (1.0f - 0.5f * a2 * a2 * a) * (1.0f - 0.5f * v2 * v2 * v));
    float bright = dot(of, float3(0.2126f, 0.7152f, 0.0722f)), lobe = max(1.81f - 1.8f * dot(dir, back_lobe), 0.01f);
    float4 mine = float4(of, bright * 0.19f / (lobe * sqrt(lobe)));
    if (!shadowed)
    {
        back_all.open += mine;
        return;
    }
    back_all.shut += mine;
    back_all.total += bright;
    float part = bright / max(back_all.total, 1e-30f);
    if (back_all.chance < part)
    {
        back_all.best = to;
        back_all.reach = reach;
        back_all.side = facing;
        back_all.chance /= part;
    }
    else
        back_all.chance = (back_all.chance - part) / max(1.0f - part, 1e-6f);
}

// Where the host has room for it in the answers (crates/larp-gpu/src/mirror.rs, words::BACK), or 0: one that knows nothing of it.
uint back_place()
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    return WaveReadLaneFirst(words.Load(152u));
}

// The pixel's into the picture of its own (the answers' dword 60). Written wherever the light from before is, whose tag speaks for both.
void back_store(uint globals, uint pixel, bool near_asked, float cone, float3 from, float3 dir, float t, float t_min)
{
    uint at = back_place();
    if (at == 0u)
        return;
    float4 light = back_all.open;
    if (back_all.total > 0.0f)
    {
        float away = length(back_all.best), gap = FAR_LAMP_GAP * (back_all.reach > 50.0f ? 5.0f : (back_all.reach > 20.0f ? 3.0f : 1.0f));
        bool shut = false;
        if (away - gap > t_min)
        {
            RayDesc ray = sun_ray(back_all.side < 0.0f ? from + dir * (t * (2.0f / 2048.0f)) : from, back_all.best / away, t_min, away - gap);
            shut = (near_asked && near_blocked(ray, same_of(table_entry(globals, 0x240u)), cone)) || far_blocked(ray);
        }
        if (!shut)
            light += back_all.shut;
    }
    if (any(isnan(light)))
        light = 0.0f;
    float bright = dot(light.xyz, float3(0.2126f, 0.7152f, 0.0722f));
    float way = bright > 0.0f ? (pow(max(light.w / bright, 1e-6f) / 0.19f, -2.0f / 3.0f) - 1.81f) / 1.8f : 1.0f;
    uint4 h = f32tof16(float4(min(light.xyz * BACK_SCALE, 65504.0f), clamp(way, -1.0f, 1.0f)));
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    answers.Store2(at + 8u * pixel, uint2(h.x | h.y << 16u, h.z | h.w << 16u));
}
