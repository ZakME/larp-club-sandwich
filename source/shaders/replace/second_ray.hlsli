// second_ray.hlsli: what a smooth thing seen in a sharp reflection mirrors itself. Included by the sun ray pass of the reflections
// (0873f80dd84a3c5c), which runs once for every sharp hit, between the reflections' trace and the programs that light the hits.
//
// The title ends at the first hit: an office's pane or a car's paint in a mirror shows the light probes' few blurred colours where in
// the street it shows the towers across the road. With the switch on (crates/larp-gpu/src/mirror.rs, `mirror 1`) one more ray goes from
// the hit in its own mirror direction, and the light of what it meets is left in a buffer of ours. The hit programs that light smooth
// things take it from there, as far as the hit is smooth, which they know and this pass does not (crates/larp-shader/src/mirror.rs,
// which has the buffer's layout).
//
// The light of the second hit, with the title's own numbers:
// - its base texture, by its record (the far city's things have records like the near ones');
// - times the light around it, from the title's irradiance cache, as the hit programs read it (d43289c11944a7a1, 0x8480-0x9920): of the 8
//   probes around those of its own room that see it; past the cache the title's sky by place (texture array +0x8c0);
// - and the sun: a shadow ray, the title's colour by height (its opaque resolve, 0x4b48-0x4cf0). None at night (`word` bit 9);
// - nothing hit: the title's sky or ground map (CS_RayMiss 0x6e0-0xd58).
// - and the lamps (second_lights.hlsli).
// Not there: dirt, some lit windows, normal maps, haze, far plants' cards.
//
// Table entries are read by `reads` lines in the .interface file. Needs, from the file that includes it: table_entry, Lane and Same with
// their reads, lane_corners, lane_point_uv, view_load4, cbv_load4, sun_ray, leaf_stops, near_blocked, far_blocked, the two scenes,
// leaf_sampler and clamp_sampler.

static const uint MIRROR_SLOT = HEAP_VIEW_SLOT + 3u;                                // larp_shader::emit::mirror_slot
static const uint MIRROR_WORDS_SLOT = HEAP_VIEW_SLOT + 4u;                          // larp_shader::emit::mirror_words_slot
static const float ONE_OVER_PI = 0.318309886f;

// ---- what the host tells (crates/larp-gpu/src/mirror.rs, `words`) ----

// One for all lanes of a run: the hit programs' fade, the room for a picture, the slot of the reflections' own sky or 0, where the camera is, and the
// slots of the near and the far world's instances and of the portals, the frame's number. Only the bits by program (second_taken) are read elsewhere.
struct Told { uint fade, room, air, sky; float3 camera; uint2 lists; uint portals, frame; };
Told second_told(uint word)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint4 head = WaveReadLaneFirst(words.Load4(128u));
    Told told;
    told.fade = head.x;
    told.room = head.y;
    told.air = head.z;                                                              // where the pictures of the lamps' glow begin (air_lamps.hlsli), or 0
    told.sky = head.w;
    uint run = 160u + 32u * ((word >> 16u) & 15u);
    uint4 lists = WaveReadLaneFirst(words.Load4(run));
    told.lists = lists.xy;
    told.frame = lists.z;
    told.portals = lists.w;
    told.camera = asfloat(WaveReadLaneFirst(words.Load3(run + 16u)));               // the view with it is not in this pass' tables
    return told;
}

// Whether the hit programs with this number take answers.
bool second_taken(uint program)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    return (words.Load((program >> 5u) << 2u) >> (program & 31u) & 1u) != 0u;
}

// ---- the triangle a ray met ----

// A geometry record's words that are asked for here: +0 to +12, +16 to +28, +32 to +44, +48 and +52, by their places.
struct Part { uint4 w0, w16, w32; uint2 w48; };
Part second_part(Same records, uint at, uint4 w0)
{
    Part r;
    r.w0 = w0;
    r.w16 = same_words4(records, at + 16u);
    r.w32 = same_words4(records, at + 32u);
    r.w48 = same_words2(records, at + 48u);
    return r;
}

float3 second_tens(uint w) { return float3(w & 1023u, (w >> 10u) & 1023u, (w >> 20u) & 1023u) * asfloat(0x3b002008u) - 1.0f; }

float3 second_octahedral(uint w, bool always_fine)
{
    bool fine = (w >> 31u) != 0u || always_fine;
    float2 a = fine ? float2(w & 1023u, (w >> 10u) & 1023u) * asfloat(0x3b002008u) - 1.0f : float2(w & 255u, (w >> 8u) & 255u) * asfloat(0x3c008081u) - 1.0f;
    float3 n = float3(a, 1.0f - abs(a.x) - abs(a.y));
    float fold = saturate(-n.z);
    n.x += n.x >= 0.0f ? -fold : fold;
    n.y += n.y >= 0.0f ? -fold : fold;
    return normalize(n);
}

