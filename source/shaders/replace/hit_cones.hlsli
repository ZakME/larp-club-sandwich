// hit_cones.hlsli: how closed the place is that a sharp reflection's ray met: the soft dark in corners, under things and in window
// frames. Included by the sun ray pass of the reflections (0873f80dd84a3c5c), which runs once for every sharp hit, between the
// reflections' trace and the programs that light the hits.
//
// In the street that dark comes from two passes over the picture. CS_ScreenSpaceBentConesCheckerboard (117143a278e9a631) looks along two
// lines through each pixel, two steps to each side, for what stands above the surface, and makes of it the share V of the sky's half
// sphere that is open. CS_FinalGather (940c2635dc1312f4) takes the light of the title's probes through that opening:
//     O = 1 - clamp(1 + 0.97 * (V^3 - 1))        the cosine of half the open cone's angle
//     light = probes * (1 - O^2)                 of even light (its other two bands have their own factors, see below)
// The hit programs have the same probes and no such thing: they light every hit as if nothing stood near it.
//
// The picture a mirror shows is a picture like the street's: every pixel has a point (where its ray ended), and the pixels beside it the
// points beside that. So here the title's first pass runs on it with the title's own numbers, seen from the camera behind the glass.
// No ray is cast. The one thing the street has and this has not is what stands outside the pane, or behind something in the mirror; the
// street's pass is as blind at the edges of the screen.
//
// The depth both passes of the street look at is the SECOND one, with the ground's relief in it (relief.hlsli): on a lawn's soil the title's own V
// follows the relief's code. The pass itself, hit_open, is in hit_open.hlsli, as it needs the relief.
//
// Not the title's: it draws V on every second pixel, fills the others in and takes the mean of five pixels (FinalGather 0x1cf8-0x1f7c);
// here each pixel looks along two lines of its own (CONE_ROUNDS). And its light through the
// cone also turns towards the opening and has a factor for each band of the probes' light (1 - O^2, 1 - O^3, 3(1 - O^4) - 2(1 - O^2)):
// the measured difference to 1 - O^2 alone is 0.03 to 0.08 (more light) on walls and none on the ground.
//
// Needs, from the file that includes it: Lane and Same with their reads, lane_corners, same_of, second_ray.hlsli, sun_rr_xxhash32.

static const float CONE_REACH = 0.03f;              // the farthest step, of the picture's height (43.2 of 1440 lines: 940c's table +0xc4)
static const float CONE_LEAST = 1.3f;               // the nearest step, in pixels (0x3fa66666)
static const float CONE_FALL = 7.8f;                // what is farther in depth than 1 / this counts nothing (table +0xfc)
static const float CONE_STRENGTH = 0.97f;           // table +0xdc (the power is 3, table +0x1fc)
static const uint CONE_ROUNDS = 1u;                 // times two lines
static const float HALF_PI = 1.57079633f;

// The reflection's picture: sizes of the traced and the full one, which of the full one's pixels are traced, the camera (from main).
struct Glass { float4 here; float2 full; uint2 turn; float4 c1, c2; float c3; float2 size; };

// The full picture's pixel a traced one stands for (the title's 0xc8-0x228).
uint2 glass_pixel(Glass g, uint x, uint y)
{
    if (g.here.x == g.full.x)
        return uint2(x, y);
    uint fx = uint(round(g.full.x * g.here.z)) * x;
    uint fy = uint(round(g.full.y * g.here.w)) * y;
    uint a = fy * 0x19660du + 0x3c6ef35fu;
    uint b = (a + fx) * 0x19660du + 0x3c6ef35fu;
    a = b * 0x19660du + a;
    a = a ^ (a >> 16u);
    b = ((b >> 16u) ^ b) + a * 0x19660du;
    a = b * 0x19660du + a;
    return uint2(fx + ((((b >> 16u) ^ b) + g.turn.x) & 1u), fy + ((((a >> 16u) ^ a) + g.turn.y) & 1u));
}

// The way from the camera through a pixel, 1 long along the camera's axis.
float3 glass_eye(Glass g, uint2 p)
{
    float u = (float(p.x) + 0.5f) * 2.0f * g.size.x - 1.0f;
    float v = 1.0f - (float(p.y) + 0.5f) * 2.0f * g.size.y;
    return float3(u * g.c1.x + v * g.c1.y + g.c1.z, u * g.c1.w + v * g.c2.x + g.c2.y, u * g.c2.z + v * g.c2.w + g.c3);
}

float3 glass_normal(uint word)
{
    float2 o = float2(word & 0xfffu, (word >> 12u) & 0xfffu) * asfloat(0x3a000801u) - 1.0f;
    float3 n = float3(o, 1.0f - abs(o.x) - abs(o.y));
    float fold = saturate(-n.z);
    n.x += n.x >= 0.0f ? -fold : fold;
    n.y += n.y >= 0.0f ? -fold : fold;
    return normalize(n);
}

