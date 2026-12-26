// far_lamps.hlsli: the light of the street's far lamps on what a sharp reflection shows.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c), whose third program (PARTS 8) runs it.
//
// The programs that light a reflection's hits know the 248 lamps of the title's ray tracing list, all within some 100 m of the camera. The
// street has more: past that the title draws every lamp as a ball or cone of light over the picture (PSSpotLight, PSPointLight,
// PSCapsuleLight, PSQuadLight 1407289e381df336): the real lamps that are loaded, and where they are not the "LOD lights" of its map files,
// which stand at the same places with the same light. So a wall lit by its own lamps at 150 m was black in glass.
//
// The host (crates/larp-gpu/src/far_lamps.rs) keeps all lamps of the loaded map that are on now, in cells by place, and a share for each:
// 0 where the hits' own list has the lamp. Here the light of the lamps around the hit is summed by the title's own rule:
//     window  = clamp(1 - (d^2 / r^2)^2)^2
//     cone    = a (a - a^2 + a^4 (3 - 2 a^2)), a = clamp((cos - cos outer) / (cos inner - cos outer))      (a spot)
//     plane   = clamp(plane.w - plane . (lamp - p))^2                                                     (where it has one)
//     light   = colour * strength * window * cone * plane * n.l / d^2     (a pipe: from its nearest point)
//               colour * strength * window * plane * 2 S c / (w h), S the angle in space, c the mean cosine of middle and corners   (a pane)
//     fade    = clamp((end - d + w) / w) by the camera's distance, for the lamp's level                    (title+0x554d830)
// One ray for a shadow, to one lamp taken by its light, as the street's own pass sends them (b0f711280e298008). That pass knows the lamps of
// one list only (its u5+0x0): spots and balls of every level that look large enough from the camera, FAR_LAMP_SHADOWED. No pipes, no panes.
// The others light the street without a shadow.
// What comes out is over pi and without the surface's colour: the hit programs add it to their light around (crates/larp-shader, near_ray).
//
// Not there: the pictures some lamps shine through, and shine (only what is even). A loaded spot's size: lamp_disc.hlsli.
// The title lights a hit by one of these itself: the strongest spot of the map files (level 2, reach 15 m or more) that a grid of 16 m cells
// about the camera names there, without a shadow (hit program d43289c11944a7a1, 0xfc10-0x10398). It keeps the shine of that one.
//
// What falls on the other side of a leaf or a lens: lamp_back.hlsli.
//
// Needs lamp_reach.hlsli, second_ray.hlsli, hit_cones.hlsli (hit_normal), near_blocked, far_blocked, sun_ray.

static const uint FAR_LEVELS = 8u;                                                  // cells of 4 m to 512 m (far_lamps.rs, LEVELS)
static const uint FAR_CELL_END = 0xffffffffu;
// How far before the lamp its ray ends, for a reach up to 20 m; three times that up to 50 m, five times above (b0f711280e298008, 0x15a0-0x15f8;
// its constants +0x98 and +0x9c, table entry 0x8c0, were .5 and 0 at two places).
#ifndef FAR_LAMP_GAP
#define FAR_LAMP_GAP 0.5f
#endif
// A lamp throws a shadow in the street if its reach is this part of its way from the camera or more (measured from the list's rows, not read:
// the smallest rows and the largest balls that are not there meet at .05).
#ifndef FAR_LAMP_SHADOWED
#define FAR_LAMP_SHADOWED 0.05f
#endif

static bool back_asked = false;                         // whether this hit's program knows how much its surface lets through (lamp_back.hlsli)
static float back_even = 0.0f;                          // far_lamp's second answer: what falls on the other side, all but the lamp's colour

#include "lamp_disc.hlsli"
#include "lamp_back.hlsli"

float3 far_octahedral(uint w)
{
    float2 o = float2(w & 0xffffu, w >> 16u) * (2.0f / 65535.0f) - 1.0f;
    float3 n = float3(o, 1.0f - abs(o.x) - abs(o.y));
    float fold = saturate(-n.z);
    n.x += n.x >= 0.0f ? -fold : fold;
    n.y += n.y >= 0.0f ? -fold : fold;
    return normalize(n);
}

