// lamp_march.hlsli: by night the short march towards a lamp that the street does on its picture, for what a sharp reflection shows.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c).
//
// In the street a lamp's shadow map is not the last word. CS_GenerateShadowMasks_Checkerboard_NoHair (5cf00dc39042edaf, 0x6670-0x71c4)
// then walks from every pixel the lamp still reaches a short way towards it over the depth picture, in six steps, and each thing that
// stands just before the way takes four fifths of the lamp (0.45 if it is a leaf). That is what makes lawns, corners and the ground under
// small things dark at night: without it the street's lawn is 1.7 times brighter. The hit programs have the shadow map alone.
//
// The picture a mirror shows is a picture like the street's (hit_cones.hlsli, contact.hlsli), so the title's march runs on it with its own
// numbers, seen from the camera behind the glass. No ray is cast. Which lamps reach the point, and how strongly, says second_lights.hlsli.
//
// Read in the listing, the constants out of the running game by night (b5 +0x80). `z` is the depth, `s` how strong the lamp's shadow is
// (its word +0x60, the top byte), `a` and `b` two numbers for each pixel and frame:
//     asks   bit 16 of the lamp's flags (+0x18)
//     from   = p + n * (0.004 z k (0.5 + 0.5 a) + e)    k = 0.25 for people and plants, else 1; e only for people and what light shines
//              through (blades, leaves): (0.005 + 0.005 a) (1 - (n . the depth picture's own normal)^2)   (0x684c-0x6888)
//              Only its DEPTH is that point's (0x6af4-0x6b44). Its place in the picture stays the pixel's own (0x6730, 0x6c10): the way runs
//              from there to where its lifted end shows. So a lift along the ground's normal hardly gets the way off the ground.
//     way    towards the lamp's middle, or a tube's nearest point, less half the size the lamp has for this (+0x54, from bit 17)
//     L      = clamp(0.04615 z, 0, 1.5) for a lamp without a shadow map, else 0.04615 + (1.45385 + 4.5 saturate(0.05 (z - 10))) (1 - s); at most `way`
//     thick  = 0.09 s + 0.3 (1 - s), of 1/depth at `from` less what the way adds to it; at least what the way adds
//     step   = a 32nd of the way from `from` to its end in the picture, the next one each time 1.3 times as long; it begins one pixel on
//     what the picture shows `b` of a step on stops it, if it is nearer than the way there by no more than two `thick` of the step
//     paint on the ground stops nothing: the street's depth has the ground there (march_paint)
//     a surface turned away from the lamp takes only saturate(z / 80) of it; one within 7.5 cm of the lamp less and less
// Left out: an object's own push (the top byte of its record's +0x18), which is not in this table, and e for a lawn's soil, some of which
// lets light through in the street (its pictures say where): it changes the soil by one part in a hundred.
//
// The hit programs take one number for all lamps. So one of the lamps that ask is taken, by chance and as often as its part of their light
// (without Ray Reconstruction the strongest), and what it loses is taken off the part of all the light that asks.
//
// Needs second_ray.hlsli, hit_cones.hlsli, relief.hlsli and contact.hlsli before it.

static const uint LAMP_STEPS = 6u;
static const uint LAMP_ASKS = 0x10000u;
static const float LAMP_LIFT = 0.004f, LAMP_PUSH = 0.005f;                          // +0x104, 0x6854
static const float2 LAMP_LENGTH = float2(0.04615385f, 1.5f);                        // +0xf0, +0xf4
static const float2 LAMP_THICK = float2(0.3f, 0.09f);                               // +0x114, +0x118
static const float LAMP_TAKES = 0.8f, LAMP_TAKES_LEAF = 0.45f;                      // +0x110, +0xfc
static const float LAMP_TURNED = 0.0125f;                                           // +0x100

