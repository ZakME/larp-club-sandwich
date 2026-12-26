//! The sun on `standard_albedo` in reflections (`CS_RaytracingResolve_b1139868`, 25b735ff019841ea) by the street's rule: Burley with
//! the energy factor as in `sun_diffuse.rs`, and for grass (its second texture was read: v117 is not 0) the share that stays on this side of the blade,
//! 1 - 0.6 sat(2 T)^2 with T = 1 - r, as the street's tiles do for its class (5). They are put on at the end.
//! Needs grass's rows of `by_hash/code.rs` (v113 = roughness squared a lane, v117). The lamps go through the same rule, with their own N.L and L.H.
//! To be called after `hit_sun::patch`, which knows the program by its length.

const LEN: usize = 75392; // before anything is put on
/// `v_mov_b32 d, 1/pi`; where the program makes it anew with 1 - F, `v_mul_legacy_f32 d, 1/pi, f`; the product in its place; what stands behind the
/// branch to the block (it comes back to it); the block.
type Place = (usize, [u32; 2], usize, [u32; 2], u32, u32, [u32; 44]);
const PLACES: [Place; 2] = [
    (0x97F8, [0x7E8C_02FF, 0x3EA2_F983], 0x9884, [0x0E8C_76FF, 0x3EA2_F983], 0x108C_7746, 0xBF80_0000, SUN),
    // The highlight's part (0xC328 on) uses v74 for its own numbers, so the block's result waits in v206: `v_mov_b32 v74, v206`
    // for points without a highlight, `v_mul_f32 v74, v206, v73` for the others.
    (0xC310, [0x7E94_02FF, 0x3EA2_F983], 0xC3CC, [0x0E94_92FF, 0x3EA2_F983], 0x1094_93CE, 0x7E94_03CE, LAMP),
];
const SUN: [u32; 44] = [
        0x0996_80F2, 0x0998_46F2, 0x119B_97CB, 0x119D_99CC, 0x119B_9BCD, 0x119D_9DCE, 0x1197_97CD, 0x1199_99CE,
        0x7D8A_EA80, 0xD54B_00CD, 0x03CD_E171, 0xD501_00CD, 0x01A9_E3CD, 0xD54B_00CE, 0x03CB_97CD, 0xD54B_00CF,
        0x03CB_99CD, 0x119D_9FCE, 0x119E_8B45, 0x119F_9F71, 0x079F_9FCF, 0x07A1_9EF3, 0x11A1_97D0, 0xD54B_00D0,
        0x072F_99D0, 0x07A1_99D0, 0x579D_A1CF, 0x119E_E2FF, 0xBEAC_ED5A, 0xD54B_00CE, 0x073B_9DCF, 0x7F96_16F9,
        0x0005_0675, 0x0997_96F2, 0xD503_80CB, 0x0203_97CB, 0x1197_97CB, 0x1197_96FF, 0xBF19_999A, 0x0397_9680,
        0xD54B_00CE, 0x073B_9DCB, 0x108D_9CFF, 0x3EA2_F983,
];

/// The same with v88 = N.L, v89 = L.H; the result in v206.
const LAMP: [u32; 44] = [
        0x0996_B0F2, 0x0998_46F2, 0x119B_97CB, 0x119D_99CC, 0x119B_9BCD, 0x119D_9DCE, 0x1197_97CD, 0x1199_99CE,
        0x7D8A_EA80, 0xD54B_00CD, 0x03CD_E171, 0xD501_00CD, 0x01A9_E3CD, 0xD54B_00CE, 0x03CB_97CD, 0xD54B_00CF,
        0x03CB_99CD, 0x119D_9FCE, 0x119E_B359, 0x119F_9F71, 0x079F_9FCF, 0x07A1_9EF3, 0x11A1_97D0, 0xD54B_00D0,
        0x072F_99D0, 0x07A1_99D0, 0x579D_A1CF, 0x119E_E2FF, 0xBEAC_ED5A, 0xD54B_00CE, 0x073B_9DCF, 0x7F96_16F9,
        0x0005_0675, 0x0997_96F2, 0xD503_80CB, 0x0203_97CB, 0x1197_97CB, 0x1197_96FF, 0xBF19_999A, 0x0397_9680,
        0xD54B_00CE, 0x073B_9DCB, 0x119D_9CFF, 0x3EA2_F983,
];

pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let has = |c: &[u8], at: usize, w: [u32; 2]| c[at..at + 4] == w[0].to_le_bytes() && c[at + 4..at + 8] == w[1].to_le_bytes();
    if stored != LEN || PLACES.iter().any(|p| !has(code, p.0, p.1) || !has(code, p.2, p.3)) {
        return false;
    }
    let branch = |from: usize, to: usize| 0xBF82_0000 | ((to as i64 - from as i64 - 4) / 4) as u16 as u32;
    let put = |c: &mut [u8], at: usize, w: u32| c[at..at + 4].copy_from_slice(&w.to_le_bytes());
    for (at, _, f, _, product, behind, block) in PLACES {
        let to = code.len();
        code.resize(to + 4 * (block.len() + 1), 0);
        put(code, at, branch(at, to));
        put(code, at + 4, behind);
        for (i, w) in block.iter().enumerate() {
            put(code, to + 4 * i, *w);
        }
        let last = to + 4 * block.len();
        put(code, last, branch(last, at + 4));
        put(code, f, product);
        put(code, f + 4, 0xBF80_0000);
    }
    true
}