// What the host tells of them (crates/larp-gpu/src/mirror.rs, words LAMPS and LIT), or 0: where they are among its words, and where the
// picture of their light begins in the answers. Read here and not in second_told, so the pass' two halves stay as they are to the byte.
uint2 far_told()
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint2 told = WaveReadLaneFirst(words.Load2(144u));
    return told.x != 0u ? told : 0u;
}

// Where the hit programs find that picture (the answers' dword 52), or 0. By one lane of the run.
void far_head(bool second)
{
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    answers.Store(52u, second ? far_told().y : 0u);
    answers.Store(60u, second && far_told().y != 0u ? back_place() : 0u);           // (lamp_back.hlsli)
}

// The angle a triangle's or pane's edge lies at: the angle between two planes.
float far_edge(float3 a, float3 b) { return acos(clamp(dot(a, b), -1.0f, 1.0f)); }

// One lamp's light on a point at `p` (in the world) with normal `n`, over its colour. `to`: the way to it.
float far_lamp(uint globals, ByteAddressBuffer data, uint at, float3 p, float3 n, float3 dir, float3 camera, float4 ends, float4 widths, out float3 to, out float reach, out uint colour)
{
    uint4 w0 = data.Load4(at), w1 = data.Load4(at + 16u);
    float3 middle = asfloat(w0.xyz) - p;
    reach = asfloat(w0.w);
    to = middle;
    colour = w1.z;
    back_even = 0.0f;
    uint kind = (w1.z >> 24u) & 7u, level = min((w1.z >> 27u) & 3u, 2u);
    float2 size = asfloat(data.Load2(at + 52u));                                    // a pipe's length; a spot's cos outer, 1 / (cos inner - cos outer); a pane's sides
    float r2 = reach * reach;
    if (kind != 4u && dot(middle, middle) >= r2)
        return 0.0f;
    float3 axis = far_octahedral(w1.x);
    if (kind == 4u)
    {
        float3 along = axis * size.x, from = middle - 0.5f * along;
        to = from + along * saturate(-dot(from, along) / max(dot(along, along), 1e-12f));
    }
    float d2 = max(dot(to, to), 1e-8f), ratio = d2 / r2, window = saturate(1.0f - ratio * ratio);
    if (!(window > 0.0f))
        return 0.0f;
    float light = window * window * asfloat(w1.w);
    float4 plane = asfloat(data.Load4(at + 32u));
    if (any(plane.xyz != 0.0f))
    {
        float in_front = saturate(plane.w - dot(plane.xyz, to));
        light *= in_front * in_front;
    }
    float far = distance(asfloat(w0.xyz), camera);
    light *= saturate((ends[level] - far + widths[level]) / widths[level]);
    if (!(light > 0.0f))
        return 0.0f;
    float3 l = to * rsqrt(d2);
    back_from = back_lobe = l;
    if (kind == 3u)                                                                 // a pane that shines to one side (the title's kind 32)
    {
        if (dot(to, axis) >= 0.0f)
            return 0.0f;
        float3 u = far_octahedral(data.Load(at + 48u)), v = cross(axis, u);
        float3 a = 0.5f * size.x * u, b = 0.5f * size.y * v;
        float3 c0 = normalize(to - a + b), c1 = normalize(to - a - b), c2 = normalize(to + a - b), c3 = normalize(to + a + b);
        float3 e0 = normalize(cross(c0, c1)), e1 = normalize(cross(c1, c2)), e2 = normalize(cross(c2, c3)), e3 = normalize(cross(c3, c0));
        float angle = far_edge(-e0, e1) + far_edge(-e1, e2) + far_edge(-e2, e3) + far_edge(-e3, e0) - 6.28318531f;
        float mean = (saturate(dot(n, c0)) + saturate(dot(n, c1)) + saturate(dot(n, c2)) + saturate(dot(n, c3)) + 4.0f * saturate(dot(n, l))) / 8.0f;
        if (back_asked)
            back_even = light * 2.0f * max(angle, 0.0f) * (saturate(-dot(n, c0)) + saturate(-dot(n, c1)) + saturate(-dot(n, c2)) + saturate(-dot(n, c3)) + 4.0f * saturate(-dot(n, l))) / (8.0f * size.x * size.y);
        return light * 2.0f * max(angle, 0.0f) * mean / (size.x * size.y);
    }
    if (kind == 2u)
    {
        float a = saturate((saturate(-dot(l, axis)) - size.x) * size.y), a2 = a * a;
        light *= a * (a - a2 + a2 * a2 * (3.0f - 2.0f * a2));
    }
    uint disc = kind == 2u ? data.Load(at + 60u) : 0u;                              // (0: of the map files)
    if (disc != 0u)
        return disc_light(globals, light, disc, axis, to, n, dir);
    if (back_asked)
        back_even = light / d2 * back_seen(globals, dot(n, l));
    return light * saturate(dot(n, l)) / d2;
}

