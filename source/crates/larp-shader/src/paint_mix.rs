//! The colour of paint with two layers in a reflection: roads and lines whose worn places have the other layer's colour.
//!
//! The street mixes the whole of both layers by the same `m` as their alpha (`paint_layers.rs` has the rule, for the traces). The hit program
//! of these materials (`standard_tnt_pxm`'s with other places, `larp-hle`'s `paint.rs`) shows the lower colour alone, by the first place on
//! the texture. Here it asks the upper colour and the mask too and mixes the colour (not the gloss, the metal and the relief, which stay
//! the lower one's), for parts whose record has both words. One hit's part is one for all lanes there, so scalars do.
//!
//! The words are put on at the program's end and reached with branches. v170 to v189 are not in the program
//! nor in what else is put on it (v197, v202 and v221 on are).

use crate::paint_tint::{branch, mov, v, vop2, vop3};

/// The good copy of `standard_tnt_pxm` with these materials' places in it: its length, and words of `paint.rs` that no other copy has.
const LEN: usize = 88512;
const OURS: [(usize, u32); 4] = [(0x1de8, 0x8108_A81E), (0x1dec, 0xF42C_060A), (0x1e10, 0x8F09_851E), (0x1e2c, 0x8F29_851F)];

/// `s_buffer_load_dword s6, s[16:19], 4`: the model's buffer is there, the corners in v14, v23, v30, their weights in v22, v21, v15, and
/// the part's record at s38 in s[12:15].
const PLACES: (usize, [u32; 2]) = (0x1cb8, [0xF420_0188, 0xFA00_0004]);
/// `s_load_dwordx4 s[12:15], s[4:5], 0x620`, behind the sample of the colour: v[50:53] by (v28, v31) at the level v34, its place on the heap in s39.
const COLOUR: (usize, [u32; 2]) = (0x22c4, [0xF408_0302, 0xFA00_0620]);
const CORNERS: [(u32, u32); 3] = [(14, 22), (23, 21), (30, 15)];

const UPPER: u32 = 170;
const MASK: u32 = 171;
const PLACE: [u32; 2] = [172, 173];
const RED: u32 = 174;
const T: u32 = 175;
/// All the registers here.
#[cfg(test)]
const OWN: std::ops::Range<u32> = UPPER..T + 15;

const LOWER_IS_SECOND: u32 = 1 << 21;
const HEAP: u32 = 0xF_FFFF;
const LITERAL: u32 = 255;
const ONE: u32 = 242;
const WAIT: u32 = 0xBF8C_3F70;
const WAIT_SCALARS: u32 = 0xBF8C_C07F;
const SUB: u32 = 4;
const MUL: u32 = 8;
const MAX: u32 = 0x10;
const FMAC: u32 = 0x2B;
const CNDMASK_3: u32 = 0x101;
const MAD_U24: u32 = 0x143;
const FMA: u32 = 0x14B;

const fn small(n: u32) -> u32 {
    128 + n
}

/// `s_and_b32`, `s_lshl_b32`, `s_lshr_b32`, `s_sub_i32`, `s_add_i32`.
const fn sop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    0x8000_0000 | op << 23 | d << 16 | b << 8 | a
}
const S_ADD: u32 = 2;
const S_SUB: u32 = 3;
const S_AND: u32 = 0x0E;
const S_LSHL: u32 = 0x1E;
const S_LSHR: u32 = 0x20;

/// `s[d]` = the word at `s[at]` in the buffer s[base..], and the same at a fixed place.
const fn word_at(d: u32, base: u32, at: u32) -> [u32; 2] {
    [0xF420_0000 | d << 6 | base / 2, at << 25]
}
const fn word(d: u32, base: u32, place: u32) -> [u32; 2] {
    [0xF420_0000 | d << 6 | base / 2, 0xFA00_0000 | place]
}

/// Vertex numbers from s[16:19].
const fn load(op: u32, d: u32, a: u32) -> [u32; 2] {
    [op, 0x8004_0000 | d << 8 | a]
}
const ONE_WORD: u32 = 0xE030_1000;
const TWO_WORDS: u32 = 0xE034_1000;
const TWO_SHORTS: u32 = 0xE8C1_1000;

/// `v[d] = from[0..3] by their weights`.
fn weighed(b: &mut Vec<u32>, d: u32, from: [u32; 3]) {
    for (k, (f, (_, weight))) in from.into_iter().zip(CORNERS).enumerate() {
        b.push(vop2(if k == 0 { MUL } else { FMAC }, d, v(weight), f));
    }
}

