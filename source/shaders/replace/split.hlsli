// split.hlsli: the first two programs of the sun ray pass (PARTS 5 and 2) as smaller ones, one after the other over the same groups of pixels. Each asks
// one thing, sends rays of one kind, and what a ray met is lit by a program of its own that runs over a list of the rays that met something: in the two
// large ones most lanes of a group waited there for the few that had one. Which program a file is, says SPLIT:
//   1  the pixels: where each ray ended (A), its normal and its record's first word (B). Also what the runs leave behind for the next frame.
//   2  by day: the sun on each hit, its short march, the air's shade
//   4  what a smooth hit mirrors and what stands within a cell of it: the rays alone. A ray that met something goes to the list
//   8  the light of what those met, by the list
//  16  the cones of the picture
// 256  those of the lawns' soil, with its relief (number 9: it runs behind 16)
//  32  cars and people around the hit: the rays alone. A hit that lost light, or is of a car, goes to the list
//  64  how much those lose, by the list
// 128  by night: the lamps' march
// The last of 32, 64 and 128 to have a pixel writes the hit's second word. Same rules, same draws, same words as PARTS 5 and 2.
//
// The scratch lies behind the lamps' short list in the answers (crates/larp-gpu/src/mirror.rs, SPLIT), one for all kinds of reflection, whose runs come one
// after the other: 64 bytes of counts, then by pixel A 16 bytes, B 16, an entry of the rays' list 24, a number of the cones' list 4, what the cones and
// the cars leave 4. The cones' list has the soil's from its end back. The rays' list is one for the mirrors' rays, from its start on, and the near
// rays', from its end back: room for five of both for each six pixels (0.23 a pixel is the most seen), and behind it the squares of the cones
// (cone_squares.hlsli). Count 4 is of both, and a ray that would make it more than there is room for is dropped: the two never meet.

static const uint RAY_BYTES = 24u;
static const uint IS_MET = 1u, IS_KNOWN = 2u, HAS_CONE = 4u, HAS_CARS = 8u;         // A's last word, under 12 bits of the frame and the run's tag
struct Room_split { uint counts, a, b, rays, cones, open, most, rays_most, wide; };
static Room_split at_split;
static const uint STALE = 0x80000000u;                                               // of an entry's pixel (y has 12 bits at most)
#if SPLIT & 8
#define LANES 64                                                                    // up to two rays a pixel: as many groups as the pixels have, twice the lanes
#else
#define LANES 32
#endif

bool split_room(Told told, uint sizes, uint kind)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint lit = WaveReadLaneFirst(words.Load(148u)), room = told.room;
    at_split.counts = lit + 8u * room + 4096u;
    at_split.a = at_split.counts + 64u;
    at_split.b = at_split.a + 16u * room;
    at_split.rays = at_split.b + 16u * room;
    at_split.cones = at_split.rays + RAY_BYTES * room;
    at_split.open = at_split.cones + 4u * room;
    at_split.most = room;
    at_split.wide = second_head(told, sizes, kind, ud[1].w >> 16u, false).x;
    at_split.rays_most = room / 6u * 5u;
    squares_at = at_split.rays + RAY_BYTES * at_split.rays_most;
    squares_most = (at_split.cones - squares_at) / 16u - 1u;
    glass_a = at_split.a;
    glass_wide = at_split.wide;
    return room != 0u && lit != 0u && at_split.wide != 0u;                                       // (a picture larger than there is room for: nothing could be kept apart)
}

// A place in list `k` for each lane that asks, by one lane of the wave.
uint split_append(uint k, bool mine)
{
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    uint many = WaveActiveCountBits(mine), before = 0u;
    if (many != 0u && WaveIsFirstLane())
        s.InterlockedAdd(at_split.counts + 4u * k, many, before);
    return WaveReadLaneFirst(before) + WavePrefixCountBits(mine);
}
uint split_count(uint k)
{
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    return WaveReadLaneFirst(s.Load(at_split.counts + 4u * k));
}