// The vertices' normals as the hit programs read them (d43289c11944a7a1, 0x830-0xed8), weighed by where the point lies. Four forms:
//   +48 not 0:              three 10-bit parts, the word at +36 + index * +40 of buffer +16
//   +48 0, +20 not 0:       (posed things: cars, people) element (+28 + index) * +32 of the typed buffer +20, octahedral
//   +48 0, +20 0, +44 > 1:  the word at +36 + index * +40 of buffer +16, octahedral
//   +48 0, +20 0, +44 <= 1: 0 three 10-bit parts, 1 no normal: (0,0,1)
// Octahedral: two 10-bit parts where bit 31 is set, two 8-bit parts where it is not (0xc98); a posed thing whose +44 is not 2 always
// 10-bit (0xda0).
float3 second_normal(Part r, Lane streams, uint3 v, float2 b)
{
    uint own = r.w16.y, form = r.w32.w;
    bool tangents = r.w48.x != 0u;
    float3 a0 = float3(0.0f, 0.0f, 1.0f), a1 = a0, a2 = a0;
    if (tangents || own != 0u || form != 1u)
    {
        uint3 w;
        if (!tangents && own != 0u)
        {
            Buffer<float4> posed = ResourceDescriptorHeap[NonUniformResourceIndex(sun_leaf_slot(own))];
            uint3 e = (r.w16.w + v) * r.w32.x;
            w = asuint(float3(posed[e.x].x, posed[e.y].x, posed[e.z].x));
        }
        else
        {
            uint3 e = v * r.w32.z + r.w32.y;
            w = uint3(lane_word(streams, e.x), lane_word(streams, e.y), lane_word(streams, e.z));
        }
        if (tangents || (own == 0u && form == 0u))
        {
            a0 = second_tens(w.x);
            a1 = second_tens(w.y);
            a2 = second_tens(w.z);
        }
        else
        {
            bool always_fine = own != 0u && form != 2u;
            a0 = second_octahedral(w.x, always_fine);
            a1 = second_octahedral(w.y, always_fine);
            a2 = second_octahedral(w.z, always_fine);
        }
    }
    return a0 * (1.0f - b.x - b.y) + a1 * b.x + a2 * b.y;
}

// The matrix that takes a normal of this instance into the world, as the hit programs have it: from the title's list of instances, not
// from the ray tracing structure. A building whose structure is built along its own box has that box' turn in the structure's matrix,
// but its normals are not turned with it. `at`: the instance's place in the list.
float3x3 second_frame(Same list, uint at)
{
    return asfloat(uint3x3(same_words3(list, at), same_words3(list, at + 16u), same_words3(list, at + 32u)));
}

// A list that is not of this frame does not name the record there (+52) that the ray met: then the structure's matrix, which is asked for
// only then. `q`: the ray's query, `l`: the list's entry.
#define SECOND_MET(q, l, is_far) \
    { uint at_i = 64u * q.CommittedInstanceIndex(), record_i = q.CommittedInstanceContributionToHitGroupIndex(); \
      m.at = 116u * ((record_i & 0x3FFFu) + q.CommittedGeometryIndex()); \
      m.primitive = q.CommittedPrimitiveIndex(); m.bary = q.CommittedTriangleBarycentrics(); m.t = q.CommittedRayT(); m.far = is_far; m.front = q.CommittedTriangleFrontFace(); \
      Same list_i = same_of(l); uint2 names_i = l == 0u ? 0xffffffffu : same_words2(list_i, at_i + 48u); m.object = NO_OBJECT; m.number = 0u; \
      if ((names_i.y & 0xffffffu) != record_i) m.frame = transpose((float3x3)q.CommittedWorldToObject3x4()); \
      else { m.frame = second_frame(list_i, at_i); m.object = (names_i.x >> 10u) & 0x3fffu; m.number = names_i.x & 0x3ffu; } }

// The normal of a point of a triangle in the world, of the side the ray met (`front`, bit 30 of the title's hit word). `n`: as second_normal
// has it; `frame`: its instance's. Not turned towards the ray: on a round edge, a kerb's for one, a normal may well look a little away from
// it, and turned about it would look into the ground.
float3 second_facing(float3 n, float3x3 frame, bool front, float3 dir)
{
    n = mul(frame, n);
    float l = dot(n, n);
    n = l > 1e-12f ? n / sqrt(l) : -dir;
    return front ? n : -n;
}

// ---- which room a point is in ----

// The title's world is in rooms. Every object names its own (+52 of the title's list of objects), every probe of the irradiance cache
// too, and a thing takes the light of its own room's probes alone (d43289c11944a7a1, 0x2f64-0x315c and 0x9108-0x9188): a car in a shop
// would else have the street's light through the wall behind it. Room 0 is outdoors. Four numbers are no room's:
static const uint ROOM_ITS_OWN = 0x1ffdu, ROOM_ALL = 0x1ffeu, ROOM_BY_FADE = 0x1fffu, NO_OBJECT = 0xffffffffu;
struct Room { uint id; float fade; };                                               // fade: how far a thing is indoors, for ROOM_BY_FADE

// `p`, `n`: the point, from the camera, and its normal; `t`: how far the ray went to it; `own`: bit 28 of the title's hit word, which the
// trace takes over from the first mirror.
Room second_room(Told told, Same objects, uint object, float3 p, float3 n, float t, bool own)
{
    Room r;
    r.id = ROOM_ALL;
    r.fade = 0.0f;
    if (object == NO_OBJECT)
        return r;
    r.fade = asfloat(same_word(objects, 68u * object));
    uint word = same_word(objects, 68u * object + 52u), portal = (word >> 13u) & 0x7ffu;
    r.id = own ? ROOM_ITS_OWN : word & 0x1fffu;
    if (!own && word >= 0x80000000u && portal != 0x7ffu)                            // it stands in a portal: the room of the side the point is on
    {
        if (told.portals == 0u)
        {
            r.id = ROOM_ALL;
            return r;
        }
        Same portals = same_of(told.portals);
        uint4 stands = same_words4(portals, 20u * portal);
        uint turned = same_word(portals, 20u * portal + 16u);
        float2 a = float2(turned & 0xffffu, turned >> 16u) * asfloat(0x38000080u) - 1.0f;
        float3 out_of = float3(a, 1.0f - abs(a.x) - abs(a.y));
        float fold = saturate(-out_of.z);
        out_of.x += out_of.x >= 0.0f ? -fold : fold;
        out_of.y += out_of.y >= 0.0f ? -fold : fold;
        if (dot(asfloat(stands.xyz) - (p - n * (0.05f * saturate(0.03125f * t))), out_of) < 0.0f)
            r.id = stands.w & 0x1fffu;
    }
    if (r.id == 0u)
        r.fade = 0.0f;
    return r;
}

