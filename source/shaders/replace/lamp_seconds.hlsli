// lamp_seconds.hlsli: by night the shadow of a lamp the title has drawn no shadow map for, on what a hit's OWN rays meet.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c); its fourth program (PARTS 16) runs this and nothing else.
//
// The first half sends up to two rays from every sharp hit: the mirror's second one (second_ray.hlsli) and the near one for the light around
// (cell_ray.hlsli). What they meet it lights itself, by all lamps of the place, and a lamp with no map shone through walls there (second_lamps):
// a dark wall's near ray met a tarp or a floor 50 times too bright, and by its colour took that for the light around. lamp_walls.hlsli takes
// the lamps off the hit alone, not off that.
//
// The first half is not to change (room/v49). So this looks again at each answer that brought light: the same ray by the same draws meets the
// same thing, and what the lamps with no map gave there comes off again, as far as a ray to one of them is stopped. With L their light together,
// one lamp drawn as often as its part of L and w what its ray lets through, L (1 - w) comes off: right in the mean, and never more than there was.
// (In brightness. The colour is all of theirs together.) Without such a lamp there nothing changes, not a bit.
//
// Needs lamp_walls.hlsli and cell_ray.hlsli.

#include "rough_lobe.hlsli"

// The colour of a thing a ray met: second_met's own lines (second_ray.hlsli), without the light. Also its normal and the kind of its record.
float3 seconds_base(uint globals, Same records, Met m, float3 dir, float before, out float3 n, out uint kinds, out float3 taken)
{
    Part r = second_part(records, m.at, same_words4(records, m.at));
    kinds = r.w0.x;
    uint3 v = lane_corners(lane_of(r.w0.w), m.primitive);
    if ((r.w0.y & 64u) != 0u)
        v = v.zyx;
    Lane streams = lane_of(r.w16.x);
    n = second_facing(second_normal(r, streams, v, m.bary), m.frame, m.front, dir);
    float4 fit = asfloat(same_words4(records, m.at + 68u));
    float2 uv = lane_point_uv(streams, v, m.bary, fit);
    uint image = sun_leaf_slot(r.w48.y);
    float pixel = second_pixel * (second_mirror + before + m.t);
    float2 dense = second_dense(streams, v, m.frame, dir, pixel);
    float covers = pixel * dense.x * sqrt(abs(fit.x * fit.y));
    float3 base = saturate(sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv - floor(uv), picture_level(image, covers)).xyz);
    taken = base;                                                                   // (what the first half has for the grounds: ground_colour.hlsli)
    Told_places places = told_places(ud[1].w >> 16u);
    bool painted = (ud[0].z & 0x800u) == 0u && second_paint(ud[1].w >> 16u, places, globals, records, m.at, r.w0.x, m.object, streams, v, (r.w0.y & 64u) != 0u, m.bary, pixel * dense, base);
    if (!painted && (ud[0].z & 0x40000u) == 0u && !ground_colour(places, records, m.at, r.w0.x, streams, v, m.bary, pixel * dense, base) && !trunk_colour(places, records, m.at, r.w0.x, m.number, streams, v, m.bary, base)
        && !second_layers(places, globals, records, m.at, r.w0.x, m.object, streams, v, m.bary, pixel * dense, base))
        base = second_tint(places, globals, records, m.at, r.w0.x, m.object, m.number, streams, v, m.bary, uv, covers, base);
    return base;
}

