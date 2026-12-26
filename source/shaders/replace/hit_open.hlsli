// hit_open.hlsli: the title's CS_ScreenSpaceBentConesCheckerboard on the picture a sharp reflection makes (see hit_cones.hlsli), with the relief of
// the ground in both depths, the point's own and that of each step, as the title's second depth has it.
//
// Needs hit_cones.hlsli and relief.hlsli before it.

// Which part's record a hit has, kept from one look to the next: most neighbours are of the same part, and most parts have no relief.
struct Relief_part { uint2 whose; uint at; };

// The relief of a traced pixel's hit whose ray met `met`, from the camera behind the glass, `deep` along its axis.
float relief_step(Relief r, RWBuffer<float4> hits, uint index, float3 met, float deep, inout Relief_part part)
{
    uint3 hit = uint3(asuint(hits[index].x), asuint(hits[min(index + 1u, MAX_ELEMENT)].x), asuint(hits[min(index + 2u, MAX_ELEMENT)].x));
    uint2 whose = uint2(hit.y & ~0x1fc00u, hit.z & 0xa0000000u);                    // (bits 10 to 16 of the second word are ours, and written meanwhile)
    if (any(whose != part.whose))
    {
        part.whose = whose;
        part.at = relief_record(r, hit);
    }
    uint kinds;
    if (part.at == 0xffffffffu)
        return 0.0f;
    float far = length(met);
    float3 look = met / max(far, 1e-6f), n;
    if (!hit_normal(r.told, r.globals, hit, look, n, kinds))
        return 0.0f;
    return min(relief_height(r, part.at, hit, -dot(n, look), deep, far), 0.9f * deep);
}

// The depth the title's pass takes at a step is not the pixel's own: its picture of depth is half as wide and high, and holds the farthest
// of each four pixels (117143a278e9a631, u5+0xa0), the relief in all four of them: on soil that is the lowest place of the four, not the relief
// of the one that is farthest without it, which closes a lawn by .05 to .06 too much (measured). Among leaves it is most
// often what is behind them: with each pixel's own depth trees came out far too closed. `far_point`: the farthest thing of the even square `at`
// is in, on the flat triangle; `high`: its relief. `z`: how deep the point is the pass runs for. False: nothing there stands in the way.
bool glass_farthest(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at, float3 behind,
                    float3 ahead, Relief r, float z, inout Relief_part part, out float3 far_point, out float high)
{
    far_point = 0.0f;
    high = 0.0f;
    if (at.x < 0 || at.y < 0 || float(at.x) >= g.here.x || float(at.y) >= g.here.y)
        return false;
    // (With one pixel in four traced a traced one is four of the picture's already.)
    bool whole = g.here.x == g.full.x;
    int2 first = whole ? at & ~1 : at;
    // The four lie beside each other, so the longest way, to the glass and on from there, is the farthest thing.
    float along = length(glass_eye(g, glass_pixel(g, at.x, at.y))), most = 0.0f;
    float4 ways = 0.0f, deeps = 0.0f, ts = 0.0f;
    uint4 words = 0u;
    uint i;
    for (i = 0u; i < (whole ? 4u : 1u); ++i)
    {
        int2 q = first + int2(i & 1u, i >> 1u);
        if (float(q.x) >= g.here.x || float(q.y) >= g.here.y)
            continue;
        uint word = asuint(ray_words.Load(int3(q, 0)).x);
        if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)
            continue;
        uint index = min(uint((float(q.y) * g.here.x + float(q.x)) * 3.0f), MAX_ELEMENT), half_t = asuint(hits[index].x) & 0x7fffu;
        float t = f16tof32(half_t);
        // A ray that met nothing has t 1 to the bit; only then are the other two words worth a look.
        if (!(t > 0.0f && t < 60000.0f)
            || (half_t == 0x3c00u && asuint(hits[min(index + 1u, MAX_ELEMENT)].x) != 0u && asuint(hits[min(index + 2u, MAX_ELEMENT)].x) < 0x80000000u))
            return false;
        float deep = distances.Load(int3(q, 0)).x;
        ways[i] = deep * along + t;
        deeps[i] = deep;
        ts[i] = t;
        words[i] = word;
        most = max(most, ways[i]);
    }
    if (most <= 0.0f)
        return false;
    // Their relief, only where a height it can have brings the farthest within the depth that counts.
    float flat_deep = most / along;
    bool high_too = r.on && abs(flat_deep - z) - relief_most(r, flat_deep, 0.0f) < z / CONE_FALL;
    float best = -1.0f;
    for (i = 0u; i < (whole ? 4u : 1u); ++i)
    {
        if (!(ways[i] > 0.0f))
            continue;
        int2 q = first + int2(i & 1u, i >> 1u);
        float3 eye = glass_eye(g, glass_pixel(g, q.x, q.y)), its = eye * deeps[i] + reflect(normalize(eye), glass_normal(words[i])) * ts[i];
        float up = 0.0f, deep = ways[i] / along;
        if (high_too && deep + relief_most(r, deep, 0.0f) > best)
            up = relief_step(r, hits, min(uint((float(q.y) * g.here.x + float(q.x)) * 3.0f), MAX_ELEMENT), its - behind, deep, part);
        if (deep - up > best)
        {
            best = deep - up;
            far_point = its;
            high = up;
        }
    }
    return dot(far_point - behind, ahead) > 0.0f;
}

