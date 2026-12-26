// 0873f80dd84a3c5c, compute: CS_RaytraceShadows_Mixed (code FNV-1a 002257ff129096eb, 7872 bytes): one sun ray for every sharp hit of
// the reflection rays. A hit the sun does not reach gets bit 15 of its record's first word, and the hit programs make its sun 0.
//
// NEEDS title+0x359915e `0f 45 dd` -> `0f 1f 00`: the pass then binds structure 0, the near world, at +0x80 (t354) in place of the
// structure of the 64 nearest people and vehicles. Without it this file still works, but nothing near shadows a reflection.
//
// As the title: which pixels and hits are asked for, the ray (origin, direction, both ends), the far city's search (+0x20, mask 0x40,
// back faces culled, not for a hit inside the box of cascades 0..2), and what is written. Ours:
// - the near search takes mask 0xA0: everything real (0x60, 0x80), not the reflection's stand-ins of far plants (0x40 alone, whose
//   boxes are opaque and threw blobs);
// - of what 0xA0 adds, the cards that stand in for far plants towards the sun (0x20 alone, record +4 bit 5) shadow by their picture, as
//   in the direct view. Where they lie in it is in a list this module's tables do not have: the layer tells its place (user data 3,
//   crates/larp-gpu/src/rr_sun.rs), and without it they are passed over, for as whole cards they put large straight slabs on buildings;
// - leaves, fences, nets and gratings shadow by their alpha, by the rules of the direct view's sun rays (sun_leaf_alpha.hlsli), at
//   the texture level the reflection trace takes for the same kind of reflection.
//
// Offsets are the title's program's. User data: dword 4 the module's table, 5 the pass', 6 the kind (0 ordinary surfaces, 1 glass,
// 2 water), 7 a switch the title leaves 0 (above its byte: ours, second_ray.hlsli), 8 the length, 9 whether the near search is made, 12 the first group (.interface).
#include "view_heap_layout.hlsli"
// In two halves (one program with all of it hung the card: a memory fault in the driver's code for it, 12-25): this file is the sun's
// shade (PARTS 1) and the second reflections (4); 0873f80dd84a3c5c.compute.after.hlsl takes it again with PARTS 2, the light that does
// not come in from around and from the lamps, and the host runs it right after (crates/larp-gpu/src/draw.rs, `run_after`), and a third with PARTS 8, the lamps' and the city's glow in the air. The first
// writes the hits' first word, the second their second word.
#ifndef PARTS
#define PARTS 5
#endif
#ifndef LAMPS
#define LAMPS 1
#endif


cbuffer UserData : register(b0, space0) { uint4 ud[4]; };

ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);
RaytracingAccelerationStructure near_scene : register(t248, space1);
RaytracingAccelerationStructure far_scene : register(t249, space1);
SamplerState leaf_sampler : register(s0, space0);
SamplerState clamp_sampler : register(s1, space0);                                  // second_ray.hlsli

#include "sun_leaf_alpha.hlsli"
#include "sun_rr.hlsli"

static const uint MAX_BYTE = 2147483584u;
static const uint MAX_ELEMENT = 134217727u;
#ifndef NEAR_MASK
#define NEAR_MASK 0xA0u
#endif
static uint test_word = 0u;
static const uint MOST_CLEAR = 64u;                     // so many clear texels on one ray, and the next leaf counts as solid

uint table_entry(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }
ByteAddressBuffer cbv_view(uint e) { return ResourceDescriptorHeap[min((e >> 31u) != 0u ? HEAP_VIEW_SLOT : e, NULL_SLOT)]; }
uint cbv_base(uint e) { return (e >> 31u) != 0u ? e << 4u : 0u; }
uint4 cbv_load4(uint e, uint off) { return cbv_view(e).Load4(min(cbv_base(e) + off, MAX_BYTE)); }

// Four dwords at byte `off` of the title's view with heap slot `e`, through its raw view.
uint4 view_load4(uint e, uint off)
{
    ByteAddressBuffer v = ResourceDescriptorHeap[min(e, NULL_SLOT)];
    return v.Load4(min(off + view_shifts.Load(min(e, 2097151u) << 2u), MAX_BYTE));
}

RayDesc sun_ray(float3 from, float3 dir, float t_min, float t_max)
{
    RayDesc r;
    r.Origin = from;
    r.TMin = t_min;
    r.Direction = dir;
    r.TMax = t_max;
    return r;
}

// The sun is a disc, and a shadow's edge as wide as it looks from there. The direct view's rays each go to a point of the disc of their
// own, another every frame, while Ray Reconstruction takes the frames (sun_rr.hlsli), and it makes the soft edge of them. The same here.
// `hash`: the pixel's of this frame. The size is the sine of 0.265 degrees, the direct view's in a clear sky (its table 0x8c0, +0xb8).
static const float SUN_SIZE = 0.00462f;
float3 sun_point(float3 middle, float3 across, float3 up, uint hash)
{
    float r = SUN_SIZE * sqrt((float(hash & 0xffffu) + 0.5f) / 65536.0f), turn = float(hash >> 16u) * (6.2831853f / 65536.0f);
    return middle * sqrt(1.0f - r * r) + (across * cos(turn) + up * sin(turn)) * r;
}