/// Where the corners have what the model's word in s[stream] says, in v[T] to v[T + 2]. s8 and s9 are free there.
fn corners(b: &mut Vec<u32>, stream: u32) {
    b.extend([sop2(S_LSHR, 8, stream, small(3)), sop2(S_AND, 8, 8, small(60))]);
    b.extend([sop2(S_LSHR, 9, stream, small(7)), sop2(S_AND, 9, 9, LITERAL), 0x01FF_FFFC]);
    for (k, (corner, _)) in (0..).zip(CORNERS) {
        b.extend(vop3(MAD_U24, false, T + k, v(corner), 8, 9));
    }
}

/// Skips the rest of `b` where s[of] is 0 or more: gives the branch's place to [`land`].
fn unless_there(b: &mut Vec<u32>, of: u32) -> usize {
    b.extend([0xBF03_0000 | small(0) << 8 | of, 0]); // s_cmp_ge_i32
    b.len()
}

fn land(b: &mut [u32], from: usize, scc: bool) {
    b[from - 1] = if scc { 0xBF85_0000 } else { 0xBF84_0000 } | (b.len() - from) as u32;
}

/// Both words of the record, the red of the corners' second colour, and the place on the textures the first layer has not.
fn places() -> Vec<u32> {
    let mut b = vec![sop2(S_ADD, 0, 38, LITERAL), 0x3C];
    b.extend(word_at(0, 12, 0));
    b.extend([sop2(S_ADD, 2, 38, LITERAL), 0x5C]);
    b.extend(word_at(2, 12, 2));
    b.extend([WAIT_SCALARS, mov(UPPER, 0), mov(MASK, 2)]);
    let from = unless_there(&mut b, 0);
    // the model's words: the place (at 12 the first, at 16 the second), the second colour, how much its short numbers are
    b.extend([sop2(S_LSHR, 3, 0, small(18)), sop2(S_AND, 3, 3, small(4)), sop2(S_SUB, 3, small(16), 3)]);
    b.extend(word_at(3, 16, 3));
    b.extend(word(6, 16, 0x30));
    b.extend(word(2, 16, 0x7C));
    b.push(WAIT_SCALARS);
    corners(&mut b, 6);
    let red = [T, T + 1, T + 2];
    for d in red {
        b.extend(load(ONE_WORD, d, d));
    }
    b.push(WAIT);
    b.extend(red.map(|d| 0x7E00_2200 | d << 17 | v(d))); // v_cvt_f32_ubyte0
    weighed(&mut b, RED, red);
    b.extend([vop2(MUL, RED, LITERAL, RED), 0x3B80_8081]);
    corners(&mut b, 3);
    for k in 0..3 {
        b.extend(load(TWO_WORDS, T + 3 + 2 * k, T + k));
        b.extend(load(TWO_SHORTS, T + 9 + 2 * k, T + k));
    }
    b.extend([WAIT, sop2(S_AND, 8, 3, small(15)), 0xBF06_0000 | small(2) << 8 | 8, 0x8508_807E]); // s_cmp_eq_u32; s_cselect_b32 s8, exec, 0
    for k in 0..6 {
        b.push(vop2(MUL, T + 9 + k, 2, T + 9 + k));
        b.extend(vop3(CNDMASK_3, false, T + 3 + k, v(T + 9 + k), v(T + 3 + k), 8));
    }
    for (k, d) in (0..).zip(PLACE) {
        weighed(&mut b, d, [T + 3 + k, T + 5 + k, T + 7 + k]);
    }
    land(&mut b, from, true);
    b.extend(PLACES.1);
    b
}

/// v[d..] = the channels of the picture whose descriptor lies at s[of] of the heap, asked as the title asks the colour.
fn ask(b: &mut Vec<u32>, of: u32, d: u32, channels: u32, at: [u32; 2]) {
    b.extend([0xF40C_0305, of << 25, WAIT_SCALARS]); // s_load_dwordx8 s[12:19], s[10:11]
    b.extend([0xF090_000A | channels << 8, 0x01A3_0000 | d << 8 | at[0], 34 << 8 | at[1]]); // image_sample_l by s[52:55]
}

