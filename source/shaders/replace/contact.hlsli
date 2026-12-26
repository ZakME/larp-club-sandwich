// contact.hlsli: the short march towards the sun that the street does on its picture, for what a sharp reflection shows. Included by the
// sun ray pass of the reflections (0873f80dd84a3c5c); for the hits whose sun ray came out open.
//
// In the street the sun's ray is not the last word. CS_ShadowRenderTiledMisc (65de113e23fa4fdd, code 0917a771dab2234e, 0x16a8-0x31d4 for
// ordinary surfaces and 0x38c0-0x53e8, the same once more, for leaves and the like) then walks from every pixel that is still lit a short
// way towards the sun over the depth picture, in twelve steps, and each thing that stands just before the way takes half of the sun. In a
// tree's crown that is a fifth of its sun, on trunks 3 %, on most walls 1 to 3 %. The hit programs have nothing like it.
//
// The picture a mirror shows is a picture like the street's (hit_cones.hlsli), so the title's march runs on it with its own numbers, seen
// from the camera behind the glass. No ray is cast. What stands outside the pane counts as open, as what stands outside the screen does
// in the street, and so does a pixel of bent glass or of another pane.
//
// Read in the listing, and measured (constants out of the running game by day; run on the street's own depth it gives what the pass itself
// wrote in 95 to 99 % of the pixels). `z` is the depth, `q` is 0 up to 80 m and 1 from 85 m:
//     from   = p + n * 0.000075 z
//     to     = from + sun * L        L = min(8, 0.04615 z), far: 0.0571 z; z here at least 2.5 m
//     step   = a 32nd of the way from `from` to `to` in the picture, the next one each time 1.25 times as long; it begins one pixel on
//     at step k the way is looked at `noise` of a step on, one number for each pixel and frame; its depth there: 1/depth goes straight
//     what the picture shows there stops it if it is nearer than the way, but by no more than its thickness:
//              depth of the way < depth of the thing / 0.9775 (far: 0.995), for leaves / 0.985 (far: 0.99)
//     each that stops it leaves 1 - S of the sun:  S = 0.5, for leaves far off sqrt(0.65)
//     from the fifth step on only leaves count (far: everything)
//     a surface that is turned away from the sun (light through a leaf) takes only min(1, z / 150) of it, plants and ground min(1, z / 80)
// `Leaves` are what the street marks by the sign of its depth: in 92 to 96 % the plants' instances (both sides, bit 24 of +52) with a
// record of two sides (0x100). People have a set of their own: L = min(0.2, 0.0785 z), six steps to it, each 1.15 times the last, 0.925, S 0.5
// and for leaves before them sqrt(0.5).
// Left out: the third set from 500 m on, and that a prop which can be moved (stencil bit 3) has the people's set too: a hit does not tell.
//
// What is left is a share of the sun, and a hit's record has room for yes or no: so it is drawn, with that chance. Without Ray
// Reconstruction, which takes the draws together, the step is looked at in its middle and half the sun is the border.
//
// The depths have the ground's relief where the street's have it (relief.hlsli; `own_relief`: the hit's own, `relief`: for those beside it).
//
// Needs hit_cones.hlsli and relief.hlsli before it.

static const uint MARCH_STEPS = 12u;
static const float MARCH_BIAS = 0.000075f;                                          // +0x6c
static const float2 MARCH_LENGTH = float2(0.04615385f, -0.01153846f);               // +0x60, +0x70, the second times q
static const float2 MARCH_THIN = float2(0.9775f, 0.0175f);                          // +0x64, +0x74
static const float2 MARCH_THIN_LEAF = float2(0.985f, 0.005f);                       // +0xf0, +0xf4
static const float2 MARCH_TAKES_LEAF = float2(0.25f, 0.4f);                         // +0x68, +0x78, the square of it
static const float MARCH_TAKES = 0.5f;                                              // +0x114
static const float MARCH_TURNED = 0.00666667f, MARCH_TURNED_PLANT = 0.0125f;        // +0x9c, and in the code (0x3c1c)