// How much a probe counts for a thing in `room`, by the cell's word that names the probe.
float second_shared(Room room, uint cell)
{
    uint its = cell >= 0x80000000u ? ROOM_ITS_OWN : (cell >> 17u) & 0xfffu;
    if (room.id == ROOM_BY_FADE)
        return its != 0u && its != ROOM_ITS_OWN ? room.fade : 1.0f - room.fade;
    return room.id == ROOM_ALL || its == room.id ? 1.0f : 0.0f;
}

// ---- the probes of the frame before ----

// The title numbers its probes anew every frame, and this pass runs between its CS_IrradianceCache_UpdateVirtualTable, which gives the
// cells the new numbers, and the passes that bring each probe's light and distances to its new number (ShadeCopy, GatherCopy,
// IntegrateIrradianceSH, SpatialFilter): read here, the frame's own cells and probes do not belong together, and every cell shows another
// probe's light each frame. All three stand twice, one for each of two frames. Those of the frame before are whole, and no pass writes
// them now. So every run leaves behind which its frame's are and where their boxes stand, and takes those of the frame before.
//
// A run's place, behind the three pictures: 0 its tag, 4 the frame's number, 8 the slots of the cells, the probes and the distances, 32
// the camera, 48 the bytes 0x58c to 0x7dc of the cache's shape.
static const uint KEPT_BYTES = 640u, KEPT_SHAPE = 48u - 0x58cu;
struct Kept { bool there; uint cells, probes, tiles, shape; float3 moved; };        // shape: what to add to an offset of the shape's

uint second_place(Told told, uint tag) { return 64u + 24u * told.room + KEPT_BYTES * (tag & 15u); }

void second_keep(Told told, uint globals, uint tag)
{
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint to = second_place(told, tag);
    Same shape = same_of(table_entry(globals, 0x320u));
    answers.Store4(to, uint4(tag, told.frame, table_entry(globals, 0x360u), table_entry(globals, 0x160u)));
    answers.Store(to + 16u, table_entry(globals, 0xbe0u));
    answers.Store3(to + 32u, asuint(told.camera));
    for (uint i = 0u; i < 37u; ++i)
        answers.Store4(to + 48u + 16u * i, same_words4(shape, 0x58cu + 16u * i));
}

// One for all lanes of a run. The frame before had up to three runs, and this frame up to two before this one; its cells are not ours.
Kept second_kept(Told told, uint globals, uint tag)
{
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint own = table_entry(globals, 0x360u);
    Kept k;
    k.there = false;
    k.cells = k.probes = k.tiles = NULL_SLOT;
    k.shape = 0u;
    k.moved = 0.0f;
    // (All three are looked at and the first that fits is chosen without a jump: these are heap slots, and see car_or_person, car_shade.hlsli.)
    [unroll] for (uint back = 1u; back < 4u; ++back)
    {
        uint before = select(tag > back, tag - back, tag + 0x7fffu - back), from = second_place(told, before);
        uint4 head = WaveReadLaneFirst(answers.Load4(from));
        uint4 more = WaveReadLaneFirst(uint4(answers.Load(from + 16u), answers.Load3(from + 32u)));
        bool fits = and(and(!k.there, head.x == before), and(told.frame - head.y <= 2u, head.z != own));
        k.there = or(k.there, fits);
        k.cells = select(fits, head.z, k.cells);
        k.probes = select(fits, head.w, k.probes);
        k.tiles = select(fits, more.x, k.tiles);
        k.shape = select(fits, from + KEPT_SHAPE, k.shape);
        k.moved = select(fits, told.camera - asfloat(more.yzw), k.moved);
    }
    return k;
}

uint kept_word(Kept k, uint off) { RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT]; return answers.Load(k.shape + off); }
uint2 kept_words2(Kept k, uint off) { RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT]; return answers.Load2(k.shape + off); }
uint4 kept_words4(Kept k, uint off) { RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT]; return answers.Load4(k.shape + off); }

// ---- the light around a point ----

// The title's numbers of its irradiance cache.
struct Around { Kept kept; Same cells, probes, shape; uint view; float exposure; uint sky; };

// The light of a probe's 27 numbers, nine a colour, in seven rows of four as they lie in memory (the last row's fourth is not used).
float3 second_sh(float4 r0, float4 r1, float4 r2, float4 r3, float4 r4, float4 r5, float3 r6, float3 n)
{
    float x = 1.023327f * n.x, y = 1.023327f * n.y, z = 1.023327f * n.z;
    float xz = 0.858086f * n.x * n.z, yz = 0.858086f * n.y * n.z, xy = 0.858086f * n.x * n.y;
    float d = 0.429043f * (n.x * n.x - n.y * n.y), zz = 0.743125f * n.z * n.z - 0.247708f;
    return max(0.0f, 0.886227f * r0.xyz + float3(r0.w, r1.w, r2.w) * x + r1.xyz * y + r2.xyz * z
        + r3.xyz * xz + float3(r3.w, r4.w, r5.w) * d + r4.xyz * yz + r5.xyz * xy + r6 * zz);
}

float4 second_halves(uint2 pair) { return f16tof32(uint4(pair.x, pair.x >> 16u, pair.y, pair.y >> 16u)); }

// Of the four distances around a point of a probe's picture, the part at least `d`: whether the probe sees the point.
float second_seen(Texture2D<float4> tiles, float2 texel_size, uint probe, float3 dir, float d)
{
    float r = sqrt(max(0.0f, 1.0f - abs(dir.z)));
    float turn = atan2(abs(dir.y), abs(dir.x) + 1e-19f) * 0.636619772f;
    float2 o = float2(r - r * turn, r * turn);
    if (dir.z < 0.0f)
        o = 1.0f - o.yx;
    o = asfloat(asuint(o) ^ (asuint(dir.xy) & 0x80000000u));
    float2 texel = float2((10u * uint2(probe & 127u, probe >> 7u)) | 1u) + 4.0f + 4.0f * o;
    float4 far = tiles.GatherRed(clamp_sampler, texel * texel_size);
    float4 s = select(abs(far) >= d, 1.0f, 0.0f);
    float2 part = frac(texel - 0.5f);
    return lerp(lerp(s.w, s.z, part.x), lerp(s.x, s.y, part.x), part.y);
}

