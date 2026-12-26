//! What a cable (power line) looks like in the reflections' hits.
//!
//! The title has no hit program for `cable`. `larp-hle`'s `rtultra::cables` lets rays meet cables and gives them `standard`'s program. But a
//! cable's constants are 64 bytes, not 256, its pictures are listed right behind them, and its vertex streams mean other things. So
//! `standard` took its tint, its normal's and its gloss's picture out of the next materials' memory, and the wire came out black.
//!
//! `standard`'s good copy asks here whether the list lies 0x40 behind the constants (every cable's does, no other material's of the kind) and
//! then takes what the street's `MSNC_VS_Cable` and `PS_Cable_Deferred` take:
//!
//! ```text
//! constants   +0 half width r, +0x10 colour, +0x34 metal, +0x38 gloss          list      [0] normal, [1] colour
//! head        +0xc signed width, -1..1 = the place across a (where `standard` has its first uv; the street's uv.x is (a + 1) / 2)
//! f = r / max(half a pixel, r) ; m = max(.35, f^2)                             (a pixel at the whole way, eye to glass to wire)
//! colour = list[1] * colour * m ; rough = 1 - gloss * m + wide
//! wide   = sqrt(min(.18, (1 + g) / 2pi * |step of the normal to the next pixel|^2))         (g = the frame's +0x620)
//! side   = towards the look, turned round the wire by 90 degrees * a
//! normal = side * f^2 + towards the look * (1 - f^2)
//! ```
//!
//! The street takes that step from the pixels beside it. A hit on a wire has no wire beside it most times, so the step is worked out: across a
//! wire of D pixels (r over half a pixel) the street draws D + .5 min(1, D), the normal turns by 180 degrees over them, and its bend counts by
//! f^2: |step|^2 = f^4 * 4 sin^2(min(90, 90 / that width) degrees). `rough`'s own widening from the lanes beside (v207) is off for it.
//!
//! The wire's own way and its side come out of the ray structure's vertices (`bvh_skinning:CSComputeCable` writes the side where others have the
//! normal, the way where they have the tangent). Left out: the normal picture; the colour picture is taken at its smallest level, as a wire
//! is some pixels wide at the most; and the colour's second end (+0x20), which is the first one's in all materials seen.
//!
//! Two blocks behind the program's end; what is no cable runs two tests more, and nothing else changes for it.

/// `standard`'s good copy: its length as it comes, and the two places with what stands there.
const LEN: usize = 89_920;
const ASK: usize = 0x1E18;
const ASK_OLD: [u32; 2] = [0xF424_008A, 0x0400_0000];
const LOOK: usize = 0x2434;
const LOOK_OLD: u32 = 0x0E70_3D38;
/// `standard_pxm` and `standard_anisotropy_pxm` are the same program with other offsets of the constants, the first of them here.
const OWN: usize = 0x1D80;
const OWN_OLD: u32 = 0x810F_940C;

/// s105 = whether it is a cable, from s2 (the list + 16) and s12 (the constants); the title's load; for a cable its constants to s84..s90, valid
/// pictures for the title's own samples, no uv set, the place across to v70.
#[rustfmt::skip]
const ASKS: [u32; 20] = [
    0x81E9_0C02, 0xF424_008A, 0x0400_0000, 0xBF06_FF69, 0x0000_0050, 0xBF85_0002, 0xBEE9_0380, 0xBF82_000C, 0xF428_150A, 0x1800_0010,
    0xF424_160A, 0x1800_0034, 0xF420_168A, 0x1800_0000, 0xBF8C_0000, 0xBE82_0318, 0xBE83_0318, 0xBE9B_03F3, 0xBE98_0319, 0x7E8C_031C,
];