// A pixel of the pass, as `main` has it.
struct Pix { uint x, y, place, index, first, which, corner; float t; float3 raw, dir, surface; float ahead; bool met, sharp; Glass g; };
bool pix_at(uint table, uint sizes, uint kind, uint at, out Pix h)
{
    h = (Pix)0;
    uint x = at & 0xffffu, y = at >> 16u;
    h.x = x;
    h.y = y;
    h.place = y * at_split.wide + x;
    Texture2D<float4> ray_words = ResourceDescriptorHeap[min(table_entry(table, 0xc0u), NULL_SLOT)];
    uint word = asuint(ray_words.Load(int3(x, y, 0)).x);
    if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)
        return false;
    float4 here = asfloat(cbv_load4(sizes, kind * 16u));
    RWBuffer<float4> hits = ResourceDescriptorHeap[min(table_entry(table, 0x100u), NULL_SLOT)];
    h.index = min(uint((float(y) * here.x + float(x)) * 3.0f), MAX_ELEMENT);
    h.first = asuint(hits[h.index].x);
    h.t = f16tof32(h.first & 0x7fffu);
    h.sharp = true;
    if (!(h.t > 0.0f && h.t < 60000.0f))
        return false;
    h.which = asuint(hits[min(h.index + 1u, MAX_ELEMENT)].x);
    h.corner = asuint(hits[min(h.index + 2u, MAX_ELEMENT)].x);
    h.met = !(h.which != 0u && h.corner < 0x80000000u);
    uint cam = table_entry(table, 0xa0u);
    Glass g;
    g.here = here;
    g.full = asfloat(cbv_load4(sizes, (kind + 3u) * 16u).xy);
    g.turn = cbv_load4(sizes, (kind + 32u) * 16u).xy;
    g.c1 = asfloat(view_load4(cam, 0x10u));
    g.c2 = asfloat(view_load4(cam, 0x20u));
    g.c3 = asfloat(view_load4(cam, 0x30u).x);
    g.size = asfloat(view_load4(cam, 0x4cu).xy);
    h.g = g;
    uint2 p = glass_pixel(g, x, y);
    float u = (float(p.x) + 0.5f) * 2.0f * g.size.x - 1.0f;
    float v = 1.0f - (float(p.y) + 0.5f) * 2.0f * g.size.y;
    float3 eye = float3(u * g.c1.x + v * g.c1.y + g.c1.z, u * g.c1.w + v * g.c2.x + g.c2.y, u * g.c2.z + v * g.c2.w + g.c3);
    float2 o = float2(word & 0xfffu, (word >> 12u) & 0xfffu) * asfloat(0x3a000801u) - 1.0f;
    float3 n = float3(o, 1.0f - abs(o.x) - abs(o.y));
    float fold = saturate(-n.z);
    n.x += n.x >= 0.0f ? -fold : fold;
    n.y += n.y >= 0.0f ? -fold : fold;
    h.raw = n;
    h.dir = reflect(normalize(eye), normalize(n));
    Texture2D<float4> distances = ResourceDescriptorHeap[min(table_entry(table, 0xe0u), NULL_SLOT)];
    h.surface = eye * distances.Load(int3(x, y, 0)).x;
    second_pixel = 2.0f * g.size.y * length(float3(g.c1.y, g.c2.x, g.c2.w));
    second_mirror = length(h.surface);
    second_pixel *= pow(dot(eye, eye), -0.75f);
    lamp_probe_eye(float3(g.c1.z, g.c2.y, g.c3), h.surface, normalize(n));
    return true;
}

float slope_of(uint sizes, uint kind) { return max(asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x), 0.0004f); }

// Where a mirror's ray begins (second_ray).
float3 mirror_from(Pix h, float3 n)
{
    if ((ud[0].z & 512u) == 0u)
        return h.surface + h.dir * (h.t * (1.0f - 1.0f / 2048.0f) - 0.0005f * (length(h.surface) + h.t)) + n * 0.0005f;
    return h.surface + h.dir * (h.t - 0.02f - 0.002f * h.t) + n * (0.01f + 0.001f * h.t);
}

