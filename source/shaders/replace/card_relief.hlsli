// card_relief.hlsli: the depth that the street gives a far plant's stand-in, for what a sharp reflection shows. Included by the sun ray pass of
// the reflections (0873f80dd84a3c5c); its fifth program (PARTS 32) alone uses it, by day.
//
// In the street a far plant is one card that turns to the camera, with a picture out of 8 x 8 views round the plant. The picture's first channel says
// how deep in the crown each texel stands, and the pixel program writes that into the depth: PS_Octa (7115e46a79c78f98, 0x2d0-0x348, 0xc88-0xcfc)
//     depth = the plane through the middle + 2 R (x - 0.5)          x 0: R nearer, 1: R farther
// R is half the plant's HEIGHT, for a slim palm twice its half width (VS_OctaWind b3ba0ef9ee352720, 0x1dc8-0x1e20: the scale along the up axis).
// So its crown has leaves in front of leaves, and the sun's ray and the short march after it (contact.hlsli) take a good part of its sun.
// The rays meet another stand-in of the same plant, two flat cards that cross in its middle (billboard_nobump, number 118, record +4 bit 4), with the
// same picture, seen from the side the ray comes from (hit program f45c13ba780b8d00). Flat, nothing of it stands before anything.
//
// Here such a hit goes to where the picture says the leaf is: off the card, along its normal, R (1 - 2 x) towards the ray. (Measured at 122 and 141 m,
// the channel made visible in the glass: the street's depth fits it with a correlation of .66 and .75, the bare card's with .32 and .21.)
// The cards are one mesh for all plants, 1 to each side of its middle, 12 x 12 fields of two triangles, and the instance's rows make it the plant's
// size. (Read in the hit program: the field, the corner and the place in the picture out of the triangle's number; measured on 25,000 hits: the
// hits lie on the instance's planes y = 0 for card 0 and x = 0 for card 1, with x or y = 2 r - 1 and z = 1 - 2 v, to 0.0002 of it.)
//
// Left out: the street mixes the three nearest views, here it is the one the hit program shows. A model whose up is not z (byte 2 of the
// flags in its row, 0 or 1) has another order in its picture; none was seen, and the row is not in a table of this pass.
//
// Needs second_ray.hlsli before it.

static const uint CARD_NUMBER = 118u;

// Whether a hit (its second and third word) is on such a card: card_relief's own test, with the fewest reads.
bool card_met(Told told, uint globals, uint which, uint corner)
{
    uint list = (corner & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (which == 0u || corner < 0x80000000u || list == 0u)
        return false;
    uint part = lane_own_word(same_of(list), 64u * (which >> 17u) + 52u);
    uint4 head = same_words4(same_of(table_entry(globals, 0x240u)), 116u * (((part & 0xffffffu) + (which & 0x3ffu)) & 0x3fffu));
    return head.x >> 22u == CARD_NUMBER && (head.y & 0x30u) == 0x10u && head.w <= 1u;
}

// How far the leaf stands from the flat hit, in the world (`dir`: the ray's way; `wide`: a pixel's width there, in metres). False: no such card.
bool card_relief(Told told, uint globals, uint3 hit, float3 dir, float wide, out float3 off)
{
    off = 0.0f;
    uint list = (hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (hit.y == 0u || hit.z < 0x80000000u || list == 0u)
        return false;
    Same its = same_of(list);
    ByteAddressBuffer instances = sun_leaf_raw(NonUniformResourceIndex(its.slot));
    uint instance = its.first + 64u * (hit.y >> 17u);
    uint2 last = instances.Load2(instance + 48u);
    uint4 head = same_words4(same_of(table_entry(globals, 0x240u)), 116u * (((last.y & 0xffffffu) + (hit.y & 0x3ffu)) & 0x3fffu));
    if (head.x >> 22u != CARD_NUMBER || (head.y & 0x30u) != 0x10u || head.w > 1u)
        return false;

    // The place in the picture, as the hit program has it.
    uint triangle_ = (hit.z >> 11u) & 0x1ffffu, column = (triangle_ >> 1u) % 12u, row = triangle_ / 24u;
    bool odd = (triangle_ & 1u) != 0u, front = (hit.z & 0x40000000u) != 0u;
    float2 b = float2(hit.z & 0x7ffu, (hit.x >> 16u) & 0x7ffu) / 2047.0f;                           // (the second corner's share, the third's)
    float2 at = float2(column, row) + (odd ? float2(1.0f - b.y, b.x + b.y) : float2(b.x, b.y));     // (column, row)
    float2 uv = saturate(float2(front ? 1.0f - at.y / 12.0f : at.y / 12.0f, 1.0f - at.x / 12.0f));
    uint2 view = head.w == 0u ? (front ? uint2(7u, 7u) : uint2(0u, 0u)) : (front ? uint2(0u, 7u) : uint2(7u, 0u));

    // The card's normal, as long as half the plant is high; and how wide it is.
    float3x3 frame = asfloat(uint3x3(instances.Load3(instance), instances.Load3(instance + 16u), instances.Load3(instance + 32u)));
    float3 across = head.w == 0u ? float3(frame[0].y, frame[1].y, frame[2].y) : float3(frame[0].x, frame[1].x, frame[2].x);
    float half_width = max(length(across), 1e-3f);
    across *= length(float3(frame[0].z, frame[1].z, frame[2].z)) / (dot(across, dir) > 0.0f ? -half_width : half_width);

    uint image = sun_leaf_slot(same_word(same_of(table_entry(globals, 0x20u)), 68u * ((last.x >> 10u) & 0x3fffu) + 48u)), w, h;
    Texture2D<float4> picture = sun_leaf_tex(NonUniformResourceIndex(image));
    picture.GetDimensions(w, h);
    float level = max(0.0f, log2(wide * float(w) / (16.0f * half_width)));          // (8 views of 2 R each across it)
    float2 inside = clamp(uv, 4.0f * exp2(level) / float(max(w, 1u)), 1.0f - 4.0f * exp2(level) / float(max(w, 1u)));   // (not into the next view)
    float2 seen = picture.SampleLevel(leaf_sampler, (inside + float2(view)) / 8.0f, level).xy;
    if (!(seen.y > 0.0f))
        return true;                                                                // (a clear texel has no depth: the plane)
    off = across * (1.0f - 2.0f * seen.x);
    return true;
}