// The light that falls on a point `p` whose normal is `n`, seen from `to_eye`: over pi, and exposed, as the hit programs have it. `p` is
// from the camera, as the cache and the sky by place are (the cache's boxes at +0x594 stand within a cell of 0 wherever the camera is).
//
// `beside`: how far a thing's own close ray went to `p`, or -1 for a mirror's. What the street's light around is gathered from (its probes'
// 64 rays) has little light around where the ray met something right beside the wall it starts from: the programs that light those hits, not the
// ones that light a mirror's, take it down to nothing under half a metre and have all of it past three quarters; in a room, or by a probe that sees the
// place all but wholly, over the first 0.15 m (230256e20bfd61ab, 0xb9e0-0xba9c; 9a6eb0b35e956927, 0xcfb8-0xd074). Sun and lamps stay.
float second_beside(Room room, float seen, float beside)
{
    if (beside < 0.0f)
        return 1.0f;
    float w = room.id == ROOM_ALL || room.id == ROOM_BY_FADE || (room.id == 0u && seen < 0.9f) ? 1.0f : 0.0f;
    return saturate((beside - 0.5f * w) / (0.15f + 0.1f * w));
}

//
// `lobe`: the brightness of the same probes by direction (their nine numbers, exposed), for lobe_along: how much of this light comes along a
// ray that something stops (car_shade.hlsli).
struct Lobe { float4 low, high; float last; };                                      // 1, x, y, z | xz, xx - yy, yz, xy | zz

static const float3 LUMINANCE = float3(0.2126f, 0.7152f, 0.0722f);

float lobe_along(Lobe l, float3 w)
{
    return max(0.0f, 0.282095f * l.low.x + 0.488603f * dot(l.low.yzw, w) + 1.092548f * (l.high.x * w.x * w.z + l.high.z * w.y * w.z + l.high.w * w.x * w.y)
                   + 0.546274f * l.high.y * (w.x * w.x - w.y * w.y) + 0.315392f * l.last * (3.0f * w.z * w.z - 1.0f));
}

// `keep` of what `l` has, and `share` of a probe's rows (second_sh has their order).
void lobe_add(inout Lobe l, float keep, float4 r0, float4 r1, float4 r2, float4 r3, float4 r4, float4 r5, float4 r6, float share)
{
    l.low = l.low * keep + share * float4(dot(r0.xyz, LUMINANCE), dot(float3(r0.w, r1.w, r2.w), LUMINANCE), dot(r1.xyz, LUMINANCE), dot(r2.xyz, LUMINANCE));
    l.high = l.high * keep + share * float4(dot(r3.xyz, LUMINANCE), dot(float3(r3.w, r4.w, r5.w), LUMINANCE), dot(r4.xyz, LUMINANCE), dot(r5.xyz, LUMINANCE));
    l.last = l.last * keep + share * dot(r6.xyz, LUMINANCE);
}

