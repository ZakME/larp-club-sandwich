//! (local) Power lines and other cables in ray-traced reflections. Read in build 1.0.2.1 (b99f876b).
//!
//! The title has no program for them there: a ray that meets one gets the grey that everything without a program gets, 0.4, and a
//! line that is nearly black on the street is a light one in the glass. They get the program of [`STANDARD`]. Their constants and
//! pictures are not laid out as its own: `larp-shader`'s `cable_look` makes it read a cable's.

use super::materials::{Materials, NO_PROGRAM};
use super::write;

const CABLE: u32 = 0x0160_5013;
/// `standard`, which nearly everything near has: its program always runs.
const STANDARD: u32 = 0xBCF0_3FC1;

/// Behind the title's making of the table of materials.
///
/// # Safety
/// `base` is the title's image, with the table made.
pub(super) unsafe fn table_made(base: usize) {
    // SAFETY: the title's own table, by contract.
    let Ok(m) = (unsafe { Materials::of(base) }) else { return };
    if let (Some(at), Some(NO_PROGRAM), Some(program)) = (m.row(CABLE), m.program(CABLE), m.program(STANDARD))
        && program < m.programs
    {
        // SAFETY: a row of the table.
        unsafe { write(at, 4, program) };
        tracing::info!("reflections: cables have their own colour");
    }
}

#[cfg(test)]
mod tests {
    use super::super::materials::tests::Title;
    use super::*;

    #[test]
    fn cables_get_the_program_of_standard_and_nothing_else_changes() {
        let mut t = Title::new(&[(CABLE, [0x1000, 0x3FF, 0x102, 0]), (STANDARD, [0x200, 0x16, 3, 4]), (7, [0x1000, 0x3FF, 0, 0])], 0x20);
        // SAFETY: the data above has all that is touched.
        unsafe { table_made(t.base()) };
        assert_eq!([0, 1, 2].map(|i| t.row(i)), [[0x1000, 0x16, 0x102, 0], [0x200, 0x16, 3, 4], [0x1000, 0x3FF, 0, 0]]);
    }

    #[test]
    fn cables_that_have_a_program_keep_it() {
        let mut t = Title::new(&[(CABLE, [0x1000, 9, 0x102, 0]), (STANDARD, [0x200, 0x16, 3, 4])], 0x20);
        // SAFETY: as above.
        unsafe { table_made(t.base()) };
        assert_eq!(t.row(0), [0x1000, 9, 0x102, 0]);
    }
}
