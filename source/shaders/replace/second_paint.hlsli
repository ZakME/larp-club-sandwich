// second_paint.hlsli: the colour a car's part has before the light, where a second ray met it. Its record's picture is no colour but the
// paint's mask: red the wear, green where on its ramp the paint is, blue nothing. The colour comes from the title's lists of paints, as
// standard_vehicle_2lyr has it (6ace57acce2ee761, 0x2700-0x3190, 0x6238-0x65b0, 0x6ef8-0x71a8); the other programs of cars have the same
// at other places. Told by the host: where the two lists are (crates/larp-gpu/src/mirror.rs, words::PAINT).
//
// - The car's own list (its object's +48): element 256 is the first of its paints, element n (n < 256) which paint region n takes; the
//   region is the fourth byte of the vertices' first colour.
// - A paint (100 bytes) has three layers (76 bytes each) in the other list: the paint, what is under it, what is worn. A layer has its
//   colour (+16), or all three 0 and then a place in the ramps: row and picture of an array (+20).
// - Pearl and the like: three colours over the ramp (the paint's bit 28); a ramp by height on the car (bit 27) is taken by the mask as others.
// - The mask turns the paint's strength up or down about its middle, by two bytes of the layer's +28.
// - Stickers (liveries, prints, stripes) lie over it: second_stickers below.
// Not here: dirt, wear and what is under the paint. A clean car has none of them.

static const uint PAINT_PLACES = 2976u;                                             // mirror.rs, words::PAINT, in bytes
static const uint PAINT_FIRST = 256u, PAINT_BYTES = 100u, LAYER_BYTES = 76u;

// Where a car's program has its ramps among its pictures and the picture's own share of the colour in its constants, in bytes; ramps 0: no paint.
// (0x15 and 0x3a had the program of 0x1 too; larp-hle gives them to other materials, rtultra/paint.rs, MOVED.)
// (0xb6 lamps and 0xbf plates do have their colour in the record's picture.)
uint2 paint_of(uint number)
{
    switch (number)
    {
    case 0x1u: case 0x5u: case 0x91u: case 0xbau: case 0x108u: case 0x12cu:
        return uint2(32u, 0xd0u);
    case 0xccu:                                                                     // loose reflectors (96e336324f993687, 0x247c)
        return uint2(32u, 0xe0u);
    case 0x28u: case 0x9cu:                                                         // brake discs, wheels
        return uint2(32u, 0xc4u);
    case 0xau: case 0x13du: case 0x14eu:                                            // loose parts, the inside
        return uint2(28u, 0xd0u);
    }
    return 0u;
}

float3 paint_bytes(uint w) { return float3(w & 255u, (w >> 8u) & 255u, (w >> 16u) & 255u) / 255.0f; }

// The prints on a car's paint, up to two over each other (2bf91065944bcff4, 0x42e0-0x4c90; words from its listing, sizes from the running
// game's descriptions of the buffers). The object's +12 is a list of 256 times 16 bytes, by the fourth byte of the vertices' second colour:
// the low halves of +0 and, over it, of +8 are rows (64 bytes) of the title's list of stickers (table entry 0x5a0), 0 none. A row:
// +0  byte 0: which of the four sets of texture places, byte 1: 0 where the paint shines through it whole (0x4784, 0x4c8c); +4 to +15: six halves, where on them the picture lies (outside of it there is none);
// +36 the picture; +48 not 0: the picture is a mask for three colours, +20, +24, +28 (the fourth byte how much of each), else its own colour;
// +32 how bright each of the three is laid on, by bytes; that is for the highlight only and not taken here.
// Not here: the row a moving thing's texture places are turned by (v63 there), and an object without a list of its own.
void second_stickers(uint stickers, uint globals, uint object, Lane streams, uint first, uint3 v, float3 part, float covers, inout float3 base)
{
    Same objects = same_of(table_entry(globals, 0x20u));
    uint4 own = same_words4(objects, 68u * object + 4u);                            // +4, +8, +12, +16
    if (stickers == 0u || own.z == 0u || (own.w & 0x1000u) != 0u)
        return;
    uint stream = lane_word(streams, 48u);
    uint at = 16u * (lane_word(streams, first * ((stream >> 3u) & 60u) + ((stream >> 7u) & 0x1fffffcu)) >> 24u);
    Lane places = lane_of(own.z);
    Same rows = same_of(stickers);
    [loop] for (uint k = 0u; k < 2u; ++k)
    {
        uint row = 64u * (lane_word(places, at + 8u * k) & 0xffffu);
        if (row == 0u)
            continue;
        uint4 head = same_words4(rows, row);
        uint set = head.x & 255u, picture = same_word(rows, row + 36u);
        uint places_at = set == 1u ? 12u : (set < 3u ? 16u : (set == 3u ? 56u : 60u));
        float2 uv = layers_uv(streams, places_at, v, part);
        float4 turn = f16tof32(uint4(head.z, head.z >> 16u, head.w, head.w >> 16u));
        uv = float2(dot(uv, turn.xy), dot(uv, turn.zw)) + f16tof32(uint2(head.y, head.y >> 16u));
        if (picture == 0u || !(all(uv > 0.0f) && all(uv < 1.0f)))
            continue;
        // (`covers` is the first set's: the sticker's own by how much of its picture the triangle has against that)
        float2 a = layers_uv(streams, places_at, v, float3(1.0f, 0.0f, 0.0f)), b = layers_uv(streams, places_at, v, float3(0.0f, 1.0f, 0.0f)) - a,
               d = layers_uv(streams, places_at, v, float3(0.0f, 0.0f, 1.0f)) - a;
        float2 a0 = layers_uv(streams, 12u, v, float3(1.0f, 0.0f, 0.0f)), b0 = layers_uv(streams, 12u, v, float3(0.0f, 1.0f, 0.0f)) - a0,
               d0 = layers_uv(streams, 12u, v, float3(0.0f, 0.0f, 1.0f)) - a0;
        float first_has = abs(b0.x * d0.y - b0.y * d0.x), has = abs((b.x * d.y - b.y * d.x) * (turn.x * turn.w - turn.y * turn.z));
        float4 c = layers_picture(picture, uv, first_has > 0.0f ? covers * sqrt(has / first_has) : 0.0f);
        if (asfloat(same_word(rows, row + 48u)) == 0.0f)
            c.xyz *= c.w;
        else
        {
            uint3 w = uint3(same_word(rows, row + 20u), same_words2(rows, row + 24u));
            float3 much = c.xyz * float3(w >> 24u) / 255.0f;
            c = saturate(float4(paint_bytes(w.x) * much.x + paint_bytes(w.y) * much.y + paint_bytes(w.z) * much.z, much.x + much.y + much.z) * c.w);
        }
        base = saturate(base * ((head.x & 0xff00u) != 0u ? 1.0f - c.w : 1.0f) + c.xyz * c.w);                                   // (the title has the alpha twice: 0x455c and 0x4738)
    }
}