float3 second_around(Around a, Room room, float3 p, float3 n, float3 to_eye, float distance, float beside, out Lobe lobe)
{
    lobe.low = lobe.high = 0.0f;
    lobe.last = 0.0f;
    float3 push = n + to_eye;
    float l = dot(push, push);
    float3 at = p + a.kept.moved + (l > 1e-6f ? push / sqrt(l) : n) * min(lerp(0.05f, 0.25f, saturate(4.0f * distance)), distance);
    uint2 counts = kept_words2(a.kept, 0x58cu);
    uint across = counts.x, up = counts.y, last = kept_word(a.kept, 0x730u) - 1u;           // (+0x730: how many boxes)
    if (across == 0u || up == 0u || across > 256u || up > 256u || last > 5u)
        return 0.0f;
    float3 q = 0.0f;
    uint c = 0u;
    for (;; ++c)
    {
        float4 plane = asfloat(kept_words4(a.kept, 0x634u + 16u * c));
        q = float3(at.xy * plane.w + plane.xy, at.z * asfloat(kept_word(a.kept, 0x690u + 16u * c)) + plane.z);
        if (all(abs(q) < 1.0f) || c >= last)
            break;
    }
    float edge = c >= last ? max(abs(q.x), max(abs(q.y), abs(q.z))) : 0.0f;

    float4 total = 0.0f;
    float best = 0.0f;
    if (edge < 1.0f)
    {
        uint3 count = uint3(across, across, up);
        float3 place = max(0.0f, (q * 0.5f + 0.5f) * float3(count) - 0.5f);
        uint3 low = uint3(place);
        float3 part = place - float3(low);
        float4 middle = asfloat(kept_words4(a.kept, 0x594u + 16u * c));
        float3 reach = float3(middle.ww, asfloat(kept_word(a.kept, 0x5f0u + 16u * c)));
        Texture2D<float4> tiles = ResourceDescriptorHeap[min(a.kept.tiles, NULL_SLOT)];
        float2 texel_size = asfloat(kept_words2(a.kept, 0x6d4u));
        // The title takes one of the 8, by chance and as often as the point is near it, if it counts (0.01 or more), else the first that
        // does. Here all that count, as much as the point is near them: what the title's comes to in time. One that hardly sees the point
        // is no light to it: to share out by how much each is seen alone would leave the light to it where no other is seen at all, and
        // that turns with every step of the camera. The far corners are asked only when none of the near ones counts.
        for (uint k = 0u; k < 16u; ++k)
        {
            if (k == 8u && total.w > 0.0f)
                break;
            uint3 corner = uint3(k & 1u, (k >> 1u) & 1u, (k >> 2u) & 1u);
            float3 near = select(corner != 0u, part, 1.0f - part);
            float w = near.x * near.y * near.z;
            if ((w < 0.004f) != (k >= 8u))
                continue;
            uint3 cell = min(low + corner, count - 1u);
            uint word = same_word(a.cells, 4u * (((c * across + cell.x) * across + cell.y) * up + cell.z));
            if (word == 0xffffffffu || (word & 0x20000000u) != 0u)
                continue;                                                           // no probe there
            float of_room = second_shared(room, word);
            if (!(of_room > 0.0f))
                continue;
            uint probe = word & 0x1ffffu;
            float3 stands = middle.xyz + reach * ((float3(cell) + 0.5f) / float3(count) * 2.0f - 1.0f);
            float3 there = at - stands;
            float d = max(length(there), 1e-4f);
            float seen = of_room * max(0.001f, second_seen(tiles, texel_size, probe, there / d, d)) * max(0.0f, 0.5f - 0.5f * dot(there / d, n));
            seen = seen < 0.2f ? seen * seen * seen * 25.0f : seen;
            float counts_for = saturate(100.0f * seen - 0.5f);                      // 0.01 and more, without a jump there
            if (!(counts_for > 0.0f))
                continue;
            uint4 h0 = same_words4(a.probes, probe * 56u), h1 = same_words4(a.probes, probe * 56u + 16u), h2 = same_words4(a.probes, probe * 56u + 32u);
            uint2 h3 = same_words2(a.probes, probe * 56u + 48u);
            best = max(best, counts_for);
            float4 r0 = second_halves(h0.xy), r1 = second_halves(h0.zw), r2 = second_halves(h1.xy), r3 = second_halves(h1.zw), r4 = second_halves(h2.xy),
                   r5 = second_halves(h2.zw), r6 = second_halves(h3);
            float share = max(w, 0.0005f) * counts_for;
            total += float4(second_sh(r0, r1, r2, r3, r4, r5, r6.xyz, n) * second_beside(room, seen, beside), 1.0f) * share;
            lobe_add(lobe, 1.0f, r0, r1, r2, r3, r4, r5, r6, share);
        }
    }
    float3 light = total.w > 0.0f ? total.xyz * (best / total.w) : 0.0f;
    float whole = total.w > 0.0f ? best / total.w * a.exposure : 0.0f;
    lobe.low *= whole;
    lobe.high *= whole;
    lobe.last *= whole;

    // Past the last of the cache, outdoors, the sky as the title has it by place, faded in over its last twentieth (0x9974-0x9bb8).
    float sky = room.id == 0u || room.id == ROOM_ALL ? saturate((edge - 0.95f) * 20.0f) : 0.0f;
    if (sky > 0.0f)
    {
        float3 fit = asfloat(same_words3(a.shape, 0x7ccu));
        Texture2DArray<float4> slices = ResourceDescriptorHeap[min(a.sky, NULL_SLOT)];
        float2 uv = p.xy * fit.z + fit.xy;
#define SECOND_SLICE(i) slices.SampleLevel(clamp_sampler, float3(uv, i), 0.0f)
        float4 r0 = SECOND_SLICE(0.0f), r1 = SECOND_SLICE(1.0f), r2 = SECOND_SLICE(2.0f), r3 = SECOND_SLICE(3.0f), r4 = SECOND_SLICE(4.0f),
               r5 = SECOND_SLICE(5.0f), r6 = SECOND_SLICE(6.0f);
        light = lerp(light, second_sh(r0, r1, r2, r3, r4, r5, r6.xyz, n) * second_beside(room, 0.0f, beside), sky);
        lobe_add(lobe, 1.0f - sky, r0, r1, r2, r3, r4, r5, r6, sky * a.exposure);
    }
    return light * (a.exposure * ONE_OVER_PI);
}

// ---- where the ray leaves the world ----

// `p` from the camera, whose place in the world is `camera`.
float3 second_nothing(Around a, uint globals, float3 p, float3 camera, float3 dir)
{
    float3 from = p + camera;
    if (dir.z < 0.0f)
    {
        Same fits = same_of(table_entry(globals, 0x380u));
        float2 at = from.xy + dir.xy * (max(0.0f, from.z) / max(-dir.z, 1e-5f));
        Texture2D<float4> ground = ResourceDescriptorHeap[min(table_entry(globals, 0x6c0u), NULL_SLOT)];
        float2 uv = at * asfloat(same_words2(fits, 0x6e0u)) + asfloat(same_words2(fits, 0x6ecu));
        return ground.SampleLevel(clamp_sampler, uv, 0.0f).xyz * a.exposure;
    }
    TextureCube<float4> sky = ResourceDescriptorHeap[min(table_entry(globals, 0xfc0u), NULL_SLOT)];
    float2 by = asfloat(same_words2(a.shape, 0x71cu));                              // 0xcf0-0xd4c: by how far off the ray begins
    float away = lerp(by.x, 1.0f, saturate(length(p) / max(by.y, 1e-3f)));
    return sky.SampleLevel(clamp_sampler, dir, 0.0f).xyz * (a.exposure * away * asfloat(same_word(a.shape, 0x728u)));
}

// The same for a mirror's ray: that is a reflection of the sky too, and shows ours (larp-gpu, own_sky.rs), if there is one. All that only lights a
// thing, the shine of rough ones too (rough_lobe.hlsli), has the title's, as in the street: ours has the glare round the sun in single texels.
float3 mirror_nothing(Told told, Around a, uint globals, float3 p, float3 dir)
{
    float3 light = second_nothing(a, globals, p, told.camera, dir);
    if (told.sky == 0u || dir.z < 0.0f)
        return light;
    TextureCube<float4> sky = ResourceDescriptorHeap[told.sky];
    float2 by = asfloat(same_words2(a.shape, 0x71cu));
    float away = lerp(by.x, 1.0f, saturate(length(p) / max(by.y, 1e-3f)));
    return sky.SampleLevel(clamp_sampler, dir, 0.0f).xyz * (a.exposure * away * asfloat(same_word(a.shape, 0x728u)));
}

