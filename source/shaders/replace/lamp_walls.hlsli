// lamp_walls.hlsli: by night the shadow of a lamp the title has drawn no shadow map for, for what a sharp reflection shows.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c); its third program (PARTS 8) runs it, after the second half.
//
// The title draws lamps' shadow maps for the lamps of the street's own picture alone (console 0x1518430 asks for the street's list, 0x8871f40)
// and keeps what it drew; the list of the rays' lamps (0x51a6750) only looks up what is there. So a lamp that stands behind the camera, and is
// seen in a mirror only, has no map until the camera has looked that way. The hit programs then give its light to everything within its reach,
// through walls and houses: 20 to 80 times the street's on walls by a villa.
//
// Here one ray goes from the hit to such a lamp and stands for the map: to the lamp's middle, as the map is drawn, with the map's strength, its
// square (second_lights.hlsli). What the title leaves out of the map, the lamp's own post or housing, it tells by the thing itself, which no table
// of ours has. Here nothing stops the ray in the last 0.35 m (housings are met 0.32 to 0.4 m before the lamp's middle, measured at 3 places by
// night), and what it meets first does not stop it if that stands within 2 m of the lamp and is met there, the most the title takes a lamp's own
// thing to be (0x1f0f0c).
//
// The hit programs take one number for all lamps, sevenths in the hit's second word (lamp_bits, lamp_march.hlsli), and the second half has left there
// what the lamps lose by the march. Say lamp k gives the part s of all the light, the march leaves m of it and the wall w. Lost is the sum of
// s (1 - m w) = s (1 - m) + s m (1 - w). The first is there already, the second is added here, as a part of what the march has left: for one of the
// lamps that want a map, by chance and as often as its part of THAT light, s m. So the sum never passes the whole, and nothing is cut off. (Drawn by s,
// with s m added, the sum of two lamps would pass it as often as it fell short, and the cut would leave up to a quarter of the light of lamps that are all
// behind walls.) m is 1 for a lamp that does not ask for the march, else what the word says is left of all those that do.
//
// Lamps before the surface speak for it. If none shines on it, those behind it do: cloth and leaves let their light through (the hit programs' 0xf03c,
// 0xfd6c: the table's second number), and that is then all the lamps' light they have. Where lamps shine from both sides the front speaks for both,
// as how much a thing lets through is not known here. But for four materials it is (lamp_through): they are as bright per lamp's light from behind as
// from before (measured at a villa by night: leaves .0075 and .0077, the others .0035 to .0106, walls .0001), so there both count alike. With the
// front speaking alone a faint lamp before a tarp kept the strong one behind it, and behind a wall, alight.
//
// This is no part of the second half, where it hung the card with code that did not even run (12-25, room/v49).
// Needs second_lights.hlsli (with PARTS 8 lamp_light leaves out how much the surface sees and tells it in lamp_sides), hit_cones.hlsli, lamp_march.hlsli.

static const uint LAMP_NO_MAP = 0x3fe00u;               // of its word +0x10: 0x1ff, no map
static const float LAMP_OWN = 2.0f;                     // 0x6159bd4
static const float LAMP_HOUSING = 0.35f;                // (measured, not the title's)
static const uint WALL_LOOKS = 256u;                    // so many triangles with holes or without a shadow at most; then what was met till there counts

// It casts a shadow and has no map of it.
bool lamp_wants(Same lights, uint number)
{
    return (same_word(lights, 512u * number + 16u) & LAMP_NO_MAP) == LAMP_NO_MAP && same_word(lights, 512u * number + 96u) >> 24u != 0u;
}

// Whether light from behind counts as much as from before: leaves (120, 281), cloth (166), fences' nets and the like (295).
bool lamp_through(uint number) { return number == 120u || number == 166u || number == 281u || number == 295u; }

#include "lamp_post.hlsli"

