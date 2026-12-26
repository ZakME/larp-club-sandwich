//! The air under the clouds' floor in the sky that glass shows: one sample for every 200 m of it, not two for all of it.
//!
//! What a ray meets that hits nothing is made of two pieces. The camera's sky cube (`CS_SkyRadianceCache_Camera_Gather`) holds the air from the
//! clouds' floor on (200 m up; no nearer than 150 m). `CS_RayMiss` lays the air below that floor over it, by the same rule as the hit programs' haze: a first
//! sample for way / round(way / 200), and a second, in the middle, for all that is left. For a house 300 m off that does; the way to the floor
//! is 1 km at 11 degrees and 6 km at 1 degree. All of its light then came from one point, 1 to 3 km out. By night the light of the open sky by place
//! (`+0x8c0`, texels of 156 m) is ten to fifty times stronger over lit streets than beside them, so the sky's lowest degrees jumped where that one point
//! left a lit place: a flat grey strip with a hard edge, at 2.9 degrees before the villa. That sample's density was also the one for a way of 200 m.
//!
//! The street's gather and the cube step finely through the same air. Here the second sample becomes a loop: `n = round(rest / 200)` samples (the
//! title's own measure; 1 to 48) of the same length, each as far off as it is. The first one stands for min(200, way), so the two meet
//! ([`crate::haze_path`] has the same cut for the hits). Between 200 and 300 m the title counted up to 100 m twice.
//!
//! The samples' code is the title's. The block behind the program's end keeps where the way began and the look's cosine (`v65`..`v68`), counts
//! (`v69`..`v73`), and loads again the constants that the samples' code writes over. `v65` and up are in neither program.
//! Checked by the old words, so a program that differs stays as it is.

struct Program { len: usize, at: &'static [(usize, &'static [u32], &'static [u32])], block: &'static [u32] }

const PROGRAMS: &[Program] = &[
    // CS_RayMiss (06bb6e728c7c99bf)
    Program { len: 23104, at: &[
        (0x119C, &[0x0E3C3AFF, 0x3BA3D70A], &[0xBF800000, 0xBF800000]),
        (0x11B4, &[0x7E3C471E, 0x203C3CF2, 0x7E3C551E, 0x0E3A3D1D], &[0x7E3A02FF, 0x43480000, 0xBF800000, 0xBF800000]),
        (0x1F4C, &[0x064634FF, 0x43480000], &[0xBF820EBC, 0xBF800000]),
        (0x2C14, &[0xBEFE0335], &[0xBF820BA4]),
    ], block: &[
        0x7E820316, 0x7E840318, 0x7E860319, 0x7E880317, 0x108A44FF, 0x3BA3D70A, 0x7E8A4745, 0x208A8AF2,
        0x1E8A8AFF, 0x42400000, 0x7E8E5545, 0x108E8F22, 0x069034FF, 0x43480000, 0x7E8C0280, 0x06928CF0,
        0xD54B001C, 0x05228F49, 0x7E340347, 0x7E46031C, 0x7E2C0341, 0x7E300342, 0x7E320343, 0x7E2E0344,
        0xBE82037E, 0xBF82F133, 0x068C8CF2, 0x7C228B46, 0xBF88001E, 0xF4080302, 0xFA000320, 0xF4240206,
        0xFA000258, 0xF4080502, 0xFA001000, 0xF428090A, 0xFA0000E0, 0xF4280A0A, 0xFA0000B4, 0xF4080602,
        0xFA000380, 0xF42009CC, 0xFA0006DC, 0xF4080F02, 0xFA001080, 0xF4280B1E, 0xFA000320, 0xF4200A1E,
        0xFA0003F0, 0xF428111E, 0xFA000380, 0xF4280C1E, 0xFA000340, 0xF428101E, 0xFA0003A0, 0xD5070034,
        0x0001E059, 0x7E8E0534, 0xBF82FFD4, 0xBEFE0335, 0xBF82F439,
    ] },
    // CS_DeferredFallbacksAlpha_SkyProbe (b7953a05b189dfc1), glass whose pixel got no ray
    Program { len: 16064, at: &[
        (0x1A14, &[0x0E3E3CFF, 0x3BA3D70A], &[0xBF800000, 0xBF800000]),
        (0x1A2C, &[0x7E3E471F, 0x203E3EF2, 0x7E3E551F, 0x0E3C3F1E], &[0x7E3C02FF, 0x43480000, 0xBF800000, 0xBF800000]),
        (0x2818, &[0x064836FF, 0x43480000], &[0xBF8205A9, 0xBF800000]),
        (0x3508, &[0xBEFE045A], &[0xBF820287]),
    ], block: &[
        0x7E820317, 0x7E840319, 0x7E86031A, 0x7E880318, 0x108A46FF, 0x3BA3D70A, 0x7E8A4745, 0x208A8AF2,
        0x1E8A8AFF, 0x42400000, 0x7E8E5545, 0x108E8F23, 0x069036FF, 0x43480000, 0x7E8C0280, 0x06928CF0,
        0xD54B001D, 0x05228F49, 0x7E360347, 0x7E48031D, 0x7E2E0341, 0x7E320342, 0x7E340343, 0x7E300344,
        0xBE86047E, 0xBF82FA46, 0x068C8CF2, 0x7C228B46, 0xBF880025, 0xF4080202, 0xFA000320, 0xF4241404,
        0xFA000258, 0xF4080402, 0xFA001000, 0xF4280A08, 0xFA0000E0, 0xF4280B08, 0xFA0000B4, 0xF4080502,
        0xFA000380, 0xF420084A, 0xFA0006DC, 0xF4080202, 0xFA001080, 0xF4241484, 0xFA000480, 0xD5030025,
        0x0001E62C, 0x7E920525, 0xF4080602, 0xFA001080, 0xF4280C0C, 0xFA000320, 0xF42008CC, 0xFA0003F0,
        0xF4280E0C, 0xFA000380, 0xF4280D04, 0xFA000340, 0xF4280F04, 0xFA0003A0, 0xD5070035, 0x0001E055,
        0x7E6E0535, 0xBF82FFCD, 0xBEFE045A, 0xBF82FD4F,
    ] },
];

