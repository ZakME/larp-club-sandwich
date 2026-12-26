//! The world for the rays to the lamps of the light around that have no shadow map.
//!
//! `CS_IrradianceCache_Shade` lights what the rays of the light cache's cells meet, `CS_IrradianceCache_ShadeVerify` lights some of it again and
//! sends back what has changed. For a lamp that wants a shadow map and has none, the
//! translated programs send a ray of ours (`larp-shader`'s `cell_lamps.rs`). The title gives them no ray-tracing structure, so it gets the
//! near one of the cells' own rays, which ran just before them: the hits are from there.
//!
//! Before them on the graphics card, that is: the title records its lists side by side, and the cells' rays mostly after the lamps' program. So
//! the last structure noted then is the one of the frame before, whose places are from the camera of the frame before. See [`Notes::of`].
//!
//! By night alone, and only with `cell_lamps 1` in the live controls' `switch.txt`: the street's own light comes from the same cache, and it is
//! darker with the walls than the title's settled picture. Without the switch the empty structure is bound, no ray
//! meets anything, and the light is the title's.

use std::sync::Mutex;

/// `CS_IrradianceCache_Shade` and `CS_IrradianceCache_ShadeVerify`: always both, or the second gives back what the first has shaded for ever.
const SHADE: [&str; 2] = ["a53a7977fe762268", "5a51983c7d66607b"];
/// The place of the near structure's view in the table of the cells' rays (`crate::bvh::IRRADIANCE_GATHER_WITH_FAR`), in dwords.
const NEAR: u32 = 32;

/// The title addresses of the near structures the cells' last rays were sent in (0 for none), each with its frame, the newest first.
struct Notes([(u64, u64); 3]);

static WORLD: Mutex<Notes> = Mutex::new(Notes([(0, 0); 3]));

impl Notes {
    fn note(&mut self, frame: u64, at: u64) {
        if self.0[0].0 != frame {
            self.0.copy_within(..2, 1);
        }
        self.0[0] = (frame, at);
    }

    /// The near structure of `frame`. If the cells' rays of that frame are not recorded yet: the title has two and builds them by turns, each at
    /// its own address, so it is the one of two frames before, whose address this frame's build writes before the lamps' program runs. Only
    /// where the last three frames went by turns; else the last one there was.
    fn of(&self, frame: u64) -> Option<u64> {
        let [a, b, c] = self.0;
        let turns = (a.0 + 1, b.0 + 2, c.0 + 3) == (frame, frame, frame) && a.1 == c.1 && b.1 != 0;
        Some(if turns { b.1 } else { a.1 }).filter(|&at| at != 0)
    }
}

/// The near structure of the frame now recorded.
fn near() -> Option<u64> {
    WORLD.lock().unwrap_or_else(|e| e.into_inner()).of(crate::frame::current())
}

/// `switch`: what the live controls say of `cell_lamps`.
fn wanted(switch: Option<i64>) -> bool {
    crate::mirror::night() && switch.is_some_and(|n| n > 0)
}

/// The structure to bind for a view of program `hash`: the title's own, `title`, or for the programs of the lamps the one noted here.
/// `dword`: where the program's own table has the view. `ours`: for the run into the reflections' own light cache (`crate::own_light`), which
/// always has the walls.
pub(crate) fn world(hash: &str, dword: Option<u32>, title: Option<u64>, ours: bool) -> Option<u64> {
    if ours && SHADE.contains(&hash) {
        return near();
    }
    world_with(crate::live::switch("cell_lamps"), hash, dword, title)
}

fn world_with(switch: Option<i64>, hash: &str, dword: Option<u32>, title: Option<u64>) -> Option<u64> {
    if SHADE.contains(&hash) {
        return near().filter(|_| wanted(switch));
    }
    if hash == crate::bvh::IRRADIANCE_GATHER_WITH_FAR && dword == Some(NEAR) {
        WORLD.lock().unwrap_or_else(|e| e.into_inner()).note(crate::frame::current(), title.unwrap_or(0));
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamps_get_the_structure_of_their_own_frame() {
        let mut n = Notes([(0, 0); 3]);
        assert_eq!(n.of(10), None);
        n.note(10, 0xa);
        assert_eq!(n.of(10), Some(0xa));
        assert_eq!(n.of(11), Some(0xa), "no turns known yet: the last one");
        n.note(11, 0xb);
        n.note(12, 0xa);
        assert_eq!(n.of(12), Some(0xa), "this frame's rays are recorded already");
        assert_eq!(n.of(13), Some(0xb), "not yet: the other of the two");
        n.note(13, 0xb);
        n.note(13, 0xb);
        assert_eq!(n.of(14), Some(0xa), "noted twice in a frame");
        assert_eq!(n.of(15), Some(0xb), "a frame without the rays: the last one");
        n.note(14, 0xc);
        assert_eq!(n.of(15), Some(0xc), "a new address: the last one until the turns are known again");
        n.note(15, 0);
        assert_eq!(n.of(15), None);
    }

    #[test]
    fn the_lamps_get_the_world_of_the_cells_rays_by_night_when_asked() {
        crate::mirror::set_sun(false);
        let on = |hash, dword, title| world_with(Some(1), hash, dword, title);
        let gather = crate::bvh::IRRADIANCE_GATHER_WITH_FAR;
        assert_eq!(on(gather, Some(NEAR), Some(0x1000)), Some(0x1000));
        assert_eq!(on(gather, Some(16), Some(0x2000)), Some(0x2000));
        assert_eq!(on("0873f80dd84a3c5c", Some(NEAR), Some(0x3000)), Some(0x3000));
        for hash in SHADE {
            assert_eq!(on(hash, None, None), Some(0x1000));
            assert_eq!(world_with(Some(0), hash, None, None), None);
            assert_eq!(world_with(None, hash, None, None), None, "off without the switch");
        }
        assert_eq!(world(SHADE[0], None, None, true), Some(0x1000), "the reflections' own run has them without a switch");
        crate::mirror::set_sun(true);
        assert_eq!(on(SHADE[0], None, None), None);
        assert_eq!(on(SHADE[1], None, None), None);
        crate::mirror::set_sun(false);
        assert_eq!(on(gather, Some(NEAR), None), None);
        assert_eq!(on(SHADE[0], None, None), None);
    }
}