// A raw view that a lane names itself, with the bytes it begins before the console's: looked up once for all that is read of it.
// Addresses are sun_leaf_word's (sun_leaf_alpha.hlsli).
struct Lane { uint slot, shift; };
Lane lane_of(uint word)
{
    Lane l;
    l.slot = sun_leaf_slot(word);
    l.shift = view_shifts.Load(min(l.slot, 2097151u) << 2u);
    return l;
}
uint lane_at(Lane l, uint off)
{
    uint a = (min(off, 2147483584u) >> 2u) << 2u, b = a + l.shift;
    return b < l.shift ? a : b;
}
uint lane_word(Lane l, uint off) { return sun_leaf_raw(NonUniformResourceIndex(l.slot)).Load(lane_at(l, off)); }
uint2 lane_words2(Lane l, uint off) { return sun_leaf_raw(NonUniformResourceIndex(l.slot)).Load2(lane_at(l, off)); }
uint lane_half(Lane l, uint at)                                                     // sun_leaf_vertex
{
    uint w = lane_word(l, 2147483644u & at);
    return (at & 2u) != 0u ? w >> 16u : w & 65535u;
}
float2 lane_uv(Lane l, uint at, bool floats, float scale)                           // sun_leaf_uv
{
    if (floats)
        return asfloat(lane_words2(l, at));
    uint w = lane_word(l, at);
    return scale * max(float2(int2(int(w << 16u) >> 16, int(w) >> 16)) / 32767.0f, -1.0f);
}

// A view that is one for all lanes (the records, the lists, the probes): an entry of a table. The entry may be a view's slot, or with bit
// 31 the bytes' place in the heap view. No offset here comes near 2^31, where the bounds of the reads would act.
struct Same { uint slot, first; };
Same same_of(uint e)
{
    Same s;
    bool direct = (e >> 31u) != 0u;                                                 // (`select` and no jump: car_or_person, car_shade.hlsli)
    s.slot = select(direct, HEAP_VIEW_SLOT, min(e & 0x1fffffffu, NULL_SLOT));
    s.first = select(direct, e << 4u, view_shifts.Load(min(s.slot, 2097151u) << 2u));
    return s;
}
uint same_word(Same s, uint off) { return sun_leaf_raw(s.slot).Load(s.first + off); }
uint lane_own_word(Same s, uint off) { return sun_leaf_raw(NonUniformResourceIndex(s.slot)).Load(s.first + off); }     // (near or far: a lane's own)
uint2 same_words2(Same s, uint off) { return sun_leaf_raw(s.slot).Load2(s.first + off); }
uint3 same_words3(Same s, uint off) { return sun_leaf_raw(s.slot).Load3(s.first + off); }
uint4 same_words4(Same s, uint off) { return sun_leaf_raw(s.slot).Load4(s.first + off); }

// The three corners of a triangle of the buffer at a record's +12, in the stream's order.
uint3 lane_corners(Lane g, uint primitive)
{
    uint2 head = lane_words2(g, 0u);
    uint words = ((head.x << 4u) & 0x1ffff0u) | 12u;
    uint p = lane_word(g, (primitive << 2u) + words);
    uint2 cluster = lane_words2(g, 12u + ((p >> 17u) & 0x7ff0u));
    uint list = words + (head.y << 2u) + ((((cluster.x << 2u) & 0x10000u) | (cluster.y & 0xffffu)) << 1u);
    return uint3(lane_half(g, list + ((p << 1u) & 254u)), lane_half(g, list + ((p >> 6u) & 254u)), lane_half(g, list + ((p >> 13u) & 254u)));
}

// The UV of a point of a triangle, of the streams at a record's +16; `fit`: the record's +68.
float2 lane_point_uv(Lane s, uint3 v, float2 bary, float4 fit)
{
    uint stream = lane_word(s, 12u);
    bool floats = (stream & 15u) == 2u;
    uint stride = (stream >> 3u) & 60u, first = (stream >> 7u) & 0x1fffffcu;
    float scale = floats ? 0.0f : asfloat(lane_word(s, 124u));
    float2 uv = lane_uv(s, v.x * stride + first, floats, scale) * (1.0f - bary.x - bary.y)
              + lane_uv(s, v.y * stride + first, floats, scale) * bary.x + lane_uv(s, v.z * stride + first, floats, scale) * bary.y;
    return uv * fit.xy + fit.zw;
}

// The level the reflection trace samples a leaf's alpha at (819b5549368af520, 0x4404-0x4514): the reflection cone's width at `t`
// against 128 texels, at most the level that leaves 64. `cone` is 0 with our "Leaves" setting, which makes this level 0.
float leaf_level(uint image, float cone)
{
    if (!(cone > 0.0f))
        return 0.0f;
    uint w, h;
    sun_leaf_tex(NonUniformResourceIndex(image)).GetDimensions(w, h);
    return min(max(0.0f, log2(2.0f * cone) + 7.0f), max(0.0f, log2(float(max(1u, min(w, h)))) - 6.0f));
}

