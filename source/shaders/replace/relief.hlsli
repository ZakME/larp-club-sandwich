// relief.hlsli: the height that the street gives a layered ground (standard_uber_4lyr_pxm_hbb: the lawns' soil), for what a sharp reflection
// shows. Included by the sun ray pass of the reflections (0873f80dd84a3c5c); its short marches (contact.hlsli, lamp_march.hlsli) use it.
//
// The street's ground is a flat triangle too. But its pixel program (f87e29908986f4d8, 0x3c5c-0x3fd4 and 0x6728-0x699c) writes how far the
// layers' height pictures stand up along the look into the third colour target, and CS_DepthProcessingHBO_59d77dff (2f03a2df10503cef) makes
// a second depth with it. The sun's march (65de113e23fa4fdd, t0#42) and the lamps' (5cf00dc39042edaf, t0#124) read that one. So clods of soil
// take light from the ground behind them: at 16:00 on a lawn a fifth of its sun. A hit is on the flat triangle.
//
//     H       = A * (h - 126/255) / max(sin 10 degrees, n . v)      metres nearer to the camera, along its axis
//     A       = c130 + (c134 - c130) * gain(saturate((z - c138) / (c13c - c138)))      the frame's constants: 0.1 up to 10 m, 2 at 200 m
//     h       = sum of w_k (126/255 + bias_k + scale_k (h_k - 126/255))                h_k the third channel of layer k's picture
//     w_k     from the mask picture and the vertices' second colour, sharpened by the heights
// Left out: that the street first moves the layers' places by at most a few cm (its parallax search), the second height of a few materials
// (constant +0x6c of the block before), wet ground and trails, and that the target keeps H in 8 bits (steps of up to 8 mm at 50 mm).
// The other materials' heights are not here: walls, pavement and the road beside it stand up by 2 to 15 mm.
//
// Needs second_ray.hlsli, second_tint.hlsli, second_layers.hlsli and hit_cones.hlsli before it.

static const uint RELIEF_NUMBER = 195u;                                             // the hit program's number
static const float RELIEF_MIDDLE = 0.4941176f, RELIEF_FLAT = asfloat(0x3e31ceafu);

struct Relief { bool on; uint globals; Told told; Same records, constants; float4 k; float2 bend; float slope; };

// None, but with the heap slots a real one has: else a slot is either that or 0, by the way a lane came, and D3D12 wants it the same for all lanes.
Relief relief_none(uint globals)
{
    Relief r = (Relief)0;
    r.records = same_of(table_entry(globals, 0x240u));
    r.constants = same_of(told_places(ud[1].w >> 16u).constants);
    return r;
}

Relief relief_of(Told told, uint globals, float slope)
{
    Relief r = relief_none(globals);
    Told_places places = told_places(ud[1].w >> 16u);
    r.told = told;
    r.globals = globals;
    r.slope = slope;
    r.on = places.constants != 0u;
    if (r.on)
    {
        Same frame = same_of(table_entry(globals, 0x380u));
        r.k = asfloat(WaveReadLaneFirst(same_words4(frame, 0x130u)));
        r.bend = asfloat(WaveReadLaneFirst(same_words2(frame, 0x140u)));
    }
    return r;
}

// Metres of height for a height picture's 1, `z` deep.
float relief_scale(Relief r, float z)
{
    float t = saturate((z - r.k.z) / (r.k.w - r.k.z)), a = 1.0f - sqrt(abs(r.bend.x)), m = r.bend.y;
    if (r.bend.x > 0.0f)
        a = 1.0f / a;
    float g = (m - t) * a, s = t < m ? m * t / (g + t) : 1.0f + (1.0f - m) * (t - 1.0f) / (1.0000005f - t - g);
    return lerp(r.k.x, r.k.y, saturate(s));
}

