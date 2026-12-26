// cone_squares.hlsli: the picture of depth that the title's cones look at (117143a278e9a631, u5+0xa0: half as wide and high, the farthest of each
// four pixels), made once a run and kept, as the title makes its own once a frame. Included by hit_open.hlsli for the split programs.
//
// Before, every step of every cone read four pixels' ray, way and hit and worked their points out again: 8 steps a pixel, 32 pixels, near a
// hundred reads. Now program 3 (split.hlsli) writes the farthest point of each even square and a step reads that: one read of 16 bytes.
// The rule is glass_farthest's: a pixel with no sharp ray does not count, one whose ray met nothing opens the square. Farthest is by the depth
// of the camera behind the glass, as in the title's picture; glass_farthest goes by the length of the way, which picks another of the four where
// all four are far and their ways, half floats, the same.
//
// A square that is not of this run (its tag and its frame, as in A) is looked at pixel by pixel: at the glass' edge, and where a run of more than
// 65,535 groups comes in parts (the host runs all programs for one part, then for the next).
// On soil (relief.hlsli) the farthest is the lowest with its relief, which hangs on who asks. Those pixels go to program 9, which looks at the four.
//
// The squares lie behind the rays' list, 16 bytes for four pixels: the list has room for 5 rays for each 6 pixels (the most seen is 0.23 a pixel).

static uint squares_at = 0u, squares_most = 0u;
uint square_tag() { return (ud[1].w >> 16u) << 12u | (ud[0].y & 0xfffu); }
// The byte of the square `at` is in. False: there is no room for it, and it is looked at pixel by pixel. (glass_wide is the widest picture of all kinds, not
// this one's: with one pixel in four traced its rows would lie twice as far apart as there is room for.)
bool square_place(Glass g, uint2 at, out uint place)
{
    bool whole = g.here.x == g.full.x;                                              // (with one pixel in four traced a traced one is a square already)
    uint2 square = whole ? at >> 1u : at;
    uint number = square.y * (whole ? (glass_wide + 1u) >> 1u : uint(ceil(g.here.x))) + square.x;
    place = squares_at + 16u * min(number, squares_most);
    return number <= squares_most;
}
uint4 square_pixel(int2 q)
{
    RWByteAddressBuffer kept = ResourceDescriptorHeap[MIRROR_SLOT];
    return kept.Load4(glass_a + 16u * (uint(q.y) * glass_wide + uint(q.x)));
}

#if SPLIT & 4
// By every pixel of the pass: the first of its square that has a sharp ray writes it, once all that have one have been traced in this part of the
// run (its last tile may be cut in the middle of a square). `met`: its ray met something, at `p`.
void square_keep(Glass g, Texture2D<float4> ray_words, uint2 at, float3 p, bool met, float3 mirror)
{
    if (g.here.x == g.full.x)
    {
        float3 ahead = reflect(normalize(float3(g.c1.z, g.c2.y, g.c3)), mirror);
        float most = dot(p, ahead);
        uint me = (at.x & 1u) | (at.y & 1u) << 1u;
        for (uint i = 0u; i < 4u; ++i)
        {
            int2 q = int2(at & ~1u) + int2(i & 1u, i >> 1u);
            if (i == me || float(q.x) >= g.here.x || float(q.y) >= g.here.y)
                continue;
            uint4 a = square_pixel(q);
            if (a.w >> 4u != square_tag())
            {
                uint word = asuint(ray_words.Load(int3(q, 0)).x);
                if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)
                    continue;                                                       // no sharp ray
                return;                                                             // one of another part: nobody writes this square, and it is looked at pixel by pixel
            }
            if (i < me)
                return;                                                             // another's to write
            met = met && (a.w & 1u) != 0u;
            float deep = dot(asfloat(a.xyz), ahead);
            if (deep > most)
            {
                most = deep;
                p = asfloat(a.xyz);
            }
        }
    }
    uint place;
    if (!square_place(g, at, place))
        return;
    RWByteAddressBuffer kept = ResourceDescriptorHeap[MIRROR_SLOT];
    kept.Store4(place, uint4(asuint(p), square_tag() << 4u | (met ? 1u : 0u)));
}
#endif

#if SPLIT & 272
// A traced pixel by what program 1 kept, or, where this run has not been there, by the title's own words. 0: no sharp ray, 1: it met nothing, 2: `p`.
uint square_point(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 q, out float3 p)
{
    uint4 a = square_pixel(q);
    p = asfloat(a.xyz);
    if (a.w >> 4u == square_tag())
        return 1u + (a.w & 1u);
    uint word = asuint(ray_words.Load(int3(q, 0)).x);
    if (word == 0xffffffffu || (word & 0xa8000000u) != 0x88000000u)
        return 0u;
    return glass_met(g, ray_words, distances, hits, q, p) ? 2u : 1u;
}

// glass_farthest (hit_open.hlsli) by what is kept.
bool square_farthest(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, int2 at, float3 behind, float3 ahead,
                     Relief r, float z, inout Relief_part part, out float3 far_point, out float high)
{
    far_point = 0.0f;
    high = 0.0f;
    if (at.x < 0 || at.y < 0 || float(at.x) >= g.here.x || float(at.y) >= g.here.y)
        return false;
#if SPLIT & 16
    RWByteAddressBuffer kept = ResourceDescriptorHeap[MIRROR_SLOT];
    uint place;
    bool room = square_place(g, at, place);
    uint4 square = kept.Load4(place);
    [branch] if (room && square.w >> 4u == square_tag())
    {
        far_point = asfloat(square.xyz);
        return (square.w & 1u) != 0u && dot(far_point - behind, ahead) > 0.0f;
    }
#endif
    bool whole = g.here.x == g.full.x;
    int2 first = whole ? at & ~1 : at;
    float3 points[4] = { (float3)0.0f, (float3)0.0f, (float3)0.0f, (float3)0.0f };
    float4 deeps = -1.0f;
    float most = 0.0f;
    uint i;
    [loop] for (i = 0u; i < (whole ? 4u : 1u); ++i)
    {
        int2 q = first + int2(i & 1u, i >> 1u);
        if (float(q.x) >= g.here.x || float(q.y) >= g.here.y)
            continue;
        uint is = square_point(g, ray_words, distances, hits, q, points[i]);
        if (is == 1u)
            return false;
        if (is == 2u)
            deeps[i] = dot(points[i] - behind, ahead);
        most = max(most, deeps[i]);
    }
    if (most <= 0.0f)
        return false;
    // Their relief, only where a height it can have brings the farthest within the depth that counts.
    bool high_too = r.on && abs(most - z) - relief_most(r, most, 0.0f) < z / CONE_FALL;
    float best = -1.0f;
    [loop] for (i = 0u; i < (whole ? 4u : 1u); ++i)
    {
        if (!(deeps[i] > 0.0f))
            continue;
        int2 q = first + int2(i & 1u, i >> 1u);
        float up = 0.0f;
        if (high_too && deeps[i] + relief_most(r, deeps[i], 0.0f) > best)
            up = relief_step(r, hits, min(uint((float(q.y) * g.here.x + float(q.x)) * 3.0f), MAX_ELEMENT), points[i] - behind, deeps[i], part);
        if (deeps[i] - up > best)
        {
            best = deeps[i] - up;
            far_point = points[i];
            high = up;
        }
    }
    return true;
}
#endif
