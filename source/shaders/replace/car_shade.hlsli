// car_shade.hlsli: the dark patch under and beside cars and people, for what a sharp reflection shows. Included by the sun ray pass of
// the reflections (0873f80dd84a3c5c), which runs once for every sharp hit, between the reflections' trace and the programs that light it.
//
// In the street that patch is not a shadow of the sun: it is there in a building's shade too. It comes from the screen probes, whose rays
// for the light around (CS_ScreenProbes_TraceRays, f22a76fcb967ee59) meet cars and people (instance mask 0xda, and theirs is 0x80). What
// a reflection shows takes its light around from the irradiance cache, whose rays never meet them (mask 0x58), and so stands there as if
// nobody did. Here every sharp hit sends the screen probes' kind of ray, for cars and people alone, and the part of them that is stopped
// is the part of the light around that is missing there. Measured on the street (ground beside a row of cars, probes with and without
// their cars): 0.30 of the light is left at 0 to 5 cm and 0.32 of the rays are free, 0.65 and 0.62 at 20 to 30 cm, 0.86 and 0.86 at 60 to 80.
//
// As the title's: spread by the cosine about the normal, the length (a cell's diagonal twice, for the cells the point lies in: 3.46 m
// within 16 m of the camera, twice that within 32, and so on), the start 2 cm along the ray, back faces culled, and what a triangle that
// is not opaque has to be to stop one (0xf98-0x1040: no picture is asked). Not as the title's: what the car itself sends back is left
// out (a hundredth to a fifteenth of the light within half a metre).
//
// A ray that is stopped takes away the light that would have come along it, and that is not the same all around: over a tyre in its arch the
// open sky, under a sill the road. So each counts by what the point's own probes have in its direction (second_ray.hlsli, Lobe). Against the
// street's own probes with and without their cars (1,488 of them) the mean error in log2 falls by a third that way: ground .33 to .22, cars
// facing up .58 to .37, tyres and wheels .77 to .38.
//
// Low parts of cars lose light by the road too. Under a sill or beside a tyre most rays meet the road within half a metre, and there a probe's
// ray brings no light around (second_beside: nothing under .5 m, all from .75 m on), where the cache, whose probes stand a metre and more from
// anything, has the road as light as in the open. So a hit on a car or a person first looks that far for anything else, and takes what is
// met for what it sends (second_met, with its sun and lamps, which do not fade) in place of what the probes have there. One such ray a
// pixel, as it is a whole second light.
//
// The title has such a set of rays for every 32nd pixel only, and a pixel takes the light of the probes around it: looked up a tile away to
// each side at most, by chance, from the four next to there, the near ones more, and only what lies in the surface's own plane counts
// (FinalGather 0x1044-0x1598), after the probes have taken from each other the same way (RadianceSpatialFilter). So far off, where a tile
// is wider than the patch, the street hardly has one. Here each ray starts where such a pixel of the glass' picture would have its probe.
//
static const uint SHADE_TURNED = 4u;                    // rays, another set for each pixel and frame, where Ray Reconstruction takes them together
static const uint SHADE_STILL = 16u;                    // rays, the same everywhere: no noise, nothing that moves
static const uint SHADE_LOW = 8u;                       // of those, the lowest: are all of them free, so are the rest
static const float PROBE_TILE = 32.0f;                  // pixels of the full picture from one of the title's screen probes to the next
static const float CELL_DIAGONAL = 3.4641016f;          // 2 sqrt(3) half cells, and the title's setting: twice
static const float SHADE_CELLS = 2.0f;                  // (its table 0x220 of CS_ScreenProbes_Inject, +0xa0)

// How far such a ray goes from `p`, from the camera (f22a76fcb967ee59, 0x3ec-0x5ec). 0 past the last box, where the title has 500 m.
float shade_reach(Same shape, float3 p)
{
    uint boxes = min(same_word(shape, 0x72cu), 6u);
    for (uint c = 0u; c < boxes; ++c)
    {
        float4 plane = asfloat(same_words4(shape, 0x4b0u + 16u * c));
        float3 q = float3(p.xy * plane.w + plane.xy, p.z * asfloat(same_word(shape, 0x50cu + 16u * c)) + plane.z);
        if (all(abs(q) <= 1.0f))
            return SHADE_CELLS * CELL_DIAGONAL * asfloat(same_word(shape, 0x41cu + 16u * c)) / float(max(same_word(shape, 0x408u), 1u));
    }
    return 0.0f;
}

bool shade_stopped(RayDesc r, Same records)
{
    RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, 0x80u, r);
    while (q.Proceed())
        if ((same_word(records, 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex())) & 0x3da00u) == 0u)
            q.CommitNonOpaqueTriangleHit();
    return q.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
}