// ---- the level of a picture ----

// As the street's: by how much of the picture a pixel of the finished image covers, `wide` (metres, by the whole way eye - glass - first hit -
// second hit) times `dense` (picture widths a metre, from the triangle's own corners). Seen at a slant a pixel covers more along the look; the
// street's sampler takes up to 16 samples there. This one takes one, at the level of the same area: half the slant's own levels.
// (The title's guess, leaf_level, takes 256 texels a metre for every picture. The holes of leaves keep it.)
static float second_pixel, second_mirror;                                           // a pixel's width at one metre; the way from the eye to the first mirror
float picture_level(uint image, float covers)
{
    uint w, h;
    sun_leaf_tex(NonUniformResourceIndex(image)).GetDimensions(w, h);
    return covers > 0.0f ? max(0.0f, log2(covers * sqrt(float(w) * float(h)))) : 0.0f;
}

// A corner's place in the object: three floats, or packed in eight bytes (24 + 24 + 16 bits) with a scale; only differences count, so without its offset.
float3 lane_corner(Lane s, uint stream, uint v, float3 scale)
{
    uint at = v * ((stream >> 3u) & 60u) + ((stream >> 7u) & 0x1fffffcu);
    uint2 a = lane_words2(s, at);
    if ((stream & 15u) == 3u)
        return asfloat(uint3(a, lane_word(s, at + 8u)));
    float3 p = float3(a.x >> 8u, ((a.y & 0xffffu) << 8u) | (a.x & 255u), a.y >> 16u) * scale;
    uint order = lane_word(s, 108u);                                                // the 16 bits go to the thinnest axis: 2 is x, y, z, 1 z, x, y, 0 z, y, x
    return order == 0u ? p.zyx : order == 1u ? p.yzx : p;
}

// Picture widths a metre of the two UV sets (streams at 12 and 16) on the triangle `v`, whose instance's rows are `frame`; the pixel's slant in `wide`.
float2 second_dense(Lane s, uint3 v, float3x3 frame, float3 dir, inout float wide)
{
    uint stream = lane_word(s, 0u);
    float3 scale = asfloat(uint3(lane_words2(s, 112u), lane_word(s, 120u)));
    float3 o = lane_corner(s, stream, v.x, scale);
    float3 across = cross(mul(frame, lane_corner(s, stream, v.y, scale) - o), mul(frame, lane_corner(s, stream, v.z, scale) - o));
    float area = max(length(across), 1e-12f);
    wide *= rsqrt(max(abs(dot(across, dir)) / area, 1.0f / 256.0f));
    float2 d;
    [unroll] for (uint k = 0u; k < 2u; ++k)
    {
        uint word = lane_word(s, 12u + 4u * k), stride = (word >> 3u) & 60u, first = (word >> 7u) & 0x1fffffcu;
        bool floats = (word & 15u) == 2u;
        float fit = floats ? 0.0f : asfloat(lane_word(s, 124u));
        float2 a = lane_uv(s, v.x * stride + first, floats, fit), b = lane_uv(s, v.y * stride + first, floats, fit) - a,
               c = lane_uv(s, v.z * stride + first, floats, fit) - a;
        d[k] = stride != 0u ? sqrt(abs(b.x * c.y - b.y * c.x) / area) : 0.0f;
    }
    return d;
}

#include "second_lights.hlsli"
#include "second_tint.hlsli"
#include "second_layers.hlsli"
#include "second_paint.hlsli"
#include "own_light.hlsli"
#include "cloud_sun.hlsli"

// ---- the second ray ----

// Far plants' cards with a picture (+4 bit 0x10) are passed over: whole they are blocks, and their picture needs the trace's own test.
#define SECOND_LOOP(q) \
    { uint clear = 0u; while (q.Proceed()) { \
        uint c_at = 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex()); \
        uint4 c_head = same_words4(records, c_at); \
        uint is = (c_head.y & 16u) != 0u ? 0u : leaf_stops(records, c_at, c_head, q.CandidatePrimitiveIndex(), q.CandidateTriangleBarycentrics(), q.CandidateTriangleFrontFace(), cone); \
        clear += is >> 1u; if (is == 1u || clear > 8u) q.CommitNonOpaqueTriangleHit(); } }

struct Met { uint at, primitive, object, number; float2 bary; float t; float3x3 frame; bool far, front; };

Around second_places(Kept kept, uint globals, uint table)
{
    Around a;
    a.kept = kept;
    a.cells = same_of(kept.cells);
    a.probes = same_of(kept.probes);
    a.shape = same_of(table_entry(globals, 0x320u));
    a.view = table_entry(table, 0x0u);
    a.exposure = asfloat(same_word(same_of(table_entry(globals, 0x2c0u)), 8u));
    a.sky = table_entry(globals, 0x8c0u);
    return a;
}

// The part of the light around, `around` with its `lobe`, that cars and people keep from a point (car_shade.hlsli).
float cars_beside(Around a, Same records, Lobe lobe, float3 around, float3 p, float3 n);

// The light that what a ray met (`m`, from `p` along `dir`) sends back along it. `slope`: how wide a pixel is, by distance; `before`: the way so far;
// `close`: the ray is a short one of the hit's own (car_shade.hlsli), not a mirror's.
float3 second_met(Told told, Around a, uint globals, uint table, Same records, Met m, float3 p, float3 dir, float slope, float before, bool sun_out, bool own, bool close);