// A far plant's card towards the sun (a record's +4, bit 5): the point `p` of it, by the card's own two rows of the list, in the plant's
// picture, whose place the instance's object tells (68 bytes; +48 the picture, +60 its first card). As the direct view's sun rays ask it
// (1250dc0656b3c091, console 0x2cbc, site 0).
//
// The list's memory is the title's for a while only: written before the reflections of ordinary surfaces, read by the street's sun rays, and
// then another pass' (palmshadow/REPORT.md). Glass and water come after that and found it full of other things, every UV about 0, and no card
// stopped the sun. So the run for ordinary surfaces (kind 0) leaves the rows behind in our buffer (cards_keep), and the others take them there.
struct Cards { Same objects, list; bool told, kept; uint place; float3 moved; };
static Cards sun_cards;                                                             // set by main before any sun ray
static const uint CARDS_KEPT = 8192u, CARDS_MARK = 0x44524143u;                     // rows of 32 bytes; mirror.rs, `CARDS`, has the room
static const uint CARDS_SLOT = HEAP_VIEW_SLOT + 3u;                                 // MIRROR_SLOT of second_ray.hlsli
uint4 cards_row(uint row, uint half_)
{
    Cards cards = sun_cards;
    if (!cards.kept)
        return same_words4(cards.list, row + 16u * half_);
    RWByteAddressBuffer answers = ResourceDescriptorHeap[CARDS_SLOT];
    return answers.Load4(cards.place + 32u + row + 16u * half_);
}
uint card_stops(uint instance, float3 p, float threshold)                           // 0 no, 1 yes, 2 no by a clear texel
{
    Cards cards = sun_cards;
    if (!cards.told)
        return 0u;
    uint object = ((instance >> 10u) & 0x3fffu) * 68u;
    uint row = ((same_word(cards.objects, object + 60u) >> 16u) + (instance & 0x3ffu)) << 5u;
    if (cards.kept && row >= CARDS_KEPT * 32u)
        return 0u;
    float4 at = float4(p + cards.moved, 1.0f);
    float2 uv = float2(dot(asfloat(cards_row(row, 0u)), at), dot(asfloat(cards_row(row, 1u)), at));
    uint image = sun_leaf_slot(same_word(cards.objects, object + 48u));
    float4 seen = sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv, 0.0f);
    if ((test_word & 0x100000u) != 0u) return 1u;                                   // (test)
    float a = (test_word & 0x80000u) != 0u ? seen.x : ((test_word & 0x40000u) != 0u ? seen.w : seen.y);
    return a >= threshold ? 1u : 2u;
}

// Whether a candidate stops the sun: 0 no, 1 yes, 2 no by a clear texel. The rules are sun_alpha_commits' and so are the reads; only
// the texture's level is not 0. `at`: the record's place, `head`: its first four words.
uint leaf_stops(Same records, uint at, uint4 head, uint primitive, float2 bary, bool front, float cone)
{
    if ((head.y & 32u) != 0u)
        return 0u;                                                                  // a far plant's card towards the sun: card_stops
    uint kinds = head.x;
    bool whole = (kinds & 7u) == 3u;
    float threshold = asfloat(same_word(records, at + 84u));
    if ((kinds & 0x3c000u) != 0u || !(threshold > 0.0f))
        return whole ? 1u : 0u;
    if (!whole && ((kinds & 512u) != 0u || (!front && (kinds & 256u) == 0u) || ((LARP_SUN_THIRD_PATH_SKIP_KINDS >> (kinds & 7u)) & 1u) != 0u))
        return 0u;
    uint3 v = lane_corners(lane_of(head.w), primitive);
    if ((head.y & 64u) != 0u)
        v = v.zyx;
    float2 uv = lane_point_uv(lane_of(same_word(records, at + 16u)), v, bary, asfloat(same_words4(records, at + 68u)));
    uint image = sun_leaf_slot(same_word(records, at + 52u));
    float alpha = sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv - floor(uv), leaf_level(image, cone)).w;
    return alpha >= threshold ? 1u : 2u;
}

// The near world: what is opaque ends the ray in the hardware, only leaves and the like come out of Proceed. `records`: the module table's
// entry of the geometry records (116 bytes each).
bool near_blocked(RayDesc r, Same records, float cone)
{
    RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, NEAR_MASK, r);
    uint clear = 0u;
    while (q.Proceed())
    {
        uint at = 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex());
        uint4 head = same_words4(records, at);
        uint is = (head.y & 32u) != 0u
            ? card_stops(q.CandidateInstanceID(), r.Origin + r.Direction * q.CandidateTriangleRayT(), asfloat(same_word(records, at + 84u)))
            : leaf_stops(records, at, head, q.CandidatePrimitiveIndex(), q.CandidateTriangleBarycentrics(), q.CandidateTriangleFrontFace(), cone);
        clear += is >> 1u;
        if (is == 1u || clear > MOST_CLEAR)
            q.CommitNonOpaqueTriangleHit();
    }
    return q.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
}

// The far city, as the title's program asks it (sites 0xf30 and 0x1660).
bool far_blocked(RayDesc r)
{
    RayQuery<RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(far_scene, RAY_FLAG_NONE, 0x40u, r);
    q.Proceed();
    return q.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
}

#include "second_ray.hlsli"
#include "hit_cones.hlsli"
#include "car_shade.hlsli"
#if PARTS & 32
#include "card_relief.hlsli"
static float3 card_ahead = 0.0f, card_off = 0.0f;                                  // the axis of the camera in the mirror, and how far the hit's leaf stands off its card
#endif
#include "relief.hlsli"
#include "hit_open.hlsli"
#include "contact.hlsli"
#include "lamp_march.hlsli"
#include "lamp_reach.hlsli"
#if PARTS & 24
#include "lamp_walls.hlsli"
#endif
#if PARTS & 8
#include "air_walls.hlsli"
#endif
#include "air_lamps.hlsli"
#include "air_city.hlsli"
#if PARTS & 8
#include "far_lamps.hlsli"
#endif
#include "cell_ray.hlsli"
#if PARTS & 16
#include "ground_colour.hlsli"
#include "lamp_seconds.hlsli"
#endif

