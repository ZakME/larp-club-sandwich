// lamp_post.hlsli: which thing carries a lamp. Included by lamp_walls.hlsli.
//
// The title leaves the thing a lamp belongs to out of the lamp's shadow map: a street lamp's post stands in its own light from top to foot. A ray of ours
// to the lamp met the post first, and it was dark in the glass below the last metres. The lamp's record in the pool names its thing (+0xe8), and the
// thing's place is the place of its instance, of its coarse model too. So the host (crates/larp-hle/src/rtultra/far_lamps.rs, `owners`) lists the lamps
// of the hits' list with their things' places, in rows of 32 bytes by the lamp's cell of 1 m (crates/larp-gpu/src/far_lamps.rs, `owners_table`).
// Without that list (far_lamps 0) nothing changes.

static const uint POST_ROWS = 2048u;                                                // (far_lamps.rs, OWNER_ROWS)
static const uint POST_STEPS = 12u;                                                 // so many things behind skins of the post at most, then it counts as passed

// Whether what stands at `stands` carries the lamp at `lamp`; both from the camera.
bool lamp_post(float3 lamp, float3 stands)
{
    ByteAddressBuffer data = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint place = data.Load(144u);                                                   // (far_told: 0 without the far lamps)
    if (place == 0u)
        return false;
    uint rows = data.Load(place + 20u);
    if (rows == 0u)
        return false;
    float3 camera = second_told(ud[1].w).camera, at = lamp + camera, own = stands + camera;
    int3 cell = int3(floor(at));
    uint slot = uint(cell.x) * 0x9e3779b1u ^ uint(cell.y) * 0x85ebca77u ^ uint(cell.z) * 0xc2b2ae3du;
    slot = (slot ^ slot >> 15u) * 0x2c1b3c6du;
    slot ^= slot >> 13u;
    for (uint k = 0u; k < 64u; ++k)
    {
        uint row = place + rows + 32u * ((slot + k) & (POST_ROWS - 1u));
        uint4 has = data.Load4(row);
        if (has.w == 0u)
            return false;
        if (distance(asfloat(has.xyz), at) < 0.03f && distance(asfloat(data.Load3(row + 16u)), own) < 0.05f)
            return true;
    }
    return false;
}

// How far along the ray the first thing after `begin` stands that is not the post at `own`: `end` where there is none. A post has up to 40 skins on the
// way from its foot to its lamp, so they are not gone through one by one. Every triangle of another thing counts here, also a leaf's clear part: whether
// it stops the light the next ray of lamp_walled asks, which begins just before it.
float lamp_post_past(float3 from, float3 dir, float3 own, float begin, float end)
{
    if (!(begin < end))
        return end;
    RayQuery<RAY_FLAG_FORCE_NON_OPAQUE | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, NEAR_MASK, sun_ray(from, dir, begin, end));
    for (uint k = 0u; k < 256u && q.Proceed(); ++k)
    {
        float3x4 stands = q.CandidateObjectToWorld3x4();
        if (distance(float3(stands[0].w, stands[1].w, stands[2].w), own) >= 0.05f)
            q.CommitNonOpaqueTriangleHit();
    }
    return q.CommittedStatus() == COMMITTED_TRIANGLE_HIT ? max(begin, q.CommittedRayT() - 0.0005f) : end;
}
