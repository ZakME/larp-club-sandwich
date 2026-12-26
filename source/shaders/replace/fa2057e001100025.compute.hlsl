// The lit windows of far towers in reflections (crates/larp-gpu/src/far_windows.rs). No program of the title's has this hash: it is a pass
// of our own, recorded right after the reflections' last program that writes a ray's light (130d3d04172e5456, CS_ResolveScreenSpace), over
// the same views. It is dispatched for the whole picture, for that program's own list has only the rays it answers itself.
//
// Past a building's own distance the title draws every window of it as a small quad over the street's picture (PS_DistantWindowEmissives,
// b611cae927f41d36, with VS_DistantWindowEmissives, 5661fc67ffeefd94), which is in no ray tracing structure. Here each reflected way is put
// through the same quads, as far as it goes before what the title's ray hit, and what they shine goes on top of the ray's light:
//
// - which quad: its corners pos, pos - A, pos - B, pos - A - B, pushed off the wall by the building's level, larger past some 3 km so that
//   it is never less than a line of the picture high (VS 0x10c-0x450);
// - its light: the building's light by the time of day, the window's own state, the palette, the pane's tint by the angle (VS 0x4c0-0x960);
// - the picture of the room: the atlas, to the power 1.3 (PS 0x160-0x20c);
// - all distances by the whole way, from the eye over the mirror; and it goes through the air as the hit's own light does: the hits'
//   formula for what the air lets through (CS_ResolveScreenSpace 0xa00-0x29c0), from the mirror to the window. The air before the mirror
//   comes over all of it later, as on the street.
//
// Not taken over: the clouds of fog in boxes (that program's loops at 0x1418 and 0x2150), and the camera's walk through the planet.
#include "view_heap_layout.hlsli"

cbuffer Told : register(b0, space0)
{
    // Slots of the title's views, as the title's program has them in its tables (bit 31: bytes of the heap view, in units of 16).
    uint t_hits, t_view, t_words, t_depth, t_light, t_frame, t_sizes, t_exposure;
    uint t_air, t_fog, t_place, t_ramp, t_ground, t_rain, t_sky_shape, kind;
    uint head;                                          // where this frame's numbers begin in `store`, in bytes
    uint test;                                          // 1: every window that is met shines the same (for looking at places alone)
    uint2 spare;
};
ByteAddressBuffer view_shifts : register(t0, space0);
ByteAddressBuffer store : register(t1, space0);
SamplerState clamped : register(s0, space0);            // the air's ramp
SamplerState wrapped : register(s1, space0);            // the rain's map and the atlas
SamplerState bordered : register(s2, space0);           // the ground's fog

struct Same { uint slot, first; };
Same same_of(uint e)
{
    Same s;
    s.slot = (e >> 31u) != 0u ? HEAP_VIEW_SLOT : min(e & 0x1fffffffu, NULL_SLOT);
    s.first = (e >> 31u) != 0u ? e << 4u : view_shifts.Load(min(s.slot, 2097151u) << 2u);
    return s;
}
uint word(Same s, uint at) { ByteAddressBuffer b = ResourceDescriptorHeap[s.slot]; return b.Load(s.first + at); }
float f1(Same s, uint at) { return asfloat(word(s, at)); }
float2 f2(Same s, uint at) { ByteAddressBuffer b = ResourceDescriptorHeap[s.slot]; return asfloat(b.Load2(s.first + at)); }
float3 f3(Same s, uint at) { ByteAddressBuffer b = ResourceDescriptorHeap[s.slot]; return asfloat(b.Load3(s.first + at)); }
float4 f4(Same s, uint at) { ByteAddressBuffer b = ResourceDescriptorHeap[s.slot]; return asfloat(b.Load4(s.first + at)); }
Texture2D<float4> picture(uint e) { Texture2D<float4> t = ResourceDescriptorHeap[min(e, NULL_SLOT)]; return t; }