#include "near_cone.hlsli"
#if SPLIT & 12
// The near ray's start and way (cell_find). False: none is asked.
bool cell_way(uint globals, Told told, float3 surface, float3 dir, float t, float3 n, uint kinds, uint hash, out float3 from, out float3 way, out float reach)
{
    from = way = 0.0f;
    reach = 0.0f;
    uint number = kinds >> 22u;
    if (number == 272u || told.lists.x == 0u || number == 195u || number == 120u || number == 281u || number == 30u || number == 290u)
        return false;
    reach = min(cell_width(same_of(table_entry(globals, 0x320u)), surface + dir * t), CELL_MOST);
    if (!(reach > 0.0f))
        return false;
    uint draw = sun_rr_xxhash32(hash, 0xce11u, 0x4a7u);
    float low = (float(draw & 0xffffu) + 0.5f) / 65536.0f, turn = 6.2831853f * float(draw >> 16u) / 65536.0f;
    float side = n.z >= 0.0f ? 1.0f : -1.0f, a = -1.0f / (side + n.z), b = n.x * n.y * a;
    float3 across = float3(1.0f + side * n.x * n.x * a, side * b, -side * n.x), up = float3(b, side + n.y * n.y * a, -n.y);
    way = n * sqrt(1.0f - low) + (across * cos(turn) + up * sin(turn)) * sqrt(low);
    from = surface + dir * t + n * (0.01f + 0.001f * t) - dir * (0.02f + 0.002f * t);
    return true;
}
#endif

#if SPLIT & 4
struct Ray_met { bool met, far, front, stale; uint instance, geometry, primitive, record; float2 bary; float t; float3x3 frame; };
// `l`: the list's entry of the words. A list that does not name the record the ray met is not of this frame: then the structure's matrix goes along (SECOND_MET).
bool ray_stale(uint l, uint instance, uint record)
{
    if (l == 0u)
        return true;
    Same its = same_of(l);
    return (lane_own_word(its, 64u * instance + 52u) & 0xffffffu) != record;
}
#define RAY_MET(q, is_far, l) { m.record = q.CommittedInstanceContributionToHitGroupIndex(); m.stale = ray_stale(l, q.CommittedInstanceIndex(), m.record); \
    if (m.stale) m.frame = transpose((float3x3)q.CommittedWorldToObject3x4()); \
    m.met = true; m.far = is_far; m.front = q.CommittedTriangleFrontFace(); m.instance = q.CommittedInstanceIndex(); \
    m.geometry = q.CommittedGeometryIndex(); m.primitive = q.CommittedPrimitiveIndex(); m.bary = q.CommittedTriangleBarycentrics(); m.t = q.CommittedRayT(); }
// second_find's rays
Ray_met mirror_ray(Told told, Same records, float3 p, float3 dir, float cone)
{
    Ray_met m = (Ray_met)0;
    RayQuery<RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, (ud[0].z & 512u) == 0u ? RAY_FLAG_CULL_BACK_FACING_TRIANGLES : RAY_FLAG_NONE, 0xC0u, sun_ray(p, dir, 0.0f, 1500.0f));
    SECOND_LOOP(q)
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
        RAY_MET(q, false, told.lists.x)
    else
    {
        RayQuery<RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> f;
        f.TraceRayInline(far_scene, RAY_FLAG_NONE, 0x40u, sun_ray(p, dir, 1.0f, 20000.0f));
        f.Proceed();
        if (f.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
            RAY_MET(f, true, told.lists.y)
    }
    return m;
}
// cell_find's
Ray_met cell_ray_(Told told, Same records, float3 from, float3 way, float reach)
{
    Ray_met m = (Ray_met)0;
    RayQuery<RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, 0x40u, sun_ray(from, way, 0.02f, 0.02f + reach));
    while (q.Proceed())
    {
        uint2 head = same_words2(records, 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex()));
        if ((head.x & 0x3da00u) == 0u && (head.y & 16u) == 0u)
            q.CommitNonOpaqueTriangleHit();
    }
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
        RAY_MET(q, false, told.lists.x)
    return m;
}
void ray_keep(uint k, uint at, uint kind_of_ray, Ray_met m)
{
    // One place, and two behind it for the matrix and the record if the list is stale: their first word is no pixel.
    RWByteAddressBuffer c = ResourceDescriptorHeap[MIRROR_SLOT];
    uint own = m.met ? (m.stale ? 3u : 1u) : 0u, many = WaveActiveSum(own), before = 0xffffffffu;
    if (many != 0u && WaveIsFirstLane())
    {
        uint all;
        c.InterlockedAdd(at_split.counts + 16u, many, all);
        if (all < at_split.rays_most && many <= at_split.rays_most - all)
            c.InterlockedAdd(at_split.counts + 4u * k, many, before);
    }
    before = WaveReadLaneFirst(before);
    uint place = before + WavePrefixSum(own);
    if (m.met && before != 0xffffffffu)                                             // (else the list is full: the pixel goes without this frame)
    {
        if (k != 0u)
            place = at_split.rays_most - place - own;
        uint to = at_split.rays + RAY_BYTES * place;
        c.Store4(to, uint4(at, m.instance | (m.far ? 0x80000000u : 0u) | (m.front ? 0x40000000u : 0u) | kind_of_ray << 28u, m.primitive | m.geometry << 20u, asuint(m.t)));
        c.Store2(to + 16u, asuint(m.bary));
        [branch] if (m.stale)
        {
            c.Store(to, at | STALE);
            c.Store4(to + 24u, uint4(0xffffffffu, m.record, asuint(m.frame[0].xy)));
            c.Store2(to + 40u, uint2(asuint(m.frame[0].z), asuint(m.frame[1].x)));
            c.Store4(to + 48u, uint4(0xffffffffu, asuint(m.frame[1].yz), asuint(m.frame[2].x)));
            c.Store2(to + 64u, asuint(m.frame[2].yz));
        }
    }
}
#endif

