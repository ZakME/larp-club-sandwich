//! (local) Grass and ground cover in ray-traced reflections (the menu's "Grass in reflections", `LARP_RT_LOD_GRASS`). Read
//! in build 1.0.2.1 (b99f876b).
//!
//! The title has the code that puts blades into its ray-tracing structure, one instance each, and has switched it off in
//! more than one place; what was never used also has its faults. So, in the order a batch of grass goes through it
//! ([`GRASS`]):
//!
//! - a batch loses its bit for ray tracing when it is made, as nearly every kind of grass is marked so ([`super::keep`]);
//! - its class is not among those the structure takes;
//! - the list wants a level of detail for rays, and grass has none: now it is the first;
//! - its far stand-ins, solid squares without a texture, would come in with it;
//! - blades were put where they are in the world, where all else is relative to the camera: a mile off;
//! - the flag that lets water's rays see through between blades was not set;
//! - the mask: rays to the sun and to lamps take what they hit as solid, so whole cards of grass would have thrown shadows,
//!   in the picture itself too. Grass has a bit of its own (0x02), which the six programs that trace reflections ask for
//!   (`larp-shader`'s `emit/by_hash/code.rs`);
//! - no grass material has a program that shades a hit. The plain textured one does it ([`programs`]), and is switched on
//!   every frame with the one for ground cover ([`super::materials`]), as the title only does that for what is marked for ray
//!   tracing.
//!
//! That program knows no roughness of a texture's own, and flat blades mirrored the sky: white grass. For what has grass's
//! mask it now takes the roughness and the ground's colour as the picture does (`by_hash/code.rs` again), the colour from
//! the blade's matrix.
//!
//! Left as it is: no wind.

use super::fixes::Fix;
use super::materials::{ALBEDO, BATCH, Materials, NO_PROGRAM};
use super::{read, write};

pub(super) const GRASS: Fix = Fix {
    name: "grass",
    without: "no grass in reflections",
    patches: &[
        // The classes: bit 11.
        (0x006C_E010, &[0x57], &[0x5f]),
        // No level: 0 for grass (draw handler type 8), -1 for all else as it was: `sub esi, 8; neg esi; sbb eax, eax`.
        (0x04E7_249B, &[0xb8, 0xff, 0xff, 0xff, 0xff, 0xe9, 0x43, 0xfd, 0xff, 0xff], &[0x83, 0xee, 0x08, 0xf7, 0xde, 0x1b, 0xc0, 0xeb, 0xf2, 0x90]),
        // A batch is left out when its model is a stand-in: `cmp byte [r9+0x34], 0xff; nop` for "has no parts".
        (0x0326_8512, &[0x66, 0x41, 0x83, 0x79, 0x36, 0x00], &[0x41, 0x80, 0x79, 0x34, 0xff, 0x90]),
        // The place less the camera's, which is squared for the distance as before.
        (
            0x0326_8753,
            &[0xc5, 0xf8, 0x28, 0x05, 0x75, 0x51, 0x1a, 0x05, 0xc4, 0x62, 0x19, 0xa8, 0xff, 0xc4, 0xc1, 0x78, 0x5c, 0xc7, 0xc5, 0xf8, 0x59, 0xc0],
            &[0xc4, 0x62, 0x19, 0xa8, 0xff, 0xc5, 0x00, 0x5c, 0x3d, 0x70, 0x51, 0x1a, 0x05, 0xc4, 0xc1, 0x00, 0x59, 0xc7, 0x0f, 0x1f, 0x40, 0x00],
        ),
        // What the blade is put in with, made shorter: the flag for water, the mask, and its colour (a byte each of red, green
        // and blue) in the last bits of the first column of its matrix, where they move nothing. xmm9 is 0 there.
        (
            0x0326_8C50,
            &[0x48, 0x89, 0xf9, 0x48, 0x89, 0xf2, 0x4d, 0x89, 0xe0, 0x4c, 0x8d, 0x8c, 0x24, 0xf0, 0x00, 0x00, 0x00, 0x44, 0x88, 0x6c, 0x24, 0x60, 0x44, 0x88, 0x6c, 0x24, 0x58, 0x44, 0x88, 0x6c, 0x24, 0x50, 0x44, 0x88, 0x6c, 0x24, 0x48, 0x44, 0x89, 0xb4, 0x24, 0xac, 0x00, 0x00, 0x00, 0x44, 0x89, 0x74, 0x24, 0x20, 0x48, 0xc7, 0x44, 0x24, 0x40, 0x00, 0x00, 0x00, 0x00, 0xc7, 0x44, 0x24, 0x38, 0x00, 0x00, 0x00, 0x00, 0xc6, 0x44, 0x24, 0x30, 0x40, 0xc6, 0x44, 0x24, 0x28, 0x04],
            &[0x48, 0x89, 0xf9, 0x4d, 0x89, 0xe0, 0x48, 0x8d, 0x94, 0x24, 0xf0, 0x00, 0x00, 0x00, 0x8b, 0x45, 0xfb, 0x88, 0x02, 0x88, 0x62, 0x04, 0xc1, 0xe8, 0x10, 0x88, 0x42, 0x08, 0x49, 0x89, 0xd1, 0x44, 0x89, 0x72, 0xbc, 0x44, 0x89, 0x74, 0x24, 0x20, 0xc5, 0x78, 0x11, 0x4c, 0x24, 0x38, 0xc5, 0x78, 0x11, 0x4c, 0x24, 0x48, 0xc5, 0x78, 0x11, 0x4c, 0x24, 0x58, 0xc6, 0x44, 0x24, 0x50, 0x01, 0xc6, 0x44, 0x24, 0x30, 0x02, 0xc6, 0x44, 0x24, 0x28, 0x04, 0x48, 0x89, 0xf2, 0x90],
        ),
        // The title gives 0x02 too, to one kind of thing: what belongs to some vehicles (entities of type 10, flag 0x2000), which
        // only the street's screen probes are to see. They no longer ask for 0x02 (`emit/sites/table/`), so those get 0x08, which the
        // probes ask for and rays of shadows and reflections do not: `mov eax, 2`.
        (0x050E_D3E4, &[0xb8, 0x02, 0x00, 0x00, 0x00], &[0xb8, 0x08, 0x00, 0x00, 0x00]),
    ],
};