// The rows of the far plants' cards, behind what the runs leave (second_place): 0 CARDS_MARK, 4 the frame's number, 16 the camera, 32 the rows.
uint cards_place(Told told) { return 64u + 24u * told.room + KEPT_BYTES * 16u; }

// By the lanes of the first group of the run for ordinary surfaces.
void cards_keep(Told told, Same list, uint lane)
{
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint to = cards_place(told);
    for (uint row = lane; row < CARDS_KEPT; row += 32u)
    {
        answers.Store4(to + 32u + 32u * row, same_words4(list, 32u * row));
        answers.Store4(to + 48u + 32u * row, same_words4(list, 32u * row + 16u));
    }
    if (lane == 0u)
    {
        answers.Store2(to, uint2(CARDS_MARK, told.frame));
        answers.Store3(to + 16u, asuint(told.camera));
    }
}

// Takes the kept rows: this frame's, or some frames' old ones where no ordinary surface mirrors sharply (that run then has no groups).
// The rows go from the camera of their frame. (The frame's number may turn between two runs of one frame: 1 is no difference.)
bool cards_kept(Told told, out uint place, out float3 moved)
{
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    place = cards_place(told);
    uint2 head = WaveReadLaneFirst(answers.Load2(place));
    uint age = told.frame - head.y;
    moved = age > 1u ? told.camera - asfloat(WaveReadLaneFirst(answers.Load3(place + 16u))) : 0.0f;
    return head.x == CARDS_MARK && age <= 8u;
}

// The sun's part, with ways out of its own: what comes after it in main comes for every hit.
void sun_of_hit(uint globals, uint table, uint sizes, uint kind, bool near_asked, float reach, bool turned, bool of_known, uint index, uint first, uint3 hit,
                uint kinds, int2 at, float3 p, float3 of_hit, float3 n, float3 surface, float3 dir, float t, Glass g, Texture2D<float4> ray_words,
                Texture2D<float4> distances, RWBuffer<float4> hits)
{
    uint x = at.x, y = at.y;
    if ((ud[1].w & 0x200u) != 0u)
        return;

    // On screen (0x460-0x4c0; the view is widened, its tip 8 m behind the camera) and inside the box of cascades 0..2 (0x4d8-0x5a4).
    uint csm = table_entry(table, 0x120u);
    float4 clip = asfloat(cbv_load4(csm, 0x250u)) * p.x + asfloat(cbv_load4(csm, 0x260u)) * p.y
                + asfloat(cbv_load4(csm, 0x270u)) * p.z + asfloat(cbv_load4(csm, 0x280u));
    bool seen = abs(clip.x) < clip.w && abs(clip.y) < clip.w && clip.z >= 0.0f;
    bool inside = seen;                                                             // 0x4cc, where s7 is not 0
    if ((ud[1].w & 0xffu) == 0u)
    {
        float2 lit = asfloat(cbv_load4(csm, 0x0u).xy) * p.x + asfloat(cbv_load4(csm, 0x10u).xy) * p.y
                   + asfloat(cbv_load4(csm, 0x20u).xy) * p.z;
        float edge = 1e30f;
        for (uint c = 0u; c < 3u; ++c)
        {
            float2 q = abs(lit * asfloat(cbv_load4(csm, 0x90u + 16u * c).xy) + asfloat(cbv_load4(csm, 0xd0u + 16u * c).xy));
            edge = min(edge, max(q.x, q.y));
        }
        inside = edge * asfloat(0x41855556u) - 7.0f < 1.0f;
    }
    // The title sends no ray for a hit on the screen inside cascades 0..2 and lets the hit program ask the shadow maps, one look and hard
    // edges. The street asks its sun's rays there, and the march after them. Ours: the near ray and the march for these too (test bit 32: off).
    if (inside && (seen || !near_asked) && !(near_asked && (ud[0].z & 0x20u) == 0u))   // 0x5b0-0x5cc
        return;

    // The sun (the title takes its middle, from another view: 0x604-0x620). Its axis and the two across it are the cascades', as in the
    // direct view's own sun rays, so both shadows fall in one place.
    float4 l0 = asfloat(cbv_load4(csm, 0x0u)), l1 = asfloat(cbv_load4(csm, 0x10u)), l2 = asfloat(cbv_load4(csm, 0x20u));
    float3 sun = -float3(l0.z, l1.z, l2.z), middle = sun;
    if (sun_rr(ud[0].x) && (ud[0].z & 0x1000000u) == 0u)
        sun = sun_point(sun, float3(l0.x, l1.x, l2.x), float3(l0.y, l1.y, l2.y), sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u)));
    test_word = ud[0].z;
    // (test bit 0x40000000: the ray begins as near as the street's, 0.0025 of the distance (1250dc0656b3c091, _3341), in place of the title's 1 %)
    bool street_start = (test_word & 0x40000000u) == 0u;
#if PARTS & 32
    p += card_off;                                                                  // (the ray begins on the leaf; the march below takes it as relief)
