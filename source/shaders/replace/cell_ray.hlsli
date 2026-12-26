// cell_ray.hlsli: what stands within a cell of the light cache of the point a sharp reflection shows. Included by the sun ray pass of the
// reflections (0873f80dd84a3c5c), after second_ray.hlsli and car_shade.hlsli.
//
// The street's light around comes from rays of its own (CS_ScreenProbes_TraceRays): what stands beside a wall or a trunk is met and gives
// its own light. A hit in a mirror has the irradiance cache instead, one probe for a cell of 1, 2 or 4 m, and that knows nothing of what
// stands nearer than about one cell. So here one ray goes out from every such hit, spread by the cosine about its normal, as long as the
// cell is wide. Free: the cache as it is, with the cone's and the cars' part taken off. Met: the light of that thing stands for the whole of
// it in this pixel and frame, and Ray Reconstruction takes the mean over pixels and frames, as it does with every other ray here.
//
// The cone (hit_cones.hlsli) goes on top, met or free, as the street has it on its own rays: near_cone.hlsli. (The two large programs, `pass_split 0`,
// still leave it off where the ray was sent.) Cars and
// people are not for this ray (their mask is 0x80 alone): car_shade.hlsli has them, in the pass' second half, and cell_ray_cars takes that part
// off what the ray brought.
//
// The light is a colour and often brighter than the cache (a sunlit wall across from a shaded one), so the dimming in the hit's second word
// cannot carry it. It goes by the answers of second_ray.hlsli, in the picture of the kind before this one (0 -> 2, 1 -> 0, 2 -> 1): that kind's
// programs have run, or are not looked for at this pixel, and the tag says whose it is. The hit programs take it (larp-shader, `near_ray.rs`).

static const uint CELL_FREE = 0xf4ee0000u;              // a free ray's mark, over the run's tag; no light has it with a stamp of 0
static const float CELL_MOST = 4.0f;                    // metres: past the third box (64 m) cells are 8 and 16 wide

// The width of the cache's cell that a hit program reads at `p`, from the camera (d43289c11944a7a1, 0x8480).
float cell_width(Same shape, float3 p)
{
    uint across = same_word(shape, 0x58cu), boxes = min(same_word(shape, 0x730u), 6u);
    for (uint c = 0u; c < boxes; ++c)
    {
        float4 plane = asfloat(same_words4(shape, 0x634u + 16u * c));
        float3 q = float3(p.xy * plane.w + plane.xy, p.z * asfloat(same_word(shape, 0x690u + 16u * c)) + plane.z);
        if (all(abs(q) < 1.0f))
            return 2.0f * asfloat(same_word(shape, 0x594u + 16u * c + 12u)) / float(max(across, 1u));
    }
    return 0.0f;                                        // past the last one the hit has the sky by place
}

// The ray and what it meets, at most a cell away: for second_ray, which lights it and leaves the answer. A hit program that finds an answer
// takes it whole, in place of its own light around and of the dimming in the hit's second word. No answer: `way` is 0 where none was asked.
bool cell_find(Told told, uint globals, Same records, float3 surface, float3 dir, float t, float3 n, uint kinds, uint hash, out float3 from, out float3 way, out Met m)
{
    from = way = 0.0f;
    m = (Met)0;
    uint number = kinds >> 22u;
    if (number == 272u || told.lists.x == 0u)                                       // grass has the light of its own picture
        return false;
    if (number == 195u)                                                             // the lawns' ground: what shades it is its relief (relief.hlsli) and
        return false;                                                               // the blades, no triangle a ray meets. The cone has both (hit_open.hlsli)
    if (number == 120u || number == 281u || number == 30u || number == 290u)
        return false;                                                               // leaves: the light through them is not in this
    float reach = min(cell_width(same_of(table_entry(globals, 0x320u)), surface + dir * t), CELL_MOST);
    if (!(reach > 0.0f))
        return false;

    uint draw = sun_rr_xxhash32(hash, 0xce11u, 0x4a7u);
    float low = (float(draw & 0xffffu) + 0.5f) / 65536.0f, turn = 6.2831853f * float(draw >> 16u) / 65536.0f;
    float side = n.z >= 0.0f ? 1.0f : -1.0f, a = -1.0f / (side + n.z), b = n.x * n.y * a;
    float3 across = float3(1.0f + side * n.x * n.x * a, side * b, -side * n.x), up = float3(b, side + n.y * n.y * a, -n.y);
    way = n * sqrt(1.0f - low) + (across * cos(turn) + up * sin(turn)) * sqrt(low);
    from = surface + dir * t + n * (0.01f + 0.001f * t) - dir * (0.02f + 0.002f * t);            // (as car_shade: t is a half float)

    // What the street's rays stop at: no picture is asked, back faces are passed (f22a76fcb967ee59, 0xf98-0x1040). Not far plants' cards with
    // a picture: whole they are blocks.
    RayQuery<RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, 0x40u, sun_ray(from, way, 0.02f, 0.02f + reach));
    while (q.Proceed())
    {
        uint2 head = same_words2(records, 116u * ((q.CandidateInstanceContributionToHitGroupIndex() & 0x3FFFu) + q.CandidateGeometryIndex()));
        if ((head.x & 0x3da00u) == 0u && (head.y & 16u) == 0u)
            q.CommitNonOpaqueTriangleHit();
    }
    if (q.CommittedStatus() != COMMITTED_TRIANGLE_HIT)
        return false;
    SECOND_MET(q, told.lists.x, false)
    return true;
}

// Whether this frame's near ray was sent for a pixel, met or free (its place and tag, above).
bool cell_asked(Told told, uint sizes, uint kind, uint2 at)
{
    if (kind > 2u)
        return false;
    uint tag = ud[1].w >> 16u;
    uint2 picture = second_head(told, sizes, kind, tag, false);
    if (at.x >= picture.x || at.y >= picture.y)
        return false;
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint2 light = answers.Load2(64u + 8u * (((kind + 2u) % 3u * picture.y + at.y) * picture.x + at.x));
    return light.y >> 16u == tag || (light.y == 0u && light.x == (CELL_FREE | tag));
}

// What cars and people leave of the light around, taken off this frame's answer of cell_ray, if it left one (its place and tag, above).
void cell_ray_cars(Told told, uint sizes, uint kind, uint2 at, float cars)
{
    if (kind > 2u)
        return;
    uint2 picture = second_head(told, sizes, kind, ud[1].w >> 16u, false);
    if (at.x >= picture.x || at.y >= picture.y)
        return;
    uint place = 64u + 8u * (((kind + 2u) % 3u * picture.y + at.y) * picture.x + at.x);
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    uint2 light = answers.Load2(place);
    if (light.y >> 16u != ud[1].w >> 16u)
        return;
    float3 left = float3(f16tof32(light.x & 0xffffu), f16tof32(light.x >> 16u), f16tof32(light.y & 0xffffu)) * cars;
    uint3 halves = f32tof16(left);
    answers.Store2(place, uint2(halves.x | halves.y << 16u, halves.z | (light.y & 0xffff0000u)));
}
