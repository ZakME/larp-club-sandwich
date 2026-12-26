// ground_colour.hlsli: the colour of the ground, for what a hit's OWN rays meet. Included by the sun ray pass of the reflections
// (0873f80dd84a3c5c); its fourth program (PARTS 16) puts the first half's answers right with it (lamp_seconds.hlsli).
//
// The first half lights what a hit's near ray and its mirror's second ray meet (second_met) and takes that thing's own colour from its first
// picture and a palette (second_tint, second_layers, second_paint). The title's grounds have no rule there and got the first picture as it is.
// That is the colour of their first material alone: no palette, no large picture over it and none of the other materials. Streets and yards are
// blended out of four (standard_uber_4lyr_spx_dm_hbb 216, standard_uber_4lyr_pxm_hbb 195); kerbs and islands have two (standard_2lyr_ground 321,
// standard_2lyr_pxm_ground 325), as house walls do. Measured at the petrol station: an island .63 where the title's street has .05, a yard .49
// for .23. So by night a pump's foot had light around from the lit ground at its side up to twelve times too bright.
// Trunks (trunk_wind 343 and 169, one program; trunk_um_wind 360; also the low plants and beds of a planter) have a palette as second_tint, but none of its mask,
// and are not in the host's list either. (No wall seen so far got darker where this kind was made black: verify/VERIFY.md.)
//
// The first half is not to change (room/v48). So lamp_seconds.hlsli, which looks again at each answer that brought light anyway, asks here: the same ray by the same draws meets the
// same thing, and where that is one of these the answer goes by the right colour over the one it was given. All the light that thing
// had went by that colour (the grounds have no light of their own), so this is exact, for the sun, the lamps and the cache alike.
//
// The colour as the title has it for its probes' rays (a47d0bb7c7e1e8ca, 0x1818-0x3d44). Not here: the height the materials blend by (the plain
// program has that only where it draws a picture, 0x11c-0x120, 0x2b44), the streamed ground over some of them (0x2318-0x2a70), wet and snow.
//
// Needs second_layers.hlsli (which has the two-layer grounds for the fourth program alone).

// c: the material's constants, t: its pictures' numbers there. By layer 0 to 3: the picture that tells how rough and high it is, and its colour.
static const uint4 GROUND_REST = uint4(16u, 0u, 20u, 4u), GROUND_COLOURS = uint4(56u, 48u, 36u, 52u);

float4 ground_bytes(Lane streams, uint at, uint3 v, float3 part)                    // a colour of the corners, 0 to 255
{
    uint stream = lane_word(streams, at);
    uint3 from = v * ((stream >> 3u) & 60u) + ((stream >> 7u) & 0x1fffffcu);
    uint3 w = uint3(lane_word(streams, from.x), lane_word(streams, from.y), lane_word(streams, from.z));
    return float4(dot(float3(w & 255u), part), dot(float3((w >> 8u) & 255u), part), dot(float3((w >> 16u) & 255u), part), dot(float3(w >> 24u), part));
}
float2 ground_uv(float which, float2 one, float2 two, float2 other) { return which == 1.0f ? one : which == 2.0f ? two : other; }

