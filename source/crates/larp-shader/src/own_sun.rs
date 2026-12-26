//! The sun at a hit that has a sun ray of its own: that ray's answer alone, not times the share of the light grid's cell.
//!
//! Outside the box of the sun's shadow maps the hit programs of the reflections (`CS_RaytracingResolve_*`) take the sun as "the hit's
//! own bit is clear" AND the number of the irradiance cache's cell around the hit (`cell_sun.rs`: the part of a cell's points that see
//! the sun). Our pass 0873f80dd84a3c5c sends a ray from every hit of a sharp reflection, leaves too, so there the cell's number is a
//! second shadow on a point known to be lit. A wall or a road in the open stands in cells with a share of 1; a tree fills its cells
//! with its own shade, and lit leaves got .2 to .7 of the sun.
//!
//! The pass sends NO ray where the reflection is not sharp (bit 27 of the ray's word: panes of rougher glass, paint, wet ground). The
//! hit's bit is clear on all of those, and the cell's number is the only shadow they have. So they keep it. The test is the pass' own:
//! `(word & 0xa8000000) == 0x88000000` (bit 31 is set for every hit).
//!
//! ```text
//! v_and_b32 x, 0xfff, word                      ->   s_branch one ; s_nop
//! s_and_b32 c, c, 32 ; s_cmp_eq_u32 c, 0        does this frame have shadow maps?
//! s_cselect_b32 c, exec, 0                      lanes without: the cell's number is all there is (stays)
//! v_cndmask_b32 d, 0, v, c                      v = the cell's number, d = the answer
//! s_or_b32 a, b, c ; s_xor_b32 e, a, -1         ->   v_max_f32 v, own, v ; s_nor_b32 e, b, c
//! s_and_saveexec_b32 _, e                       the lanes whose own bit is clear: shadow maps where they reach, else v
//! one:  the and ; own = bit 27 and not bit 29 of the word, as 1.0 or 0 ; s_branch back
//! ```
//!
//! `v` is not read behind the block (it gets `d` there) and `a` is not read again (checked in all 327).

/// The register that keeps it from the ray's word to the sun. No program has the first but two (6ace57acce2ee761, a car's, and
/// 9e2ddf8e3739553c), and those two do not have the second (`real_programs` looks at every one).
const FREE: [u32; 2] = [202, 219];

/// Which of them, by the reads of the short forms, as those two programs have them. (A number that only looks like one costs nothing: the second
/// is as good there.)
fn free(words: &[u32]) -> u32 {
    let named = words.iter().any(|w| w >> 25 < 0x3F && w & 0x1FF == 256 + FREE[0]);
    FREE[usize::from(named)]
}

/// The words at `i`, if the place begins there: which word is the `s_or_b32`, and what takes its place and the next one's.
fn place(w: &[u32], own: u32) -> Option<(usize, [u32; 2])> {
    let c = w[0] & 0xFF;
    if w[0] != 0x8700_A000 | c << 16 | c || w[1] != 0xBF06_8000 | c || w[2] & 0xFF80_FFFF != 0x8500_807E {
        return None;
    }
    let m = w[2] >> 16 & 0x7F;
    // (the cars' programs have an s_and_b32 of something else in between)
    let k = if w[3] >> 23 == 0x10E { 4 } else { 3 };
    let [sel, regs, or, xor, save] = w[k..k + 5] else { return None };
    let (v, a, e) = (regs >> 9 & 0xFF, or >> 16 & 0x7F, xor >> 16 & 0x7F);
    let fits = sel >> 8 == 0xD5_0100
        && regs == 0x2_0080 | v << 9 | m << 18
        && v != sel & 0xFF
        && or >> 23 == 0x110
        && or >> 8 & 0xFF == m
        && xor == 0x8900_C100 | e << 16 | a
        && save & 0xFF80_FFFF == 0xBE80_3C00 | e;
    fits.then_some((k + 2, [0x2000_0100 | v << 17 | v << 9 | own, 0x8D00_0000 | e << 16 | m << 8 | or & 0xFF]))
}

/// Where the ray's word is taken apart, `v_and_b32 x, 0xfff, word`, the first of its kind, near the beginning; and the word's register.
fn ray_word(words: &[u32]) -> Option<(usize, u32)> {
    let i = words.iter().take(0x200).zip(&words[1..]).position(|(&a, &b)| a & 0xFE01_FFFF & !(0xFF << 9) == 0x3600_00FF && b == 0xFFF)?;
    Some((i, words[i] >> 9 & 0xFF))
}

fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | (to as i64 - from as i64 - 1) as i16 as u16 as u32
}

/// Register `o` out of the ray's word in register `w`.
fn own(o: u32, w: u32) -> [u32; 6] {
    let v = |r: u32| 256 + r;
    [
        0x2C00_0000 | o << 17 | w << 9 | (128 + 2),              // v_lshrrev_b32 o, 2, w
        0x7E00_6E00 | o << 17 | v(o),                            // v_not_b32 o, o
        0x3600_0000 | o << 17 | o << 9 | v(w),                   // v_and_b32 o, w, o
        0xD548_0000 | o, v(o) | (128 + 27) << 9 | (128 + 1) << 18, // v_bfe_u32 o, o, 27, 1
        0x7E00_0C00 | o << 17 | v(o),                            // v_cvt_f32_u32 o, o
    ]
}