#ifdef SPLIT
// (split.hlsli: where its first program left the same for this run, and the width of that picture)
static uint glass_a = 0u, glass_wide = 0u;
#endif
// Where the ray of the traced pixel `at` ended, from the camera. False: no ray, not a sharp one, or it met nothing.
bool glass_met(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at, out float3 p)
{
    p = 0.0f;
    if (at.x < 0 || at.y < 0 || float(at.x) >= g.here.x || float(at.y) >= g.here.y)
        return false;
#ifdef SPLIT
    {
        RWByteAddressBuffer kept = ResourceDescriptorHeap[MIRROR_SLOT];
        uint4 a = kept.Load4(glass_a + 16u * (uint(at.y) * glass_wide + uint(at.x)));
        if (a.w >> 4u == ((ud[1].w >> 16u) << 12u | (ud[0].y & 0xfffu)))              // (this run's: its tag and its frame)
        {
            p = asfloat(a.xyz);
            return (a.w & 1u) != 0u;
        }
    }
#endif
    uint word = asuint(ray_words.Load(int3(at, 0)).x);
    if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)
        return false;
    uint index = min(uint((float(at.y) * g.here.x + float(at.x)) * 3.0f), MAX_ELEMENT);
    float t = f16tof32(asuint(hits[index].x) & 0x7fffu);                            // (bit 15 may be written meanwhile, these are not)
    if (!(t > 0.0f && t < 60000.0f))
        return false;
    if (asuint(hits[min(index + 1u, MAX_ELEMENT)].x) != 0u && asuint(hits[min(index + 2u, MAX_ELEMENT)].x) < 0x80000000u)
        return false;
    float3 eye = glass_eye(g, glass_pixel(g, at.x, at.y));
    p = eye * distances.Load(int3(at, 0)).x + reflect(normalize(eye), glass_normal(word)) * t;
    return true;
}

// The normal of a hit, of the side the ray met: of the three corners, as second_ray has it. False: the instances are not known.
bool hit_normal(Told told, uint globals, uint3 hit, float3 dir, out float3 n, out uint kinds)
{
    kinds = 0u;
    n = -dir;
    uint list = (hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (hit.z < 0x80000000u || list == 0u)
        return false;
    Same records = same_of(table_entry(globals, 0x240u)), its = same_of(list);
    ByteAddressBuffer instances = sun_leaf_raw(NonUniformResourceIndex(its.slot));
    uint instance = its.first + 64u * (hit.y >> 17u);
    uint at = 116u * (((instances.Load(instance + 52u) & 0xffffffu) + (hit.y & 0x3ffu)) & 0x3fffu);
    Part r = second_part(records, at, same_words4(records, at));
    float2 bary = float2(hit.z & 0x7ffu, (hit.x >> 16u) & 0x7ffu) / 2047.0f;
    uint3 corners = lane_corners(lane_of(r.w0.w), (hit.z >> 11u) & 0x1ffffu);
    float3x3 frame = asfloat(uint3x3(instances.Load3(instance), instances.Load3(instance + 16u), instances.Load3(instance + 32u)));
    bool grass = instances.Load(instance + 48u) >> 24u == 2u;
    if (grass)                                                                      // grass: only its height is scaled, and its normal is not (larp-shader's grass_normal.rs)
    {
        float3 x = float3(frame[0].x, frame[1].x, frame[2].x), z = float3(frame[0].z, frame[1].z, frame[2].z);
        float level = sqrt(dot(x, x) / max(dot(z, z), 1e-12f));
        frame[0].z *= level; frame[1].z *= level; frame[2].z *= level;
    }
    kinds = r.w0.x;
    n = second_facing(second_normal(r, lane_of(r.w16.x), corners, bary), frame, (hit.z & 0x40000000u) != 0u, dir);
    uint constants = told_places(ud[1].w >> 16u).constants;
    if (grass && constants != 0u)
    {
        // A blade's normal is turned to the eye and leaned to the ground's by the material's +0xb0 (.56 to .70), as the street's pixel
        // program (grass_batch, 0x39c-0x4e4) and the hit program (by_hash/code.rs, 0x125d8) do.
        float3 up = float3(frame[0].z, frame[1].z, frame[2].z);
        float lean = asfloat(same_word(same_of(constants), same_word(records, at + 96u) + 0xb0u));
        n = normalize(lerp(dot(n, dir) > 0.0f ? -n : n, up / max(length(up), 1e-6f), lean));
    }
    return true;
}

// How much of the light around does NOT come in: O * O. 0 is an open place.
float hit_closed(float open)
{
    float v = min(open, 1.0f), o = saturate(CONE_STRENGTH * (1.0f - v * v * v));
    return o * o;
}