/// How far blades show and how big one must look, in degrees: the title's 32 m and 1.0 degree at its best level, no grass at
/// the others. (At 64 m a hedge with flowers across a crossing was cut in two.)
pub(super) const METRES: f32 = 100.0;
pub(super) const ANGLE: f32 = 0.5;

const STANDARD_ALBEDO: u32 = 0x2C97_58C3;
const STANDARD_BATCH: u32 = 0x05AC_49C2;
/// `grass_batch` and its kinds: `_wind`, plain, `_floating_veg_no_bump`, `_underwater`, `_floating_veg`, `_camera_aligned`,
/// `_camera_facing_wind`, `_filler`, `_floating_veg_tess`, `_floating_veg_wind`, `_nobump`. (Not `_imposter`.)
const MATERIALS: [u32; 11] = [
    0x3B0C_BEDB, 0x10D7_3576, 0x6A4F_2291, 0xFFD4_3C48, 0x4FC7_0B35, 0xC54B_6CB2, 0x2719_C90F, 0xF309_36D2, 0x453B_500C, 0x3917_F504, 0xC2F0_94ED,
];

/// Behind the title's making of the table of materials.
///
/// # Safety
/// `base` is the title's image, with the table made.
pub(super) unsafe fn table_made(base: usize) {
    // SAFETY: as this function's.
    match unsafe { programs(base) } {
        Ok(n) => tracing::info!("reflections: grass: {n} materials have a program for rays now"),
        Err(e) => tracing::warn!("reflections: grass is grey there: {e}"),
    }
}