#endif
    RayDesc ray = sun_ray(street_start ? p - dir * (t * (1.0f / 2048.0f)) : p, sun, street_start ? max(0.0025f * (length(surface) + t), 0.001f) : 0.01f * t, reach);                                // 0x5e4
    bool blocked = false;
    if (near_asked)
    {
        // The trace's cone for this kind of reflection (its atan, b17), at the hit's distance: the sun's rays run beside each other.
        float cone = asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x) * t;
        blocked = near_blocked(ray, same_of(table_entry(globals, 0x240u)), cone);
    }
    if (!blocked && !inside)                                                        // 0xdf0-0xdfc
        blocked = far_blocked(ray);
    // What is close by, as the street has it after its sun's ray: the short march over the picture (contact.hlsli; test bit 0x20000000: off).
    if (!blocked && of_known && (test_word & 0x20000000u) == 0u)
    {
        uint draw = turned ? sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u) ^ 0x3c0c0000u) : 0x7fff8000u;
        float own_relief;
        Relief relief = relief_here(globals, sizes, kind, hit, kinds, of_hit, surface, dir, t, g, own_relief);
#if PARTS & 32
        p -= card_off;
        own_relief = -dot(card_off, card_ahead);
#endif
        float left = sun_march(g, ray_words, distances, hits, second_told(ud[1].w), same_of(table_entry(globals, 0x240u)), int2(x, y), p, of_hit, kinds,
                               normalize(n), surface, dir, t, middle, (float(draw & 0xffffu) + 0.5f) / 65536.0f, relief, own_relief);
        blocked = (float(draw >> 16u) + 0.5f) / 65536.0f >= left;
    }
#if PARTS & 32
    // (a second look at a hit the first half has judged as flat: both ways)
    if (blocked != ((first & 0x8000u) != 0u))
        hits[index] = asfloat((first & ~0x8000u) | (blocked ? 0x8000u : 0u)).xxxx;
#else
    if (blocked)
        hits[index] = asfloat(first | 0x8000u).xxxx;                                // 0x1da4-0x1dc4
#endif
}

// By day: whether the sun reaches the air on the way from the glass to the hit, at a point by chance. The street's haze asks its shadow
// maps at each step; the hit programs ask nothing (crates/larp-shader, `haze_path`), and the maps lie before the camera, not where the
// mirror looks. (Below 50 m the title shows no haze in a hit. From 580.7 m on the street asks nothing either and takes the air as lit:
// 5995a1d9d7944b16, 0x1378; the fog's constants, +0xa08.)
bool air_dark(uint globals, uint table, uint sizes, uint kind, bool near_asked, float reach, bool turned, uint2 at, float3 surface, float3 dir, float t)
{
    if ((ud[1].w & 0x200u) != 0u || !(t > 50.0f) || (ud[0].z & 128u) != 0u)         // (test bit 128: off)
        return false;
    uint cascades = table_entry(table, 0x120u);
    float3 axis = -float3(asfloat(cbv_load4(cascades, 0x0u)).z, asfloat(cbv_load4(cascades, 0x10u)).z, asfloat(cbv_load4(cascades, 0x20u)).z);
    float way_t = t * (turned ? (float(sun_rr_xxhash32(at.x, at.y, ud[0].y ^ (kind << 30u) ^ 0x2c9d5adeu) >> 16u) + 0.5f) / 65536.0f : 0.5f);
    if (length(surface) + way_t >= 580.7f)
        return false;
    RayDesc way = sun_ray(surface + dir * way_t, axis, 0.0f, reach);
    if (near_asked && near_blocked(way, same_of(table_entry(globals, 0x240u)), asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x) * way_t))
        return true;
    return far_blocked(way);
}

#ifdef SPLIT
#include "split.hlsli"
#else
[numthreads(32, 1, 1)]
void main(uint3 group : SV_GroupID, uint3 tid : SV_GroupThreadID)
{
    uint globals = ud[1].x;
    uint table = ud[1].y;
    uint kind = ud[1].z;                                                            // s6
    float reach = (ud[0].z & 0x20000u) == 0u ? 4096.0f : float(ud[2].x);                                                   // s8, 0x5ec
    bool second = (ud[1].w & 0x100u) != 0u;                                         // ours (crates/larp-gpu/src/mirror.rs)
    bool near_asked = ud[2].y != 0u;                                                // s9, 0x5b0
#if PARTS & 32
    // The fifth program. Its first group makes the lamps' short list for the third, which runs after it (lamp_reach.hlsli); by night, or with the
    // cards below not asked for, the host sends no more than that one.
    if (group.x == 0u && second)
        lamp_list_make(globals, tid.x);
    if ((ud[1].w & 0x200u) != 0u || (city_told(ud[1].w).asked & CITY_CARDS) == 0u)
        return;
#endif
    sun_cards.told = ud[0].w != 0u && (ud[0].z & 0x2000000u) == 0u;                 // ours (crates/larp-gpu/src/rr_sun.rs)
    sun_cards.objects = same_of(table_entry(globals, 0x20u));
    sun_cards.list = same_of(ud[0].w);
    sun_cards.kept = kind != 0u;
    sun_cards.place = 0u;
    sun_cards.moved = 0.0f;
    if (kind != 0u)
        sun_cards.told = second && (ud[0].z & 0x2000000u) == 0u && cards_kept(second_told(ud[1].w), sun_cards.place, sun_cards.moved);
    else if ((PARTS & 5) != 0 && second && ud[0].w != 0u && group.x == 0u && ud[3].x == 0u)
        cards_keep(second_told(ud[1].w), sun_cards.list, tid.x);

    // Second reflections: which probes and cells are this frame's, for the next one's (second_kept).
    if ((PARTS & 5) != 0 && second && group.x == 0u && tid.x == 0u)
        second_keep(second_told(ud[1].w), globals, ud[1].w >> 16u);
#if PARTS & 8
    if (group.x == 0u && tid.x == 0u)
        far_head(second);                                                           // (far_lamps.hlsli)
#endif

    // The group's pixels: how many in the top 5 bits (0 for 32), the first one's place below.
    Buffer<float4> groups = ResourceDescriptorHeap[min(table_entry(table, 0x40u), NULL_SLOT)];
    uint w = asuint(groups[min(group.x + ud[3].x, MAX_ELEMENT)].x);                 // 0x34
    if (tid.x > (w >> 27u) - 1u)                                                    // 0x44-0x4c
        return;
    Buffer<float4> pixels = ResourceDescriptorHeap[min(table_entry(table, 0x60u), NULL_SLOT)];
    uint at = asuint(pixels[min((w & 0x07ffffffu) + tid.x, MAX_ELEMENT)].x);        // 0x84
    uint x = at & 0xffffu, y = at >> 16u;

    Texture2D<float4> ray_words = ResourceDescriptorHeap[min(table_entry(table, 0xc0u), NULL_SLOT)];
    uint word = asuint(ray_words.Load(int3(x, y, 0)).x);                            // 0xb4
    if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)                 // 0x230-0x254: bit 27, a sharp reflection
        return;

    // The full picture's pixel this one stands for (0xc8-0x228): the same, or one of two each way by turns.
    uint sizes = table_entry(globals, 0x1020u);
    float4 here = asfloat(cbv_load4(sizes, kind * 16u));