/// Whether the code is a hit program of the reflections, and now takes the sun so. To be called after the rules that know their programs by the
/// whole length ([`crate::dim`], [`crate::hit_sun`]).
pub(crate) fn patch(code: &mut Vec<u8>) -> bool {
    let words: Vec<u32> = code.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let o = free(&words);
    let mut found = words.windows(9).enumerate().filter_map(|(i, w)| place(w, o).map(|(k, new)| (i + k, new)));
    // One place in a program, or it is not what this is about.
    let (Some((at, new)), None) = (found.next(), found.next()) else { return false };
    let Some((from, w)) = ray_word(&words).filter(|r| r.0 < at) else { return false };
    let to = words.len();
    if to + 9 - from > 0x7FFF {
        return false;
    }
    let mut put = |i: usize, w: u32| code[4 * i..4 * i + 4].copy_from_slice(&w.to_le_bytes());
    put(at, new[0]);
    put(at + 1, new[1]);
    put(from, branch(from, to));
    put(from + 1, 0xBF80_0000);
    for w in [words[from], words[from + 1]].into_iter().chain(own(o, w)).chain([branch(to + 8, from + 2)]) {
        code.extend_from_slice(&w.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_le_bytes()).collect()
    }
    fn words(c: &[u8]) -> Vec<u32> {
        c.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
    }

    /// billboard_nobump f45c13ba780b8d00: 0x390 and 0xa2ac on.
    const WORD: [u32; 2] = [0x360C_32FF, 0xFFF];
    const CARD: [u32; 9] =
        [0x870E_A00E, 0xBF06_800E, 0x850E_807E, 0xD501_004C, 0x003A_6E80, 0x8809_0E09, 0x8909_C109, 0xBEC5_3C09, 0xBF88_01C3];
    /// A two layer car: one more word in between.
    const CAR: [u32; 9] =
        [0x870E_A00E, 0xBF06_800E, 0x850E_807E, 0x8709_097E, 0xD501_0049, 0x003A_7A80, 0x8809_0E09, 0x890E_C109, 0xBEC8_3C0E];

    #[test]
    fn both_forms() {
        for (site, k, new) in [(CARD, 5, [0x206E_6FCA, 0x8D09_0E09]), (CAR, 6, [0x207A_7BCA, 0x8D0E_0E09])] {
            let old = [&[0u32][..], &WORD, &[0], &site].concat();
            let mut c = bytes(&old);
            assert!(patch(&mut c));
            let w = words(&c);
            assert_eq!((w[1], w[2], w[4 + k], w[5 + k]), (0xBF82_000B, 0xBF80_0000, new[0], new[1]));
            assert_eq!(w[13..], [0x360C_32FF, 0xFFF, 0x2D94_3282, 0x7F94_6FCA, 0x3795_9519, 0xD548_00CA, 0x0205_37CA, 0x7F94_0DCA, 0xBF82_FFED]);
            assert!(!patch(&mut c));
        }
    }

    #[test]
    fn not_others() {
        let whole = |s: &[u32]| bytes(&[&WORD[..], s].concat());
        assert!(!patch(&mut whole(&[CARD, CARD].concat())));
        assert!(!patch(&mut bytes(&CARD))); // (no ray word)
        let mut other = CARD;
        other[3] = 0xD501_0037; // the answer goes into the number itself
        assert!(!patch(&mut whole(&other)));
    }

    /// What the words mean, for every sort of ray word: 1 where the pass sends a ray (0873f80dd84a3c5c, 0x230), else 0.
    #[test]
    fn own_is_the_pass_test() {
        for top in 0..256u32 {
            let w = top << 24 | 0xAB_CDEF;
            let own = ((w & !(w >> 2)) >> 27 & 1) as f32;
            if w >> 31 == 1 {
                assert_eq!(own == 1.0, w & 0xA800_0000 == 0x8800_0000, "{top:x}");
            }
        }
    }

    /// With real programs (`LARP_HIT_PROGRAMS`): it fires on those of the reflections, nobody else has the register, and all of it still parses.
    #[test]
    fn real_programs() {
        let (mut with, mut second, mut without) = (0, Vec::new(), Vec::new());
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let code = native.patched_code();
            let w = words(&code);
            let p = crate::ir::build(&code, native.wave64, native.vgprs).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let insts: Vec<_> = p.blocks.iter().flat_map(|b| &b.insts).collect();
            // (the v_max and the s_nor behind it)
            let site: Vec<u32> = w.windows(2).filter(|w| w[0] >> 25 == 0x10 && w[0] >> 9 & 0xFF == w[0] >> 17 & 0xFF && w[1] >> 23 == 0x11A)
                .map(|w| w[0] & 0x1FF).filter(|r| FREE.contains(&r.wrapping_sub(256))).collect();
            let [r] = site[..] else {
                assert!(site.is_empty(), "{name}");
                without.push(name);
                continue;
            };
            let reg = crate::ir::Reg::V((r - 256) as u8);
            let named = |write: bool| insts.iter().filter(|i| i.write(reg).is_some() || !write && i.read(reg).is_some()).count();
            assert_eq!((named(true), named(false)), (5, 6), "{name}: somebody else has {reg:?}");
            with += 1;
            if r - 256 != FREE[0] {
                second.push(name);
            }
        }
        println!("own_sun: with {with} ({second:?} in the second register), without {} {without:?}", without.len());
    }
}