// What is left of one lamp's light after the march. As sun_march; `number`: the lamp, `noise`: a, b.
float lamp_left(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, Told told, Same records, int2 at,
                float3 p, float3 n, uint kinds, float3 mirror, float3 way, float3 dir, float t, Same lights, uint number, float2 noise, Relief relief, float own_relief)
{
    // Where the lamp is.
    uint o = 512u * number;
    uint4 w0 = same_words4(lights, o), w16 = same_words4(lights, o + 16u);
    float3 to_lamp = asfloat(w0.xyz) - p;
    if (w16.z >> 30u == 2u)
    {
        float3 along = lamp_axis(w16.yz) * lamp_halves(same_word(lights, o + 44u)).y, end = to_lamp - 0.5f * along;
        to_lamp = end + along * saturate(-dot(end, along) / max(dot(along, along), 1e-12f));
    }
    float off = length(to_lamp), far = max(0.0f, off - f16tof32(same_word(lights, o + 84u) >> 17u));
    if (!(far > 0.0f))
        return 1.0f;
    float3 lamp = to_lamp / off;

    // The camera behind the glass, and its picture (sun_march).
    float3 ahead = normalize(float3(g.c1.z, g.c2.y, g.c3)), right = float3(g.c1.x, g.c1.w, g.c2.z), down = -float3(g.c1.y, g.c2.x, g.c2.w);
    ahead = reflect(ahead, mirror);
    right = reflect(right, mirror) * (0.5f * g.here.x / dot(right, right));
    down = reflect(down, mirror) * (0.5f * g.here.y / dot(down, down));
    float3 from = dir * (length(way) + t), behind = p - from;
    float z = dot(from, ahead);
    if (!(z > 0.05f))
        return 1.0f;
    float2 own = float2(dot(from, right), dot(from, down)) / z;
    own_relief = min(own_relief, 0.9f * z);                                         // (sun_march)
    from *= 1.0f - own_relief / z;
    z -= own_relief;

    float strength = float(same_word(lights, o + 96u) >> 24u) / 255.0f;
    bool mapped = (w16.x & 0x3fe00u) != 0x3fe00u;
    float reach = mapped ? LAMP_LENGTH.x + (LAMP_LENGTH.y - LAMP_LENGTH.x + 4.5f * saturate(0.05f * (z - 10.0f))) * (1.0f - strength)
                         : clamp(LAMP_LENGTH.x * z, 0.0f, LAMP_LENGTH.y);
    float thick = lerp(LAMP_THICK.x, LAMP_THICK.y, strength);
    bool soft = (kinds & 1u) != 0u || kinds >> 22u == 272u;                         // (1 people, 3 plants; grass_batch's record says 0, the street draws it as 3)
    float lift = z * (soft ? 0.25f : 1.0f) * LAMP_LIFT * (0.5f + 0.5f * noise.x);
    if ((kinds & 3u) == 1u || march_leaf(told, records, hits, min(uint((float(at.y) * g.here.x + float(at.x)) * 3.0f), MAX_ELEMENT)))
    {
        // The normal the picture itself shows, as the street takes it: from the pixels to the right and below.
        float3 beside_x, beside_y, flat_ = 0.0f;
        if (glass_met(g, ray_words, distances, hits, at + int2(float(at.x) + 1.0f < g.here.x ? 1 : -1, 0), beside_x) &&
            glass_met(g, ray_words, distances, hits, at + int2(0, float(at.y) + 1.0f < g.here.y ? 1 : -1), beside_y))
            flat_ = cross(beside_x - p, beside_y - p);
        float along = dot(n, flat_);
        lift += LAMP_PUSH * (1.0f + noise.x) * saturate(1.0f - along * along / max(dot(flat_, flat_), 1e-20f));
    }
    from += n * lift;
    float3 to = from + lamp * min(reach, far);
    float begin = dot(from, ahead), deep = dot(to, ahead);
    if (!(begin > 0.02f && deep > 0.02f))
        return 1.0f;
    float near_ = 1.0f / begin, more = 1.0f / deep - near_;
    float2 place = own, across = float2(dot(to, right), dot(to, down)) / deep - place;  // (the pixel's own place, not the lifted point's)
    float2 first = across / 32.0f;
    float skip = 1.0f / max(length(first * g.full / g.here.xy), 1e-6f);             // (one pixel of the full picture)
    place += first * skip;
    near_ += more / 32.0f * skip;                                                   // (its depth goes on as far, 0x6c18)
    float rest = 1.0f / deep - near_, window = max(abs(rest), (near_ - rest) * thick);

    float left = 1.0f, part = 1.0f / 32.0f;
    for (uint k = 0u; k < LAMP_STEPS; ++k)
    {
        float2 look = place + across * (part * noise.y);
        float ray = near_ + more * (part * noise.y);                                // 1 / depth of the way there
        int2 beside = at + int2(floor(look - own + 0.5f));
        if (any(beside < 0) || any(float2(beside) >= g.here.xy))
            break;                                                                  // off the picture, and so is the rest of the way
        float3 met;
        if (glass_met(g, ray_words, distances, hits, beside, met))
        {
            met -= behind;
            float deep_there = dot(met, ahead), seen = 1.0f / max(deep_there, 1e-6f);
            float stands = 1.0f / max(deep_there - relief_beside(relief, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT), met,
                                                                 deep_there, ray, ray / (ray + 2.0f * part * window)), 1e-6f);
            if (abs(ray + part * window - stands) < part * window && length(float2(dot(met, right), dot(met, down)) * seen - look) < 1.5f
                && !march_paint(told, records, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT)))
                left *= 1.0f - (march_leaf(told, records, hits, min(uint((float(beside.y) * g.here.x + float(beside.x)) * 3.0f), MAX_ELEMENT)) ? LAMP_TAKES_LEAF : LAMP_TAKES);
        }
        place += across * part;
        near_ += more * part;
        part *= 1.3f;
    }
    float some = lerp(1.0f, left, saturate(20.0f * dot(n, lamp)));
    return lerp(1.0f, lerp(some, left, saturate(LAMP_TURNED * z)), saturate(13.333333f * far));
}