#if PARTS & 32
    // The fifth program: by day the sun of the far plants' crossed cards once more, with the depth their picture tells (card_relief.hlsli; test bit
    // 0x80000000: off). One hit in some hundred is one: the others go before anything else is asked.
    if (!second || !near_asked || (ud[1].w & 0x200u) != 0u || (ud[0].z & 0x80000000u) != 0u)
        return;
    {
        RWBuffer<float4> its = ResourceDescriptorHeap[min(table_entry(table, 0x100u), NULL_SLOT)];
        uint at_hit = min(uint((float(y) * here.x + float(x)) * 3.0f), MAX_ELEMENT);
        if (!card_met(second_told(ud[1].w), globals, asuint(its[min(at_hit + 1u, MAX_ELEMENT)].x), asuint(its[min(at_hit + 2u, MAX_ELEMENT)].x)))
            return;
    }
#endif
    float2 full = asfloat(cbv_load4(sizes, (kind + 3u) * 16u).xy);
    uint px = x, py = y;
    if (here.x != full.x)
    {
        uint2 turn = cbv_load4(sizes, (kind + 32u) * 16u).xy;                       // 0x188
        uint fx = uint(round(full.x * here.z)) * x;
        uint fy = uint(round(full.y * here.w)) * y;
        uint a = fy * 0x19660du + 0x3c6ef35fu;
        uint b = (a + fx) * 0x19660du + 0x3c6ef35fu;
        a = b * 0x19660du + a;
        a = a ^ (a >> 16u);
        b = ((b >> 16u) ^ b) + a * 0x19660du;
        a = b * 0x19660du + a;
        px = fx + ((((b >> 16u) ^ b) + turn.x) & 1u);
        py = fy + ((((a >> 16u) ^ a) + turn.y) & 1u);
    }

    // The surface that reflects, from the camera (0x2b8-0x3a8), its normal (0x294-0x3d0) and the reflected direction (-0x40c).
    uint cam = table_entry(table, 0xa0u);
    float4 c1 = asfloat(view_load4(cam, 0x10u)), c2 = asfloat(view_load4(cam, 0x20u));
    float c3 = asfloat(view_load4(cam, 0x30u).x);
    float2 size = asfloat(view_load4(cam, 0x4cu).xy);
    float u = (float(px) + 0.5f) * 2.0f * size.x - 1.0f;
    float v = 1.0f - (float(py) + 0.5f) * 2.0f * size.y;
    float3 eye = float3(u * c1.x + v * c1.y + c1.z, u * c1.w + v * c2.x + c2.y, u * c2.z + v * c2.w + c3);
    float2 o = float2(word & 0xfffu, (word >> 12u) & 0xfffu) * asfloat(0x3a000801u) - 1.0f;
    float3 n = float3(o, 1.0f - abs(o.x) - abs(o.y));
    float fold = saturate(-n.z);
    n.x += n.x >= 0.0f ? -fold : fold;
    n.y += n.y >= 0.0f ? -fold : fold;
    float3 dir = reflect(normalize(eye), normalize(n));
    Texture2D<float4> distances = ResourceDescriptorHeap[min(table_entry(table, 0xe0u), NULL_SLOT)];
    float3 surface = eye * distances.Load(int3(x, y, 0)).x;                         // 0x418-0x420
    second_pixel = 2.0f * size.y * length(float3(c1.y, c2.x, c2.w));            // (of the whole picture, whatever part of it is traced)
    second_mirror = length(surface);
    second_pixel *= pow(dot(eye, eye), -0.75f);                                 // (a pixel off the middle is narrower, by cos^1.5: eye is one deep)
    lamp_probe_eye(float3(c1.z, c2.y, c3), surface, normalize(n));

    // The hit: three words a pixel, t a half float in the first (0x2e4-0x34c, 0x428-0x45c).
    RWBuffer<float4> hits = ResourceDescriptorHeap[min(table_entry(table, 0x100u), NULL_SLOT)];
    uint index = min(uint((float(y) * here.x + float(x)) * 3.0f), MAX_ELEMENT);
    uint first = asuint(hits[index].x);
    float t = f16tof32(first & 0x7fffu);
    if (!(t > 0.0f && t < 60000.0f))
        return;
    // (ours: a ray that met nothing has t 1, a second word and no bit 31 in the third. Where the second is 0 the hit was seen on the
    // picture itself, and the third is an older frame's.)
    uint which = asuint(hits[min(index + 1u, MAX_ELEMENT)].x), corner = asuint(hits[min(index + 2u, MAX_ELEMENT)].x);
    bool missed = which != 0u && corner < 0x80000000u;
