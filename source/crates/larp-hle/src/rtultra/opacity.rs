//! (local) How opaque paint is in ray-traced reflections. Read in build 1.0.2.1 (b99f876b).
//!
//! The street blends a sheet of paint over what is under it with `scale * (texture's alpha * corners' alpha) ^ power`; scale and
//! power are two numbers of its material (power is 1 but for one kind of ground earth, 0.5 there, which is left out here). Rays
//! meet paint by chance, as often as its alpha says, but knew nothing of the scale: thin dirt on a road (0.2 to 0.6) was black
//! there, and layers that only change the gloss or the relief (0, as on doors) were painted on.
//!
//! Now the limit of a part that is met by chance has the scale in its lower half: that is the upper half of the float 10 / scale, and
//! the upper half is that of 0.1 as ever. The reflection traces take their random number by it (`larp-shader`'s
//! `emit/by_hash/code.rs`). All other rays, those of the street for sun, lamps and probes among them, only compare with it, and for
//! them it stays 0.1 (0.0996 to 0.1000). (0.1 / scale as the limit would do for the traces, but the street's rays meet the same parts.)

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use super::materials::Materials;

/// `vmovd xmm0, [MARK]`, the limit of a part that is met by chance (`cutouts.rs`). The material is in r13: its effect, and at
/// +0x30 a place that has its numbers' place. A `jmp` to the store of xmm0 is behind it; al is asked after that, so all but
/// xmm0 stays as it is.
const LIMIT: (usize, [u8; 8]) = (0x04EE_1219, [0xc5, 0xf9, 0x6e, 0x05, 0x53, 0xcc, 0x28, 0x01]);

/// By name, where the scale is among the material's numbers (`PS_DeferredTextured` of each was read: the alpha of the colour target).
const SCALES: [(u32, u16); 35] = [
    (0xD41D_DCC3, 0xB8), // standard_decal_blend
    (0xEC8E_6107, 0xB8), // _ground
    (0xACCA_CEC6, 0xB8), // _no_ss_write
    (0xCB0A_D158, 0xB8), // _secmo
    (0xF21C_BE87, 0xB8), // standard_decal_grass
    (0xEA9C_CE3A, 0xB8), // standard_pxm_decal
    (0x7074_6DF0, 0xB8), // _ground
    (0x4F18_0C2F, 0xB0), // standard_retroreflection_decal_blend
    (0xD79C_18CC, 0xD4), // standard_retroreflection_decal_hbb
    (0x0372_06EE, 0xDC), // standard_decal_hbb
    (0x0CA0_D9A0, 0xDC), // _ground
    (0x3A7A_BCB9, 0xDC), // _secmo
    (0xD7D0_2123, 0xBC), // standard_iridescence_decal_blend
    (0xE00E_C0AC, 0xBC), // _ground
    (0x826D_C20C, 0xE0), // standard_iridescence_decal_hbb
    (0x7D57_DC17, 0xE0), // _ground
    (0x4431_C5C3, 0xEC), // standard_2lyr_decal_blend
    (0x42C6_4B5E, 0xEC), // _ground
    (0xCB3E_A093, 0xE8), // standard_2lyr_decal_hbb
    (0x617B_869F, 0xE8), // _ground
    (0x3A6B_37E3, 0x100), // standard_2lyr_pxm_decal
    (0x4F0B_809B, 0x100), // _ground
    (0x1D2B_3396, 0x104), // standard_2lyr_pxm_decal_hbb
    (0xDE6B_843D, 0x104), // _ground
    (0x0B3C_A885, 0xF0), // standard_2lyr_retroreflection_decal_blend
    (0xCAAE_2E10, 0xE4), // standard_2lyr_retroreflection_decal_hbb
    (0x1FE8_5521, 0x104), // standard_2lyr_retroreflection_pxm_decal
    (0x6A36_EB0A, 0xD0), // terrain_decal
    (0xA36C_F645, 0xD0), // _ground
    (0xC8FD_534C, 0xCC), // prop_batch_decal_blend
    (0x1178_FFAF, 0xEC), // _um_wind
    (0xD3BA_FA31, 0xF8), // prop_batch_decal_hbb
    (0x3D21_A301, 0xC8), // trunk_decal_blend
    (0xD8FA_4FA5, 0xC8), // _vehicle_clip
    (0x2160_9928, 0xC8), // trunk_nodpm_decal_blend
];
/// The bark that `paint.rs`'s 0x156 has, whose numbers are 0x10 nearer.
const TRUNKS: [u32; 3] = [0x4949_4AE0, 0x3459_2F73, 0x6002_C3E1];
/// `standard_decal_normal_only`, `_ground`: the street writes no colour for them.
const NEVER: [u32; 2] = [0x5E92_7617, 0xACC4_3036];

/// By row of the title's table of materials: which number is the scale (from 1), 0 for none, 0xFF for a sheet without colour.
const ROWS: usize = 2048;
static PLACES: [AtomicU8; ROWS] = [const { AtomicU8::new(0) }; ROWS];

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    let mut c = vec![0xff, 0x25, 0, 0, 0, 0]; // jmp [rip], and where to
    c.extend((super::paint_layers::limit as *const () as usize as u64).to_le_bytes());
    // SAFETY: a whole instruction that is jumped to and not into; what is called keeps all but its xmm0 and the flags,
    // which the store behind it does not ask.
    if let Err(e) = unsafe { larp_loader::call_stub(base + LIMIT.0, &LIMIT.1, &c) } {
        tracing::warn!("reflections: thin paint is thick there: title+{:#x}: {e}", LIMIT.0);
    }
}