fn word(code: &[u8], at: usize) -> Option<u32> {
    code.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// `len`: of the code as stored; the block's jumps are for a place right behind it.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let fits = |p: &&Program| p.len == len && code.len() == len && p.at.iter().all(|(at, old, _)| old.iter().enumerate().all(|(i, &w)| word(code, at + 4 * i) == Some(w)));
    let Some(p) = PROGRAMS.iter().find(fits) else { return false };
    for (at, _, new) in p.at {
        for (i, w) in new.iter().enumerate() { code[at + 4 * i..at + 4 * i + 4].copy_from_slice(&w.to_le_bytes()); }
    }
    code.extend(p.block.iter().flat_map(|w| w.to_le_bytes()));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(p: &Program) -> Vec<u8> {
        let mut c = vec![0; p.len];
        for (at, old, _) in p.at { for (i, w) in old.iter().enumerate() { c[at + 4 * i..at + 4 * i + 4].copy_from_slice(&w.to_le_bytes()); } }
        c
    }

    /// Where the jump (`s_branch`, or `s_cbranch_execz`) at `at` goes.
    fn target(w: u32, at: usize) -> Option<usize> {
        matches!(w >> 16, 0xBF82 | 0xBF88).then(|| (at as i64 + 4 + 4 * i64::from(w as u16 as i16)) as usize)
    }

    #[test]
    fn jumps_stay_in_the_program_and_only_known_words_change() {
        for p in PROGRAMS {
            let old = stored(p);
            let mut c = old.clone();
            assert!(patch(&mut c, p.len));
            assert_eq!(c.len(), p.len + 4 * p.block.len());
            let mut back = 0;
            for (i, &w) in p.block.iter().enumerate() {
                let at = p.len + 4 * i;
                // (a constant's second word can look like a jump: none does here)
                if let Some(to) = target(w, at) {
                    assert!(to < c.len());
                    if to < p.len { back += 1; assert!(p.at.iter().any(|a| to > a.0)); }
                }
            }
            assert_eq!(back, 2, "into the loop, and out of it");
            let ours = |i: usize| p.at.iter().any(|(at, _, new)| (*at..at + 4 * new.len()).contains(&i));
            assert!((0..p.len).all(|i| c[i] == old[i] || ours(i)));
            let mut other = old.clone();
            other[p.at[2].0] ^= 1;
            assert!(!patch(&mut other, p.len), "a program that differs stays");
        }
    }
}
