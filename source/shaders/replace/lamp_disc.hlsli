// lamp_disc.hlsli: a spot of the street that is loaded has a size. Part of far_lamps.hlsli (0873f80dd84a3c5c, PARTS 8).
//
// The title lights by its loaded spots as by discs (TL_PS_PBR_MATERIAL_TRANSLUCENT 0x2db4-0x3198, 0x38b0-0x3a78; its rows' radius, dword 11,
// and push, top byte of dword 16: title+0x2e83c5, from the lamp's shape, title+0x5523e70). The disc has radius r and is pushed out along the axis:
//     light over 1 / (d^2 + r^2), d the way to the pushed middle
//     how much is seen: the title's picture by the side of the lamp ITSELF (n.l without the push), and by r / sqrt(d^2 + r^2)
//     light through a surface goes by the place of the disc that is nearest to the way of the view, straight on where that runs through the disc.
//     The title counts the way to the disc's plane from its other side (0x2e20, 0x2fd4): that holds for a surface BEHIND the plane (a flood light's lens
//     just before its lamps), and one before it has the light come back instead. Kept as it is; its reflection's disc (0x30e8-0x3130) has the right side
// The lamps of the map files have no size. Balls have one too, but what was read of it does not give the street's light within one, so they go without.

static const float DISC_SEEN = 0.01010101f;

static float3 back_from = 0.0f;                         // of the lamp far_lamp was asked for last: the way to its middle,
static float3 back_lobe = 0.0f;                         // and to the place its light comes through from

// `to` stays the way to the lamp, which the shadow ray takes. Where that lies below the surface's own plane but part of the disc above (a mast in its lamps'
// middle), it becomes the way to the middle of that part: a ray to the lamp itself would end in the surface it starts from.
// `disc`: the radius as a half, and the push in 255ths. `light`: the lamp's over its colour and way. What comes from the front, over the colour.
float disc_light(uint globals, float light, uint disc, float3 axis, inout float3 to, float3 n, float3 dir)
{
    float r = f16tof32(disc & 0xffffu), push = float((disc >> 16u) & 0xffu) / 255.0f;
    float3 middle = to + push * axis;
    float all = dot(middle, middle) + r * r, size = sqrt(saturate(DISC_SEEN * sqrt(all) / r - DISC_SEEN));
    float facing = dot(n, normalize(to));
    Texture2D<float4> picture = ResourceDescriptorHeap[min(table_entry(globals, 0xb20u), NULL_SLOT)];
    float2 seen = picture.SampleLevel(clamp_sampler, float2(0.5f + (facing < 0.0f ? -0.5f : 0.5f) * sqrt(abs(facing)), size), 0.0f).xy;
    light /= all;
    if (back_asked)
    {
        float3 way = dir - (saturate(1.1f * dot(dir, axis) + 0.2f) + 0.001f) * axis;
        float3 off = way * (-dot(middle, axis) / dot(way, axis)) - middle;          // from the middle to where the view's way meets the disc's plane
        float3 place = middle + off * saturate(r * rsqrt(max(dot(off, off), 1e-12f)));
        back_from = normalize(middle);
        back_lobe = dot(place, place) > 1e-4f ? normalize(place) : normalize(to);
        back_even = light * seen.y;
    }
    float under = -dot(n, middle);
    if (!back_asked && under >= 0.0f)
    {
        float3 up = n - dot(n, axis) * axis;
        float rise = length(up);
        if (r * rise > under)
            to = middle + up * (0.5f * (r + under / rise) / rise);
    }
    return light * seen.x;
}