// Where the record of a hit's part is, or none (its three words).
uint relief_record(Relief r, uint3 hit)
{
    uint list = (hit.z & 0x20000000u) != 0u ? r.told.lists.y : r.told.lists.x;
    if (!r.on || hit.y == 0u || hit.z < 0x80000000u || list == 0u)
        return 0xffffffffu;
    Same its = same_of(list);
    uint base = sun_leaf_raw(NonUniformResourceIndex(its.slot)).Load(its.first + 64u * (hit.y >> 17u) + 52u);
    uint at = 116u * (((base & 0xffffffu) + (hit.y & 0x3ffu)) & 0x3fffu);
    return same_word(r.records, at) >> 22u == RELIEF_NUMBER ? at : 0xffffffffu;
}

// The most the relief can be there, without a look at a picture: (scale 1 is the most the materials have)
float relief_most(Relief r, float z, float facing) { return relief_scale(r, z) * (1.0f - RELIEF_MIDDLE) / max(RELIEF_FLAT, facing); }

float2 relief_uv(Lane streams, uint at, uint3 v, float3 part) { return layers_uv(streams, at, v, part); }

// H of a hit whose record is at `at`; `facing`: its normal with the way to the camera; `z`: how deep, `far`: how long the whole way is.
float relief_height(Relief r, uint at, uint3 hit, float facing, float z, float far)
{
    uint c = same_word(r.records, at + 56u), t = same_word(r.records, at + 64u);
    Lane streams = lane_of(same_word(r.records, at + 16u));
    float2 bary = float2(hit.z & 0x7ffu, (hit.x >> 16u) & 0x7ffu) / 2047.0f;
    float3 part = float3(1.0f - bary.x - bary.y, bary);
    uint3 v = lane_corners(lane_of(same_word(r.records, at + 12u)), (hit.z >> 11u) & 0x1ffffu);
    float wide = r.slope * far;

    // The layers' shares before their heights: the mask, or the vertices' second colour as much as its fourth part says.
    float2 uv0 = relief_uv(streams, 12u, v, part), uv1 = relief_uv(streams, 16u, v, part);
    float which = asfloat(same_word(r.constants, c + 0x70u));
    float2 mask_uv = which == 1.0f ? uv0 : (which == 2.0f ? uv1 : relief_uv(streams, 56u, v, part));
    float3 mask = layers_picture(same_word(r.constants, t + 8u), mask_uv, wide).xyz;
    uint colour = lane_word(streams, 48u);
    uint3 place = v * ((colour >> 3u) & 60u) + ((colour >> 7u) & 0x1fffffcu);
    uint3 bytes = uint3(lane_word(streams, place.x), lane_word(streams, place.y), lane_word(streams, place.z));
    float4 own = float4(dot(float3(bytes & 255u), part), dot(float3((bytes >> 8u) & 255u), part), dot(float3((bytes >> 16u) & 255u), part),
                        dot(float3(bytes >> 24u), part)) / 255.0f;
    float4 share = float4(lerp(mask, own.xyz, own.w), 0.0f);
    share.w = lerp(saturate(1.0f - mask.x - mask.y - mask.z), saturate(1.0f - own.x - own.y - own.z), own.w);
    share = saturate(share);

    // Their heights: the pictures of the layers' relief.
    float4 a_fit = asfloat(same_words4(r.constants, c)), b_fit = asfloat(same_words4(r.constants, c + 16u)), sel = asfloat(same_words4(r.constants, c + 32u));
    float2 uva = uv0 * a_fit.xy + a_fit.zw, uvb = uv1 * b_fit.xy + b_fit.zw;
    uint4 pictures = uint4(same_words2(r.constants, t + 16u), same_words2(r.constants, t));
    pictures = pictures.xzyw;                                                       // t +16, +0, +20, +4
    float4 h = RELIEF_MIDDLE;
    for (uint k = 0u; k < 4u; ++k)
        if (share[k] > 0.0f)
            h[k] = layers_picture(pictures[k], sel[k] == 1.0f ? uva : uvb, wide).z;

    float4 steep = asfloat(same_words4(r.constants, c + 0xf0u)), low = asfloat(same_words4(r.constants, c + 0x100u)), sharp = asfloat(same_words4(r.constants, c + 0x110u));
    float4 a = saturate(max(0.01f, steep * (h - low)) * share);
    float most = max(max(a.x, a.y), max(a.z, a.w));
    if (!(most > 0.0f))
        return 0.0f;
    float4 w = pow(max(a / most, 1e-9f), 20.0f - 19.0f * saturate(1.754386f * (sharp - 0.2f))) - 0.001f;
    w = saturate(w / dot(w, 1.0f));
    float4 scale = asfloat(same_words4(r.constants, c + 0xa0u)), bias = asfloat(same_words4(r.constants, c + 0xb0u));
    float high = dot(w, RELIEF_MIDDLE + bias + scale * (h - RELIEF_MIDDLE));
    return relief_scale(r, z) * (high - RELIEF_MIDDLE) / max(RELIEF_FLAT, facing);
}