// All of them at `p`, over pi. `from`: where a ray away from the surface may begin.
float3 far_light(Told told, uint globals, uint place, bool near_asked, float cone, float3 p, uint3 hit, float3 dir, float3 from, float t_min, uint hash)
{
    ByteAddressBuffer data = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint4 head = WaveReadLaneFirst(data.Load4(place));                              // table, its size less one, references, lamps
    uint shares = WaveReadLaneFirst(data.Load(place + 16u));
    float4 ends = asfloat(WaveReadLaneFirst(data.Load4(place + 32u))), widths = asfloat(WaveReadLaneFirst(data.Load4(place + 48u)));
    float3 world = p + told.camera, sum = 0.0f, best = 0.0f;
    float3 n = 0.0f;
    bool known = false;
    float3 open = 0.0f;                                                             // of the lamps that throw no shadow
    float total = 0.0f, chance = (float(hash & 0xffffffu) + 0.5f) / 16777216.0f, best_reach = 0.0f;
    for (uint level = 0u; level < FAR_LEVELS; ++level)
    {
        int3 cell = int3(floor(world / float(4u << level)));
        uint2 key = uint2((uint(cell.x) & 0xffffu) | uint(cell.y) << 16u, (uint(cell.z) & 0xffffu) | level << 16u);
        uint slot = (key.x * 0x9e3779b1u ^ key.y * 0x85ebca77u);
        slot = (slot ^ slot >> 15u) * 0x2c1b3c6du;
        slot = (slot ^ slot >> 13u) & head.y;
        uint4 row = uint4(0u, FAR_CELL_END, 0u, 0u);
        for (uint tries = 0u; tries < 64u; ++tries)                                 // (the host leaves no cell further than that)
        {
            row = data.Load4(place + head.x + 16u * slot);
            if (row.y == FAR_CELL_END || all(row.xy == key))
                break;
            slot = (slot + 1u) & head.y;
        }
        if (row.y == FAR_CELL_END || any(row.xy != key))
            continue;
        for (uint k = 0u; k < row.w; ++k)
        {
            uint number = data.Load(place + head.z + 4u * (row.z + k));
            uint share = (data.Load(place + shares + (number & ~3u)) >> (8u * (number & 3u))) & 0xffu;
            if (share == 0u)
                continue;
            // The hit's normal only where a lamp comes as far as here: one hit in twenty.
            if (!known)
            {
                uint4 ball = data.Load4(place + head.w + 64u * number);
                float3 off = asfloat(ball.xyz) - world;
                uint kinds;
                if (((data.Load(place + head.w + 64u * number + 24u) >> 24u) & 7u) != 4u && dot(off, off) >= asfloat(ball.w) * asfloat(ball.w))
                    continue;
                if (!hit_normal(told, globals, hit, dir, n, kinds))
                    return 0.0f;
                known = true;
                back_asked = back_known(kinds >> 22u);
            }
            float3 to;
            float reach;
            uint colour;
            float light = far_lamp(globals, data, place + head.w + 64u * number, world, n, dir, told.camera, ends, widths, to, reach, colour) * (float(share) / 255.0f);
            if (back_asked)
            {
                uint shape = (colour >> 24u) & 7u;
                back_add(back_even * (float(share) / 255.0f), float3(colour & 0xffu, (colour >> 8u) & 0xffu, (colour >> 16u) & 0xffu) / 255.0f, n, dir, to, reach,
                         !(shape == 3u || shape == 4u || reach < FAR_LAMP_SHADOWED * length(p + to)));
            }
            if (!(light > 0.0f))
                continue;
            float3 of = light * float3(colour & 0xffu, (colour >> 8u) & 0xffu, (colour >> 16u) & 0xffu) / 255.0f;
            float bright = dot(of, float3(0.2126f, 0.7152f, 0.0722f));
            uint shape = (colour >> 24u) & 7u;
            if (shape == 3u || shape == 4u || reach < FAR_LAMP_SHADOWED * length(p + to))    // (p from the camera, `to` from p to the lamp)
            {
                open += of;
                continue;
            }
            sum += of;
            total += bright;
            float mine = bright / max(total, 1e-30f);
            if (chance < mine)
            {
                best = to;
                best_reach = reach;
                chance /= mine;
            }
            else
                chance = (chance - mine) / max(1.0f - mine, 1e-6f);
        }
    }
    if (!(total > 0.0f))
        return open * ONE_OVER_PI;
    float away = length(best), gap = FAR_LAMP_GAP * (best_reach > 50.0f ? 5.0f : (best_reach > 20.0f ? 3.0f : 1.0f));
    if (away - gap > t_min)
    {
        RayDesc ray = sun_ray(from, best / away, t_min, away - gap);
        if ((near_asked && near_blocked(ray, same_of(table_entry(globals, 0x240u)), cone)) || far_blocked(ray))
            return open * ONE_OVER_PI;
    }
    return (open + sum) * ONE_OVER_PI;
}