/// Behind the title's making of the table of materials; before any part is made.
///
/// # Safety
/// `base` is the title's image, with the table made.
pub(super) unsafe fn table_made(base: usize) {
    // SAFETY: the title's own table, by contract.
    let Ok(m) = (unsafe { Materials::of(base) }) else { return };
    super::paint_layers::table_made(&m);
    let places = SCALES.into_iter().map(|(hash, at)| (hash, (at / 4) as u8));
    let places = places.chain(TRUNKS.map(|hash| (hash, 0xB8 / 4))).chain(NEVER.map(|hash| (hash, 0xFF)));
    let n = places.filter(|&(hash, place)| m.number(hash).and_then(|row| PLACES.get(row)).map(|at| at.store(place, Relaxed)).is_some()).count();
    tracing::info!("reflections: {n} kinds of paint are as thin as on the street");
}

/// The limit of the part of the material in r13, in xmm0. Of the numbers only what is under 1 changes anything.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn limit() {
    core::arch::naked_asm!(
        "push rax",
        "push rcx",
        "mov eax, {mark}",
        "vmovd xmm0, eax",
        "mov rax, [r13]",
        "test rax, rax",
        "je 9f",
        "movzx eax, word ptr [rax + {place}]",
        "cmp eax, {rows}",
        "jae 9f",
        "lea rcx, [rip + {places}]",
        "movzx eax, byte ptr [rcx + rax]",
        "test eax, eax",
        "je 9f",
        "cmp eax, 0xFF",
        "je 7f",
        "mov rcx, [r13 + 0x30]",
        "test rcx, rcx",
        "je 9f",
        "mov rcx, [rcx]",
        "test rcx, rcx",
        "je 9f",
        "lea rcx, [rcx + rax * 4]",
        "mov eax, [rcx]",
        "cmp eax, 0x3F800000", // 1 and more, and under 0
        "jae 9f",
        "cmp eax, 0x38000000", // next to nothing
        "jb 7f",
        "mov eax, 0x41200000", // 10
        "vmovd xmm0, eax",
        "vdivss xmm0, xmm0, dword ptr [rcx]",
        "vmovd eax, xmm0",
        "add eax, 0x8000",
        "shr eax, 16",
        "or eax, 0x3DCC0000",
        "jmp 8f",
        "7: mov eax, 0x3DCC7E00", // no alpha is over that times a random number
        "8: vmovd xmm0, eax",
        "9: pop rcx",
        "pop rax",
        "ret",
        mark = const u32::from_le_bytes(super::cutouts::MARK),
        place = const super::materials::PLACE,
        rows = const ROWS,
        places = sym PLACES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`limit`] says for a material with the row `row` and the number `scale` at `place`.
    fn of(row: u16, place: usize, scale: f32) -> (u32, u64) {
        let mut effect = vec![0u8; 0xD18];
        effect[0xD14..0xD16].copy_from_slice(&row.to_le_bytes());
        let mut numbers = [7f32; 128];
        numbers[place / 4] = scale;
        let blocks = [numbers.as_ptr() as u64, 0];
        let material = [effect.as_ptr() as u64, 0, 0, 0, 0, 0, blocks.as_ptr() as u64];
        let (bits, kept): (u32, u64);
        // SAFETY: the material above has all that is read; r13 and rax are given back.
        unsafe {
            core::arch::asm!("push r13", "sub rsp, 8", "mov r13, {m}", "mov rax, 0x1234", "call {f}", "add rsp, 8", "pop r13", "vmovd {o:e}, xmm0",
                m = in(reg) material.as_ptr(), f = sym limit, o = lateout(reg) bits, out("rax") kept, out("xmm0") _);
        }
        (bits, kept)
    }

    #[test]
    fn the_scale_is_in_the_lower_half() {
        const MARK: u32 = u32::from_le_bytes(super::super::cutouts::MARK);
        PLACES[5].store(0xB8 / 4, Relaxed);
        PLACES[6].store(0xFF, Relaxed);
        PLACES[7].store((0x104 / 4) as u8, Relaxed);
        assert_eq!(of(4, 0xB8, 0.5), (MARK, 0x1234));
        assert_eq!(of(0xFFFF, 0xB8, 0.5), (MARK, 0x1234));
        for s in [1.0, 1.5, -0.5] {
            assert_eq!(of(5, 0xB8, s), (MARK, 0x1234));
        }
        // What the traces make of it: a random number below 1, by the limit, by its lower half as a float's upper one.
        let by = |b: u32| f32::from_bits(b) * f32::from_bits(b << 16);
        assert!((by(MARK) - 1.0).abs() < 0.003);
        for i in 1..1000 {
            let s = i as f32 / 1000.0;
            for (row, place) in [(5, 0xB8), (7, 0x104)] {
                let (b, kept) = of(row, place, s);
                assert_eq!((b >> 16, kept), (0x3DCC, 0x1234));
                assert!((by(b) * s - 1.0).abs() < 0.0075, "{s} {b:x}");
                assert!((b as u16 as i16) > 0 && (f32::from_bits(b) - 0.1).abs() < 0.0004);
            }
        }
        for b in [of(5, 0xB8, 0.0).0, of(6, 0, 1.0).0] {
            assert!(b >> 16 == 0x3DCC && (b as u16 as i16) > 0 && by(b) > 1e30 && by(b).is_finite());
        }
        // The limits that are no chance are 0 or less there: none, a half, 0.1, 0.4.
        assert!([0f32, 0.5, 0.1, 0.4].iter().all(|x| (x.to_bits() as u16 as i16) <= 0));
    }
}