// Where the ray starts: on the same plane as `p`, as far off in the picture as the probe that a pixel takes its light from may be. `depth`: of
// the point, from the camera behind the glass. `n`: its normal.
float3 shade_place(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at, float3 p, float3 n, float depth, uint hash)
{
    float4 r = float4(uint4(hash, hash >> 8u, hash >> 16u, hash >> 24u) & 0xffu) / 255.0f;
    uint more = sun_rr_xxhash32(hash, 0x50b0u, 0x7e1du);
    float3 s = float3(uint3(more, more >> 8u, more >> 16u) & 0xffu) / 255.0f;
    // (once by the lookup, a tile to each side; once by the choice among the four; once between the probes)
    float2 tiles = (r.xy * 2.0f - 1.0f) + (r.zw + s.xy - 1.0f) + (s.z < 0.5f ? float2(s.z * 2.0f - 0.5f, 0.0f) : float2(0.0f, s.z * 2.0f - 1.5f));
    float2 pixels = PROBE_TILE * g.here.xy / g.full;
    [unroll] for (uint k = 0u; k < 2u; ++k)
    {
        float3 q;
        if (glass_met(g, ray_words, distances, hits, at + int2(round(tiles * pixels)), q))
        {
            float off = dot(q - p, n) / depth;
            if (exp2(-500000.0f * off * off) > s.y && abs(dot(q - p, q - p)) < depth * depth * 0.25f)
                return q;
        }
        tiles *= 0.25f;                                                             // (the title's, where the first look leaves the plane)
    }
    return p;
}

static const float NEAR_REACH = 0.75f;                  // from here on a met thing has all of its light around (230256e20bfd61ab, 0xba4c-0xba9c)
static const uint BESIDE_TURNED = 2u;                   // rays from what a second reflection met, where Ray Reconstruction takes them together
static const uint BESIDE_STILL = 4u;                    // the same everywhere

// What the light around of a hit is made of: for its probes and what a ray meets.
struct Hit_light { Told told; Around a; Lobe lobe; float all; uint table; float slope, before; bool sun_out, own, known; };

// Ray `k` of `count`, spread by the cosine about `n`.
float3 shade_way(float3 n, uint k, uint count, float2 shift)
{
    float side = n.z >= 0.0f ? 1.0f : -1.0f, a = -1.0f / (side + n.z), b = n.x * n.y * a;
    float3 across = float3(1.0f + side * n.x * n.x * a, side * b, -side * n.x), up = float3(b, side + n.y * n.y * a, -n.y);
    float low = (float(k) + shift.x) / float(count), turn = 6.2831853f * frac(float(k) * 0.75487767f + shift.y);
    return n * sqrt(1.0f - low) + (across * cos(turn) + up * sin(turn)) * sqrt(low);
}

// What is no car and nobody and nearer than NEAR_REACH: whether the ray meets such a thing, and the light it sends back: none where a car or
// somebody stands before it (a tyre between a sill and the road).
bool near_met(uint globals, Same records, Hit_light h, float3 from, float3 way, out float sends)
{
    sends = 0.0f;
    // (the probes' mask, 0xda, without cars and people, who have 0x80 and some 0x10 or 0x08, and without our grass, 0x02, whose records are not
    // like these; cards of far plants are blocks when whole)
    RayQuery<RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, 0x40u, sun_ray(from, way, 0.02f, NEAR_REACH));
    while (q.Proceed())
    {
        uint2 head = same_words2(records, 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex()));
        if ((head.x & 0x3da00u) == 0u && (head.y & 16u) == 0u)
            q.CommitNonOpaqueTriangleHit();
    }
    if (q.CommittedStatus() != COMMITTED_TRIANGLE_HIT)
        return false;
    if (shade_stopped(sun_ray(from, way, 0.02f, max(q.CommittedRayT(), 0.021f)), records))
        return true;
    Met m;
    SECOND_MET(q, h.told.lists.x, false)
    sends = dot(second_met(h.told, h.a, globals, h.table, records, m, from, way, h.slope, h.before, h.sun_out, h.own, true), LUMINANCE);
    return true;
}

// None yet, but with the slots a real one has, whatever way a lane comes (relief_none, relief.hlsli, has why).
Hit_light hit_none(uint globals, uint table)
{
    Hit_light h = (Hit_light)0;
    h.told = second_told(ud[1].w);
    h.a = second_places(second_kept(h.told, globals, ud[1].w >> 16u), globals, table);
    h.table = table;
    return h;
}
#define HIT_SLOTS(h, none) { h.told = none.told; h.a = none.a; h.table = none.table; }

// The light around of the hit itself, by the probes the hit programs take. Not known without the frame before (second_kept): every stopped
// ray counts alike then, and nothing is looked for beside.
Hit_light hit_light(uint globals, uint table, uint sizes, uint kind, uint3 hit, float3 p, float3 n, float3 dir, float t)
{
    Hit_light h = (Hit_light)0;
    h.told = second_told(ud[1].w);
    Kept kept = second_kept(h.told, globals, ud[1].w >> 16u);
    uint list = (hit.z & 0x20000000u) != 0u ? h.told.lists.y : h.told.lists.x;
    if (!kept.there || list == 0u)
        return h;
    h.a = second_places(kept, globals, table);
    h.table = table;
    h.slope = max(asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x), 0.0004f);
    h.before = t;
    h.sun_out = (ud[1].w & 0x200u) == 0u;
    h.own = (hit.z & 0x10000000u) != 0u;
    uint object = (lane_own_word(same_of(list), 64u * (hit.y >> 17u) + 48u) >> 10u) & 0x3fffu;
    Room room = second_room(h.told, same_of(table_entry(globals, 0x20u)), object, p, n, t, h.own);
    h.all = dot(second_around(h.a, room, p, n, -dir, t, -1.0f, h.lobe), LUMINANCE);
    h.known = h.all > 1e-6f;
    return h;
}