// ---- this frame's numbers (far_windows.rs, `Frame`) ----
static const uint N_FILES = 0u, N_TIME = 4u, N_CELLS = 8u, N_GAMMA = 12u, N_STRENGTH = 16u, N_FADE = 20u, N_PANE = 24u, N_PANE_MOST = 28u;
static const uint N_LEVEL = 32u, N_NEAREST = 36u, N_ATLAS = 40u, N_SEED = 44u, N_START = 48u, N_PUSH = 52u, N_FACTORS = 64u, N_OFFS = 96u, N_PALETTE = 128u, N_LIST = 400u;
static const uint FILE = 64u;                           // a file: box (6 floats), its nodes, windows, types, groups, half its largest window, `nearest`
static const uint NODE = 32u, WINDOW = 32u, TYPE = 100u, GROUP = 20u;

// `before`: from the eye to the mirror; `eye`: the eye behind the mirror, from which all distances count; `squash`: depth by way
struct Way { float3 from, dir, eye; float before, end, squash, size_at, push; };

float half_of(uint w) { return f16tof32(w); }

// Within the title's box: how far the way goes before it is in, or -1.
float enter(float3 lo, float3 hi, float3 from, float3 over, float end)
{
    float3 a = (lo - from) * over, b = (hi - from) * over, n = min(a, b), f = max(a, b);
    float t0 = max(max(n.x, n.y), max(n.z, 0.0f)), t1 = min(min(f.x, f.y), min(f.z, end));
    return t0 <= t1 ? t0 : -1.0f;
}

// The title's curve between a building's two distances of a level (0x4da94d0).
float level_reach(uint type, uint level)
{
    uint two = store.Load(type + 16u + 4u * level);
    float near = float(two & 0xffffu), far = float(two >> 16u);
    return far + (near - far) * asfloat(store.Load(head + N_FACTORS + 4u * level));
}

static const float3 PANES[8] = { float3(15.0f, 12.5f, 12.5f), float3(30.0f, 7.5f, 10.0f), float3(50.0f, 15.0f, 7.5f), float3(45.0f, 40.0f, 40.0f),
                                 float3(22.5f, 12.5f, 15.0f), float3(200.0f, 125.0f, 125.0f), float3(30.0f, 40.0f, 40.0f), float3(350.0f, 200.0f, 150.0f) };