/// Gives the materials of grass the program of `standard_albedo`; how many there were.
///
/// # Safety
/// `base` is the title's image, with the table made.
unsafe fn programs(base: usize) -> Result<usize, String> {
    // SAFETY: the title's own tables, by contract.
    unsafe {
        let m = Materials::of(base)?;
        m.check(&[(STANDARD_ALBEDO, ALBEDO), (STANDARD_BATCH, BATCH)])?;
        let mut n = 0;
        for at in MATERIALS.into_iter().filter_map(|hash| m.row(hash)) {
            if read::<u32>(at, 4) == NO_PROGRAM {
                write(at, 4, u32::from(ALBEDO));
                n += 1;
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(rva: usize) -> (&'static [u8], &'static [u8]) {
        let (_, old, new) = GRASS.patches.iter().find(|p| p.0 == rva).unwrap();
        (old, new)
    }

    /// `code` and a `ret`, in memory that runs.
    fn page(code: &[u8]) -> usize {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
            ((at + code.len()) as *mut u8).write(0xc3);
        }
        at
    }

    #[test]
    fn only_grass_gets_a_level() {
        let (_, new) = patch(0x04E7_249B);
        let f = page(&new[..7]);
        for kind in 0..=255u64 {
            let mut a = 0x55u64;
            // SAFETY: three instructions on rax and rsi.
            unsafe { std::arch::asm!("push rsi", "mov rsi, {k}", "call {f}", "pop rsi", k = in(reg) kind, f = in(reg) f, inout("rax") a) };
            assert_eq!(a as u32, if kind == 8 { 0 } else { u32::MAX }, "{kind}");
        }
        // Then to the jump that is 5 bytes ahead of it, which goes where the old one did.
        assert_eq!((new[7], 9 + i32::from(new[8] as i8)), (0xeb, -5));
    }

    #[test]
    fn blades_are_placed_from_the_camera() {
        // Both load the camera's place (title+0x840d8d0).
        let (old, new) = patch(0x0326_8753);
        let to = |code: &[u8], at: usize| 0x0326_8753 + at as i64 + 4 + i64::from(i32::from_le_bytes(code[at..at + 4].try_into().unwrap()));
        assert_eq!((to(old, 4), to(new, 9)), (0x0840_D8D0, 0x0840_D8D0));
    }

    #[test]
    fn a_blades_colour_is_in_its_matrix() {
        let (old, new) = patch(0x0326_8C50);
        assert_eq!((old.len(), new.len(), old[27..32].to_vec(), old[71]), (77, 77, vec![0x44, 0x88, 0x6c, 0x24, 0x50], 0x40));
        // From `mov eax, [rbp - 5]` to `mov [rdx + 8], al`.
        assert_eq!((&new[14..17], &new[25..28]), (&[0x8b, 0x45, 0xfb][..], &[0x88, 0x42, 0x08][..]));
        let f = page(&new[14..28]);
        let colour = [10u8, 200, 255, 77];
        let mut x = [1.0f32, -0.25, 3.0, 9.0];
        // SAFETY: loads four bytes and writes one to each of the first three.
        unsafe {
            std::arch::asm!("push rbp", "mov rbp, {c}", "call {f}", "pop rbp", c = in(reg) colour.as_ptr() as usize + 5, f = in(reg) f,
                in("rdx") x.as_mut_ptr(), out("rax") _)
        };
        assert_eq!([0, 1, 2].map(|i| x[i].to_bits() as u8), [10, 200, 255]);
        for (new, old) in x.into_iter().zip([1.0f32, -0.25, 3.0, 9.0]) {
            assert!((new / old - 1.0).abs() < 4e-5, "{new} {old}");
        }
    }

    #[test]
    fn materials_get_the_program_only_when_the_numbers_are_known() {
        use super::super::materials::tests::Title;
        let row = |program: u32| [0, program, 0, 0];
        let of = |albedo| [(STANDARD_ALBEDO, row(albedo)), (STANDARD_BATCH, row(BATCH.into())), (MATERIALS[1], row(7)), (MATERIALS[4], row(NO_PROGRAM))];
        let mut t = Title::new(&of(ALBEDO.into()), 0x200);
        // SAFETY: the data above has all that is touched.
        assert_eq!(unsafe { programs(t.base()) }, Ok(1));
        assert_eq!([0, 1, 2, 3].map(|i| t.row(i)[1]), [ALBEDO.into(), BATCH.into(), 7, ALBEDO.into()]);
        let mut t = Title::new(&of(5), 0x200);
        // SAFETY: as above.
        assert!(unsafe { programs(t.base()) }.is_err());
        assert_eq!(t.row(3)[1], NO_PROGRAM);
    }
}