// By the instance's mask, not by the material: a quarter of what one sees of cars and people has a material of ordinary things.
bool car_or_person(uint3 hit)
{
    uint list = second_told(ud[1].w).lists.x;
    // The list is asked for every hit, and one of the far world or without a list only then said no to: `&&` and `?:` jump, and a hit that jumped past the
    // list's own heap slot here lost the card (12-26, the first hit on the far world in the frame).
    uint word = same_word(same_of(select(list != 0u, list, NULL_SLOT)), 64u * (hit.y >> 17u) + 48u);
    return and((hit.z & 0x20000000u) == 0u, (word & 0x80000000u) != 0u);
}

// The part of the light around that cars and people take from a hit, and from a car or a person what lies right beside it. `n`: the
// hit's normal (hit_normal), `surface`, `dir`, `t`: the reflected ray from the camera's side. `turned`: a set of rays of its own, by `hash`.
float car_shade(uint globals, uint table, uint sizes, uint kind, uint3 hit, bool second, Same records, float3 surface, float3 dir, float t,
                float3 n, bool turned, uint hash, Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at,
                float depth, bool spread)
{
    float reach = shade_reach(same_of(table_entry(globals, 0x320u)), surface + dir * t);
    if (!(reach > 0.0f))
        return 0.0f;
    float3 p = surface + dir * t, lift = n * (0.01f + 0.001f * t) - dir * (0.02f + 0.002f * t); // (t is a half float: not to begin behind the ground)
    float2 shift = turned ? float2(hash & 0xffffu, hash >> 16u) / 65536.0f : 0.5f;
    uint count = turned ? SHADE_TURNED : SHADE_STILL, stopped = 0u;
    bool close = second && (ud[0].z & 4u) == 0u && car_or_person(hit);              // (a test bit)
    Hit_light none = hit_none(globals, table), h = none;
    if (close)
        h = hit_light(globals, table, sizes, kind, hit, p, n, dir, t);
    HIT_SLOTS(h, none)
    for (uint i = 0u; i < count; ++i)
    {
        uint k = count - 1u - i;                                                    // the lowest first
        float3 way = shade_way(n, k, count, shift), from = p;
        if (spread)
            from = shade_place(g, ray_words, distances, hits, at, p, n, depth, sun_rr_xxhash32(hash, k, 0x9a0eu));
        if (shade_stopped(sun_ray(from + lift, way, 0.02f, 0.02f + reach), records))
            stopped |= 1u << k;
        if (!turned && i + 1u == SHADE_LOW && stopped == 0u && !close)
            return 0.0f;
    }
    if (stopped == 0u && !h.known)
        return 0.0f;
    if (!close && second && (ud[0].z & 16u) == 0u)                                  // (a test bit)
        h = hit_light(globals, table, sizes, kind, hit, p, n, dir, t);
    HIT_SLOTS(h, none)
    if (!h.known)
        return float(countbits(stopped)) / float(count);
    float gone = 0.0f;
    for (uint r = 0u; r < count; ++r)
        if ((stopped >> r & 1u) != 0u)
            gone += lobe_along(h.lobe, shade_way(n, r, count, shift));
    // Beside: along one of the rays, for all of them, as what it meets has to be lit. Less what the probes have there. All else is reckoned
    // before it: whatever is still needed after this ray has to be kept over the rays from what it meets.
    if (close)
    {
        uint k = (hash >> 5u) % count;
        float3 way = shade_way(n, k, count, shift);
        float there = (stopped >> k & 1u) != 0u ? 0.0f : lobe_along(h.lobe, way), sends;
        if (near_met(globals, records, h, p + lift, way, sends))
            gone += float(count) * (there - sends);
    }
    return saturate(gone / (float(count) * h.all));
}

float cars_beside(Around a, Same records, Lobe lobe, float3 around, float3 p, float3 n)
{
    float all = dot(around, LUMINANCE), reach = shade_reach(a.shape, p);
    if (!(all > 1e-6f && reach > 0.0f))
        return 0.0f;
    bool turned = sun_rr(ud[0].x);
    uint hash = sun_rr_xxhash32(asuint(p.x), asuint(p.y), ud[0].y ^ asuint(p.z)), count = turned ? BESIDE_TURNED : BESIDE_STILL;
    float2 shift = turned ? float2(hash & 0xffffu, hash >> 16u) / 65536.0f : 0.5f;
    float gone = 0.0f;
    for (uint k = 0u; k < count; ++k)
    {
        float3 way = shade_way(n, k, count, shift);
        if (shade_stopped(sun_ray(p + n * 0.02f, way, 0.02f, 0.02f + reach), records))
            gone += lobe_along(lobe, way);
    }
    return saturate(gone / (float(count) * all));
}
