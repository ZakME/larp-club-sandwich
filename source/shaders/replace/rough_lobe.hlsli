// rough_lobe.hlsli: what a rough thing shown by a sharp reflection shines with. Included by split.hlsli (1, 4 and 8) and lamp_seconds.hlsli (PARTS 16).
//
// The street's light around is two pictures, E for the matt part and S for the shine (dce085c07b9414b6, +0xa0): S is the light from about the mirrored
// direction, somewhat wider the rougher the surface is (lobe_way). A hit program has E for both. Here a hit whose shine is a good part of its light gets a ray of its own:
// one way out of the lobe about the mirrored direction, through the near world and then the far one, to the sky, lit like all others (second_met). The
// hit program takes its light for the whole of what comes in for the shine (larp-shader, `rough_lobe.rs`): red's sign says so. No factor: over the
// draws the mean of the answers is the lobe's mean.
//
// How rough a hit is and what part of its light is shine only its own program knows, and that runs after this pass. It leaves both in a word by pixel
// for the next frame: alpha and the share, a byte each, under a mark of this pass, which kind of thing was there (lobe_mark). A pixel that
// shows another thing now looks around itself for one that showed this: whether that is the last frame's word or already this one's, mark and numbers
// belong together (one store). None: no ray in this frame.
//
// A hit whose program is known to be a mirror's (second_taken) keeps its one ray for that while it is smooth enough to be taken whole.

static const uint LOBE_OFF = 0u; // no test bit left: `rough_lobe 0` in switch.txt has it off
static const float LOBE_FROM = 0.10f, LOBE_ALL = 0.15f;                             // the share from which rays are sent, and from which every frame: under it E for S is less than the grain

static const float LOBE_ROUGH = 0.15f;                                              // alpha at which a mirror's answer begins to be taken less than whole (.43 of .35, larp-gpu mirror.rs)

// Where the words begin; 0 without.
uint lobe_words()
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint place = WaveReadLaneFirst(words.Load(156u));
    return place == 0u || (ud[0].z & LOBE_OFF) != 0u ? 0u : place;
}
uint lobe_at(uint2 picture, uint kind, uint2 at) { return 4u * ((kind * picture.y + at.y) * picture.x + at.x); }

#if SPLIT & 1
// Which thing: by what stands in its geometry's record (program, flags and index buffer), never 0. Not by the record's number: the title fills
// that table anew in every frame, and of the things it has in two frames running two thirds get another number (read live: 0.2 to 73 %).
uint lobe_mark(Told told, uint globals, uint which, uint corner)
{
    uint list = select((corner & 0x20000000u) != 0u, told.lists.y, told.lists.x);
    if (which == 0u || list == 0u)
        return 0u;
    uint part = lane_own_word(same_of(list), 64u * (which >> 17u) + 52u) + (which & 0x3ffu);
    uint4 head = same_words4(same_of(table_entry(globals, 0x240u)), 116u * (part & 0x3fffu));
    return sun_rr_xxhash32(head.x, head.w, 0x10b4u) >> 17u | 0x8000u;
}
void lobe_keep(Told told, uint globals, uint2 picture, uint kind, uint2 at, uint which, uint corner, bool met)
{
    uint now = lobe_words();
    if (now == 0u || kind > 2u || any(at >= picture))
        return;
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    uint mark = met ? lobe_mark(told, globals, which, corner) : 0u, found = 0u;
    static const int2 near[9] = { int2(0, 0), int2(2, 0), int2(-2, 0), int2(0, 2), int2(0, -2), int2(9, 0), int2(-9, 0), int2(0, 9), int2(0, -9) };
    for (uint i = 0u; i < 9u && found == 0u && mark != 0u; ++i)
    {
        int2 q = int2(at) + near[i];
        if (any(q < 0) || any(q >= int2(picture)))
            continue;
        uint w = s.Load(now + lobe_at(picture, kind, uint2(q)));
        if (w >> 16u == mark)
            found = w & 0xffffu;
    }
    s.Store(now + lobe_at(picture, kind, at), mark << 16u | found);
}
#endif

