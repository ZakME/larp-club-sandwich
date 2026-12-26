// second_tint.hlsli: the colour a second ray's hit has before the light. It needs the host's word of where the materials' constants are and
// of each program's place in them (crates/larp-gpu/src/mirror.rs), and leaves the bare picture without it.
//
// Many things of the title have a light grey picture and take their colour from a palette: the vertices name the column, the thing its row
// (d43289c11944a7a1, 0x1fb8-0x2790; prop_batch_dirt 06989306fb3b54c2 and prop_batch_lod d5ef4f2bb16d9fa3 have the same at other places).
// A mask in the picture's fourth channel's place holds it back or puts a second colour there. The host tells the place by the program's
// number, for those that work it out this way (mirror.rs, TINTS). Not here: the layers of dirt, and how much of the colour is a metal's.

static const uint TOLD_PLACES = 672u, TINT_PLACES = 1952u;                          // mirror.rs, words::GLOW and TINTS, in bytes

struct Told_places { uint constants, glows, rows; };                                // slots of the view heap, or 0
Told_places told_places(uint tag)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint3 s = WaveReadLaneFirst(words.Load3(TOLD_PLACES + 16u * (tag & 15u)));
    Told_places t;
    t.constants = s.x;
    t.glows = s.y;
    t.rows = s.z;
    return t;
}
uint told_byte(uint first, uint number)
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    return (words.Load(first + (number & ~3u)) >> (8u * (number & 3u))) & 255u;
}

float tint_smooth(float x) { return x * x * (3.0f - 2.0f * x); }
float3 tint_linear(float3 c) { return float3(c.x > 0.04045f ? pow((c.x + 0.055f) / 1.055f, 2.4f) : c.x / 12.92f, c.y > 0.04045f ? pow((c.y + 0.055f) / 1.055f, 2.4f) : c.y / 12.92f,
                                            c.z > 0.04045f ? pow((c.z + 0.055f) / 1.055f, 2.4f) : c.z / 12.92f); }

// `at`: the hit's geometry record, `word` its first dword; `number`: which of a batch it is (the last ten bits of its instance's +48);
// `uv`, `covers`: as for its picture; `base`: that picture's colour.
float3 second_tint(Told_places places, uint globals, Same records, uint at, uint word, uint object, uint number, Lane streams, uint3 v, float2 b, float2 uv, float covers, float3 base)
{
    uint told = told_byte(TINT_PLACES, word >> 22u);
    if (told == 0u || places.constants == 0u)
        return base;
    Same constants = same_of(places.constants);
    uint c = same_word(records, at + 96u), t = same_word(records, at + 64u);

    // The row.
    uint row = 0u;
    if ((told & 128u) != 0u)
    {
        uint list = same_word(records, at + 56u), entry = 64u * number + 52u;
        if (list == 0xffffffffu)
            return base;                                                            // (by the object then, in a list the pass does not have)
        uint w = (list >> 31u) != 0u ? same_word(constants, (list & 0x7fffffffu) + entry) : lane_word(lane_of(list), entry);
        row = (w >> 31u) != 0u ? 0u : w >> 24u;
    }
    else
    {
        if (places.rows == 0u || object == NO_OBJECT)
            return base;
        uint data = same_word(same_of(table_entry(globals, 0x20u)), 68u * object + 20u);
        float own = asfloat(same_word(same_of(places.rows), 4u * (same_word(same_of(table_entry(globals, 0x5c0u)), 48u * data) & 0xffffu)));
        row = uint(max(own < 0.0f ? asfloat(same_word(constants, c)) : own, 0.0f));
    }

    // The palette. The last three bits of its width say how long a row is.
    Texture1D<float4> palette = ResourceDescriptorHeap[NonUniformResourceIndex(sun_leaf_slot(same_word(constants, t + 8u)))];
    uint width, levels;
    palette.GetDimensions(0u, width, levels);
    uint across = 256u >> (width & 7u), rows = width >> (8u - (width & 7u));
    if (rows == 0u)
        return base;
    uint first = min(row, rows - 1u) * across;
    uint stream = lane_word(streams, 4u), stride = (stream >> 3u) & 60u, from = (stream >> 7u) & 0x1fffffcu;
    uint3 column = uint3(lane_word(streams, v.x * stride + from), lane_word(streams, v.y * stride + from), lane_word(streams, v.z * stride + from)) >> 16u & 255u;
    float3 tint = palette.Load(int2(first + column.x, 0)).xyz * (1.0f - b.x - b.y) + palette.Load(int2(first + column.y, 0)).xyz * b.x
                + palette.Load(int2(first + column.z, 0)).xyz * b.y;

    // The mask. (The second colour is three floats behind the two, not across a line of 16 bytes.)
    uint mask_at = c + 4u * (told & 127u), colour_at = mask_at + 8u;
    if ((4u * (told & 127u) + 8u) % 16u > 4u)
        colour_at = c + ((4u * (told & 127u) + 23u) & ~15u);
    float2 k = asfloat(same_words2(constants, mask_at));
    float held = 0.0f;
    if (k.x != 0.0f)
    {
        uint image = sun_leaf_slot(same_word(constants, t + 4u));
        held = k.x * (1.0f - sun_leaf_tex(NonUniformResourceIndex(image)).SampleLevel(leaf_sampler, uv - floor(uv), picture_level(image, covers)).w);
    }
    tint = 1.0f + lerp(1.0f - held, tint_smooth(saturate(2.0f - 2.0f * held)), k.y) * (tint - 1.0f);
    if (k.y != 0.0f)
        tint = lerp(tint, tint_linear(asfloat(same_words3(constants, colour_at))), k.y * tint_smooth(saturate(1.0f - 2.0f * held)));
    return saturate(tint * base);
}
