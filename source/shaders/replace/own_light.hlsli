// own_light.hlsli: the light of its own a second ray's hit has: signs, lamps' glass, lit panels. It needs the host's word of where the
// materials' constants and the objects' brightness are (crates/larp-gpu/src/mirror.rs), and gives nothing without it.
//
// As the title's hit program standard_emissive_layer (58a085bb8210cccc) works it out, 0x1cb8-0x2a00 and 0xedfc; the others that count have
// the same block at another place, which the host tells by the program's number. A lit window with a room behind it, the lamps drawn many at
// a time and moving signs have other blocks: they are left dark. Left out too: the slide of a moving picture (hit table +0x5e0).

static const uint GLOW_PLACES = 928u;                                               // crates/larp-gpu/src/mirror.rs, words::PLACES, in bytes

float3 glow_bytes(uint w) { return float3(w & 255u, (w >> 8u) & 255u, (w >> 16u) & 255u) / 255.0f; }
float3 glow_picture(uint slot, float2 uv) { return sun_leaf_tex(NonUniformResourceIndex(sun_leaf_slot(slot))).SampleLevel(leaf_sampler, uv - floor(uv), 0.0f).xyz; }

// `at`: the hit's geometry record; `word`: its first dword; `v`, `b`: the triangle's corners and the place in it; `base`: its colour;
// `facing`: how far the vertices' normal looks along the ray back.
float3 own_light(Around a, Told_places places, uint globals, Same records, uint at, uint word, uint object, Lane streams, uint3 v, float2 b, float3 base, float facing)
{
    uint place = 4u * told_byte(GLOW_PLACES, word >> 22u);
    if (place == 0u || object == NO_OBJECT)
        return 0.0f;
    if (places.constants == 0u || places.glows == 0u)
        return 0.0f;
    Same constants = same_of(places.constants), glows = same_of(places.glows);
    uint c = same_word(records, at + 96u) + place, t = same_word(records, at + 64u);
    uint4 c0 = same_words4(constants, c);                                           // +4, +8: how strong, by night and by day; +12: colour
    uint3 c12 = same_words3(constants, c + 12u), power = same_words3(constants, c + 60u);
    float2 turn = asfloat(same_words2(constants, c + 32u));
    float tint = asfloat(same_word(constants, c + 24u)), second = asfloat(same_word(constants, c + 44u)), edge = asfloat(same_word(constants, c + 56u));

    float strong = asfloat(c0.y);
    if (asfloat(c0.z) >= 0.0f)
        strong = lerp(strong, asfloat(c0.z), asfloat(same_word(same_of(table_entry(globals, 0x380u)), 0x628u)));

    // Its picture, by the first or the second uv as they are in the streams; the vertices' colour.
    float3 part = float3(1.0f - b.x - b.y, b);
    uint stream = lane_word(streams, round(second) != 0.0f ? 16u : 12u), stride = (stream >> 3u) & 60u, first = (stream >> 7u) & 0x1fffffcu;
    bool floats = (stream & 15u) == 2u;
    float scale = floats ? 0.0f : asfloat(lane_word(streams, 124u));
    float2 uv = lane_uv(streams, v.x * stride + first, floats, scale) * part.x + lane_uv(streams, v.y * stride + first, floats, scale) * part.y
              + lane_uv(streams, v.z * stride + first, floats, scale) * part.z;
    uv = float2(turn.x * uv.x - turn.y * uv.y, turn.x * uv.y + turn.y * uv.x);
    stream = lane_word(streams, 48u);
    stride = (stream >> 3u) & 60u;
    first = (stream >> 7u) & 0x1fffffcu;
    float3 colour = glow_bytes(lane_word(streams, v.x * stride + first)) * part.x + glow_bytes(lane_word(streams, v.y * stride + first)) * part.y
                  + glow_bytes(lane_word(streams, v.z * stride + first)) * part.z;
    float3 glow = pow(max(colour * asfloat(c12) * glow_picture(same_word(constants, t + 24u), uv), 0.0f), asfloat(power)) * strong;
    if (edge > 0.0f)
        glow *= pow(saturate(facing), edge);

    // The object's own: 24 bytes, by the high half of its instance data's +16.
    uint data = same_word(same_of(table_entry(globals, 0x20u)), 68u * object + 20u);
    uint own = 24u * (same_word(same_of(table_entry(globals, 0x5c0u)), 48u * data + 16u) >> 16u);
    uint4 o = same_words4(glows, own);
    glow *= asfloat(o.x) * glow_bytes(o.y);
    if (int(o.w) >= 0)
    {
        uint2 pictures = same_words2(glows, own + 16u);
        glow *= glow_picture(pictures.x, asfloat(o.zw)) * glow_picture(pictures.y, asfloat(o.zw)).x;
    }
    return glow * lerp(1.0f, base, tint) * asfloat(same_word(a.shape, 0x724u));
}
