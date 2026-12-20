// a41f0b553a07e79d, compute, the Ray Reconstruction variant: RTShadowTrace32TemporalHQ_OneOver2RPP_TiledFarOnly.
//
// Runs the code of RTShadowTrace32TemporalHQ_TiledFarOnly (813783478ebb80e6.compute.hlsl), which traces every
// pixel of its tiles each frame, in place of this program's own, which traces one pixel in two and gives the
// others their history. An addition of ours, not the console's.
//
// Why: the passes that class the screen's tiles give every traced tile the class of the fullest rate (their
// rules in crates/larp-shader/src/emit/by_hash/code.rs), but which program takes a class is the title's
// choice on the CPU. A run at the settings tested (DLSS Ultra Quality at 3440 x 1440) executed
// ffd9788ba9fec033, the tiled half-rate program, and none of the eight full-rate ones: their tiles kept the
// console's averaging and blur, and Ray Reconstruction got none of the sun's shadow raw
// (crates/larp-gpu/src/rr_sun.rs counted no execution of the eight). This is its far-only form, given the
// same.
//
// Why the code fits: the two programs bind the same (the .views beside them, the root views, 12 dwords of
// user data, rows 1 and 2 read alike), take their tiles from the same list and write the same views, for each
// pixel and for each 8 x 8 block; and in the console's own frames a tile goes from one rate to the other
// between frames, so each reads what the other stored. They differ in the groups a tile has: 4 here, 8 in the
// full-rate program's dispatch. So each group here runs two of the full-rate program's (LARP_SUN_TWO_GROUPS,
// in main of 813783478ebb80e6.compute.hlsl), and a tile's 4 groups trace all 256 of its pixels.
//
// The word of crates/larp-gpu/src/rr_sun.rs is written for this program too: while Ray Reconstruction takes
// the frames its tiles' shadow reaches it unaveraged and unblurred, as a full-rate program's does.
//
// The cost, while it is bound: about twice this program's time on the card, every pixel being traced where one in two was.
//
// Only while Ray Reconstruction denoises the frames: the layer builds this file (a41f0b553a07e79d.compute.rr.dxil) as a second
// pipeline of the program and binds it in place of a41f0b553a07e79d.compute.hlsl, the program's own half-rate
// translation, only while crate::dlss::rr_denoising() (crates/larp-gpu/src/pipeline/host.rs, rr_strip_sibling;
// larp_shader's RrStrip::SunFullRate). Without Ray Reconstruction the half-rate program runs as before and this
// costs no time on the card.

#define LARP_SUN_TWO_GROUPS
#include "view_heap_layout.hlsli"
#include "813783478ebb80e6.compute.hlsl"
