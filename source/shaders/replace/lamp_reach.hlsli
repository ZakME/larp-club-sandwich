// lamp_reach.hlsli: which lamps can light a place at all, asked before the lamps' whole rule is worked out. Included by the sun ray pass of the
// reflections (0873f80dd84a3c5c) for its third, fourth and fifth program.
//
// It takes nothing off the picture: the short list is asked by the same numbers as the lamps themselves were, and lamp_near leaves out only lamps
// that lamp_light (second_lights.hlsli) gives no light for, by its first two conditions, the reach (1 - (reach d^2)^2 > 0) and a spot's cone
// (cos * x + y > 0). Both are asked with some room to spare, as the numbers are rounded elsewhere.

// A lamp's ball: its middle, how far its light goes (a tube: from its nearest point), and a spot's axis and least cosine (-2: no cone).
struct Lamp_ball { float3 at; float far; float3 axis; float edge; };
Lamp_ball lamp_ball(Same lights, uint number)
{
    uint o = 512u * number;
    uint4 w0 = same_words4(lights, o), w16 = same_words4(lights, o + 16u);
    uint type = w16.z >> 30u;
    float reach = f16tof32(w0.w);
    Lamp_ball b;
    b.at = asfloat(w0.xyz);
    b.far = reach > 0.0f ? 1.01f * rsqrt(reach) + 0.05f : 1e9f;
    if (type == 2u)
        b.far += abs(lamp_halves(same_word(lights, o + 44u)).y);                     // (twice what it is)
    b.axis = 0.0f;
    b.edge = -2.0f;
    if (type == 1u)
    {
        float2 cone = lamp_halves(w16.w);
        b.axis = lamp_axis(w16.yz);
        if (cone.x > 0.0f && cone.y < 0.0f)
            b.edge = -cone.y / cone.x - 0.01f;
    }
    return b;
}

// Whether its light comes within `round` of `p`. (A cone wider than a half ball is taken as none.)
bool lamp_near(Lamp_ball b, float3 p, float round)
{
    float3 c = p - b.at;
    float d2 = dot(c, c), far = b.far + round;
    if (!(d2 < far * far))
        return false;
    if (!(b.edge > 0.0f))
        return true;
    float along = dot(c, b.axis), side = sqrt(max(d2 - along * along, 0.0f)), sine = sqrt(saturate(1.0f - b.edge * b.edge));
    return side * b.edge - along * sine < round + 0.02f;                            // (how far outside of the cone's side)
}

static const uint LAMPS_ALL = 248u;                                                 // (as many as the title has at most)

// The lamps' short list, behind the far lamps' picture in the answers (crates/larp-gpu/src/mirror.rs, LIST), or 0: there are no answers.
// A lamp of the title's is 512 bytes, and what a wave asks of all of them (air_glow) lies in five places of each: that was a fifth of the third
// program's time. Here it is 16 bytes a lamp: the middle, and how far its light goes in the air, less than 0 for a tube, 0 for one that has none there.
uint lamp_list()
{
    ByteAddressBuffer words = ResourceDescriptorHeap[MIRROR_WORDS_SLOT];
    uint2 lit = WaveReadLaneFirst(uint2(words.Load(148u), words.Load(132u)));
    return lit.x != 0u && lit.y != 0u ? lit.x + 8u * lit.y : 0u;
}

// The fifth program's first group makes it, before the third runs. `lane`: 0 to 31.
void lamp_list_make(uint globals, uint lane)
{
    uint list = lamp_list();
    if (list == 0u)
        return;
    Same lights = same_of(table_entry(globals, 0x3c0u));
    uint count = same_word(same_of(table_entry(globals, 0x320u)), 0x6f0u);          // how many lamps there are
    RWByteAddressBuffer answers = ResourceDescriptorHeap[MIRROR_SLOT];
    for (uint i = lane; i < LAMPS_ALL; i += 32u)
    {
        uint at = 512u * i, flags = same_word(lights, at + 24u), type = flags >> 30u;
        float reach = f16tof32(same_word(lights, at + 124u) >> 16u);
        bool none = i >= count || (flags & 0x120000u) != 0u || type == 3u || !(reach > 0.0f) || !(asfloat(same_word(lights, at + 88u)) > 0.0f);
        uint far = none ? 0u : max(asuint(rsqrt(reach)), 1u) | (type == 2u ? 0x80000000u : 0u);     // (1: a reach of none at all is no "none", for the
        answers.Store4(list + 16u * i, uint4(same_words3(lights, at), far));                        // wave draws for each lamp it takes, lit or not)
    }
}