// What a ray from `p` (from the camera) along `dir` meets: whether anything; `cone`: how wide a pixel is at `p`.
bool second_find(Told told, Same records, float3 p, float3 dir, float slope, float cone, out Met m)
{
    m = (Met)0;
    RayQuery<RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    // (the street's mirror ray passes back faces in all its walks: emit/sites/table/6d7fe7745ab9c6d8.rs)
    q.TraceRayInline(near_scene, (ud[0].z & 512u) == 0u ? RAY_FLAG_CULL_BACK_FACING_TRIANGLES : RAY_FLAG_NONE, 0xC0u, sun_ray(p, dir, 0.0f, 1500.0f));
    SECOND_LOOP(q)
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
        SECOND_MET(q, told.lists.x, false)
    else
    {
        RayQuery<RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> f;
        f.TraceRayInline(far_scene, RAY_FLAG_NONE, 0x40u, sun_ray(p, dir, 1.0f, 20000.0f));
        f.Proceed();
        if (f.CommittedStatus() != COMMITTED_TRIANGLE_HIT)
            return false;
        SECOND_MET(f, told.lists.y, true)
    }
    return true;
}

float3 second_met(Told told, Around a, uint globals, uint table, Same records, Met m, float3 p, float3 dir, float slope, float before, bool sun_out, bool own, bool close)
{
    Part r = second_part(records, m.at, same_words4(records, m.at));
    uint3 v = lane_corners(lane_of(r.w0.w), m.primitive);                           // in the order of the ray tracing structure
    if ((r.w0.y & 64u) != 0u)
        v = v.zyx;
    Lane streams = lane_of(r.w16.x);
    float3 n = second_facing(second_normal(r, streams, v, m.bary), m.frame, m.front, dir);
    float4 fit = asfloat(same_words4(records, m.at + 68u));
    float2 uv = lane_point_uv(streams, v, m.bary, fit);
    uint image = sun_leaf_slot(r.w48.y);
    float wide = slope * (before + m.t), pixel = second_pixel * (second_mirror + before + m.t);
    float2 dense = second_dense(streams, v, m.frame, dir, pixel);
    float covers = pixel * dense.x * sqrt(abs(fit.x * fit.y));
    float3 base = saturate(sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv - floor(uv), picture_level(image, covers)).xyz);
    Told_places places = told_places(ud[1].w >> 16u);
    bool painted = (ud[0].z & 0x800u) == 0u && second_paint(ud[1].w >> 16u, places, globals, records, m.at, r.w0.x, m.object, streams, v, (r.w0.y & 64u) != 0u, m.bary, pixel * dense, base);  // (a test bit)
    if (!painted && (ud[0].z & 0x40000u) == 0u && !second_layers(places, globals, records, m.at, r.w0.x, m.object, streams, v, m.bary, pixel * dense, base))  // (a test bit)
        base = second_tint(places, globals, records, m.at, r.w0.x, m.object, m.number, streams, v, m.bary, uv, covers, base);
    float3 hit = p + dir * m.t;
    Room room = second_room(told, same_of(table_entry(globals, 0x20u)), m.object, hit, n, m.t, own);
    Lobe lobe;
    float3 light = second_around(a, room, hit, n, -dir, m.t, close ? m.t : -1.0f, lobe);
    // What a mirror shows has the dark patch under and beside cars, the first one's (car_shade.hlsli) and so the second one's.
    if (!close && !m.far && (ud[0].z & 8u) == 0u)                                   // (a test bit)
        light *= 1.0f - cars_beside(a, records, lobe, light, hit, n);
    if (close && ((r.w0.x & 7u) == 2u || (r.w0.x & 3u) == 1u || (r.w0.x & 64u) != 0u))  // (leaves, cut out things: 0xb928-0xb9c0, constants +0x734, +0x738)
        light *= lerp(0.1f, 1.0f, saturate(2.0f * m.t));
    if ((ud[0].z & 0x800000u) == 0u)                                                // (a test bit)
    {
        lamp_wide = close ? lamp_probe_wide(hit, m.t) : 0.0f;   // (a ray for the light around)
        light += second_lamps(a, globals, room, m.object, r.w0.x & 3u, hit, n);
        lamp_wide = 0.0f;
    }
    if (sun_out)
    {
        float4 sun = asfloat(view_load4(a.view, 0x120u));                           // where its light goes
        float faces = saturate(-dot(sun.xyz, n));
        if (faces > 0.0f)
        {
            uint csm = table_entry(table, 0x120u);                                 // (its axis, as in main: view +0x110 is a quarter of a degree off)
            float3 to_sun = -float3(asfloat(cbv_load4(csm, 0x0u).z), asfloat(cbv_load4(csm, 0x10u).z), asfloat(cbv_load4(csm, 0x20u).z));
            RayDesc s = sun_ray(hit + n * (0.01f + 0.0005f * (before + m.t)), to_sun, 0.0f, 300.0f);
            if (!(!m.far && near_blocked(s, records, wide)) && !far_blocked(sun_ray(s.Origin, to_sun, 1.0f, 5000.0f)))
            {
                Texture1D<float4> air = ResourceDescriptorHeap[min(table_entry(globals, 0xec0u), NULL_SLOT)];
                float3 through = air.SampleLevel(clamp_sampler, sqrt(sqrt(max(0.000125f * (hit.z + told.camera.z), 0.0f))), 0.0f).xyz;
                float3 colour = asfloat(view_load4(a.view, 0x13cu).xyz)
                              * (asfloat(same_word(same_of(table_entry(globals, 0x400u)), 0xb4u)) * asfloat(same_word(a.shape, 0x710u)));
                light += cloud_sun(a, globals, csm, hit, colour * through, close) * (faces * ONE_OVER_PI);
            }
        }
    }
    light *= base;
    if ((ud[0].z & 0x400000u) == 0u)                                                // (a test bit)
        light += own_light(a, places, globals, records, m.at, r.w0.x, m.object, streams, v, m.bary, base, -dot(n, dir));
    return light;
}