#ifdef SPLIT
#include "cone_squares.hlsli"
#endif

// V of the title's pass. `at`: the traced pixel; `p`, `n`: the point its ray met, from the camera, and its normal; `mirror`: the glass'
// normal; `way`: from the camera to the glass, with its length; `t`: from there to the point. `hash`: the pixel's of this frame.
float hit_open(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at, float3 p, float3 n,
               float3 mirror, float3 way, float3 dir, float t, uint hash, uint rounds, Relief relief, float own_relief)
{
    // The camera behind the glass: its axes are the camera's in the mirror, and the point as deep as the whole way is long along them.
    float3 ahead = normalize(float3(g.c1.z, g.c2.y, g.c3)), right = float3(g.c1.x, g.c1.w, g.c2.z), up = float3(g.c1.y, g.c2.x, g.c2.w);
    float far = length(way), z = max((far + t) * dot(way / far, ahead), 0.01f);
    float pixel = length(up) * 2.0f / g.here.y;                                     // a pixel's height, a metre deep
    float3 behind = p - dir * (far + t), middle = (p - behind) / z;                 // that camera, and the way to the point, a metre deep
    // (on the ground's relief: nearer to that camera, at the same place of its picture, as sun_march has it)
    own_relief = min(own_relief, 0.9f * z);
    z -= own_relief;
    p = behind + middle * z;
    ahead = reflect(ahead, mirror);
    right = reflect(normalize(right), mirror);
    up = reflect(normalize(up), mirror);
    float3 to_eye = -dir;
    float reach = CONE_REACH * g.here.y, sum = 0.0f;
    Relief_part part;
    part.whose = 0xffffffffu;
    part.at = 0xffffffffu;

    for (uint round_ = 0u; round_ < rounds; ++round_)
    {
        float r = (float((hash >> (16u * round_)) & 0xffu) + 0.5f) / 256.0f, turn = (float((hash >> (16u * round_ + 8u)) & 0xffu) + 0.5f) / 256.0f * HALF_PI;
        float2 steps = float2(r, r + 1.0f) * 0.5f;
        steps = steps * steps * reach + CONE_LEAST;
        for (uint line_ = 0u; line_ < 2u; ++line_)
        {
            float s, c;
            sincos(turn + float(line_) * HALF_PI, s, c);
            float3 along = normalize(right * c - up * s);                           // (a picture's y goes down)
            float3 level = along - to_eye * dot(along, to_eye);
            float3 axis = normalize(cross(along, to_eye));
            float3 in_plane = n - axis * dot(n, axis);
            float size = length(in_plane);
            float cosine = saturate(dot(in_plane, to_eye) / max(size, 1e-6f));
            float lean = (dot(level, in_plane) < 0.0f ? -1.0f : 1.0f) * acos(cosine);
            float2 horizon;
            for (uint side = 0u; side < 2u; ++side)
            {
                float way_ = side == 0u ? 1.0f : -1.0f, low = cos(lean + way_ * HALF_PI), best = -1.0f;
                for (uint k = 0u; k < 2u; ++k)
                {
                    float3 q;
                    float high;
                    float cos_h = low;
                    int2 beside = at + int2(round(way_ * steps[k] * float2(c, s)));
#if defined(SPLIT) && (SPLIT & 272)
                    if (square_farthest(g, ray_words, distances, hits, beside, behind, ahead, relief, z, part, q, high))
#else
                    if (glass_farthest(g, ray_words, distances, hits, beside, behind, ahead, relief, z, part, q, high))
#endif
                    {
                        // (On bent glass, or on another pane, the pixel beside may show a place that the camera behind this glass sees
                        // elsewhere. The title looks at nothing but its steps, so that is open. On flat glass it is the step itself.)
                        float deep = dot(q - behind, ahead);
                        if (length((q - behind) / deep - middle) < 1.5f * (steps[k] + 2.0f) * pixel)
                        {
                            // The step's own way from that camera, as deep as the farthest of its four, its relief on it.
                            deep -= high;
                            float3 eye = reflect(glass_eye(g, glass_pixel(g, beside.x, beside.y)), mirror);
                            float3 d = behind + eye / dot(eye, ahead) * deep - p;
                            float depth = dot(d, ahead), len = max(length(d), 1e-6f);
                            float fall = saturate(depth * CONE_FALL / z * (depth * CONE_FALL / z));
                            cos_h = lerp(dot(d, to_eye) / len, low, fall);
                        }
                    }
                    best = max(best, cos_h);
                }
                horizon[side] = acos(clamp(best, -1.0f, 1.0f));
            }
            float h1 = lean + min(HALF_PI, horizon.x - lean), h0 = lean + max(-HALF_PI, -horizon.y - lean);
            sum += (0.85f * size + 0.15f) * (2.0f * cosine + 2.0f * (h0 + h1) * sin(lean) - cos(2.0f * h0 - lean) - cos(2.0f * h1 - lean));
        }
    }
    return max(sum / (8.0f * float(rounds)), 0.01f);
}