// One window. Its light, or 0; `t`: how far from the mirror it is met.
float3 window_light(uint at, uint types, uint groups, Way way, out float t)
{
    t = 0.0f;
    uint4 w0 = store.Load4(at), w1 = store.Load4(at + 16u);
    float3 pos = asfloat(w0.xyz);
    float3 a = float3(half_of(w0.w), half_of(w0.w >> 16u), half_of(w1.x)), b = float3(half_of(w1.x >> 16u), half_of(w1.y), half_of(w1.y >> 16u));
    float3 n = cross(a, b);
    float area = dot(n, n);
    if (!(area > 0.0f))
        return 0.0f;
    n /= sqrt(area);
    float slant = dot(n, way.dir);
    if (abs(slant) < 1e-5f)
        return 0.0f;
    float plain = dot(pos - way.from, n) / slant;                                   // on the wall itself: enough to pass over most
    float s = clamp((way.before + plain) * way.squash / way.size_at, 1.0f, 4.0f);
    float shift = s * way.push / abs(slant);                                        // the most its push off the wall can move it
    if (plain + shift <= 0.0f || plain - shift > way.end)
        return 0.0f;
    float3 x0 = way.from + way.dir * plain - pos;
    float aa = dot(a, a), bb = dot(b, b), ab = dot(a, b), den = aa * bb - ab * ab;
    if (!(den > 0.0f))
        return 0.0f;
    float beside = length(x0 + 0.5f * (a + b));
    if (beside > 0.5f * s * (sqrt(aa) + sqrt(bb)) + shift)
        return 0.0f;
    uint type = types + TYPE * (w1.z & 0xffffu);
    uint group_at = store.Load(type + 12u);
    bool whole = (group_at >> 31u) == 0u;                                           // it has its distances by level
    float3 centre = asfloat(store.Load3(type));
    uint level = store.Load(head + N_LEVEL), first = store.Load(head + N_START);
    float fade_over = asfloat(store.Load(head + N_FADE)), hi = whole ? level_reach(type, min(level, 5u)) : asfloat(store.Load(type + 16u));
    float d = distance(centre, way.eye), lo = max(0.0f, hi - fade_over);
    float fade = hi > lo ? saturate((d - lo) / (hi - lo)) : (d >= hi ? 1.0f : 0.0f);
    if (!(fade > 0.0f))
        return 0.0f;
    uint which = 5u;
    if (whole)
        for (which = min(first, 5u); which < 5u; ++which)
        {
            if (distance(asfloat(store.Load3(type + 40u + 12u * which)), way.eye) < level_reach(type, which))
                break;
        }
    float off = s * asfloat(store.Load(head + N_OFFS + 4u * (whole ? which : min(store.Load(type + 20u), 5u))));
    t = dot(pos + n * off - way.from, n) / slant;
    if (!(t > 0.0f) || t > way.end)
        return 0.0f;
    // The quad scaled about its middle: pos + (s - 1) / 2 (A + B) and from there along -s A and -s B.
    float3 x = way.from + way.dir * t - (pos + n * off + 0.5f * (s - 1.0f) * (a + b));
    float xa = -dot(x, a), xb = -dot(x, b);
    float u = (xa * bb - xb * ab) / (den * s), v = (xb * aa - xa * ab) / (den * s);
    if (u < 0.0f || u > 1.0f || v < 0.0f || v > 1.0f)
        return 0.0f;

    // The light, by the building's group and the window's state.
    uint state = w1.w, group = groups + GROUP * (group_at & 0xffffffu);
    uint2 g0 = store.Load2(group);
    uint3 g1 = store.Load3(group + 8u);
    uint h = ((state >> 6u) & 63u) + g0.y + store.Load(head + N_SEED);
    h ^= h >> 16u; h *= 0x85ebca6bu; h ^= h >> 13u; h *= 0xc2b2ae35u; h ^= h >> 16u;
    uint span = (g1.x >> 16u) * 60u;
    bool late = asuint(store.Load(head + N_TIME)) >= (g1.x & 0xffffu) * 60u + (span != 0u ? h % span : 0u);
    float bright = (state >> 29u & 1u) != 0u ? 1.0f : half_of(late ? g0.x : g0.x >> 16u);
    uint colour = late ? g1.y : g1.z;
    if (colour == 0u)
    {
        if ((state >> 28u & 1u) != 0u)
            return 0.0f;
        colour = (state >> 31u) != 0u && (g1.y & 0xffffffu) != 0u ? g1.y : store.Load(head + N_PALETTE + 4u * (state & 63u));
    }
    if (!(bright > 0.0f))
        return 0.0f;
    float3 c = float3(colour & 0xffu, colour >> 8u & 0xffu, colour >> 16u & 0xffu) * (bright * fade / 255.0f);
    float pane = min(asfloat(store.Load(head + N_PANE_MOST)), asfloat(store.Load(head + N_PANE)) / max(1e-4f, abs(slant)));
    c = round(saturate(c * exp(-pane * PANES[state >> 12u & 7u])) * 255.0f) / 255.0f;
    if (!any(c > 0.0f))
        return 0.0f;
    if (test == 1u)
        return 1.0f;

    // The room's picture (the title takes its finest level at any distance). It begins at the corner pos - A: the VS gives pos
    // the cell's right edge (0x378 with 0x394-0x524).
    uint cell = w1.z >> 16u & 0xffu, cells = max(1u, store.Load(head + N_CELLS)), atlas = store.Load(head + N_ATLAS);
    float2 uv = (float2(cell % cells, cell / cells) + float2(1.0f - u, v)) / float(cells);
    float3 room = picture(atlas).SampleLevel(wrapped, uv, 0.0f).rgb;
    return c * pow(max(room, 0.0f), asfloat(store.Load(head + N_GAMMA))) * asfloat(store.Load(head + N_STRENGTH));
}