/// For a cable: the normal (v52, v56, v31), then colour, metal, roughness, and for all else of `standard` what changes nothing (no palette, no
/// tint, no mask, no edge light). Ends with the title's word.
#[rustfmt::skip]
const LOOKS: [u32; 164] = [
    0xBF06_8069, 0xBF85_00A1, 0xBF8C_0000, 0x7E90_172E, 0x1090_9139, 0x7E92_1735, 0x1092_9339, 0x7E94_172D, 0x1094_9539, 0x1096_910C,
    0x5696_930E, 0x5696_950D, 0xD54B_004C, 0x2432_914B, 0xD54B_004D, 0x243A_934B, 0xD54B_004E, 0x2436_954B, 0x1096_994C, 0x5696_9B4D,
    0x5696_9D4E, 0x2096_96FF, 0x2B8C_BCCC, 0x7E96_5D4B, 0x1098_994B, 0x109A_9B4B, 0x109C_9D4B, 0x109E_9934, 0x569E_9B38, 0x569E_9D1F,
    0xD54B_0050, 0x24D2_994F, 0xD54B_0051, 0x24E2_9B4F, 0xD54B_0052, 0x247E_9D4F, 0x1096_A150, 0x5696_A351, 0x5696_A552, 0x2096_96FF,
    0x2B8C_BCCC, 0x7E96_5D4B, 0x10A0_A14B, 0x10A2_A34B, 0x10A4_A54B, 0xD54B_0056, 0x241A_1508, 0xD54B_0057, 0x241E_1708, 0xD54B_0058,
    0x2416_8F08, 0x10B2_AD56, 0x56B2_AF57, 0x56B2_B158, 0x7EB2_6759, 0x06B2_B308, 0xF408_0E2E, 0xFA00_0320, 0xF40C_1205, 0x7C00_0000,
    0xBF8C_0000, 0xF420_0E1C, 0xFA00_0010, 0xBF8C_0000, 0x10B2_B238, 0x10B2_B2F0, 0x7EB2_5559, 0x10B2_B25A, 0xD503_805A, 0x0002_B280,
    0x10B4_B4F0, 0x06B4_B559, 0x7EB4_555A, 0x10B4_B4FF, 0x3E80_0000, 0x1EB4_B4FF, 0x3E80_0000, 0x7EB4_6B5A, 0x10B4_B55A, 0x10B4_B4F6,
    0xF408_0E02, 0xFA00_0680, 0xBF8C_0000, 0xF420_0E1C, 0xFA00_0620, 0xBF8C_0000, 0x1EB2_B2F2, 0x10B2_B359, 0x10B4_B559, 0x10B4_B559,
    0x7EB6_0238, 0x06B6_B6F2, 0x10B4_B55B, 0x10B4_B4F8, 0x1EB4_B4FF, 0x3E38_51EC, 0x7EB0_675A, 0xD557_0053, 0x03C9_E746, 0x10A6_A6FF,
    0x3E80_0000, 0x7EA8_6D53, 0x7EAA_6B53, 0x1068_9954, 0x5668_A155, 0x0868_1934, 0xD54B_0034, 0x0432_6959, 0x1070_9B54, 0x5670_A355,
    0x0870_1D38, 0xD54B_0038, 0x043A_7159, 0x103E_9D54, 0x563E_A555, 0x083E_1B1F, 0xD54B_001F, 0x0436_3F59, 0x1096_6934, 0x5696_7138,
    0x5696_3F1F, 0x2096_96FF, 0x2B8C_BCCC, 0x7E96_5D4B, 0x1068_694B, 0x1070_714B, 0x103E_3F4B, 0x20B2_B2FF, 0x3EB3_3333, 0x7EB4_02F0,
    0x7EB6_02F0, 0x7EB8_02FF, 0x4160_0000, 0xF090_0708, 0x0192_2F5A, 0xBF8C_0000, 0x105E_5E54, 0x105E_5F59, 0x1060_6055, 0x1060_6159,
    0x1062_6256, 0x1062_6359, 0x7E64_02F2, 0x7E48_0258, 0x104A_B259, 0x084A_4AF2, 0xD503_8025, 0x0002_4B58, 0x7E1E_0280, 0x7E66_0280,
    0x7E7E_0280, 0x7E3C_02F2, 0x7F9E_0280, 0xBE88_0380, 0xBE89_03F2, 0xBE86_0380, 0xBEA1_0380, 0xBEA4_0380, 0xBEA5_0380, 0xBEA8_03F2,
    0xBEA9_03F2, 0xBEAA_03F2, 0xBEEA_037E, 0x0E70_3D38,
];

fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | (to as i64 - from as i64 - 1) as i16 as u16 as u32
}

/// Whether the code is that program (`stored` bytes long before any rule), and now knows cables.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let at = |p: usize| code.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let was = [at(ASK), at(ASK + 4), at(LOOK), at(OWN)];
    if stored != LEN || code.len() % 4 != 0 || was != [ASK_OLD[0], ASK_OLD[1], LOOK_OLD, OWN_OLD].map(Some) {
        return false;
    }
    let asks = code.len() / 4;
    let looks = asks + ASKS.len() + 1;
    let end = looks + LOOKS.len();
    if end - ASK / 4 > 0x7FFF {
        return false;
    }
    for (p, w) in [(ASK, branch(ASK / 4, asks)), (ASK + 4, 0xBF80_0000), (LOOK, branch(LOOK / 4, looks))] {
        code[p..p + 4].copy_from_slice(&w.to_le_bytes());
    }
    let blocks = ASKS.into_iter().chain([branch(looks - 1, ASK / 4 + 2)]).chain(LOOKS);
    code.extend(blocks.chain([branch(end, LOOK / 4 + 1)]).flat_map(u32::to_le_bytes));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_ways_back() {
        let mut c = vec![0u8; LEN + 40];
        assert!(!patch(&mut c, LEN));
        for (p, w) in [(ASK, ASK_OLD[0]), (ASK + 4, ASK_OLD[1]), (LOOK, LOOK_OLD), (OWN, OWN_OLD)] {
            c[p..p + 4].copy_from_slice(&w.to_le_bytes());
        }
        assert!(!patch(&mut c, LEN + 4));
        let old = c.clone();
        assert!(patch(&mut c, LEN));
        assert!(!patch(&mut c, LEN));
        let w: Vec<u32> = c.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let to = |i: usize| (i as i64 + 1 + (w[i] & 0xFFFF) as u16 as i16 as i64) as usize;
        let n = old.len() / 4;
        let looks = n + ASKS.len() + 1;
        assert_eq!((to(ASK / 4), to(LOOK / 4)), (n, looks));
        assert_eq!((to(looks - 1), to(w.len() - 1)), (ASK / 4 + 2, LOOK / 4 + 1));
        let changed: Vec<usize> = (0..old.len()).step_by(4).filter(|&i| c[i..i + 4] != old[i..i + 4]).collect();
        assert_eq!(changed, [ASK, ASK + 4, LOOK]);
    }

    /// With real programs (`LARP_HIT_PROGRAMS`): in no other than `standard`'s good copy, and it still parses.
    #[test]
    fn real_programs() {
        let mut with = Vec::new();
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let code = native.patched_code();
            let block: Vec<u8> = LOOKS.iter().flat_map(|w| w.to_le_bytes()).collect();
            if !code.windows(block.len()).step_by(4).any(|b| b == block) {
                continue;
            }
            crate::ir::build(&code, native.wave64, native.vgprs).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            with.push(name);
        }
        println!("cable_look: {with:?}");
        assert!(with.is_empty() || with == ["0881f5f4597e036c"]);
    }
}