/// s2, s8, s9 and scc are free there; vcc and s3 are not.
fn colour() -> Vec<u32> {
    const OWN: [u32; 2] = [28, 31];
    let first_lane = |d: u32, a: u32| 0x7E00_0400 | d << 17 | v(a);
    let heap = |of: u32| [sop2(S_AND, 9, of, LITERAL), HEAP, sop2(S_LSHL, 9, 9, small(5))];
    let mut b = vec![first_lane(2, UPPER)];
    let from = unless_there(&mut b, 2);
    b.extend([WAIT, first_lane(8, MASK)]);
    let (mask, upper, at) = (T, T + 1, [T + 4, T + 5]);
    b.extend(heap(8));
    ask(&mut b, 9, mask, 4, OWN);
    b.extend([sop2(S_AND, 8, 2, LITERAL), LOWER_IS_SECOND, 0x8508_807E]); // s_cselect_b32 s8, exec, 0
    for k in 0..2 {
        b.extend(vop3(CNDMASK_3, false, at[k], v(PLACE[k]), v(OWN[k]), 8));
    }
    b.extend(heap(2));
    ask(&mut b, 9, upper, 7, at);
    b.extend([sop2(S_AND, 8, 2, LITERAL), LOWER_IS_SECOND, 0]);
    let own = b.len();
    ask(&mut b, 39, 50, 15, PLACE);
    land(&mut b, own, false);
    b.push(WAIT);
    let (m, r, s) = (T + 6, T + 7, T + 8);
    b.extend(vop3(FMA, true, m, v(RED), v(mask), v(RED)));
    b.extend([first_lane(8, MASK), sop2(S_LSHR, 8, 8, small(20)), 0x7E00_0C00 | r << 17 | 8, vop2(MUL, r, LITERAL, r), 0x3980_0801]); // v_cvt_f32_u32; 1 / 4095
    b.extend([vop2(MUL, r, v(r), r), vop2(MAX, r, LITERAL, r), 0x3A83_126F, 0x7E00_5400 | r << 17 | v(r), vop2(SUB, s, ONE, r)]);
    b.extend(vop3(FMA, false, s, v(s), v(m), v(r)));
    b.extend([0x7E00_5400 | s << 17 | v(s), vop2(MUL, m, v(s), m), vop2(MUL, m, v(53), m)]); // v_rcp_f32
    for k in 0..3 {
        b.push(vop2(SUB, r, v(50 + k), upper + k));
        b.extend(vop3(FMA, false, 50 + k, v(m), v(r), v(upper + k)));
    }
    land(&mut b, from, true);
    b.extend(COLOUR.1);
    b
}

/// Gives the hit program of paint with two layers the colour of both; whether it is that. `stored`: its length before anything of ours was put on.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let is = |at: usize, w: &[u32]| code.get(at..at + 4 * w.len()).is_some_and(|c| c.chunks_exact(4).zip(w).all(|(c, w)| c == w.to_le_bytes()));
    if stored != LEN || !OURS.iter().all(|&(at, w)| is(at, &[w])) || !is(PLACES.0, &PLACES.1) || !is(COLOUR.0, &COLOUR.1) {
        return false;
    }
    for (at, block) in [(PLACES.0, places()), (COLOUR.0, colour())] {
        let to = code.len();
        code.extend(block.iter().flat_map(|w| w.to_le_bytes()));
        code.extend(branch(code.len(), at + 8).to_le_bytes());
        code[at..at + 4].copy_from_slice(&branch(at, to).to_le_bytes());
        code[at + 4..at + 8].copy_from_slice(&0xBF80_0000u32.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_ways_back() {
        let mut c = vec![0u8; LEN];
        assert!(!patch(&mut c, LEN));
        for (at, w) in OURS.into_iter().chain([PLACES, COLOUR].into_iter().flat_map(|(at, w)| [(at, w[0]), (at + 4, w[1])])) {
            c[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
        assert!(!patch(&mut c.clone(), LEN + 4));
        assert!(patch(&mut c, LEN));
        assert!(!patch(&mut c, LEN));
        let word = |at: usize| u32::from_le_bytes(c[at..at + 4].try_into().unwrap());
        let to = |at: usize| (at as i64 + 4 + 4 * i64::from(word(at) as u16 as i16)) as usize;
        assert_eq!([to(PLACES.0), to(to(COLOUR.0) - 4), to(c.len() - 4)], [LEN, PLACES.0 + 8, COLOUR.0 + 8]);
    }

    /// In the real program (`LARP_HIT_PROGRAMS`): nothing else, ours included, has the registers.
    #[test]
    fn nobody_else_has_the_registers() {
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let mut code = native.patched_code();
            // (without the ways to our words nothing gets there)
            if LEN != native.code.len() || !OURS.iter().all(|&(at, w)| code[at..at + 4] == w.to_le_bytes()) {
                continue;
            }
            for (at, w) in [PLACES, COLOUR].into_iter().flat_map(|(at, w)| [(at, w[0]), (at + 4, w[1])]) {
                code[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
            let p = crate::ir::build(&code, native.wave64, native.vgprs).unwrap();
            let mut taken: Vec<u8> = Vec::new();
            for i in p.blocks.iter().flat_map(|b| &b.insts) {
                taken.extend(i.writes.iter().chain(&i.reads).filter_map(|r| if let crate::ir::Reg::V(n) = r.0 { Some(n) } else { None }));
            }
            taken.sort_unstable();
            taken.dedup();
            println!("{name}: {:?}", taken.iter().filter(|&&n| n > 150).collect::<Vec<_>>());
            let mine: Vec<_> = taken.iter().filter(|&&n| OWN.contains(&u32::from(n))).collect();
            assert!(mine.is_empty(), "{name}: {mine:?}");
        }
    }
}