// ---- what the air lets through ----

struct Air { Same air, fog, place, shape; float3 world; };
float2 to_ground(Air a, float3 p) { return float2(f1(a.fog, 0x210u) * p.x + f1(a.fog, 0x220u), 1.0f - f1(a.fog, 0x224u) - f1(a.fog, 0x214u) * p.y); }

// How much of the light a metre of air takes away, at `p` in the world, `way` metres from the mirror.
float3 thickness(Air a, float3 p, float way)
{
    float planet = f1(a.fog, 0x918u);
    float2 centre = f2(a.shape, 0x258u);
    float r = length(float3(p.xy - centre, p.z + planet)), high = r - planet;
    float from = saturate(f1(a.air, 0xe0u) * way), k = f1(a.air, 0xb8u), c = f1(a.air, 0xbcu);
    float bend = k > from ? k * from / (c * (k - from) + from) : (from - 1.0f) * (1.0f - k) / ((1.00000095f - from) - c * (k - from)) + 1.0f;
    float2 most = f2(a.air, 0xc0u), slope = f2(a.air, 0xe4u);
    float m = ((most.y - most.x) * saturate(r * slope.x + slope.y) + most.x) * ((f1(a.air, 0xb4u) - 1.0f) * saturate(bend) + 1.0f);
    float up = sqrt(saturate(high * 0.00025f));
    float3 takes = picture(t_ramp).SampleLevel(clamped, float2(up, 0.625f), 0.0f).rgb * m;
    if (p.z < f1(a.place, 0x6dcu))
    {
        float3 g = picture(t_ground).SampleLevel(bordered, to_ground(a, p), 0.0f).xyz;
        takes += saturate((g.x - p.z) / (1e-7f + f1(a.fog, 0xa7cu))) * g.z * f3(a.fog, 0x390u);
    }
    float4 low = f4(a.fog, 0x420u), high_ = f4(a.fog, 0x430u);
    float one = saturate(1.0f - (high - low.x) * low.y), two = saturate(1.0f - (high - high_.x) * high_.y);
    takes += (low.z * one * one * one + high_.z * two * two * two) * f3(a.fog, 0x380u);
    float base = f1(a.fog, 0x3e0u), lift = saturate(1.0f - high / base);
    float2 drift = f2(a.fog, 0x848u);
    float rain = picture(t_rain).SampleLevel(wrapped, (p.xy + drift * lift) * f1(a.fog, 0x3f0u) + 0.5f, 0.0f).x;
    if (rain != 0.0f)
        takes += f1(a.fog, 0xa9cu) * rain * saturate(1.0f - 20.0f * (saturate((high - base) * f1(a.fog, 0x3e8u)) - (f1(a.fog, 0x83cu) - 0.05f))) * f3(a.fog, 0x3a0u);
    return takes;
}

// From the mirror at `from` to `t` along `dir`; the hits' own two stretches (0xe4c-0xe94, 0x1be8-0x1c84): the first is the
// whole way cut into a whole number of stretches of about 200 m, the second always begins at 200 m.
float3 through(Air a, float3 from, float3 dir, float t)
{
    float2 begins = f2(a.fog, 0xb70u), eye = f2(a.fog, 0xb78u);
    float part = saturate(t * begins.x + begins.y) * saturate(length(from) * eye.x + eye.y);
    float3 left = 1.0f;
    if (part > 0.0f)
    {
        float most = min(t, f1(a.fog, 0x808u)), first = min(max(most / max(1.0f, round(most * 0.005f)), 1e-6f), max(most, 0.01f));
        float3 world = from + a.world;
        left = exp(-first * thickness(a, world + dir * min(0.5f * first, most), 0.0f));
        if (t > 200.0f)
        {
            float rest = min(t - 200.0f, max(most - 200.0f, 0.01f));
            left *= exp(-rest * thickness(a, world + dir * min(200.0f + 0.5f * rest, most), 200.0f));
        }
        left = 1.0f + (left - 1.0f) * part;
    }
    if (t < 10000.0f)
    {
        float2 ends = f2(a.fog, 0xa10u);
        left *= max(0.05f, saturate(t * ends.x + ends.y));
    }
    return left;
}

