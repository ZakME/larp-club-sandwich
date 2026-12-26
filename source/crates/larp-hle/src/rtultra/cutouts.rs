//! (local) Lattices, fences and vents in ray-traced reflections: things whose picture has holes. Read in build 1.0.2.1
//! (b99f876b).
//!
//! On the street such a pixel is there when its alpha is over a number that is another one for every pixel and frame, so what is
//! half see-through in the picture is half see-through there. A ray took all that is over 0.1 as solid, and a shutter's lattice,
//! whose holes have an alpha of about a half, was a flat plate. The reflection traces have such a number now for parts whose limit is
//! [`MARK`] (`larp-shader`'s `emit/by_hash/code.rs`). For all other rays, the sun's too, that is the 0.1 it was; the street's
//! shadows have one limit for all pixels as well.
//!
//! The title has a limit of 0.0039 for one material, a kind of ground cover; that number is the mark now, and the ground cover has
//! 0.1 as its other kinds do. Leaves do not get it: the street has them thicker than their alpha, and with this they are too thin.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use super::fixes::Fix;
use super::materials::Materials;
use super::{read, write};

/// 0.0997: the upper half of 0.1, and as the lower one that of the float 10, which is what the traces take their random number by
/// ([`super::opacity`]).
pub(super) const MARK: [u8; 4] = 0x3DCC_4120u32.to_le_bytes();
const LIMITS: Fix = Fix {
    name: "lattices",
    without: "lattices are solid in reflections",
    // Read in one place, `title+0x4ee1219`, where a part gets its limit.
    patches: &[(0x0616_DE74, &0x3B80_7BBBu32.to_le_bytes(), &MARK)],
};
static ON: AtomicBool = AtomicBool::new(false);

/// `grass_batch`, the one that had 0.0039.
const GROUND: u32 = 0x10D7_3576;

/// By name: `standard_cutout_hbb`, `_ground`, `_secmo`; `standard_dirt_cutout`, `_ground`, `_secmo`; `standard_2lyr_cutout_hbb`,
/// `_ground`, `_secmo`; `standard_doublesided_cutout`, `_secmo`; `prop_batch_cutout_hbb`, `_dirt_cutout`, `_2lyr_cutout_hbb`;
/// `cutout_fence`, `_inst`, `_normal`, `cutout_hard_inst`. Each one's pixel program was read.
const MATERIALS: [u32; 18] = [
    0x5D3B_9BFA, 0xCBE2_712D, 0x359D_791E, 0xC188_81F1, 0xF489_E365, 0x05E6_43CB, 0xB734_9A95, 0x4CE5_3879, 0x6F58_E927, //
    0xF836_35FB, 0x3397_0045, 0x46DD_8CC9, 0xAEDB_0716, 0x0F5E_3253, 0x4FA4_32A7, 0x67BA_2EA8, 0x0637_62CF, 0x4A04_878F,
];

/// In a row's first word: the limit, and the one that is [`MARK`]; 0 is 0.1.
const LIMIT: u32 = 7 << 2;
const ANY: u32 = 2 << 2;

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: as this function's.
    ON.store(unsafe { LIMITS.install(base) }, Relaxed);
}

/// Behind the title's making of the table of materials.
///
/// # Safety
/// `base` is the title's image, with the table made.
pub(super) unsafe fn table_made(base: usize) {
    if ON.load(Relaxed) {
        // SAFETY: as this function's.
        unsafe { give(base) };
    }
}

/// # Safety
/// As [`table_made`].
unsafe fn give(base: usize) {
    // SAFETY: the title's own table, by contract.
    match unsafe { Materials::of(base) } {
        Ok(m) => {
            if let Some(at) = m.row(GROUND) {
                // SAFETY: a row of the table.
                unsafe { write(at, 0, read::<u32>(at, 0) & !LIMIT) };
            }
            let mut n = 0;
            for at in MATERIALS.into_iter().filter_map(|hash| m.row(hash)) {
                // SAFETY: a row of the table.
                unsafe { write(at, 0, read::<u32>(at, 0) & !LIMIT | ANY) };
                n += 1;
            }
            tracing::info!("reflections: {n} materials with holes are see-through as on the street");
        }
        Err(e) => tracing::warn!("reflections: lattices are solid there: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::materials::tests::Title;
    use super::*;

    #[test]
    fn only_the_limit_of_things_with_holes_changes() {
        let mut t = Title::new(
            &[(MATERIALS[3], [0x8000_0201, 0xB1, 3, 4]), (7, [0x201, 0xB1, 3, 4]), (MATERIALS[14], [0x205, 0x80, 0, 0]), (GROUND, [0x8, 0x110, 0, 0])],
            7,
        );
        // SAFETY: the data above has all that is touched.
        unsafe { give(t.base()) };
        assert_eq!([0, 1, 2, 3].map(|i| t.row(i)), [[0x8000_0209, 0xB1, 3, 4], [0x201, 0xB1, 3, 4], [0x209, 0x80, 0, 0], [0, 0x110, 0, 0]]);
    }
}
