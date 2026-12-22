//! How many sun rays a cell of the irradiance cache gets.
//!
//! What a ray hits (reflections, bounced light) and has no sun shadow ray of its own takes the sun of a
//! cell of the irradiance cache around it: leaves above all. The title sends one ray a cell, from its
//! exact middle, and stores lit or not. So a single branch swaying through that line switched whole
//! clumps of leaves in a reflection between lit and dark, several times a second. Ray Reconstruction,
//! which is given the rays as they are, showed every switch.
//!
//! The replacement of the pass (`shaders/replace/cell_sun.hlsli`) sends rays from points spread evenly
//! over the cell and stores the part of them that is lit. `larp-shader`'s `cell_sun.rs` has every program
//! that reads the number take it as a share of the light.

/// `CS_IrradianceCache_ShadowTrace` and `CS_IrradianceCache_ShadowTrace_WithFar`.
const PROGRAMS: [&str; 2] = ["5f13c9550dc4ab39", "f607780aa8e502d0"];

/// The user-data dword the replacement reads the count at: the second of the four root constants the
/// title's programs have, which read the first alone.
pub(crate) const DWORD: usize = 7;

pub(crate) fn is_program(hash: &str) -> bool {
    PROGRAMS.contains(&hash)
}

/// The rays a cell: 0 for the replacement's own number. `cell_sun <n>` in the live controls'
/// `switch.txt` sets another one, up to 64; 1 is the title's single ray.
pub(crate) fn rays() -> u32 {
    crate::live::switch("cell_sun").map_or(0, |n| u32::try_from(n).unwrap_or(0))
}