// As second_layers: false where the thing is no such ground, or the host did not tell where the constants are.
bool ground_colour(Told_places places, Same records, uint at, uint word, Lane streams, uint3 v, float2 b, float2 covers, inout float3 base)
{
    uint number = word >> 22u;
    if ((number != 216u && number != 195u) || places.constants == 0u)
        return false;
    Same constants = same_of(places.constants);
    uint c = same_word(records, at + 56u), t = same_word(records, at + 64u);          // (not at + 96, as the other materials: 0x1d44-0x1d68)
    float3 part = float3(1.0f - b.x - b.y, b);
    float2 uv0 = layers_uv(streams, 12u, v, part), uv1 = layers_uv(streams, 16u, v, part), uv2 = layers_uv(streams, 56u, v, part);
    float4 own = ground_bytes(streams, 4u, v, part), blend = ground_bytes(streams, 48u, v, part) / 255.0f, more = ground_bytes(streams, 52u, v, part);
    float3 tint = tint_linear(own.xyz / 255.0f);                                    // (0x2ed0-0x2f8c)
    float hard = fmod(round(more.z), 16.0f) / 15.0f;                                // (0x20c0-0x2150)

    // How much of each: a picture's three channels, or by the corners' last byte the corners' own (0x21c8-0x2248).
    float4 where = asfloat(same_words4(constants, c + 0x70u));
    float2 uv = ground_uv(where.x, uv0, uv1, uv2);
    float wide = where.x == 1.0f ? covers.x : covers.y;
    float3 mask = layers_picture(same_word(constants, t + 8u), where.y != 1.0f ? uv : saturate(uv), wide).xyz;
    float4 much = lerp(float4(mask, saturate(1.0f - mask.x - mask.y - mask.z)), float4(blend.xyz, saturate(1.0f - blend.x - blend.y - blend.z)), blend.w);

    // The large picture over all of them (0x2dac-0x2ec4), and each material's own (0x2ff8-0x3334 and three times more).
    uv = ground_uv(where.z, uv0, uv1, uv2);
    if (where.w > 1.0f)
        uv = uv * (254.0f / 256.0f) + 1.0f / 256.0f;
    float3 large = layers_picture(same_word(constants, t + 64u), uv, 0.0f).xyz;
    float4 near_fit = asfloat(same_words4(constants, c)), far_fit = asfloat(same_words4(constants, c + 16u)), which = asfloat(same_words4(constants, c + 32u));
    float4 large_mode = asfloat(same_words4(constants, c + 0x120u)), large_gain = asfloat(same_words4(constants, c + 0x130u));
    float4 large_much = asfloat(same_words4(constants, c + 0x140u)), tint_mode = asfloat(same_words4(constants, c + 0x150u));
    float4 tint_gain = asfloat(same_words4(constants, c + 0x160u)), tint_much = asfloat(same_words4(constants, c + 0x170u));
    float2 tinted = asfloat(same_words2(constants, c + 0x180u)), held = asfloat(same_words2(constants, c + 0x194u));      // held.x: the large one's, .y: the tint's
    float3 sum = 0.0f;
    [loop] for (uint k = 0u; k < 4u; ++k)
    {
        if (!(much[k] > 0.0f))
            continue;
        bool one = which[k] == 1.0f;
        uv = one ? uv0 * near_fit.xy + near_fit.zw : uv1 * far_fit.xy + far_fit.zw;
        float over = one ? covers.x * sqrt(abs(near_fit.x * near_fit.y)) : covers.y * sqrt(abs(far_fit.x * far_fit.y));
        float rest = layers_picture(same_word(constants, t + GROUND_REST[k]), uv, over).w;
        float3 bare = layers_picture(same_word(constants, t + GROUND_COLOURS[k]), uv, over).xyz, own_tint = tint * tint_gain[k];
        float grey = dot(bare, LUMINANCE);
        float3 with = tinted.y != 0.0f ? lerp(own_tint * grey, saturate(bare * tint), hard) : tint_mode[k] == 1.0f ? saturate(own_tint * bare) : own_tint * grey;
        with = lerp(bare, with, held.y == 0.0f ? tint_much[k] : saturate((large_mode[k] == 0.0f && large_much[k] > 0.0f ? 1.0f - rest : rest) * tint_much[k]));
        float3 colour = tinted.x != 0.0f ? with : bare, over_it = large * large_gain[k];
        over_it = large_mode[k] == 1.0f ? saturate(over_it * colour) : over_it * dot(colour, LUMINANCE);
        colour = lerp(colour, over_it, held.x != 0.0f ? saturate(rest * large_much[k]) : large_much[k]);
        sum += much[k] * lerp(colour, with, own.w / 255.0f);
    }
    base = saturate(sum);
    return true;
}

// A trunk: its picture (`base` as it comes) by a palette's colour, or as much as the material says by one colour of its own
// (649850fad69f9228, 0x1cd4-0x2620; 74930ddd74e36464 has the same 48 bytes further on). The row is in the list of the things drawn together.
bool trunk_colour(Told_places places, Same records, uint at, uint word, uint number, Lane streams, uint3 v, float2 b, inout float3 base)
{
    uint kind = word >> 22u, list = same_word(records, at + 56u);
    if ((kind != 343u && kind != 169u && kind != 360u) || places.constants == 0u || list == 0xffffffffu)
        return false;
    Same constants = same_of(places.constants);
    uint c = same_word(records, at + 96u) + (kind == 360u ? 0xccu : 0x9cu), entry = 64u * number + 52u;
    uint w = (list >> 31u) != 0u ? same_word(constants, (list & 0x7fffffffu) + entry) : lane_word(lane_of(list), entry);
    uint stream = lane_word(streams, 4u);
    uint3 from = v * ((stream >> 3u) & 60u) + ((stream >> 7u) & 0x1fffffcu);
    float3 columns = float3((uint3(lane_word(streams, from.x), lane_word(streams, from.y), lane_word(streams, from.z)) >> 16u) & 255u);
    uint palette = sun_leaf_slot(same_word(constants, same_word(records, at + 64u) + 8u));
    float3 tint = layers_tint(palette, columns, (w >> 31u) != 0u ? 0u : w >> 24u, float3(1.0f - b.x - b.y, b));
    base = saturate(base * lerp(tint, tint_linear(asfloat(same_words3(constants, c + 4u))), asfloat(same_word(constants, c))));
    return true;
}

// What the first half's answer goes by: the right colour over the one it was given, or 1 (test bit 0x2000: off; 0x40000: no colours but the first pictures').
float3 ground_right(Same records, uint at, float3 taken, float3 right)
{
    uint number = same_word(records, at) >> 22u;
    bool ground = number == 216u || number == 195u || number == 321u || number == 325u || number == 343u || number == 169u || number == 360u;
    return ground && (ud[0].z & 0x42000u) == 0u ? right / max(taken, 1.0f / 1024.0f) : 1.0f;
}
