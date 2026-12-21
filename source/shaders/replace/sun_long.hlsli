// sun_long.hlsli (local, not LarpSandwich's): the sun's shadow without Ray Reconstruction.
//
// The console's TemporalHQ programs keep a mean of a pixel's last results over 4 frames at most
// (count = min(1 + history's count, cap)) and write, for each 8 x 8 block, a blur width that is the penumbra's
// width divided by the block's least count: the longer the history, the narrower the blur. Through thin gaps
// under a clear sun (the vertical blinds at the test spot spot-7) four frames of half- or quarter-rate rays
// leave single ray hits standing, and the shrunken blur does not fill them in: sparkles inside the discs of
// light. Here the cap is 15 (the count is kept in 4 bits) and the divisor is held at LARP_SUN_BLUR_MOST, 1:
// the whole width whatever the count. Measured in the 0.6.3 source build on its own translation of these
// programs: grain on the wall strip 6.9 -> 3.9, the vane stripes on a character as defined, flicker the same.
// While Ray Reconstruction takes the frames sun_rr.hlsli's cap of 1 and width of 0 come first, so this
// changes nothing there. -DLARP_SUN_HISTORY_CAP=1082130432u -DLARP_SUN_BLUR_MOST=4.0f builds the console's own.
#ifndef LARP_SUN_LONG_INCLUDED
#define LARP_SUN_LONG_INCLUDED

#ifndef LARP_SUN_HISTORY_CAP
#define LARP_SUN_HISTORY_CAP 1097859072u // 15.0
#endif
#ifndef LARP_SUN_BLUR_MOST
#define LARP_SUN_BLUR_MOST 1.0f
#endif

#endif