// The head of the answers of this kind of reflection, by one lane of a wave (all say the same): width and height of a picture, the run's
// tag, the hit programs' fade. One by kind: the kinds are recorded apart, and each has its own run.
uint2 second_head(Told told, uint sizes, uint kind, uint tag, bool write)
{
    float2 most = 1.0f;
    for (uint k = 0u; k < 6u; ++k)
        most = max(most, asfloat(cbv_load4(sizes, k * 16u).xy));
    uint2 size = uint2(ceil(min(most, 16384.0f)));
    if (size.x * size.y > told.room)
        size = 0u;
    if (write)
    {
        RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
        answers.Store4(16u * kind, uint4(size, size.x != 0u ? tag : 0u, told.fade));
        answers.Store(48u, told.air);                                               // (the fourth head: its tag stays 0)
    }
    return size;
}

// (cell_ray.hlsli)
bool cell_find(Told told, uint globals, Same records, float3 surface, float3 dir, float t, float3 n, uint kinds, uint hash, out float3 from, out float3 way, out Met m);

// surface: the first mirror, from the camera; dir: the reflected ray; t: its length; `hit`: the trace's three words of what it met;
// `place`: the pixel among the answers. `word`: the pass' dword (bit 9 no sun, bit 10 red, from bit 16 the tag).
//
// The words, as the hit programs take them (d43289c11944a7a1, 0x930-0xb00): 0: t, a half float, and from bit 16 the third corner's part
// in 11 bits; 1: the geometry in 10 bits and from bit 17 the instance; 2: the second corner's part in 11 bits, then the triangle in 17,
// bit 28 the first mirror's own light (second_room), bit 29 the far world, bit 31 a hit. The corners are in the stream's order there.
//
// `cell`: whether to ask besides what stands within a cell of the light cache of the point (cell_ray.hlsli). Both rays go through one loop with
// one second_met: the program is that large that a second copy of it is not to be had (as one program with the rest it hung the card).
void second_ray(Told told, Kept kept, uint globals, uint table, uint sizes, uint kind, uint2 picture, uint2 at_pixel, float3 surface, float3 dir, float t, float slope,
                uint3 hit, uint word, bool cell, float3 of_hit, uint kinds, uint hash)
{
    uint place = (kind * picture.y + at_pixel.y) * picture.x + at_pixel.x;
    uint list = (hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x, instance = 64u * (hit.y >> 17u);
    if (hit.z < 0x80000000u || list == 0u || !kept.there)                           // (none before: no answer in this frame)
        return;
    // (near or far is a lane's own)
    Same records = same_of(table_entry(globals, 0x240u)), its = same_of(list);
    ByteAddressBuffer instances = sun_leaf_raw(NonUniformResourceIndex(its.slot));
    instance += its.first;
    uint at = 116u * (((instances.Load(instance + 52u) & 0xffffffu) + (hit.y & 0x3ffu)) & 0x3fffu);
    uint4 w0 = same_words4(records, at);
    bool mirrors = second_taken(w0.x >> 22u);                                       // (or a material that mirrors nothing)
    if (!mirrors && !cell)
        return;
    Part r = second_part(records, at, w0);
    float2 bary = float2(hit.z & 0x7ffu, (hit.x >> 16u) & 0x7ffu) / 2047.0f;
    uint3 corners = lane_corners(lane_of(w0.w), (hit.z >> 11u) & 0x1ffffu);
    float3x3 frame = asfloat(uint3x3(instances.Load3(instance), instances.Load3(instance + 16u), instances.Load3(instance + 32u)));
    float3 n = second_facing(second_normal(r, lane_of(r.w16.x), corners, bary), frame, (hit.z & 0x40000000u) != 0u, dir);
    float3 p = surface + dir * (t - 0.02f - 0.002f * t) + n * (0.01f + 0.001f * t);    // (t is a half float: not to begin behind the pane)
    // The street's mirror ray begins 0.0005 of the eye's way before the surface and no way off it (6d7fe7745ab9c6d8, 0x510-0x530): from a car it
    // meets the car itself within centimetres. Ours began 4 cm off at 10 m and passed that. The eye's way here is the folded one, by the pane, so
    // it is along `dir` that the point is taken back. One step of a half float is at most 1 / 1024 of t: half of that is all it can lie behind.
    if ((ud[0].z & 512u) == 0u)                                                     // (a test bit)
        p = surface + dir * (t * (1.0f - 1.0f / 2048.0f) - 0.0005f * (length(surface) + t)) + n * 0.0005f;
    Around a = second_places(kept, globals, table);
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    [loop] for (uint k = mirrors ? 0u : 1u; k < (cell ? 2u : 1u); ++k)
    {
        float3 way = reflect(dir, n);
        Met m;
        bool met;
        if (k == 0u)
            met = second_find(told, records, p, way, slope, slope * t, m);
        else
        {
            met = cell_find(told, globals, records, surface, dir, t, of_hit, kinds, hash, p, way, m);
            place = ((kind + 2u) % 3u * picture.y + at_pixel.y) * picture.x + at_pixel.x;
            if (!met)                                                               // free: the cache as it is, and the second half is told
            {
                if (any(way != 0.0f))
                    answers.Store2(64u + 8u * place, uint2(0xf4ee0000u | (word >> 16u), 0u));
                break;
            }
        }
        float3 light;
        if (met)
            light = second_met(told, a, globals, table, records, m, p, way, slope, t, (word & 0x200u) == 0u, (hit.z & 0x10000000u) != 0u, k != 0u);
        else
            light = k == 0u ? mirror_nothing(told, a, globals, p, way) : second_nothing(a, globals, p, told.camera, way);
        if (k == 0u && (word & 0x400u) != 0u)
            light = float3(50000.0f, 0.0f, 0.0f);
        uint3 half_light = f32tof16(clamp(light, 0.0f, 60000.0f));
        answers.Store2(64u + 8u * place, uint2(half_light.x | half_light.y << 16u, half_light.z | (word >> 16u) << 16u));
    }
}