// What of the lamp's light the ray lets through. `n`, `dir`: turned round for light that comes from behind a sheet: it begins on the lamp's side.
float lamp_walled(Same records, Same lights, uint number, float3 p, float3 n, float3 dir, float t, float cone)
{
    uint o = 512u * number;
    float strength = float(same_word(lights, o + 96u) >> 24u) / 255.0f;
    float3 lamp = asfloat(same_words3(lights, o)), from = p + n * (0.01f + 0.001f * t) - dir * (0.02f + 0.002f * t);     // (as car_shade: t is a half float)
    float3 way = lamp - from;
    float off = length(way), end = off - LAMP_HOUSING;
    if (!(end > 0.02f && end < 10000.0f))                                           // (nor where a number is none)
        return 1.0f;
    float begin = 0.02f;
    uint clear = 0u;
    for (uint skins = 0u; skins < POST_STEPS && begin < end; ++skins)
    {
        RayQuery<RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
        q.TraceRayInline(near_scene, RAY_FLAG_NONE, NEAR_MASK, sun_ray(from, way / off, begin, end));
        for (uint k = 0u; k < WALL_LOOKS && q.Proceed(); ++k)
        {
            uint at = 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex());
            uint is = leaf_stops(records, at, same_words4(records, at), q.CandidatePrimitiveIndex(), q.CandidateTriangleBarycentrics(), q.CandidateTriangleFrontFace(), cone);
            clear += is >> 1u;
            if (is == 1u || clear > MOST_CLEAR)
                q.CommitNonOpaqueTriangleHit();
        }
        if (q.CommittedStatus() != COMMITTED_TRIANGLE_HIT)
            return 1.0f;
        float3x4 stands = q.CommittedObjectToWorld3x4();
        float3 its = float3(stands[0].w, stands[1].w, stands[2].w);
        if (off - q.CommittedRayT() < LAMP_OWN && length(its - lamp) < LAMP_OWN)
            return 1.0f;
        if (!lamp_post(lamp, its))
            return 1.0f - strength * strength;
        begin = lamp_post_past(from, way / off, its, q.CommittedRayT() + 0.002f, end);  // (its own post: on from the next thing that is not it)
    }
    return 1.0f;
}