// ---- the picture ----

// Which of the full picture's pixels a traced one stands for (CS_ResolveScreenSpace 0x188-0x280).
uint2 full_pixel(Same sizes, uint2 p)
{
    float4 small = f4(sizes, 16u * kind), full = f4(sizes, 16u * (kind + 3u));
    if (small.x == full.x)
        return p;
    ByteAddressBuffer b = ResourceDescriptorHeap[sizes.slot];
    uint2 turn = b.Load2(sizes.first + 16u * (kind + 32u));
    const uint m = 0x19660du, c = 0x3c6ef35fu;
    uint2 at = uint2(round(full.xy * small.zw)) * p;
    uint x = at.y * m + c, y = (x + at.x) * m + c;
    x = y * m + x; x ^= x >> 16u;
    y = ((y >> 16u) ^ y) + x * m; x = y * m + x;
    return at + ((uint2((y >> 16u) ^ y, (x >> 16u) ^ x) + turn) & 1u);
}

float3 octahedron(uint w)
{
    float2 e = float2(w & 0xfffu, w >> 12u & 0xfffu) * (2.0f / 4095.0f) - 1.0f;
    float z = 1.0f - abs(e.x) - abs(e.y), fold = saturate(-z);
    return normalize(float3(e.x + (e.x >= 0.0f ? -fold : fold), e.y + (e.y >= 0.0f ? -fold : fold), z));
}