// The light of all lamps with no map on `p`, over pi, and one of them by its part of it.
float3 seconds_wanting(Told told, uint globals, uint object, uint kinds, float3 p, float3 n, float t, bool own, bool turned, float chance, out uint taken)
{
    taken = 0xffffffffu;
    Same shape = same_of(table_entry(globals, 0x320u));
    float3 q = p - asfloat(same_words3(shape, 0x6dcu)), fit = asfloat(same_words3(shape, 0x6f8u));
    uint count = same_word(shape, 0x6ecu), box = uint(max(0.0f, log2(max(fit.z * max(abs(q.x), max(abs(q.y), abs(q.z))), 1e-6f))));
    if (box > 5u || count - 1u > 127u || !(fit.y > 0.0f))
        return 0.0f;
    uint3 cell = min(uint3(max(0.0f, float(count) * (q / (0.03125f * fit.x * float(1u << box)) * 0.5f + 0.5f))), count - 1u);
    uint place = 32u * (((box * count + cell.x) * count + cell.y) * count + cell.z);
    Same grid = same_of(table_entry(globals, 0x500u));
    uint head = same_word(grid, place);
    if ((head & 0xffffff7fu) == 0u)
        return 0.0f;
    Lamps l;
    l.lights = same_of(table_entry(globals, 0x3c0u));
    l.colours = same_of(table_entry(globals, 0x420u));
    l.shadows = same_of(table_entry(globals, 0x0u));
    l.objects = same_of(table_entry(globals, 0x20u));
    l.lut = table_entry(globals, 0xb20u);
    l.shares = same_word(same_of(table_entry(globals, 0x380u)), 0x70cu);
    l.object = object;
    l.kind = kinds & 3u;
    l.room = second_room(told, l.objects, object, p, n, t, own);
    l.p = p;
    l.n = n;
    l.world = p + asfloat(same_words3(shape, 0xdcu));
    float3 all = 0.0f;
    float sum = 0.0f, best = 0.0f;
    for (uint k = 0u; k < 8u; ++k)
        for (uint bits = k == 0u ? head & 0xffffff00u : (head >> (k - 1u) & 1u) != 0u ? same_word(grid, place + 4u * k) : 0u; bits != 0u; bits &= bits - 1u)
        {
            uint number = 32u * k + firstbitlow(bits) - 8u;
            if (!lamp_wants(l.lights, number))
                continue;
            float3 light = lamp_light(l, number) * lamp_sides.x;
            float its = dot(light, LUMINANCE);
            if (!(its > 0.0f))
                continue;
            all += light;
            sum += its;
            float mine = its / sum;                                                 // (one draw for all, as lamps_left)
            bool take = turned ? chance < mine : its > best;
            chance = take ? chance / mine : (chance - mine) / max(1.0f - mine, 1e-6f);
            best = max(best, its);
            taken = take ? number : taken;
        }
    return all * fit.y;
}