// The same for the traced pixel beside, whose ray met `met`, from the camera behind the glass. `ray`: 1 / depth of the way there, `least`: how
// much of 1 / depth its thickness lets by. Looks at no picture where no height it can have changes the answer: first with the most that any
// slope gives, then with its own normal. (Not the normal where the march began: that may be a blade's or a trunk's.)
bool relief_matters(float ray, float least, float deep, float most) { return ray * max(deep - most, 0.01f) <= 1.0f && ray * (deep + most) > least; }
float relief_beside(Relief r, RWBuffer<float4> hits, uint index, float3 met, float deep, float ray, float least)
{
#if PARTS & 32
    // (the third program: the march of a far plant's card. Its own leaves and those of the plants beside it stand where their picture says)
    float3 leaf;
    if (card_relief(r.told, r.globals, uint3(asuint(hits[index].x), asuint(hits[min(index + 1u, MAX_ELEMENT)].x), asuint(hits[min(index + 2u, MAX_ELEMENT)].x)),
                    normalize(met), r.slope * length(met), leaf))
        return -dot(leaf, card_ahead);
#endif
    if (!r.on || !relief_matters(ray, least, deep, relief_most(r, deep, 0.0f)))
        return 0.0f;
    uint3 hit = uint3(asuint(hits[index].x), asuint(hits[min(index + 1u, MAX_ELEMENT)].x), asuint(hits[min(index + 2u, MAX_ELEMENT)].x));
    uint at = relief_record(r, hit), kinds;
    if (at == 0xffffffffu)
        return 0.0f;
    float far = length(met);
    float3 look = met / max(far, 1e-6f), n;
    if (!hit_normal(r.told, r.globals, hit, look, n, kinds))
        return 0.0f;
    float facing = -dot(n, look);
    return relief_matters(ray, least, deep, relief_most(r, deep, facing)) ? relief_height(r, at, hit, facing, deep, far) : 0.0f;
}

// The relief for a march that begins on this hit, and the hit's own height `own`: right before the march, so that no ray's way has to keep it.
// Test bit 1024: off. `sizes`: the trace's cones for this kind of reflection (its atan, b17).
Relief relief_here(uint globals, uint sizes, uint kind, uint3 hit, uint kinds, float3 of_hit, float3 surface, float3 dir, float t, Glass g, out float own)
{
    Relief r = relief_none(globals);
    own = 0.0f;
    if ((ud[0].z & 1024u) != 0u)
        return r;
    Same records = r.records, constants = r.constants;                              // (as where it is asked for)
    r = relief_of(second_told(ud[1].w), globals, max(asfloat(cbv_load4(sizes, kind == 0u ? 0xacu : (kind == 1u ? 0x170u : 0x278u)).x), 0.0004f));
    r.records = records;
    r.constants = constants;
    uint its = kinds >> 22u == RELIEF_NUMBER ? relief_record(r, hit) : 0xffffffffu;
    float far = length(surface) + t;
    if (its != 0xffffffffu)
        own = relief_height(r, its, hit, -dot(of_hit, dir), max(far * dot(normalize(surface), normalize(float3(g.c1.z, g.c2.y, g.c3))), 0.01f), far);
    return r;
}