#include "rough_lobe.hlsli"

#if SPLIT & 96
// car_shade's rays: how many, their turn, their length, where they begin.
struct Cars { float reach; float2 shift; uint count; float3 lift; };
Cars cars_of(uint globals, Pix h, float3 n, bool turned, uint hash)
{
    Cars c;
    c.reach = shade_reach(same_of(table_entry(globals, 0x320u)), h.surface + h.dir * h.t);
    c.lift = n * (0.01f + 0.001f * h.t) - h.dir * (0.02f + 0.002f * h.t);
    c.shift = turned ? float2(hash & 0xffffu, hash >> 16u) / 65536.0f : 0.5f;
    c.count = turned ? SHADE_TURNED : SHADE_STILL;
    return c;
}
#endif

#if SPLIT & 224
void second_word(RWBuffer<float4> hits, Pix h, float open, float lamps, bool turned, uint seed)
{
    uint even = turned ? sun_rr_xxhash32(h.x, h.y, seed ^ 0x0e7e0000u) : 0x80008000u;
    uint less = lamp_bits(1.0f - open, 1.0f - lamps, float2(even & 0xffffu, even >> 16u) / 65536.0f) << 10u;
    if ((ud[1].w & 0x200u) == 0u && (h.which & 0x1fc00u) == 0x10000u)               // the air's shade, by day
        less = (64u | min(uint(saturate(1.0f - open) * 7.0f + float(even >> 16u) / 65536.0f), 7u) << 3u) << 10u;
    if (less != (h.which & 0x1fc00u))
        hits[min(h.index + 1u, MAX_ELEMENT)] = asfloat((h.which & ~0x1fc00u) | less).xxxx;
}
#endif