// `was`: the hit's second word as the second half left it. The rest as second_ray has it.
void lamp_seconds(uint globals, uint sizes, uint kind, bool near_asked, uint3 hit, uint2 at_pixel, float3 surface, float3 dir, float t)
{
    // The lamps as lamp_walls: by night, and told of losses. (0x100: the answers are there. Test bit 0x8000: off, and the test bits of the rays themselves.)
    // The grounds' colour (ground_colour.hlsli) by day too.
    bool lamps = (ud[1].w & 0x1b00u) == 0x1b00u && (ud[0].z & 0x80c000u) == 0u;
    if ((ud[1].w & 0x100u) == 0u || !(lamps || (ud[0].z & 0x42000u) == 0u) || !near_asked || kind > 2u || hit.y == 0u || hit.z < 0x80000000u)
        return;
    Told told = second_told(ud[1].w);
    uint tag = ud[1].w >> 16u;
    uint2 picture = second_head(told, sizes, kind, tag, false);
    if (told.lists.x == 0u || at_pixel.x >= picture.x || at_pixel.y >= picture.y)
        return;
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint2 where = 64u + 8u * ((uint2(kind, (kind + 2u) % 3u) * picture.y + at_pixel.y) * picture.x + at_pixel.x);
    uint2 answer[2] = { answers.Load2(where.x), answers.Load2(where.y) };
    bool lit[2];
    [unroll] for (uint i = 0u; i < 2u; ++i)                                         // (a free ray's mark has no tag)
        lit[i] = answer[i].y >> 16u == tag && (answer[i].x | (answer[i].y & 0xffffu)) != 0u;
    lit[1] = lit[1] && sun_rr(ud[0].x) && (ud[0].z & 0x10000u) == 0u;
    if (!lit[0] && !lit[1])
        return;

    float3 of_hit;
    uint kinds;
    if (!hit_normal(told, globals, hit, dir, of_hit, kinds))
        return;
    Same records = same_of(table_entry(globals, 0x240u));
    float slope = max(asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x), 0.0004f);
    uint hash = sun_rr_xxhash32(at_pixel.x, at_pixel.y, ud[0].y ^ (kind << 30u) ^ 0x5ade0000u);          // (main's, for the near ray)
    bool own = (hit.z & 0x10000000u) != 0u, turned = sun_rr(ud[0].x);
    uint lobe = answer[0].x & 0x8000u;                                              // a shine's ray in the mirror's place, and red's sign for it (rough_lobe.hlsli)
    [loop] for (uint k = lit[0] ? 0u : 1u; k < (lit[1] ? 2u : 1u); ++k)
    {
        // The ray as the first half sent it (second_ray). Grass has a normal of its own there: its mirror ray is not looked at again.
        float3 p = surface + dir * (t * (1.0f - 1.0f / 2048.0f) - 0.0005f * (length(surface) + t)) + of_hit * 0.0005f, way = reflect(dir, of_hit);
        if ((ud[0].z & 512u) != 0u)
            p = surface + dir * (t - 0.02f - 0.002f * t) + of_hit * (0.01f + 0.001f * t);
        Met m;
        bool met = k == 0u && lobe != 0u ? lobe_find(told, records, picture, kind, at_pixel, surface, dir, t, of_hit, hash, p, way, m)
                 : k == 0u ? kinds >> 22u != 272u && second_find(told, records, p, way, slope, slope * t, m)
                           : cell_find(told, globals, records, surface, dir, t, of_hit, kinds, hash, p, way, m);
        if (!met)
            continue;
        float3 n;
        uint kinds_there, taken, draws = sun_rr_xxhash32(hash, 0x5ec0u + k, 0x3a12u);
        float3 bare, there = p + way * m.t, base = seconds_base(globals, records, m, way, t, n, kinds_there, bare);
        float3 right = ground_right(records, m.at, bare, base), light = 0.0f;
        if (lamps)
        {
            lamp_wide = k == 1u ? lamp_probe_wide(there, m.t) : 0.0f;   // (as second_met lit it)
            light = seconds_wanting(told, globals, m.object, kinds_there, there, n, m.t, own, turned, (float(draws >> 8u) + 0.5f) / 16777216.0f, taken);
            lamp_wide = 0.0f;
        }
        else
            taken = 0xffffffffu;
        float left = 1.0f;
        if (taken != 0xffffffffu)
            left = lamp_walled(records, same_of(table_entry(globals, 0x3c0u)), taken, there, n, way, m.t, slope * (t + m.t));
        if (!(left < 1.0f) && all(right == 1.0f))
            continue;
        light *= base * (1.0f - left);
        if (k != 0u)
        {
            // The second half has taken the cone's and the cars' part off this answer (near_cone_answer, cell_ray_cars). It left that part in the hit's
            // second word too, by chance in sevenths.
            uint was = (hit.y >> 10u) & 127u;
            light *= 1.0f - (was >= 64u ? float((was >> 3u) & 7u) / 7.0f : float(was) / 63.0f);
        }
        uint2 a = answer[k];
        uint sign = k == 0u ? lobe : 0u;
        a.x &= ~sign;
        uint3 halves = f32tof16(clamp(float3(f16tof32(a.x & 0xffffu), f16tof32(a.x >> 16u), f16tof32(a.y & 0xffffu)) * right - light, 0.0f, 60000.0f));
        answers.Store2(where[k], uint2(halves.x | sign | halves.y << 16u, halves.z | (a.y & 0xffff0000u)));
    }
}
