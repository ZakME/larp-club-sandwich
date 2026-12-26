// second_layers.hlsli: the colour of a thing whose material has two layers, before the light: standard_2lyr, _pxm and _interior (0xefa55e3,
// 5ececdeb, 9aa61fc9; the walls of most houses). Its record's picture is the first layer alone, light grey, and most of its colour comes
// from the palette (second_tint.hlsli says how that is laid out). As the title has it (9a6eb0b35e956927, 0x20ac-0x31dc):
// - each layer: its picture x (1 + strong x held x (palette - 1)); the first takes the palette's column by the first colour's third byte
//   from the thing's own row, or the column by the second colour's fourth byte from the row after it, and so does the second layer;
// - which layer: the second colour's first byte and a mask, sharpened.
// Needs the host's word of where the constants are, as the tint does. Not here: the dirt over both (at most a few tenths darker) and the
// object's own share of wet and worn, which the pass does not have: taken as the materials have it.

struct Layers { uint uv0, tint0, strong0, uv1, wide1, tint1, strong1, mask_uv, turned, mask, held, cut; uint colour1, held1, held0, picture; };
bool layers_of(uint number, out Layers l)                                           // places in the constants and among the pictures, in bytes
{
    l = (Layers)0;
    if (number == 98u)
    {
        Layers a = { 20u, 52u, 16u, 72u, 80u, 108u, 68u, 116u, 120u, 128u, 256u, 276u, 16u, 20u, 28u, 44u };
        l = a;
    }
    else if (number == 36u)
    {
        Layers a = { 20u, 60u, 16u, 80u, 84u, 120u, 76u, 128u, 132u, 144u, 256u, 276u, 16u, 20u, 28u, 44u };
        l = a;
    }
    else if (number == 220u)
    {
        Layers a = { 28u, 60u, 24u, 84u, 88u, 116u, 80u, 120u, 124u, 128u, 236u, 256u, 20u, 24u, 36u, 60u };
        l = a;
    }
#if PARTS & 16                                                                     // the first half stays as it is: ground_colour.hlsli says why
    else if (number == 321u)                                                        // standard_2lyr_ground (44dfb4c9f4f58355, 0x20a8-0x3268)
    {
        Layers a = { 20u, 52u, 16u, 72u, 80u, 108u, 68u, 116u, 120u, 128u, 236u, 256u, 16u, 20u, 28u, 44u };
        l = a;
    }
    else if (number == 325u)                                                        // standard_2lyr_pxm_ground (8c9910d177e922b6)
    {
        Layers a = { 20u, 60u, 16u, 80u, 84u, 120u, 76u, 128u, 132u, 144u, 256u, 276u, 16u, 20u, 28u, 44u };
        l = a;
    }
#endif
    return l.mask != 0u;
}

float2 layers_uv(Lane streams, uint at, uint3 v, float3 part)
{
    uint stream = lane_word(streams, at), stride = (stream >> 3u) & 60u, first = (stream >> 7u) & 0x1fffffcu;
    bool floats = (stream & 15u) == 2u;
    float scale = floats ? 0.0f : asfloat(lane_word(streams, 124u));
    return lane_uv(streams, v.x * stride + first, floats, scale) * part.x + lane_uv(streams, v.y * stride + first, floats, scale) * part.y
         + lane_uv(streams, v.z * stride + first, floats, scale) * part.z;
}
float4 layers_picture(uint slot, float2 uv, float covers)
{
    uint image = sun_leaf_slot(slot);
    return sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv - floor(uv), picture_level(image, covers));
}
float3 layers_tint(uint palette_at, float3 columns, uint row, float3 part)          // columns: the three corners'
{
    Texture1D<float4> palette = ResourceDescriptorHeap[NonUniformResourceIndex(palette_at)];
    uint width, levels;
    palette.GetDimensions(0u, width, levels);
    uint across = 256u >> (width & 7u), rows = width >> (8u - (width & 7u));
    if (rows == 0u)
        return 1.0f;
    uint3 at = min(row, rows - 1u) * across + uint3(columns);
    return palette.Load(int2(at.x, 0)).xyz * part.x + palette.Load(int2(at.y, 0)).xyz * part.y + palette.Load(int2(at.z, 0)).xyz * part.z;
}