// What is left of all lamps' light on a hit. `hit`: its three words, `turned`: draws of its own, by `hash`.
float lamps_left(Glass g, Texture2D<float4> ray_words, Texture2D<float4> distances, RWBuffer<float4> hits, uint globals, uint3 hit, int2 at,
                 float3 p, float3 n, uint kinds, float3 mirror, float3 way, float3 dir, float t, bool turned, uint hash, Relief relief, float own_relief)
{
    Told told = second_told(ud[1].w);
    uint list = (hit.z & 0x20000000u) != 0u ? told.lists.y : told.lists.x;
    if (list == 0u)
        return 1.0f;
    // The cell of the lamps' grid (second_lamps).
    Same shape = same_of(table_entry(globals, 0x320u));
    float3 q = p - asfloat(same_words3(shape, 0x6dcu)), fit = asfloat(same_words3(shape, 0x6f8u));
    uint count = same_word(shape, 0x6ecu), box = uint(max(0.0f, log2(max(fit.z * max(abs(q.x), max(abs(q.y), abs(q.z))), 1e-6f))));
    if (box > 5u || count - 1u > 127u || !(fit.y > 0.0f))
        return 1.0f;
    uint3 cell = min(uint3(max(0.0f, float(count) * (q / (0.03125f * fit.x * float(1u << box)) * 0.5f + 0.5f))), count - 1u);
    uint place = 32u * (((box * count + cell.x) * count + cell.y) * count + cell.z);
    Same grid = same_of(table_entry(globals, 0x500u));
    uint head = same_word(grid, place);
    if ((head & 0xffffff7fu) == 0u)
        return 1.0f;

    Lamps l;
    l.lights = same_of(table_entry(globals, 0x3c0u));
    l.colours = same_of(table_entry(globals, 0x420u));
    l.shadows = same_of(table_entry(globals, 0x0u));
    l.objects = same_of(table_entry(globals, 0x20u));
    l.lut = table_entry(globals, 0xb20u);
    l.shares = same_word(same_of(table_entry(globals, 0x380u)), 0x70cu);
    l.object = (lane_own_word(same_of(list), 64u * (hit.y >> 17u) + 48u) >> 10u) & 0x3fffu;
    l.kind = kinds & 3u;
    l.room = second_room(told, l.objects, l.object, p, n, t, (hit.z & 0x10000000u) != 0u);
    l.p = p;
    l.n = n;
    l.world = p + asfloat(same_words3(shape, 0xdcu));

    float all = 0.0f, ask = 0.0f, best = 0.0f, chance = (float(hash & 0xffffu) + 0.5f) / 65536.0f;
    uint taken = 0xffffffffu;
    for (uint k = 0u; k < 8u; ++k)
    {
        uint bits = k == 0u ? head & 0xffffff00u : (head >> (k - 1u) & 1u) != 0u ? same_word(grid, place + 4u * k) : 0u;
        for (; bits != 0u; bits &= bits - 1u)
        {
            uint number = 32u * k + firstbitlow(bits) - 8u;
            float light = dot(lamp_light(l, number), float3(0.2126f, 0.7152f, 0.0722f));
            if (!(light > 0.0f))
                continue;
            all += light;
            if ((same_word(l.lights, 512u * number + 24u) & LAMP_ASKS) == 0u)
                continue;
            ask += light;
            if (turned)
            {
                float mine = light / ask;                                           // one draw for all: what is left of it is as even as it was
                bool take = chance < mine;
                chance = take ? chance / mine : (chance - mine) / max(1.0f - mine, 1e-6f);
                taken = take ? number : taken;
            }
            else if (light > best)
            {
                best = light;
                taken = number;
            }
        }
    }
    if (taken == 0xffffffffu)
        return 1.0f;
    float2 noise = turned ? float2(sun_rr_xxhash32(hash, taken, 0x1a3bu) & 0xffffu, hash >> 16u) / 65536.0f : 0.5f;
    float left = lamp_left(g, ray_words, distances, hits, told, same_of(table_entry(globals, 0x240u)), at, p, n, kinds, mirror, way, dir, t, l.lights, taken, noise, relief, own_relief);
    return 1.0f - ask / all * (1.0f - left);
}

// The two shares in the seven free bits of the hit's second word (crates/larp-shader, `dim`): the light around's loss in 63rds, or, from 64
// on, that in sevenths and the lamps' loss in sevenths. `even`: two numbers from 0 to 1 that carry what falls between, 0.5 to round.
uint lamp_bits(float around, float lamps, float2 even)
{
    uint loss = min(uint(saturate(lamps) * 7.0f + even.x), 7u);
    return loss == 0u ? min(uint(saturate(around) * 63.0f + 0.5f), 63u) : 64u | min(uint(saturate(around) * 7.0f + even.y), 7u) << 3u | loss;
}