#if (SPLIT & 12) || (PARTS & 16)
// Alpha of the pixel's hit if it gets a ray in this frame, else 0.
float lobe_asked(Told told, uint2 picture, uint kind, uint2 at, uint hash)
{
    uint now = lobe_words();
    if (now == 0u || kind > 2u || any(at >= picture))
        return 0.0f;
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    uint w = s.Load(now + lobe_at(picture, kind, at));
    float share = float(w & 0xffu) / 255.0f, alpha = float(w >> 8u & 0xffu) / 255.0f;
    float draw = (float(sun_rr_xxhash32(hash, 0x10beu, 0x51u) & 0xffffu) + 0.5f) / 65536.0f;
    return share > lerp(LOBE_FROM, LOBE_ALL, draw) ? alpha : 0.0f;
}

// The half sphere about a normal as the title lays it out in its probes' pictures (17e736204a05a105, 940c2635dc1312f4 0x2f34-0x307c): equal areas.
float3 lobe_unfold(float2 uv)
{
    float2 q = uv * 2.0f - 1.0f, p = 0.5f * float2(q.x + q.y, q.x - q.y);
    float r = saturate(abs(p.x) + abs(p.y)), turn = r > 0.0f ? 0.78539816f * ((abs(p.y) - abs(p.x)) / max(r, 1e-6f) + 1.0f) : 0.0f, s = r * sqrt(2.0f - r * r);
    return float3((p.x < 0.0f ? -s : s) * cos(turn), (p.y < 0.0f ? -s : s) * sin(turn), 1.0f - r * r);
}
float2 lobe_fold(float3 d)
{
    float r = sqrt(saturate(1.0f - abs(d.z))), f = r * 0.63661977f * atan2(abs(d.y), max(abs(d.x), 1e-9f));
    float2 p = d.z < 0.0f ? float2(1.0f - f, 1.0f - r + f) : float2(r - f, f);
    p = float2(d.x < 0.0f ? -p.x : p.x, d.y < 0.0f ? -p.y : p.y);
    return 0.5f * float2(p.x + p.y, p.x - p.y) + 0.5f;
}

// One way of a lobe about `r`, as the title filters its probes' pictures: seen, faced and mirrored in one direction, weight by the cosine. With
// x = cos2 of the half angle its share is (2 x - 1) / (1 - k x)^2, k = 1 - alpha^2: drawn without the first factor, and kept by it. `n`: never into that surface; 0: any.
float3 lobe_about(float3 r, float3 n, float alpha, uint hash)
{
    float k = clamp(1.0f - alpha * alpha, 0.004f, 0.999999f), low = 1.0f / (1.0f - 0.5f * k), high = 1.0f / (1.0f - k);
    float side = r.z >= 0.0f ? 1.0f : -1.0f, a = -1.0f / (side + r.z), b = r.x * r.y * a;
    float3 across = float3(1.0f + side * r.x * r.x * a, side * b, -side * r.x), up = float3(b, side + r.y * r.y * a, -r.y);
    float3 way = r;
    for (uint i = 0u; i < 12u; ++i)
    {
        uint one = sun_rr_xxhash32(hash, i, 0x10b1u), two = sun_rr_xxhash32(hash, i, 0x10b2u);
        float x = saturate((1.0f - 1.0f / lerp(low, high, (float(one & 0xffffu) + 0.5f) / 65536.0f)) / k), c = 2.0f * x - 1.0f;
        if ((float(one >> 16u) + 0.5f) / 65536.0f > c)
            continue;
        float turn = 6.2831853f * float(two & 0xffffu) / 65536.0f, s = sqrt(saturate(1.0f - c * c));
        float3 w = r * c + (across * cos(turn) + up * sin(turn)) * s;
        if (dot(w, n) >= 0.0f)
        {
            way = w;
            break;
        }
    }
    return way;
}

