// lamp_probe.hlsli: the lamps on a thing that a ray FOR THE LIGHT AROUND met (cell_ray.hlsli, car_shade.hlsli), as the title lights it.
// Included by second_lights.hlsli.
//
// The street's light around comes from rays of its screen probes. What they meet is lit by the hit programs without a mirror (standard:
// CS_RaytracingResolve_ae7b7f3c_Wrapped, 64698613aff4bcad), and these make every lamp wider than it is, all 244 of them alike (0x2bd4-0x2c6c,
// 0xcaec-0xcafc, 0xcf5c-0xcf64, 0xe164, 0xe5ac, 0xe898): with w = max(0.1, depth from the camera + the ray's length, half that length) a
// quarter of w lies on the squared distance of the lamp. So a lamp 1 m off a thing 20 m deep gives it a sixth of what it gives the pixel that
// shows the same thing. The programs of a mirror's rays have next to nothing of it, and those of the light probes
// (f21e9178) and of the screen none: `lamp_wide` stays 0 there.
//
// The camera is behind the glass here: depth is that of the picture in it, along the whole way eye - glass - hit - thing.

static float lamp_wide = 0.0f;                                                      // w of the ray whose thing is lit; 0: the lamps as they are
static float3 probe_ahead = 0.0f;                                                   // where the camera looks, by the glass
static float probe_deep = 0.0f;                                                     // the picture's depth is this and dot(probe_ahead, a place)

// `eye_ahead`: where the camera looks; `surface`: the glass, from the camera; `mirror`: its normal.
void lamp_probe_eye(float3 eye_ahead, float3 surface, float3 mirror)
{
    float3 a = normalize(eye_ahead);
    probe_ahead = reflect(a, mirror);
    probe_deep = dot(a - probe_ahead, surface);
}

// `p`: the thing, from the camera; `t`: the ray's length. A test bit has it off (sun_dbg 4096).
float lamp_probe_wide(float3 p, float t)
{
    float wide = max(0.1f, max(probe_deep + dot(probe_ahead, p) + t, 0.5f * t));    // (0.1: their constant +0x24, in a table that this pass has not)
    return (ud[0].z & 0x1000u) == 0u ? wide : 0.0f;
}

// The squared distance by which a lamp is weaker, `d2`, with the ray's own width on it. (Not in the third program, PARTS 8: it has no such ray.)
float lamp_probe_off(float d2)
{
#if PARTS & 8
    return d2;
#else
    return d2 + 0.25f * lamp_wide;
#endif
}

// The part a lamp of this radius keeps: one far smaller than the ray is wide fades out (0xcf5c, 0xd4e4-0xd4f4, 0xd8dc, 0xdb9c: 1 / max(0.0001, 0.00005 w)).
float lamp_probe_fade(float radius)
{
#if PARTS & 8
    return saturate(10000.0f * radius);
#else
    return saturate(min(10000.0f, 20000.0f / max(lamp_wide, 1.0f)) * radius);
#endif
}