// As second_layers; `turned`: the triangle's corners were turned about for its other side. False where it is no paint or the host did not tell.
bool second_paint(uint tag, Told_places places, uint globals, Same records, uint at, uint word, uint object, Lane streams, uint3 v, bool turned, float2 b, float2 covers, inout float3 base)
{
    uint2 of = paint_of(word >> 22u);
    if (of.x == 0u || places.constants == 0u || object == NO_OBJECT)
        return false;
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint3 lists = WaveReadLaneFirst(words.Load3(PAINT_PLACES + 16u * (tag & 15u)));   // (the third: the stickers)
    uint own = same_word(same_of(table_entry(globals, 0x20u)), 68u * object + 48u);
    if (lists.x == 0u || lists.y == 0u || own == 0u)                                // (0: the title's list for all, which the pass does not have)
        return false;
    Same constants = same_of(places.constants), paints = same_of(lists.x), layers = same_of(lists.y);
    uint c = same_word(records, at + 96u), t = same_word(records, at + 64u);

    // Which paint.
    Lane car = lane_of(own);
    uint stream = lane_word(streams, 4u), first = turned ? v.z : v.x;
    uint region = lane_word(streams, first * ((stream >> 3u) & 60u) + ((stream >> 7u) & 0x1fffffcu)) >> 24u;
    region = lane_word(car, 4u * region);
    uint paint = lane_word(car, 4u * PAINT_FIRST) + (region < 256u ? region : 0u);
    uint flags = same_word(paints, PAINT_BYTES * paint + 48u), layer = LAYER_BYTES * 3u * paint;

    // Its mask.
    float3 part = float3(1.0f - b.x - b.y, b);
    bool uv0 = same_word(constants, c + 20u) == 0x3f800000u;
    float3 mask = layers_picture(same_word(constants, t), layers_uv(streams, uv0 ? 12u : 16u, v, part), uv0 ? covers.x : covers.y).xyz;
    float x = saturate(mask.y);

    // The colour.
    uint3 l = uint3(same_word(layers, layer + 4u), same_words2(layers, layer + 16u));
    float3 colour = paint_bytes(l.y);
    float ramp = all(colour == 0.0f) ? 1.0f : 0.0f;
    if ((flags & 0x10000000u) != 0u)
        colour = paint_bytes(l.x) * saturate(1.0f - 2.0f * x) + paint_bytes(same_word(layers, layer + LAYER_BYTES + 4u)) * saturate(1.0f - 2.0f * abs(x - 0.5f))
               + paint_bytes(same_word(layers, layer + 2u * LAYER_BYTES + 4u)) * saturate(2.0f * x - 1.0f);
    if (ramp != 0.0f)
    {
        Texture2DArray<float4> ramps = ResourceDescriptorHeap[NonUniformResourceIndex(sun_leaf_slot(same_word(constants, t + of.x)))];
        colour = ramps.SampleLevel(clamp_sampler, float3(x, (float(l.z & 255u) + 0.5f) / 256.0f, float((l.z >> 8u) & 255u)), 0.0f).xyz;
    }
    colour = lerp(colour, mask, asfloat(same_word(constants, c + of.y)));
    uint matt = same_word(layers, layer + 72u);                                     // (0x6c00-0x6c40)
    if ((matt & 255u) > 2u)
        colour *= float((matt >> 8u) & 255u) / 255.0f;

    // The mask's turn: hue as it is, more white or more black.
    float s = 2.0f * (mask.y - 0.5f) * (1.0f - ramp);
    uint by = same_word(layers, layer + 28u);
    float f = 1.0f - saturate(abs(s)) * float((by >> (s >= 0.0f ? 24u : 16u)) & 255u) / 255.0f;
    float most = max(colour.x, max(colour.y, colour.z)), least = min(colour.x, min(colour.y, colour.z)), deep = most > 0.0f ? (most - least) / most : 0.0f;
    float3 hue = most > least ? (colour - least) / (most - least) : float3(1.0f, 0.0f, 0.0f);
    if (s >= 0.0f)
    {
        most = 1.0f - f * (1.0f - most);
        deep *= f;
    }
    else
    {
        most *= f;
        deep = 1.0f - f * (1.0f - deep);
    }
    base = saturate(most * (1.0f + deep * (hue - 1.0f)));
    if ((ud[0].z & 256u) == 0u)                                                    // (a test bit)
        second_stickers(lists.z, globals, object, streams, first, v, part, covers.x, base);
    return true;
}