// Whether the thing that the traced pixel's ray met is one the street marks: a leaf.
bool march_leaf(Told told, Same records, RWBuffer<float4> hits, uint index)
{
    uint which = asuint(hits[min(index + 1u, MAX_ELEMENT)].x), corner = asuint(hits[min(index + 2u, MAX_ELEMENT)].x);
    uint list = (corner & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (which == 0u || list == 0u)
        return false;
    Same its = same_of(list);
    uint base = sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load(its.first + 64u * (which >> 17u) + 52u);
    return (base & 0x1000000u) != 0u && (same_word(records, 116u * (((base & 0xffffffu) + (which & 0x3ffu)) & 0x3fffu)) & 0x100u) != 0u;
}

// Whether it is paint: a line, a stain, a stencil, a leaf's print, the bark over a trunk's seam (numbers of larp-hle's rtultra/materials.rs, FREE). In the title such a
// thing is a sheet that floats 8 to 23 mm over the road. The street draws it on the ground's picture without a depth of its own, so there
// it stands in nobody's way; a ray meets the sheet itself.
bool march_paint(Told told, Same records, RWBuffer<float4> hits, uint index)
{
    uint which = asuint(hits[min(index + 1u, MAX_ELEMENT)].x), corner = asuint(hits[min(index + 2u, MAX_ELEMENT)].x);
    uint list = (corner & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (which == 0u || list == 0u)
        return false;
    Same its = same_of(list);
    uint base = sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load(its.first + 64u * (which >> 17u) + 52u);
    uint number = same_word(records, 116u * (((base & 0xffffffu) + (which & 0x3ffu)) & 0x3fffu)) >> 22u;
    return number == 0x157u || number == 0x151u || number == 0xd9u || number == 0x15eu || number == 0x149u || number == 0x156u;
}

// What is left of the sun. As hit_open: `at` the traced pixel, `p`, `n` its point, from the camera, and its normal, `kinds` the first word of
// its record, `mirror` the glass' normal, `way` from the camera to the glass, `t` from there to the point. `sun`: towards its middle.
float sun_march(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, Told told, Same records, int2 at,
                float3 p, float3 n, uint kinds, float3 mirror, float3 way, float3 dir, float t, float3 sun, float noise, Relief relief, float own_relief)
{
    // The camera behind the glass, and its picture: a point's place in it, in traced pixels from the middle, is (dot with right, dot with down) / dot with ahead.
    float3 ahead = normalize(float3(g.c1.z, g.c2.y, g.c3)), right = float3(g.c1.x, g.c1.w, g.c2.z), down = -float3(g.c1.y, g.c2.x, g.c2.w);
    ahead = reflect(ahead, mirror);
    right = reflect(right, mirror) * (0.5f * g.here.x / dot(right, right));
    down = reflect(down, mirror) * (0.5f * g.here.y / dot(down, down));
    float3 from = dir * (length(way) + t), behind = p - from;
    float z = dot(from, ahead);
    if (!(z > 0.05f))
        return 1.0f;
    float2 own = float2(dot(from, right), dot(from, down)) / z;
    // (the street's march begins on the ground's relief: nearer to that camera, at the same place of its picture)
    own_relief = min(own_relief, 0.9f * z);
    from *= 1.0f - own_relief / z;
    z -= own_relief;

    bool person = (kinds & 3u) == 1u;
    float q = saturate(2.0f * saturate((z - 75.0f) * 0.1f) - 1.0f);
    person = person && q == 0.0f;
    float reach = max(z, 2.5f) * (MARCH_LENGTH.x + MARCH_LENGTH.y * q), thin = MARCH_THIN.x + MARCH_THIN.y * q;
    float thin_leaf = MARCH_THIN_LEAF.x + MARCH_THIN_LEAF.y * q, takes_leaf = sqrt(MARCH_TAKES_LEAF.x + MARCH_TAKES_LEAF.y * q), count = 32.0f, grow = 1.25f;
    reach = q == 0.0f ? min(8.0f, reach) : 8.0f + q * (reach * (1.0f + 0.65f * q) - 8.0f);
    if (person)
    {
        reach = min(0.2f, 0.0784615f * max(z, 0.4f));                               // +0xb4
        thin = thin_leaf = 0.925f;                                                  // +0xb8, +0xf8
        takes_leaf = 0.70710678f;                                                   // +0x98
        count = 6.0f;
        grow = 1.15f;
    }

    from += n * (MARCH_BIAS * z);
    float3 to = from + sun * reach;
    float deep = dot(to, ahead);
    if (!(deep > 0.0f))
        return 1.0f;
    float near_ = 1.0f / dot(from, ahead), near_step = (1.0f / deep - near_) / count;
    float2 step_ = (float2(dot(to, right), dot(to, down)) / deep - own) / count;
    float first = 1.0f / max(length(step_ * g.full / g.here.xy), 1e-6f);            // (one pixel of the full picture)
    float2 place = own + step_ * first;
    near_ += near_step * first;

    float left = 1.0f;
    for (uint k = 0u; k < MARCH_STEPS; ++k)
    {
        float2 look = place + step_ * noise;
        float ray = near_ + near_step * noise;                                      // 1 / depth of the way there
        int2 beside = at + int2(floor(look - own + 0.5f));
        if (any(beside < 0) || any(float2(beside) >= g.here.xy))
            break;                                                                  // off the picture, and so is the rest of the way
        float3 met;
        if (glass_met(g, ray_words, distances, hits, beside, met))
        {
            met -= behind;
            float deep_there = dot(met, ahead), seen = 1.0f / max(deep_there, 1e-6f), stands = seen;
            stands = 1.0f / max(deep_there - relief_beside(relief, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT), met,
                                                           deep_there, ray, min(thin, thin_leaf)), 1e-6f);
            // (nearer than the way by a leaf's or by anything's thickness, and seen where the camera behind this glass has it: hit_open)
            if (ray <= stands && ray > min(thin, thin_leaf) * stands && length(float2(dot(met, right), dot(met, down)) * seen - look) < 1.5f)
            {
                bool leaf = march_leaf(told, records, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT));
                if (ray > (leaf ? thin_leaf : thin) * stands && (leaf || k < 4u || q > noise)
                    && !march_paint(told, records, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT)))
                    left *= 1.0f - (leaf ? takes_leaf : MARCH_TAKES);
            }
        }
        place += step_;
        near_ += near_step;
        step_ *= grow;
        near_step *= grow;
    }
    uint like = kinds & 7u;                                                         // (3 plants, 4 ground)
    return dot(n, sun) > 0.0f ? left : lerp(1.0f, left, saturate(z * (like == 3u || like == 4u ? MARCH_TURNED_PLANT : MARCH_TURNED)));
}
