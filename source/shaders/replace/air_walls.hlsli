// air_walls.hlsli: by night the shadow, in the air, of a lamp the title has drawn no shadow map for.
// Included by the sun ray pass of the reflections (0873f80dd84a3c5c); only its third program (PARTS 8) has it, for air_lamps.hlsli.
//
// The street's own glow is dark where a lamp's shadow map says so. The title draws those maps for the lamps of the street's picture alone (see
// lamp_walls.hlsli), so a lamp that is seen in a mirror only shone through a whole house and laid its colour over the sky beside it. For such a lamp
// one ray goes from the point in the air to the lamp and stands for the map: the ray, the lamp's own housing and the map's strength are those of
// surfaces (lamp_walled).
//
// One ray a pixel, without a bias: air_glow draws two points of all lamps and steps. What the ones of lamps with no map would add is kept back here, and
// if both are such, one of the two is taken by its light and stands for their sum. Its ray then says whether that comes at all.
//
// Asked for with the surfaces' (bit 12 of the pass' dword: `lamp_walls`, by night alone); test bit 0x80000: off, for the air alone.
// Needs lamp_walls.hlsli.

struct AirHeld { bool on; float all, chance; float3 light, p; uint number; };

AirHeld air_hold_none(bool near_asked, uint hash)
{
    AirHeld h;
    h.on = (ud[1].w & 0x1200u) == 0x1200u && (ud[0].z & 0x80000u) == 0u && near_asked;
    h.all = 0.0f;
    h.chance = (float(sun_rr_xxhash32(hash, 0xa1b0u, 0x3a11u) & 0xffffffu) + 0.5f) / 16777216.0f;
    h.light = 0.0f;
    h.p = 0.0f;
    h.number = 0u;
    return h;
}

// Keeps back what the lamp adds at `p`, if it has no map it should have. False: it adds it as it is.
bool air_hold(inout AirHeld h, Same lights, uint number, float3 p, float3 light)
{
    if (!h.on || !lamp_wants(lights, number))
        return false;
    float bright = dot(light, float3(0.2126f, 0.7152f, 0.0722f));
    if (!(bright > 0.0f))
        return true;
    h.all += bright;
    float mine = bright / h.all;
    bool take = h.chance < mine;
    h.chance = take ? h.chance / mine : (h.chance - mine) / max(1.0f - mine, 1e-6f);
    if (take)
    {
        h.light = light / bright;
        h.p = p;
        h.number = number;
    }
    return true;
}

// What of it comes. `slope`: how wide a pixel's look gets a metre, `surface`: the mirror.
float3 air_held(AirHeld h, uint globals, Same lights, float3 surface, float slope)
{
    if (!(h.all > 0.0f))
        return 0.0f;
    return h.light * (h.all * lamp_walled(same_of(table_entry(globals, 0x240u)), lights, h.number, h.p, 0.0f, 0.0f, 0.0f, slope * distance(h.p, surface)));
}