// Takes it off the hit at `index`: bits 10 to 16 of its second word. `hit`: its three words, `at`: the pixel.
void lamp_walls(uint globals, uint sizes, uint kind, bool near_asked, RWBuffer<float4> hits, uint index, uint3 hit, uint2 at, float3 surface, float3 dir, float t)
{
    // Bit 9: no sun, 11: the hit programs are told of losses, 12: this is asked for (crates/larp-gpu/src/mirror.rs, `lamp_walls`; test bit 0x4000: off).
    if ((ud[1].w & 0x1a00u) != 0x1a00u || (ud[0].z & 0x4000u) != 0u || !near_asked || hit.y == 0u || hit.z < 0x80000000u)
        return;
    uint was = (hit.y >> 10u) & 127u, lost = was >= 64u ? was & 7u : 0u;
    if (lost == 7u)
        return;                                                                     // (nothing is left to take)
    Told told = second_told(ud[1].w);
    uint list = (hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (list == 0u)
        return;

    // The cell of the lamps' grid (second_lamps), and whether there is such a lamp in it at all.
    float3 p = surface + dir * t;
    Same shape = same_of(table_entry(globals, 0x320u));
    float3 q = p - asfloat(same_words3(shape, 0x6dcu)), fit = asfloat(same_words3(shape, 0x6f8u));
    uint count = same_word(shape, 0x6ecu), box = uint(max(0.0f, log2(max(fit.z * max(abs(q.x), max(abs(q.y), abs(q.z))), 1e-6f))));
    if (box > 5u || count - 1u > 127u || !(fit.y > 0.0f))
        return;
    uint3 cell = min(uint3(max(0.0f, float(count) * (q / (0.03125f * fit.x * float(1u << box)) * 0.5f + 0.5f))), count - 1u);
    uint place = 32u * (((box * count + cell.x) * count + cell.y) * count + cell.z);
    Same grid = same_of(table_entry(globals, 0x500u)), lights = same_of(table_entry(globals, 0x3c0u));
    uint head = same_word(grid, place);
    bool wanted = false;
    for (uint i = 0u; i < 8u && !wanted; ++i)
        for (uint some = i == 0u ? head & 0xffffff00u : (head >> (i - 1u) & 1u) != 0u ? same_word(grid, place + 4u * i) : 0u; some != 0u && !wanted; some &= some - 1u)
        {
            uint one = 32u * i + firstbitlow(some) - 8u;
            wanted = lamp_wants(lights, one) && lamp_near(lamp_ball(lights, one), p, 0.02f);
        }
    if (!wanted)
        return;

    float3 n;
    uint kinds;
    if (!hit_normal(told, globals, hit, dir, n, kinds))
        return;
    Lamps l;
    l.lights = lights;
    l.colours = same_of(table_entry(globals, 0x420u));
    l.shadows = same_of(table_entry(globals, 0x0u));
    l.objects = same_of(table_entry(globals, 0x20u));
    l.lut = table_entry(globals, 0xb20u);
    l.shares = same_word(same_of(table_entry(globals, 0x380u)), 0x70cu);
    l.object = (lane_own_word(same_of(list), 64u * (hit.y >> 17u) + 48u) >> 10u) & 0x3fffu;
    l.kind = kinds & 3u;
    l.room = second_room(told, l.objects, l.object, p, n, t, (hit.z & 0x10000000u) != 0u);
    l.p = p;
    l.n = n;
    l.world = p + asfloat(same_words3(shape, 0xdcu));

    // x: the lamps before the surface that do not ask for the march, y: all behind it, z: those before it that do. Each its own draw.
    bool turned = sun_rr(ud[0].x), through = lamp_through(kinds >> 22u);
    uint hash = sun_rr_xxhash32(at.x, at.y, ud[0].y ^ (kind << 30u) ^ 0x3a11b000u), more_hash = sun_rr_xxhash32(hash, 0x50b0u, 0x3a11u);
    float2 all = 0.0f, spare = (float2(more_hash & 0xffffu, more_hash >> 16u) + 0.5f) / 65536.0f;
    float3 ask = 0.0f, best = 0.0f, chance = float3((float2(hash & 0xffffu, hash >> 16u) + 0.5f) / 65536.0f, spare.x);
    float marched = 0.0f;
    uint3 taken = 0xffffffffu;
    for (uint k = 0u; k < 8u; ++k)
        for (uint bits = k == 0u ? head & 0xffffff00u : (head >> (k - 1u) & 1u) != 0u ? same_word(grid, place + 4u * k) : 0u; bits != 0u; bits &= bits - 1u)
        {
            uint number = 32u * k + firstbitlow(bits) - 8u;
            float2 light = dot(lamp_light(l, number), float3(0.2126f, 0.7152f, 0.0722f)) * lamp_sides;
            if (!(light.x + light.y > 0.0f))
                continue;
            if (through)
                light = float2(light.x + light.y, 0.0f);
            all += light;
            bool asks = (same_word(lights, 512u * number + 24u) & LAMP_ASKS) != 0u;
            if (asks)
                marched += light.x;
            if (!lamp_wants(lights, number))
                continue;
            float3 its = float3(asks ? 0.0f : light.x, light.y, asks ? light.x : 0.0f);
            ask += its;
            float3 mine = turned ? its / max(ask, 1e-30f) : 0.0f;                   // one draw for all of a kind, as lamps_left; else the strongest
            bool3 take = turned ? and(chance < mine, its > 0.0f) : its > best;
            chance = select(take, chance / max(mine, 1e-6f), (chance - mine) / max(1.0f - mine, 1e-6f));
            best = max(best, its);
            taken = select(take, number, taken);
        }

    // What the march has left of the lamps that ask for it (`kept`), of all lamps' light (`rest`), and of that of those with no map (`some`).
    bool behind = !(all.x > 0.0f);
    float gone = float(lost) / 7.0f, kept = !behind && marched > 0.0f ? saturate(1.0f - gone * all.x / marched) : 1.0f;
    float rest = behind ? all.y : all.x - marched * (1.0f - kept);
    float2 some = behind ? float2(ask.y, 0.0f) : float2(ask.x, ask.z * kept);
    float part = min((some.x + some.y) / rest, 1.0f);
    if (!(some.x + some.y > 0.0f && rest > 0.0f && part > 0.0f))
        return;
    bool asking = turned ? spare.y * (some.x + some.y) >= some.x : some.y > some.x;
    uint number = behind ? taken.y : (asking ? taken.z : taken.x);
    if (number == 0xffffffffu)
        return;

    if (through)                                                                    // (then the ray begins on this lamp's side)
        behind = dot(asfloat(same_words3(lights, 512u * number)) - p, n) < 0.0f;
    float cone = asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x) * t;
    float left = lamp_walled(same_of(table_entry(globals, 0x240u)), lights, number, p, behind ? -n : n, behind ? -dir : dir, t, cone);
    if (!(left < 1.0f))
        return;
    float more = (1.0f - gone) * part * (1.0f - left);
    uint draw = turned ? sun_rr_xxhash32(hash, number, 0x7e1du) : 0x80008000u;
    float2 even = float2(draw & 0xffffu, draw >> 16u) / 65536.0f;
    uint now = uint(clamp(float(lost) + 7.0f * more + even.x, 0.0f, 7.0f));
    if (now == lost)
        return;
    // (The light around stays as it is where it is in sevenths already. No lamps' loss goes in 63rds: 64 with none is the air's shade.)
    uint around = was >= 64u ? (was >> 3u) & 7u : min(uint(float(was) / 9.0f + even.y), 7u);
    uint less = now == 0u ? 9u * around : 64u | around << 3u | now;
    hits[min(index + 1u, MAX_ELEMENT)] = asfloat((hit.y & ~0x1fc00u) | less << 10u).xxxx;
}