// The pixel's far lamps into the picture of their own (the answers' dword 52), with the run's tag as an answer has it.
void far_lamps(Told told, uint globals, uint sizes, uint kind, uint tag, uint2 at, bool near_asked, uint3 hit, float3 surface, float3 dir, float t, uint hash)
{
    uint2 lamps = far_told();
    if (lamps.x == 0u || lamps.y == 0u || kind > 2u)
        return;
    uint2 picture = pass_picture;
    if (at.x >= picture.x || at.y >= picture.y)
        return;
    // (Where hit_normal has no answer there is none here either, not even one without light: the end of this says why. Its own test, for the
    // normal itself is asked only where a lamp comes as far as the hit.)
    if (hit.z < 0x80000000u || ((hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x) == 0u)
        return;
    // (the ray begins as the sun's: 0873f80dd84a3c5c.compute.hlsl, sun_of_hit)
    float3 p = surface + dir * t, from = p - dir * (t * (1.0f / 2048.0f));
    float cone = asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x) * t;
    back_all.chance = (float(sun_rr_xxhash32(hash, 0xbac2u, 0x51deu) & 0xffffffu) + 0.5f) / 16777216.0f;
    float t_min = max(0.0025f * (length(surface) + t), 0.001f);
    float3 light = far_light(told, globals, lamps.x, near_asked, cone, p, hit, dir, from, t_min, hash);
    // (an answer without light too: where there is one the hit programs leave out the even light of the title's own far lamp, which is among
    // these: crates/larp-shader, near_ray)
    if (any(isnan(light)))
        light = 0.0f;
    uint3 h = f32tof16(min(light, 65504.0f));
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    answers.Store2(lamps.y + 8u * (at.y * picture.x + at.x), uint2(h.x | h.y << 16u, h.z | tag << 16u));
    back_store(globals, at.y * picture.x + at.x, near_asked, cone, from, dir, t, t_min);
}
