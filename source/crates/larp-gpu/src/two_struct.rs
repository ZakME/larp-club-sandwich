//! (local) A ray-tracing structure of the reflections' own, beside the title's.
//!
//! The title keeps one world for all of its rays: the street's light probes, the light cache, shadows, reflections. What we
//! put into it for reflections (plants with the picture's models, grass) the street's rays met too, and trees with all their
//! leaves made the street 4 to 5 % darker by day. Now the title's list has both, its own plants and ours, and each thing in it says whose
//! it is (`larp_hle`'s `rtultra/two_struct.rs`): in the top bits of its geometry's address, which the title copies unread into the
//! instance descriptions of the build ([`MARK`] and the rest). From one such list two top levels are built, the title's without what is
//! ours and a twin without what is the title's alone (`crate::rt`). Both have every instance at its own number, what is left out as an
//! instance of nothing. So everything that goes by an instance's number, and all bottom levels, are shared, and a program is only bound with the
//! other structure ([`theirs`]).
//!
//! One thing of the title's is in ours too: its plants, for rays to the sun ([`side`]). The street's leaves are drawn as dense as the ones a
//! reflection shows, but the ray from them to the sun meets the title's plants for rays, which have fewer leaves and larger ones. With our own a
//! seventh of the leaves that are lit on the street was in shade in the glass. Reflections ask with other bits of the mask (0xC5 and 0xD5, grass
//! 0x02, second ones 0xC0) than rays to the sun (0x20), so one structure has both: the title's plants with the sun's bit alone, ours without it.
//!
//! The twin is a build of the same call and list as the title's, right behind it, always in full, at a place of its own that stays. It is
//! bound only where the record of the title's structure is of the same call ([`crate::rt::structure`]); else the title's own is.
//!
//! On by default; `two_struct 0` in the live controls' `switch.txt` switches it off. After switching off, the list is made and both are built for some
//! frames more ([`LINGER`]): lists recorded before that may still trace the twin.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The bits of an instance's word for its geometry that are an address.
pub const ADDRESS: u64 = (1 << 48) - 1;
/// On every instance of a list with things in it that are not for both.
pub const MARK: u64 = 1 << 48;
/// Only for reflections.
pub const OURS: u64 = 2 << 48;
/// Only for the title's rays.
pub const TITLES: u64 = 4 << 48;
/// In the title's structure rays do not ask for its picture, in ours they do.
pub const SOLID: u64 = 8 << 48;

/// The programs that trace the reflections, all forms of the two: `sr_tracing:CS_RaytraceVBuffer_*` for glass, water, mirrors and car paint, and
/// `CS_RaytraceShadows_*`, whose replacement also has the second ray and the walls of lamps.
const PROGRAMS: [&str; 8] = [
    "0873f80dd84a3c5c",
    "08e50a381bf0a55d",
    "0fa0a1fcb90a8d21",
    "381ef16494cc782d",
    "41d9434155880e8a",
    "51ada146938b49a2",
    "6d7fe7745ab9c6d8",
    "8e5d070d8d4793ea",
];

/// Frames for which the list goes on having both after switching off.
const LINGER: u64 = 8;
/// The last frame it was on, and one more; 0 for never.
static ON: AtomicU64 = AtomicU64::new(0);

fn on(switch: Option<i64>) -> bool {
    switch.is_none_or(|n| n > 0)
}

/// Whether the list is to have the title's own things beside ours. Asked once a frame, where the title fills it.
pub fn both() -> bool {
    lasts(on(crate::live::switch("two_struct")), crate::frame::current(), &ON)
}

fn lasts(on: bool, now: u64, last: &AtomicU64) -> bool {
    if on {
        last.store(now + 1, Relaxed);
    }
    let last = last.load(Relaxed);
    on || last != 0 && now < last + LINGER
}

/// Whether program `hash` traces the reflections' structure. `own_light`: it runs into the reflections' own light cache (`crate::own_light`).
pub(crate) fn theirs(hash: &str, own_light: bool) -> bool {
    (own_light || PROGRAMS.contains(&hash)) && on(crate::live::switch("two_struct"))
}

/// Whether the first description of a list, by its word for the geometry, is of one with both.
pub(crate) fn marked(word: u64) -> bool {
    word & MARK != 0
}

/// The name of the twin of the structure named `at`: no address the card has.
pub(crate) const fn twin(at: u64) -> u64 {
    at | 1 << 62
}

/// What the pass that writes a structure's instances has to do for the one named `name` (its `theirs`): 0 the title's, 1 ours, where rays to
/// the sun meet the title's plants, 2 ours with `sun_plants 0` in `switch.txt`, where they meet ours. (Ours is built anew every frame.)
pub(crate) fn side(name: u64) -> u32 {
    if !is_twin(name) { 0 } else if crate::live::switch("sun_plants") == Some(0) { 2 } else { 1 }
}

/// The structure a twin is of; any other name as it is.
pub(crate) const fn title_of(name: u64) -> u64 {
    name & !(1 << 62)
}

pub(crate) const fn is_twin(name: u64) -> bool {
    name & 1 << 62 != 0
}

/// Says the first twin and every larger one.
pub(crate) fn built(count: u32, room: u32, bytes: u64) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_max(bytes, Relaxed) < bytes {
        tracing::info!(count, room, mib = bytes as f64 / f64::from(1 << 20), "reflections have a ray structure of their own (local)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_switching_off_the_list_has_both_for_some_frames() {
        let last = AtomicU64::new(0);
        assert!(!lasts(false, 0, &last) && !lasts(false, 5, &last));
        assert!(lasts(true, 10, &last));
        assert!(lasts(false, 11, &last) && lasts(false, 10 + LINGER, &last));
        assert!(!lasts(false, 11 + LINGER, &last));
        assert!(on(Some(1)) && !on(Some(0)) && on(None));
    }

    #[test]
    fn a_twin_has_a_name_of_its_own() {
        let at = 0x0123_4567_8900;
        assert!(is_twin(twin(at)) && !is_twin(at));
        assert_eq!((side(at), side(twin(at))), (0, 1));
        assert_eq!((title_of(twin(at)), title_of(at)), (at, at));
        assert!(twin(at) > ADDRESS && [MARK, OURS, TITLES, SOLID].iter().all(|b| b & ADDRESS == 0));
        assert!(marked(at | MARK | OURS) && !marked(at));
    }

    #[test]
    fn only_the_reflections_are_theirs() {
        assert!(PROGRAMS.is_sorted());
        for street in ["3592426e3e9142d8", "b58eb3ca6ee46427", "a53a7977fe762268", "f22a76fcb967ee59", "be59cd593738e557"] {
            assert!(!PROGRAMS.contains(&street));
        }
        assert!(PROGRAMS.contains(&crate::mirror::PASS) && PROGRAMS.contains(&crate::rr_objects::TRACE));
    }
}
