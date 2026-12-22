//! How many of the irradiance cache's light probes the title traces again a frame.
//!
//! Most of what a ray hits is lit from the irradiance cache: light probes in a grid around the camera,
//! 32 cells along each axis at five sizes, with 32,768 probes for all of them. A cell keeps its probe
//! for 64 frames after a ray last marked it, and the probes' own rays do much of that marking. A probe
//! is due to be traced again after 64 frames, up to four times as often near the camera. So the cells
//! keep their probes as long as each probe is traced when it is due.
//!
//! `CS_IrradianceCache_Schedule` takes the 256 most overdue ones a frame, which does for less than half of the
//! pool. The test spots have 16,000 to 28,000 in use and 280 to 500 of them due a frame. At 256 a round
//! took 120 frames, and cells went without a probe for some of them, until a ray marked them again. What
//! such a probe lit took its light from another one meanwhile: a wall seen in a reflection went dark for
//! a moment every 3.5 seconds.
//!
//! With [`LEAST`] a frame the whole pool is traced in time. Only probes that are due are taken, and one
//! costs little: 512 a frame took the card 0.02 ms longer than 256 on a GeForce RTX 5070 Ti. No limit
//! at all would take the probes made at once, after a cut, in one frame every 64.

use larp_shader::RootType;
use larp_shader::emit::UserData;

/// `CS_IrradianceCache_Schedule`. It runs twice a frame: for the probes' rays, and for the light on what they hit.
const SCHEDULE: &str = "29cb081b31c4db70";

/// The least probes a frame. The pool in 64 frames is 512; with those near the camera due more often a
/// full one needs up to about 600.
const LEAST: u32 = 640;

pub(crate) fn is_program(hash: &str) -> bool {
    hash == SCHEDULE
}

/// The dword of the program's root values its budget is in, the second of its root constants.
pub(crate) fn dword(user_data: &[UserData]) -> Option<usize> {
    user_data.iter().find(|u| u.root == RootType::Constants && u.dword == 1).map(|u| u.index as usize)
}

/// The budget in place of the title's own: never less than that, and none where it wants none.
/// `probe_budget <n>` in the live controls' `switch.txt` sets another least, 0 the title's own.
pub(crate) fn budget(title: u32) -> u32 {
    let least = crate::live::switch("probe_budget").map_or(LEAST, |n| u32::try_from(n).unwrap_or(0));
    raised(title, least)
}

fn raised(title: u32, least: u32) -> u32 {
    if title == 0 { 0 } else { title.max(least) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_budget_does_for_the_whole_pool_and_is_never_lowered() {
        const { assert!(LEAST >= 32_768 / 64) };
        assert_eq!(raised(256, LEAST), LEAST);
        assert_eq!(raised(2048, LEAST), 2048);
        assert_eq!(raised(256, 0), 256);
        assert_eq!(raised(0, LEAST), 0);
    }
}