#if PARTS & 16
    // The fourth program looks again at what the hit's own two rays met (lamp_seconds.hlsli), in their answers: the grounds' colour (ground_colour.hlsli),
    // and by night the shadow of lamps with no map.
    if (second && !missed)
        lamp_seconds(globals, sizes, kind, near_asked, uint3(first, which, corner), uint2(x, y), surface, dir, t);
#elif PARTS & 8
    // The third program: the lamps' glow in the air of the way, for hits and misses (air_lamps.hlsli).
    // And the city's glow there (air_city.hlsli). The host says which of the two are asked for.
    City city = city_told(ud[1].w);
    Told told = second_told(ud[1].w);
    pass_picture = second_head(told, sizes, kind, ud[1].w >> 16u, false);
    uint draws = sun_rr(ud[0].x) ? sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u) ^ 0x1a3bf000u) : 0x80008000u;
    if (second && (city.asked & CITY_LAMPS) != 0u)
        air_lamps(told, globals, sizes, kind, ud[1].w >> 16u, uint2(x, y), near_asked, eye, surface, dir, missed ? 60000.0f : t, draws);
    // (Smooth things, kind 0, keep the title's number on their sky, CS_RayMiss' +0x71c, which stands for this glow: only their hits get it.)
    if (second && (city.asked & CITY_GLOW) != 0u && (kind != 0u || !missed))
        air_city(told, city, globals, sizes, kind, ud[1].w >> 16u, uint2(x, y), eye, surface, dir, missed ? 60000.0f : t, draws);
    // The light of the street's far lamps on a hit goes to a picture of its own behind the answers (far_lamps.hlsli).
    if (second && !missed && which != 0u)
        far_lamps(told, globals, sizes, kind, ud[1].w >> 16u, uint2(x, y), near_asked, uint3(first, which, corner), surface, dir, t,
                  sun_rr(ud[0].x) ? sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u) ^ 0x0fa17000u) : 0x80008000u);
    // And by night the shadow of the lamps that have no map (lamp_walls.hlsli): in the hit's second word, after what the second half left there.
    lamp_walls(globals, sizes, kind, near_asked, hits, index, uint3(first, which, corner), uint2(x, y), surface, dir, t);
#elif PARTS & 32
    if (missed || which == 0u)
        return;
    float slope = max(asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x), 0.0004f);
    if (!card_relief(second_told(ud[1].w), globals, uint3(first, which, corner), dir, slope * (length(surface) + t), card_off))
        return;
    card_ahead = reflect(normalize(float3(c1.z, c2.y, c3)), normalize(n));
    Glass g;
    g.here = here;
    g.full = full;
    g.turn = cbv_load4(sizes, (kind + 32u) * 16u).xy;
    g.c1 = c1;
    g.c2 = c2;
    g.c3 = c3;
    g.size = size;
    sun_of_hit(globals, table, sizes, kind, near_asked, reach, sun_rr(ud[0].x), true, index, first, uint3(first, which, corner), CARD_NUMBER << 22u | 0x103u, int2(x, y),
               surface + dir * t, -dir, n, surface, dir, t, g, ray_words, distances, hits);
#else
    if (missed)
        return;
    float3 p = surface + dir * t;

    // How much of the light around does not come in, by day and by night, for the hit programs to take off (crates/larp-shader, `dim`): in a
    // corner (hit_cones.hlsli), and beside cars and people (car_shade.hlsli). 127ths, in bits 10 to 16 of the hit's second word, where the
    // title has nothing but the number of a window's colour that no program of ours reads. Not where the hit was seen on the picture itself:
    // the second word is 0 there, and the picture has both. (Bit 11 is ours, crates/larp-gpu/src/mirror.rs.)
    bool turned = sun_rr(ud[0].x), of_known = false;
    uint kinds = 0u;
    float3 of_hit = -dir;
    if (which != 0u)
        of_known = hit_normal(second_told(ud[1].w), globals, uint3(first, which, corner), dir, of_hit, kinds);
    Glass g;
    g.here = here;
    g.full = full;
    g.turn = cbv_load4(sizes, (kind + 32u) * 16u).xy;
    g.c1 = c1;
    g.c2 = c2;
    g.c3 = c3;
    g.size = size;
#if PARTS & 1
    sun_of_hit(globals, table, sizes, kind, near_asked, reach, turned, of_known, index, first, uint3(first, which, corner), kinds, int2(x, y), p, of_hit, n, surface, dir, t, g, ray_words, distances, hits);
    // The air's shade goes to the second half in the hit's second word: bit 6 of its seven with the low three off, which lamp_bits never makes.
    if ((ud[1].w & 0x800u) != 0u && which != 0u)
    {
        uint air = air_dark(globals, table, sizes, kind, near_asked, reach, turned, uint2(x, y), surface, dir, t) ? 0x10000u : 0u;
        if (air != (which & 0x1fc00u))
            hits[min(index + 1u, MAX_ELEMENT)] = asfloat((which & ~0x1fc00u) | air).xxxx;
    }
