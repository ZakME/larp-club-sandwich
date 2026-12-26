// The third program of this pass: the lamps' glow in the air between a mirror and what it shows (air_lamps.hlsli), and the
// city's (air_city.hlsli). It runs right after the second half, over the same bindings, while one of the two is on (crates/larp-gpu/src/draw.rs, `run_after`).
// Also the street's far lamps (far_lamps.hlsli) and, by night, the shadow of lamps that have no map (lamp_walls.hlsli).
#define PARTS 8
#include "0873f80dd84a3c5c.compute.hlsl"