// As second_tint; false where the thing has no two layers or the host did not tell.
bool second_layers(Told_places places, uint globals, Same records, uint at, uint word, uint object, Lane streams, uint3 v, float2 b, float2 covers, inout float3 base)
{
    Layers l;
    if (!layers_of(word >> 22u, l) || places.constants == 0u || places.rows == 0u || object == NO_OBJECT)
        return false;
    Same constants = same_of(places.constants);
    uint c = same_word(records, at + 96u), t = same_word(records, at + 64u);
    float3 part = float3(1.0f - b.x - b.y, b);
    float2 uv0 = layers_uv(streams, 12u, v, part), uv1 = layers_uv(streams, 16u, v, part);

    // The two colours' bytes.
    uint sa = lane_word(streams, 4u), sb = lane_word(streams, 48u);
    uint3 fa = v * ((sa >> 3u) & 60u) + ((sa >> 7u) & 0x1fffffcu), fb = v * ((sb >> 3u) & 60u) + ((sb >> 7u) & 0x1fffffcu);
    uint3 first = uint3(lane_word(streams, fa.x), lane_word(streams, fa.y), lane_word(streams, fa.z));
    uint3 second = uint3(lane_word(streams, fb.x), lane_word(streams, fb.y), lane_word(streams, fb.z));

    uint data = same_word(same_of(table_entry(globals, 0x20u)), 68u * object + 20u);
    float own = asfloat(same_word(same_of(places.rows), 4u * (same_word(same_of(table_entry(globals, 0x5c0u)), 48u * data) & 0xffffu)));
    uint row = uint(max(own < 0.0f ? asfloat(same_word(constants, c)) : own, 0.0f));
    uint palette = sun_leaf_slot(same_word(constants, t + 4u));
    float3 a = layers_tint(palette, float3((first >> 16u) & 255u), row, part), z = layers_tint(palette, float3(second >> 24u), row + 1u, part);

#define LAYERS_NUMBER(o) asfloat(same_word(constants, c + (o)))
    float held = LAYERS_NUMBER(l.held);
    float2 near_uv = LAYERS_NUMBER(l.uv0) == 1.0f ? uv0 : uv1, far_uv = LAYERS_NUMBER(l.uv1) == 1.0f ? uv0 : uv1;
    float2 mask_uv = LAYERS_NUMBER(l.mask_uv) == 1.0f ? uv0 : uv1, scale = asfloat(same_words2(constants, c + l.wide1));
    float near_covers = LAYERS_NUMBER(l.uv0) == 1.0f ? covers.x : covers.y, mask_covers = LAYERS_NUMBER(l.mask_uv) == 1.0f ? covers.x : covers.y;
    float far_covers = (LAYERS_NUMBER(l.uv1) == 1.0f ? covers.x : covers.y) * sqrt(abs(scale.x * scale.y));
    far_uv = float2(scale.x * far_uv.x, 1.0f - scale.y * (1.0f - far_uv.y));

    float strong = LAYERS_NUMBER(l.strong0) * (1.0f - held * (1.0f - layers_picture(same_word(constants, t + l.held0), near_uv, near_covers).w));
    float3 colour = saturate(layers_picture(same_word(constants, t), near_uv, near_covers).xyz * (1.0f + strong * ((LAYERS_NUMBER(l.tint0) < 1.1f ? a : z) - 1.0f)));

    // How much of the second.
    float4 k = asfloat(same_words4(constants, c + l.mask)), s = asfloat(same_words4(constants, c + l.mask + 16u));
    float masked = dot(layers_picture(same_word(constants, t + l.picture), mask_uv, mask_covers), k);
    if (LAYERS_NUMBER(l.turned) != 0.0f)
        masked = 1.0f - masked;
    float much = dot(float3(second & 255u), part) / 255.0f;
    much = saturate(much + much * masked);
    float sharp = 1.0f / max(0.001f, s.x * s.x);
    much = saturate(much / max(0.01f, sharp + (1.0f - sharp) * much));
    much = saturate(much * (s.y < 0.0f ? 1.0f : min(s.z, 3.0f)) + s.w);
    if (much > 0.0f)
    {
        float4 other = layers_picture(same_word(constants, t + l.colour1), far_uv, far_covers);
        if (LAYERS_NUMBER(l.cut) != 0.0f)
            much *= other.w;
        strong = LAYERS_NUMBER(l.strong1) * (1.0f - held * (1.0f - layers_picture(same_word(constants, t + l.held1), far_uv, far_covers).w));
        colour = lerp(colour, saturate(other.xyz * (1.0f + strong * ((LAYERS_NUMBER(l.tint1) < 1.1f ? a : z) - 1.0f))), much);
    }
#undef LAYERS_NUMBER
    base = saturate(colour);
    return true;
}
