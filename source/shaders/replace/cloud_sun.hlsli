// cloud_sun.hlsli: how much of the sun a cloud lets through to what a ray of ours met. Included by second_ray.hlsli, before second_met.
//
// The title's hit programs all take the sun times the clouds' shade: a map around the camera, by the shadow cascades' constants
// (d43289c11944a7a1 0xb4d4-0xb620, 64698613aff4bcad 0xbeb8-0xbfe4; sr_tracing_CS_ResolveGBuffer_Opaque ebae7557dce64668 0x4024-0x4160, whose table is
// laid out as this pass'). In the clear it is 1 and nothing changes.

static const uint CLOUD_MAP = 0xc20u;                                               // (0x1120 in the hit programs' table)

// `p` from the camera.
float cloud_left(Around a, uint globals, uint csm, float3 p)
{
    float4 q = float4(p, 1.0f);
    float3 at = float3(dot(asfloat(cbv_load4(csm, 0x210u)), q), dot(asfloat(cbv_load4(csm, 0x220u)), q), dot(asfloat(cbv_load4(csm, 0x230u)), q));
    float edge = max(abs(at.x * 2.0f - 1.0f), abs(at.y * 2.0f - 1.0f));
    float2 ends = asfloat(same_words2(a.shape, 0x244u));                            // past the map; the least that comes through
    Texture2D<float4> clouds = ResourceDescriptorHeap[min(table_entry(globals, CLOUD_MAP), NULL_SLOT)];
    float3 cloud = clouds.SampleLevel(clamp_sampler, at.xy, 1.0f).xyz;
    float left = saturate(exp(-min(cloud.z, max(0.0f, cloud.y * at.z - cloud.x))) + ends.y);
    return !(edge <= 1.0f) ? ends.x : lerp(left, ends.x, saturate(10.0f * (edge - 0.9f)));
}

// The sun's light `sun` on `p` under the clouds. A ray for the light around and one for the shine (`once`) are the street's probe rays, whose programs take
// the shade once. What a mirror shows is lit as the street's picture: once more on the sun alone, and the sky from the sun's side for what is gone
// (larp-shader, hit_sun.rs: shade (sun (1 - w (1 - c)) c + w (1 - c) s sky), its w and s the scene's +0x114 and +0x110).
float3 cloud_sun(Around a, uint globals, uint csm, float3 p, float3 sun, bool once)
{
    float c = cloud_left(a, globals, csm, p);
    if (once || c >= 1.0f)
        return sun * c;
    float2 more = asfloat(same_words2(a.shape, 0x110u));
    float gone = more.y * (1.0f - c);
    float3 fit = asfloat(same_words3(a.shape, 0x7ccu)), to_sun = asfloat(same_words3(a.shape, 0xecu));
    Texture2DArray<float4> slices = ResourceDescriptorHeap[min(a.sky, NULL_SLOT)];
    float2 uv = p.xy * fit.z + fit.xy;
#define CLOUD_SLICE(i) slices.SampleLevel(clamp_sampler, float3(uv, i), 0.0f)
    float3 sky = second_sh(CLOUD_SLICE(0.0f), CLOUD_SLICE(1.0f), CLOUD_SLICE(2.0f), CLOUD_SLICE(3.0f), CLOUD_SLICE(4.0f), CLOUD_SLICE(5.0f), CLOUD_SLICE(6.0f).xyz, to_sun) * a.exposure;
#undef CLOUD_SLICE
    return sun * (c * (1.0f - gone)) + sky * (gone * more.x * c / max(c, 0.001f));
}