// The way of the ray for a hit's shine. Up to a roughness of .4 the street has rays of its own there, as wide as the surface is rough. Above it S is
// read from the probe's picture of the half sphere (940c2635dc1312f4, 0x3088-0x31a4), which is a good deal sharper than the surface: 8 x 8 places as
// they are for alpha under .357, from there on turning into 4 x 4 of a lobe of alpha .125, and those into 2 x 2 of .375:
//     level = min(2, log2(1 + 8 max(0, .35 alpha - .125)))            (.35: its constants +0x104, the same by day and night)
// between two levels and four places by their weights. Here one of each is drawn by the same weights, and a way within the place of the 8 x 8. (The
// title's weight 1 / (1 + Y exposure) moves the filtered pictures by .3 % and is left out.)
static const float LOBE_READ = 0.16f;
float3 lobe_way(float3 r, float3 n, float alpha, uint hash)
{
    if (alpha < LOBE_READ)
        return lobe_about(r, n, alpha, hash);
    float side = n.z >= 0.0f ? 1.0f : -1.0f, a = 1.0f / (side + n.z), b = n.x * n.y * a;
    float3 across = float3(side * n.x * n.x * a - 1.0f, side * b, side * n.x), up = float3(b, n.y * n.y * a - side, n.y);
    uint one = sun_rr_xxhash32(hash, 0x10b3u, 1u), two = sun_rr_xxhash32(hash, 0x10b3u, 2u), three = sun_rr_xxhash32(hash, 0x10b3u, 3u);
    float level = min(2.0f, log2(1.0f + 8.0f * max(0.0f, 0.35f * alpha - 0.125f)));
    uint l = min(uint(level + float(one & 0xffffu) / 65536.0f), 2u);
    float many = float(8u >> l);
    float2 at = clamp(lobe_fold(float3(dot(across, r), dot(up, r), dot(n, r))) * many, 0.5f, many - 0.5f) - 0.5f;
    at = min(floor(at + float2(two & 0xffffu, two >> 16u) / 65536.0f), many - 1.0f);
    if (l != 0u)
        at = clamp(floor(8.0f * lobe_fold(lobe_about(lobe_unfold((at + 0.5f) / many), 0.0f, l == 1u ? 0.125f : 0.375f, hash))), 0.0f, 7.0f);
    float3 w = lobe_unfold((at + (float2(three & 0xffffu, three >> 16u) + 0.5f) / 65536.0f) / 8.0f);
    return normalize(across * w.x + up * w.y + n * w.z);
}

// Where the ray begins: as the near ray's (cell_way).
float3 lobe_from(float3 surface, float3 dir, float t, float3 n) { return surface + dir * t + n * (0.01f + 0.001f * t) - dir * (0.02f + 0.002f * t); }

void lobe_answer(uint place, float3 light, uint tag)
{
    RWByteAddressBuffer s = ResourceDescriptorHeap[MIRROR_SLOT];
    uint3 half_light = f32tof16(clamp(light, 0.0f, 60000.0f));
    s.Store2(place, uint2(half_light.x | 0x8000u | half_light.y << 16u, half_light.z | tag << 16u));
}
#endif

#if PARTS & 16
// The same ray once more, for what it met near by (lamp_seconds.hlsli): `hash` is the pass' own of the pixel.
bool lobe_find(Told told, Same records, uint2 picture, uint kind, uint2 at, float3 surface, float3 dir, float t, float3 n, uint hash, out float3 from, out float3 way, out Met m)
{
    from = lobe_from(surface, dir, t, n);
    way = lobe_way(reflect(dir, n), n, lobe_asked(told, picture, kind, at, hash), hash);
    m = (Met)0;
    RayQuery<RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(near_scene, RAY_FLAG_NONE, 0x40u, sun_ray(from, way, 0.02f, 1500.0f));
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
#endif

#if SPLIT & 4
// The near world as the street's own rays go through it (f22a76fcb967ee59: mask 0x40, back faces passed, no picture asked) and then the far one.
Ray_met lobe_ray(Told told, Same records, uint globals, float3 from, float3 way)
{
    float r = asfloat(same_word(same_of(table_entry(globals, 0x320u)), 0x7c8u)), along = dot(from, way), room = r * r - dot(from, from);
    float end = room > 0.0f && r > 0.0f ? sqrt(room + along * along) - along : 0.0f;
    Ray_met m = cell_ray_(told, records, from, way, 1500.0f);
    if (!m.met)
    {
        RayQuery<RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_CULL_BACK_FACING_TRIANGLES | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> f;
        f.TraceRayInline(far_scene, RAY_FLAG_NONE, 0x40u, sun_ray(from, way, max(end, 1.0f), 20000.0f));
        f.Proceed();
        if (f.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
            RAY_MET(f, true, told.lists.y)
    }
    return m;
}
#endif