#endif

    // These two last: they send rays from what a ray met, and all that main still needs after them has to be kept over those.
    test_word = 0u;
#if PARTS & 2
    if ((ud[1].w & 0x800u) != 0u && which != 0u)
    {
        uint seed = sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u) ^ 0x5ade0000u);
        float open = 1.0f, lamps = 1.0f;
        if (of_known)
        {
            // On grass too. That needs the blade's normal as the street has it (hit_normal, hit_cones.hlsli): with the bare one a third went, not a tenth.
            bool near_sent = (ud[0].z & 0x10000u) == 0u && second && near_asked && cell_asked(second_told(ud[1].w), sizes, kind, uint2(x, y));   // (cell_ray.hlsli)
            if ((ud[0].z & 0x4000000u) == 0u && !near_sent)    // (test bits)
            {
                // (The relief only on the soil itself: every other point would look for soil at each of its steps, a millisecond for nothing seen.)
                float own_relief = 0.0f;
                Relief relief = relief_none(globals);
                [branch] if (kinds >> 22u == RELIEF_NUMBER)
                {
                    Same records_ = relief.records, constants_ = relief.constants;         // (the same, but to the compiler a slot that a jump chose)
                    relief = relief_here(globals, sizes, kind, uint3(first, which, corner), kinds, of_hit, surface, dir, t, g, own_relief);
                    relief.records = records_;
                    relief.constants = constants_;
                }
                open = 1.0f - hit_closed(hit_open(g, ray_words, distances, hits, int2(x, y), p, of_hit, normalize(n), surface, dir, t,
                                                  turned ? sun_rr_xxhash32(x, y, seed) : 0xc0404080u, (ud[0].z & 0x10000000u) != 0u ? 2u : CONE_ROUNDS, relief, own_relief));
            }
            if (near_asked && (ud[0].z & 0x8000000u) == 0u)
            {
                float depth = max((length(surface) + t) * dot(normalize(surface), normalize(float3(c1.z, c2.y, c3))), 0.01f);
                float cars = 1.0f - car_shade(globals, table, sizes, kind, uint3(first, which, corner), second, same_of(table_entry(globals, 0x240u)), surface,
                                         dir, t, of_hit, turned, seed, g, ray_words, distances, hits, int2(x, y), depth, turned && (ud[0].z & 0x200000u) == 0u);
                open *= cars;
                if ((ud[0].z & 0x10000u) == 0u && second && cars < 1.0f)
                    cell_ray_cars(second_told(ud[1].w), sizes, kind, uint2(x, y), cars);
            }
        }
        // By night the lamps' short march over the picture (lamp_march.hlsli; test bit 64: off).
#if LAMPS
        if (of_known && (ud[1].w & 0x200u) != 0u && (ud[0].z & 64u) == 0u)
        {
            float own_relief;
            Relief relief = relief_here(globals, sizes, kind, uint3(first, which, corner), kinds, of_hit, surface, dir, t, g, own_relief);
            lamps = lamps_left(g, ray_words, distances, hits, globals, uint3(first, which, corner), int2(x, y), p, of_hit, kinds, normalize(n), surface,
                               dir, t, turned, sun_rr_xxhash32(x, y, seed ^ 0x1a3b0000u), relief, own_relief);
        }
#endif
        uint even = turned ? sun_rr_xxhash32(x, y, seed ^ 0x0e7e0000u) : 0x80008000u;
        uint less = lamp_bits(1.0f - open, 1.0f - lamps, float2(even & 0xffffu, even >> 16u) / 65536.0f) << 10u;
        if ((which & 0x1fc00u) == 0x10000u)                                         // the air's shade, from the first half
            less = (64u | min(uint(saturate(1.0f - open) * 7.0f + float(even >> 16u) / 65536.0f), 7u) << 3u) << 10u;
        if (less != (which & 0x1fc00u))
            hits[min(index + 1u, MAX_ELEMENT)] = asfloat((which & ~0x1fc00u) | less).xxxx;
    }

#endif
#if PARTS & 4
    // Second reflections (second_ray.hlsli): what a smooth hit mirrors itself, whatever the sun's part found. At night the pass runs
    // for them alone (bit 9). After the rest, as its rays are the next deepest.
    if (second)
    {
        Told told = second_told(ud[1].w);
        uint2 picture = second_head(told, sizes, kind, ud[1].w >> 16u, WaveIsFirstLane());
        float slope = asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x);
        if (near_asked && kind < 3u && x < picture.x && y < picture.y)
        {
            // (the cell's ray, cell_ray.hlsli: test bit 0x10000: off)
            bool cell = (ud[0].z & 0x10000u) == 0u && (ud[1].w & 0x800u) != 0u && which != 0u && of_known && turned;
            second_ray(told, second_kept(told, globals, ud[1].w >> 16u), globals, table, sizes, kind, picture, uint2(x, y), surface, dir, t, max(slope, 0.0004f),
                       uint3(first, which, corner), ud[1].w, cell, of_hit, kinds, sun_rr_xxhash32(x, y, ud[0].y ^ (kind << 30u) ^ 0x5ade0000u));
        }
    }
#endif
#endif
}
#endif