[numthreads(8, 8, 1)]
void main(uint2 pixel : SV_DispatchThreadID)
{
    Same sizes = same_of(t_sizes);
    float4 small = f4(sizes, 16u * kind);
    if (any(float2(pixel) >= small.xy))
        return;
    uint files = store.Load(head + N_FILES);
    if (files == 0u)
        return;
    Texture2D<uint> words = ResourceDescriptorHeap[min(t_words, NULL_SLOT)];
    uint w = words.Load(int3(pixel, 0));
    if (w == 0xffffffffu || (w >> 31u) == 0u || (w >> 29u & 1u) != 0u)              // no ray was sent
        return;
    float depth = picture(t_depth).Load(int3(pixel, 0)).x;
    if (!(depth > 0.0f) || depth > 1e6f)
        return;

    // How far the ray went. A hit that was seen on the street's own picture (word 1 is 0) has its windows from there.
    Buffer<float4> hits = ResourceDescriptorHeap[min(t_hits, NULL_SLOT)];
    uint at = 3u * (pixel.y * uint(small.x) + pixel.x);
    uint h1 = asuint(hits[at + 1u].x);
    if (h1 == 0u)
        return;
    uint h2 = asuint(hits[at + 2u].x);
    bool sky = (h2 >> 31u) == 0u || (h1 & 0x3ffu) == 0x3ffu;
    uint bits = asuint(hits[at].x) & 0x7fffu;
    // (the word has it rounded to a half: the wall may be up to half a step further on)
    float end = sky ? 1e6f : f16tof32(min(bits, 0x7bfeu)) + 0.5f * (f16tof32(min(bits, 0x7bfeu) + 1u) - f16tof32(min(bits, 0x7bfeu)));

    // No window is lit nearer to the eye than its building's distance less the fade: `nearest` is that for the nearest of its windows,
    // of all files and of each. Most rays end before it.
    Same view = same_of(t_view), frame = same_of(t_frame);
    float2 full = f2(view, 68u);
    uint2 p = full_pixel(sizes, pixel);
    float2 ndc = float2(2.0f, -2.0f) * (float2(p) + 0.5f) / full + float2(-1.0f, 1.0f);
    float3 r0 = f3(view, 16u), r1 = f3(view, 28u), r2 = f3(view, 40u);               // the rows of the matrix from the picture into the world
    float3 ray = float3(dot(r0, float3(ndc, 1.0f)), dot(r1, float3(ndc, 1.0f)), dot(r2, float3(ndc, 1.0f)));
    float along = length(ray);
    float reach = depth * along + end;
    if (reach < asfloat(store.Load(head + N_NEAREST)))
        return;
    float3 from = ray * (depth * 0.9995f), eye = ray / along, n = octahedron(w);
    float3 dir = eye - 2.0f * dot(eye, n) * n;
    float3 world = -f3(frame, 192u);

    Way way;
    way.from = from + world;
    way.dir = dir;
    way.before = depth * along;
    way.eye = way.from - dir * way.before;
    way.end = end;
    way.squash = 1.0f / along;                                                      // (a ray's depth is one a unit of `ray`)
    way.size_at = f1(view, 72u) * f1(frame, 84u);
    way.push = asfloat(store.Load(head + N_PUSH));
    float3 over = 1.0f / (select(dir >= 0.0f, 1.0f, -1.0f) * max(abs(dir), 1e-7f));

    Air air;
    air.air = same_of(t_air); air.fog = same_of(t_fog); air.place = same_of(t_place); air.shape = same_of(t_sky_shape); air.world = world;
    float3 sum = 0.0f;
    [loop] for (uint i = 0u; i < files; ++i)
    {
        uint file = head + N_LIST + FILE * i;
        float3 lo = asfloat(store.Load3(file)), hi = asfloat(store.Load3(file + 12u));
        uint4 parts = store.Load4(file + 24u);
        if (reach < asfloat(store.Load(file + 44u)))
            continue;
        // A window is pushed off its wall and is larger far away: the boxes with it.
        float far_corner = way.before + length(max(abs(lo - way.from), abs(hi - way.from)));
        float s = clamp(far_corner / way.size_at, 1.0f, 4.0f), wider = s * way.push + (s - 1.0f) * asfloat(store.Load(file + 40u));
        if (enter(lo - wider, hi + wider, way.from, over, end) < 0.0f)
            continue;
        uint stack[32], held = 0u, node = 0u;
        [loop] for (uint step = 0u; step < 4096u; ++step)
        {
            uint2 kids = store.Load2(parts.x + NODE * node + 24u);
            if (kids.y != 0u)
            {
                for (uint k = 0u; k < kids.y; ++k)
                {
                    float t;
                    float3 c = window_light(parts.y + WINDOW * (kids.x + k), parts.z, parts.w, way, t);
                    if (any(c > 0.0f))
                        sum += c * through(air, from, dir, t);
                }
            }
            else
            {
                float t0[2];
                for (uint k = 0u; k < 2u; ++k)
                {
                    uint at_k = parts.x + NODE * (kids.x + k);
                    t0[k] = enter(asfloat(store.Load3(at_k)) - wider, asfloat(store.Load3(at_k + 12u)) + wider, way.from, over, end);
                }
                if (t0[0] >= 0.0f)
                {
                    if (t0[1] >= 0.0f && held < 32u)
                        stack[held++] = kids.x + 1u;
                    node = kids.x;
                    continue;
                }
                if (t0[1] >= 0.0f)
                {
                    node = kids.x + 1u;
                    continue;
                }
            }
            if (held == 0u)
                break;
            node = stack[--held];
        }
    }
    if (!any(sum > 0.0f))
        return;
    RWTexture2D<float4> light = ResourceDescriptorHeap[min(t_light, NULL_SLOT)];
    float4 old = light[pixel];
    light[pixel] = float4(old.rgb + sum * f1(same_of(t_exposure), 4u), old.a);
}