[numthreads(LANES, 1, 1)]
void main(uint3 group : SV_GroupID, uint3 tid : SV_GroupThreadID)
{
    uint globals = ud[1].x, table = ud[1].y, kind = ud[1].z, tag = ud[1].w >> 16u;
    float reach = (ud[0].z & 0x20000u) == 0u ? 4096.0f : float(ud[2].x);
    bool near_asked = ud[2].y != 0u, night = (ud[1].w & 0x200u) != 0u, shade = (ud[1].w & 0x800u) != 0u;
    uint sizes = table_entry(globals, 0x1020u);
    Told told = second_told(ud[1].w);
    if (!split_room(told, sizes, kind))
        return;
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    bool turned = sun_rr(ud[0].x);

#if SPLIT & 74                                                                      // whatever sends a ray to the sun: 64 does for what stands beside a car
    sun_cards.objects = same_of(table_entry(globals, 0x20u));
    sun_cards.list = same_of(ud[0].w);
    sun_cards.kept = kind != 0u;
    sun_cards.place = 0u;
    sun_cards.moved = 0.0f;
    sun_cards.told = ud[0].w != 0u && (ud[0].z & 0x2000000u) == 0u;
    if (kind != 0u)
        sun_cards.told = (ud[0].z & 0x2000000u) == 0u && cards_kept(told, sun_cards.place, sun_cards.moved);
#endif
#if SPLIT & 1
    if (group.x == 0u)
    {
        if (kind == 0u && ud[0].w != 0u && ud[3].x == 0u)
            cards_keep(told, same_of(ud[0].w), tid.x);
        if (tid.x == 0u)
        {
            second_keep(told, globals, tag);
            s.Store4(at_split.counts, uint4(0u, 0u, 0u, 0u));
            s.Store2(at_split.counts + 16u, 0u);
        }
    }
#endif

    // The pixel: the group's own, or the list's.
#if SPLIT & 344
#if SPLIT & 8
    uint of = group.x * LANES + tid.x, many;
#elif SPLIT & 272
    uint of = group.x * 32u + tid.x, many = min(split_count(SPLIT == 256 ? 5u : 1u), at_split.most);
#else
    uint of = group.x * 32u + tid.x, many = min(split_count(2u), at_split.most);
#endif
#if SPLIT & 8
    // The mirrors' first, then the near rays', which go back from the list's end.
    many = min(split_count(0u), at_split.rays_most);
    uint near_many = min(split_count(3u), at_split.rays_most - many);
    if (of >= many + near_many)
        return;
    of = of < many ? of : at_split.rays_most - 1u - (of - many);
#else
    if (of >= many)
        return;
#endif
#if SPLIT & 8
    uint4 ray = s.Load4(at_split.rays + RAY_BYTES * of);
    float2 bary = asfloat(s.Load2(at_split.rays + RAY_BYTES * of + 16u));
    if (ray.x == 0xffffffffu)
        return;
    uint at = ray.x & ~STALE;
#elif SPLIT & 272
    uint at = s.Load(at_split.cones + 4u * (SPLIT == 256 ? at_split.most - 1u - of : of));
#else
    uint2 entry = s.Load2(at_split.rays + 8u * of);
    uint at = entry.x;
#endif
#else
    Buffer<float4> groups = ResourceDescriptorHeap[min(table_entry(table, 0x40u), NULL_SLOT)];
    uint w = asuint(groups[min(group.x + ud[3].x, MAX_ELEMENT)].x);
    if (tid.x > (w >> 27u) - 1u)
        return;
    Buffer<float4> pixels = ResourceDescriptorHeap[min(table_entry(table, 0x60u), NULL_SLOT)];
    uint at = asuint(pixels[min((w & 0x07ffffffu) + tid.x, MAX_ELEMENT)].x);
#endif
    Pix h;
    if (!pix_at(table, sizes, kind, at, h))
    {
#if SPLIT & 1
        if (h.sharp)                                                                // (a sharp ray without a length: one that met nothing, for the cones)
            s.Store4(at_split.a + 16u * h.place, uint4(0u, 0u, 0u, (ud[0].y & 0xfffu) << 4u | tag << 16u));
#endif
        return;
    }
    uint3 hit = uint3(h.first, h.which, h.corner);
    uint seed = sun_rr_xxhash32(h.x, h.y, ud[0].y ^ (kind << 30u) ^ 0x5ade0000u);
    RWBuffer<float4> hits = ResourceDescriptorHeap[min(table_entry(table, 0x100u), NULL_SLOT)];
    Texture2D<float4> ray_words = ResourceDescriptorHeap[min(table_entry(table, 0xc0u), NULL_SLOT)];
    Texture2D<float4> distances = ResourceDescriptorHeap[min(table_entry(table, 0xe0u), NULL_SLOT)];
    Same records = same_of(table_entry(globals, 0x240u));
    second_head(told, sizes, kind, tag, (SPLIT & 1) != 0 && h.met && WaveIsFirstLane());

#if SPLIT & 1
    {
        float3 n = 0.0f;
        uint kinds = 0u, flags = h.met ? IS_MET : 0u;
        if (h.met && h.which != 0u && hit_normal(told, globals, hit, h.dir, n, kinds))
            flags |= IS_KNOWN;
        s.Store4(at_split.a + 16u * h.place, uint4(asuint(h.surface + h.dir * h.t), flags | (ud[0].y & 0xfffu) << 4u | tag << 16u));
        s.Store4(at_split.b + 16u * h.place, uint4(asuint(n), kinds));
        if (WaveIsFirstLane())
            s.Store(56u, lobe_words());                                  // for the hit programs (the fourth head's third word: only a kind of its own may look, rough_lobe.rs)
        lobe_keep(told, globals, second_head(told, sizes, kind, tag, false), kind, uint2(h.x, h.y), h.which, h.corner, (flags & IS_KNOWN) != 0u);
    }
#else
#if SPLIT & 4
    square_keep(h.g, ray_words, uint2(h.x, h.y), h.surface + h.dir * h.t, h.met, normalize(h.raw));
#endif
    if (!h.met)
        return;
    uint4 a = s.Load4(at_split.a + 16u * h.place), b = s.Load4(at_split.b + 16u * h.place);
    float3 p = asfloat(a.xyz), n = asfloat(b.xyz);
    bool known = (a.w & IS_KNOWN) != 0u;
    uint kinds = b.w;

#if SPLIT & 2
    sun_of_hit(globals, table, sizes, kind, near_asked, reach, turned, known, h.index, h.first, hit, kinds, int2(h.x, h.y), p, known ? n : -h.dir, h.raw, h.surface, h.dir, h.t, h.g,
               ray_words, distances, hits);
    if (shade && h.which != 0u)
    {
        uint air = air_dark(globals, table, sizes, kind, near_asked, reach, turned, uint2(h.x, h.y), h.surface, h.dir, h.t) ? 0x10000u : 0u;
        if (air != (h.which & 0x1fc00u))
            hits[min(h.index + 1u, MAX_ELEMENT)] = asfloat((h.which & ~0x1fc00u) | air).xxxx;
    }
#endif

#if SPLIT & 4
    // As second_ray: no answers without the frame before.
    Kept kept = second_kept(told, globals, tag);
    uint2 picture = second_head(told, sizes, kind, tag, false);
    bool can = near_asked && kind < 3u && h.x < picture.x && h.y < picture.y && known && kept.there;
    bool cell = (ud[0].z & 0x10000u) == 0u && shade && turned, asked = false;
    float slope = slope_of(sizes, kind);
    {
        Ray_met m = (Ray_met)0;
        float alpha = can ? lobe_asked(told, picture, kind, uint2(h.x, h.y), seed) : 0.0f;
        bool mirrors = can && second_taken(kinds >> 22u), lobe = alpha > (mirrors ? LOBE_ROUGH : 0.0f);
        if (lobe || mirrors)
        {
            float3 from = mirror_from(h, n), way = reflect(h.dir, n);
            if (lobe)
            {
                from = lobe_from(h.surface, h.dir, h.t, n);
                way = lobe_way(way, n, alpha, seed);
                m = lobe_ray(told, records, globals, from, way);
            }
            else
                m = mirror_ray(told, records, from, way, slope * h.t);
            if (!m.met)
            {
                Around around = second_places(kept, globals, table);
                float3 light = lobe ? second_nothing(around, globals, from, told.camera, way) : mirror_nothing(told, around, globals, from, way);
                uint place = 64u + 8u * ((kind * picture.y + h.y) * picture.x + h.x);
                if (lobe)
                    lobe_answer(place, light, tag);
                else
                {
                    if ((ud[1].w & 0x400u) != 0u)
                        light = float3(50000.0f, 0.0f, 0.0f);
                    uint3 half_light = f32tof16(clamp(light, 0.0f, 60000.0f));
                    s.Store2(place, uint2(half_light.x | half_light.y << 16u, half_light.z | tag << 16u));
                }
            }
        }
        ray_keep(0u, at, lobe ? 1u : 0u, m);
    }
    {
        Ray_met m = (Ray_met)0;
        float3 from, way;
        float far;
        if (can && cell && cell_way(globals, told, h.surface, h.dir, h.t, n, kinds, seed, from, way, far))
        {
            asked = true;
            m = cell_ray_(told, records, from, way, far);
            if (!m.met)
                s.Store2(64u + 8u * (((kind + 2u) % 3u * picture.y + h.y) * picture.x + h.x), uint2(CELL_FREE | tag, 0u));
        }
        ray_keep(3u, at, 2u, m);
        bool cone = known && shade && (!asked || near_cone()) && !cones_off();
        bool soil = kinds >> 22u == RELIEF_NUMBER;
        uint to = split_append(1u, cone && !soil), to_soil = split_append(5u, cone && soil);
        if (cone)
        {
            s.Store(at_split.cones + 4u * (soil ? at_split.most - 1u - to_soil : to), at);
            s.Store(at_split.a + 16u * h.place + 12u, a.w | HAS_CONE);
        }
    }
#endif

#if SPLIT & 8
    {
        bool near = (ray.y >> 29u & 1u) != 0u, lobe = (ray.y >> 28u & 1u) != 0u, far = (ray.y & 0x80000000u) != 0u;
        uint2 picture = second_head(told, sizes, kind, tag, false);
        Around around = second_places(second_kept(told, globals, tag), globals, table);
        float3 from, way;
        float long_;
        if (near)
            cell_way(globals, told, h.surface, h.dir, h.t, n, kinds, seed, from, way, long_);
        else if (lobe)
        {
            from = lobe_from(h.surface, h.dir, h.t, n);
            way = lobe_way(reflect(h.dir, n), n, lobe_asked(told, picture, kind, uint2(h.x, h.y), seed), seed);
        }
        else
        {
            from = mirror_from(h, n);
            way = reflect(h.dir, n);
        }
        Met m;
        uint instance = 64u * (ray.y & 0x0fffffffu), geometry = ray.z >> 20u;
        m.primitive = ray.z & 0xfffffu;
        m.bary = bary;
        m.t = asfloat(ray.w);
        m.far = far;
        m.front = (ray.y & 0x40000000u) != 0u;
        uint list = far ? told.lists.y : told.lists.x;
        Same its = same_of(list);
        uint2 names = list == 0u ? 0xffffffffu : uint2(lane_own_word(its, instance + 48u), lane_own_word(its, instance + 52u));
        m.at = 116u * ((names.y & 0x3fffu) + geometry);
        m.frame = asfloat(uint3x3(sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load3(its.first + instance), sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load3(its.first + instance + 16u),
                                  sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load3(its.first + instance + 32u)));
        m.object = (names.x >> 10u) & 0x3fffu;
        m.number = names.x & 0x3ffu;
        [branch] if ((ray.x & STALE) != 0u)
        {
            uint3 r0 = s.Load3(at_split.rays + RAY_BYTES * of + 28u), r1 = uint3(s.Load2(at_split.rays + RAY_BYTES * of + 40u), 0u);
            m.at = 116u * ((r0.x & 0x3fffu) + geometry);
            m.frame = asfloat(uint3x3(uint3(r0.yz, r1.x), uint3(r1.y, s.Load2(at_split.rays + RAY_BYTES * of + 52u)), uint3(s.Load(at_split.rays + RAY_BYTES * of + 60u), s.Load2(at_split.rays + RAY_BYTES * of + 64u))));
            m.object = NO_OBJECT;
            m.number = 0u;
        }
        float3 light = second_met(told, around, globals, table, records, m, from, way, slope_of(sizes, kind), h.t, !night, (h.corner & 0x10000000u) != 0u, near || lobe);
        uint place = ((near ? (kind + 2u) % 3u : kind) * picture.y + h.y) * picture.x + h.x;
        if (lobe)
        {
            lobe_answer(64u + 8u * place, light, tag);
            return;
        }
        if (!near)
        {
            if ((ud[1].w & 0x400u) != 0u)
                light = float3(50000.0f, 0.0f, 0.0f);
        }
        uint3 half_light = f32tof16(clamp(light, 0.0f, 60000.0f));
        s.Store2(64u + 8u * place, uint2(half_light.x | half_light.y << 16u, half_light.z | tag << 16u));
    }
#endif

#if SPLIT & 272
    {
        float own_relief = 0.0f;
        Relief relief = relief_none(globals);
#if SPLIT & 256
        Same records_ = relief.records, constants_ = relief.constants;             // (the same, but to the compiler a slot that a jump chose)
        relief = relief_here(globals, sizes, kind, hit, kinds, n, h.surface, h.dir, h.t, h.g, own_relief);
        relief.records = records_;
        relief.constants = constants_;
#endif
        float open = 1.0f - hit_closed(hit_open(h.g, ray_words, distances, hits, int2(h.x, h.y), p, n, normalize(h.raw), h.surface, h.dir, h.t,
                                                turned ? sun_rr_xxhash32(h.x, h.y, seed) : 0xc0404080u, cones_twice() ? 2u : CONE_ROUNDS, relief, own_relief));
        s.Store(at_split.open + 4u * h.place, asuint(open));
    }
#endif

#if SPLIT & 32
    if (!shade || h.which == 0u)
        return;
    {
        float open = 1.0f;
        if ((a.w & HAS_CONE) != 0u)
            open = asfloat(s.Load(at_split.open + 4u * h.place));
        near_cone_answer(told, sizes, kind, uint2(h.x, h.y), open);
        uint stopped = 0u;
        bool lit = false;                                                           // to the list
        if (known && near_asked && (ud[0].z & 0x8000000u) == 0u)
        {
            Cars c = cars_of(globals, h, n, turned, seed);
            if (c.reach > 0.0f)
            {
                float depth = max((length(h.surface) + h.t) * dot(normalize(h.surface), normalize(float3(h.g.c1.z, h.g.c2.y, h.g.c3))), 0.01f);
                bool spread = turned && (ud[0].z & 0x200000u) == 0u, close = (ud[0].z & 4u) == 0u && car_or_person(hit);
                lit = close;
                for (uint i = 0u; i < c.count; ++i)
                {
                    uint k = c.count - 1u - i;
                    float3 way = shade_way(n, k, c.count, c.shift), from = p;
                    if (spread)
                        from = shade_place(h.g, ray_words, distances, hits, int2(h.x, h.y), p, n, depth, sun_rr_xxhash32(seed, k, 0x9a0eu));
                    if (shade_stopped(sun_ray(from + c.lift, way, 0.02f, 0.02f + c.reach), records))
                        stopped |= 1u << k;
                    if (!turned && i + 1u == SHADE_LOW && stopped == 0u && !close)
                        break;
                }
                lit = lit || stopped != 0u;
            }
        }
        uint to = split_append(2u, lit);
        if (lit)
            s.Store2(at_split.rays + 8u * to, uint2(at, stopped));
        else if (!night || (ud[0].z & 64u) != 0u)
            second_word(hits, h, open, 1.0f, turned, seed);
    }
#endif

#if SPLIT & 64
    {
        // What car_shade does once its rays are back.
        uint stopped = entry.y;
        Cars c = cars_of(globals, h, n, turned, seed);
        bool close = (ud[0].z & 4u) == 0u && car_or_person(hit);
        float loss = 0.0f;
        Hit_light none = hit_none(globals, table), l = none;
        if (close || (ud[0].z & 16u) == 0u)
            l = hit_light(globals, table, sizes, kind, hit, p, n, h.dir, h.t);
        HIT_SLOTS(l, none)
        if (!l.known)
            loss = float(countbits(stopped)) / float(c.count);
        else
        {
            float gone = 0.0f;
            for (uint r = 0u; r < c.count; ++r)
                if ((stopped >> r & 1u) != 0u)
                    gone += lobe_along(l.lobe, shade_way(n, r, c.count, c.shift));
            if (close)
            {
                uint k = (seed >> 5u) % c.count;
                float3 way = shade_way(n, k, c.count, c.shift);
                float there = (stopped >> k & 1u) != 0u ? 0.0f : lobe_along(l.lobe, way), sends;
                if (near_met(globals, records, l, p + c.lift, way, sends))
                    gone += float(c.count) * (there - sends);
            }
            loss = saturate(gone / (float(c.count) * l.all));
        }
        float cars = 1.0f - loss, open = 1.0f;
        if ((a.w & HAS_CONE) != 0u)
            open = asfloat(s.Load(at_split.open + 4u * h.place));
        open *= cars;
        if ((ud[0].z & 0x10000u) == 0u && cars < 1.0f)
            cell_ray_cars(told, sizes, kind, uint2(h.x, h.y), cars);
        if (!night || (ud[0].z & 64u) != 0u)
            second_word(hits, h, open, 1.0f, turned, seed);
        else
        {
            s.Store(at_split.open + 4u * h.place, asuint(open));
            s.Store(at_split.a + 16u * h.place + 12u, a.w | HAS_CARS);
        }
    }
#endif

#if SPLIT & 128
    if (!night || !shade || h.which == 0u || (ud[0].z & 64u) != 0u)
        return;
    {
        float open = 1.0f, lamps = 1.0f, own_relief = 0.0f;
        if ((a.w & (HAS_CONE | HAS_CARS)) != 0u)
            open = asfloat(s.Load(at_split.open + 4u * h.place));
        if (known)
        {
            Relief relief = relief_here(globals, sizes, kind, hit, kinds, n, h.surface, h.dir, h.t, h.g, own_relief);
            lamps = lamps_left(h.g, ray_words, distances, hits, globals, hit, int2(h.x, h.y), p, n, kinds, normalize(h.raw), h.surface, h.dir, h.t, turned,
                               sun_rr_xxhash32(h.x, h.y, seed ^ 0x1a3b0000u), relief, own_relief);
        }
        second_word(hits, h, open, lamps, turned, seed);
    }
#endif
#endif
}
