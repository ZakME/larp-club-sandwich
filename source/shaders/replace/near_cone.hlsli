// near_cone.hlsli: the picture's cones on hits that have sent a near ray too. Included by split.hlsli (4, 16 and 32), where cell_ray.hlsli is known.
//
// The street's light around is what its probe rays bring, and those meet what stands close as well, TIMES what the picture's cones leave
// (FinalGather 940c2635dc1312f4, 0x20c0). A hit that sent a near ray (cell_ray.hlsli) had no cone at all, met or free. Measured by day at four places,
// hits in shade by what our cone takes there: 1.03-1.18 of the street where it takes nothing, 1.8-2.8 where it takes .4 and more; with it .86-1.38.
//
// A free ray leaves the cache to the hit, which takes the cone from its second word (second_word). A ray that met something is taken whole by the hit
// program (near_ray.rs), so there the cone goes onto the answer itself: near_cone_answer, once, in the program that comes after the cones.
//
// Test bits 0x4000000 (no cones) and 0x10000000 (two rounds) together, `sun_dbg 335544320`: off, as before. Alone each means what it did.
static const uint NEAR_CONE = 0x14000000u;
bool near_cone() { return (ud[0].z & NEAR_CONE) != NEAR_CONE; }
bool cones_off() { return (ud[0].z & NEAR_CONE) == 0x4000000u; }
bool cones_twice() { return (ud[0].z & NEAR_CONE) == 0x10000000u; }
void near_cone_answer(Told told, uint sizes, uint kind, uint2 at, float open)
{
    if (near_cone() && open < 1.0f)
        cell_ray_cars(told, sizes, kind, at, open);                                 // (a free ray's mark has no tag: it stays)
}
