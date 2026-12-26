//! The street's wider roughness where the normal turns from pixel to pixel, for what a reflection shows.
//!
//! The street's programs end with it (`PS_DeferredTextured*`; n is the finished normal, right and below are the pixel's
//! neighbours, s the material's strength, g the frame's, 0.5):
//!
//! ```text
//! r = saturate(r + sqrt(min(0.18, s / (2 pi) (1 + g) (|n(right) - n|^2 + |n(below) - n|^2))))
//! ```
//!
//! Of the title's hit programs (`CS_RaytracingResolve_*`) only the trees have it, with the neighbours in the wave: the points of a
//! program lie there in the order of the picture, in blocks of 8 by 4 pixels. The others leave it out, and bark, ground, dirt and
//! props came out 10 to 20 % too smooth. Here they get it, on r before anything is made of it. A neighbour counts only if it is
//! the pixel next to this one. Both sides are asked and their mean taken (lanes +-1 and +-8): which lane a pixel gets changes from
//! frame to frame, and with one side alone r jumped with it. Where one of the two ways has none the other stands for both, where
//! both have none, r stays.
//!
//! The words are put on at the program's end and reached with branches. The rows go by length and words and not by the key, as in
//! `look.rs`. v207 to v217 and s105 (which `hit_sun.rs` uses only within a block of its own) are in none of the programs.

/// The strength: where the first of the material's constants is read, its two words, the register with
/// where they begin, the strength's offset from there (0: the street's program has none, it is 1). The widening: the
/// load of the frame's words for r, its two words, r, the normal.
struct Row {
    len: u32,
    /// A word that no other hit program of this length and these words has.
    tell: (u32, u32),
    material: (u32, [u32; 2], u32, u32),
    place: (u32, [u32; 2]),
    r: u8,
    n: [u8; 3],
}

const ROWS: &[Row] = include!("rough_rows.rs");

const STRENGTH: u32 = 207;
const PIXEL: u32 = 208;
const NEXT: u32 = 209;
const TURN: [u32; 3] = [210, 211, 212];
const SUM: u32 = 213;
const COUNT: u32 = 214;
const SCALE: u32 = 215;
const SUM_Y: u32 = 216;
const COUNT_Y: u32 = 217;
const S: u32 = 105;

const WAIT: u32 = 0xBF8C_C07F;
const LITERAL: u32 = 255;
const ONE: u32 = 242;
const ONE_OVER_2PI: u32 = 248;
/// The pixel of a hit program.
const X: u32 = 0;
const Y: u32 = 3;
/// In the frame's buffer (bytes): g.
const FRAME_STRENGTH: u32 = 0x620;

const ADD: u32 = 0x03;
const SUB: u32 = 0x04;
const MUL_LEGACY: u32 = 0x07;
const MUL: u32 = 0x08;
const MIN: u32 = 0x0F;
const MAX: u32 = 0x10;
const LSHLREV: u32 = 0x1A;
const AND: u32 = 0x1B;
const OR: u32 = 0x1C;
const ADD_NC: u32 = 0x25;
const SUB_NC: u32 = 0x26;
const FMAC: u32 = 0x2B;

const fn v(reg: u32) -> u32 {
    256 + reg
}

/// `op d, a, v[b]`.
const fn vop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    op << 25 | d << 17 | b << 9 | a
}

const fn mov(d: u32, a: u32) -> u32 {
    0x7E00_0200 | d << 17 | a
}

/// `s_buffer_load_dword s105, <the buffer of `like`>`.
const fn load(like: u32, offset: u32, base: u32) -> [u32; 2] {
    [0xF420_0000 | S << 6 | like & 0x3F, base << 25 | offset]
}

/// `ds_swizzle_b32 d, v[a]`: lane ^ `xor`.
const fn swizzle(d: u32, a: u32, xor: u32) -> [u32; 2] {
    [0xD8D4_0000 | xor << 10 | 0x1F, d << 24 | a]
}

/// `v_mov_b32 d, v[a]` from the lane one on (0x101, `row_shl:1`) or back (0x111), within 16 lanes; 0 from outside.
const fn row_shift(d: u32, a: u32, way: u32) -> [u32; 2] {
    [0x7E00_02FA | d << 17, 0xFF0C_0000 | way << 8 | a]
}

fn word(code: &[u8], at: u32) -> Option<u32> {
    let at = at as usize;
    code.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put(code: &mut [u8], at: u32, words: &[u32]) {
    for (at, w) in (at as usize..).step_by(4).zip(words) {
        code[at..at + 4].copy_from_slice(&w.to_le_bytes());
    }
}

/// `s_branch` at `from` to `to`.
fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | u32::from(((i64::from(to) - i64::from(from) - 4) / 4) as u16)
}

/// Puts `block` and the two words `own` of `at` on at the end; `at` goes there, and it comes back behind them.
fn detour(code: &mut Vec<u8>, at: u32, own: [u32; 2], block: &[u32]) {
    let to = code.len() as u32;
    let words = [block, &own, &[0]].concat();
    code.resize(code.len() + 4 * words.len(), 0);
    put(code, to, &words);
    let end = code.len() as u32 - 4;
    put(code, end, &[branch(end, at + 8)]);
    put(code, at, &[branch(at, to), 0xBF80_0000]);
}

/// Adds the square of the way to the normal of another lane to `sum` and one to `count`, if that is the pixel `step` on or back.
fn side(b: &mut Vec<u32>, n: [u32; 3], read: fn(u32, u32) -> [u32; 2], step: u32, sum: u32, count: u32) {
    b.extend(read(NEXT, PIXEL));
    for (d, n) in TURN.into_iter().zip(n) {
        b.extend(read(d, n));
    }
    for (d, n) in TURN.into_iter().zip(n) {
        b.push(vop2(SUB, d, v(d), n));
    }
    b.extend([vop2(MUL, TURN[0], v(TURN[0]), TURN[0]), vop2(FMAC, TURN[0], v(TURN[1]), TURN[1]), vop2(FMAC, TURN[0], v(TURN[2]), TURN[2])]);
    // next - own is step or -step: with step on top 0 or 2 step
    b.extend([vop2(SUB_NC, NEXT, v(NEXT), PIXEL), vop2(ADD_NC, NEXT, LITERAL, NEXT), step]);
    b.extend([vop2(AND, NEXT, LITERAL, NEXT), !(2 * step)]);
    b.extend([0xD4C2_0000 | S, 128 | v(NEXT) << 9]); // v_cmp_eq_u32 s105, 0, NEXT
    b.extend([0xD501_0000 | NEXT, 128 | ONE << 9 | S << 18]); // v_cndmask_b32 NEXT, 0, 1.0, s105
    b.extend([vop2(MUL_LEGACY, TURN[0], v(NEXT), TURN[0]), vop2(ADD, sum, v(TURN[0]), sum), vop2(ADD, count, v(NEXT), count)]);
}

fn widening(row: &Row) -> Vec<u32> {
    let n = row.n.map(u32::from);
    let r = u32::from(row.r);
    let mut b = load(row.place.1[0], FRAME_STRENGTH, 125).to_vec();
    b.extend([SUM, COUNT, SUM_Y, COUNT_Y].map(|d| mov(d, 128)));
    b.extend([vop2(LSHLREV, PIXEL, 144, Y), vop2(OR, PIXEL, v(X), PIXEL)]);
    b.extend([WAIT, mov(SCALE, S), vop2(ADD, SCALE, ONE, SCALE), vop2(MUL, SCALE, v(STRENGTH), SCALE), vop2(MUL, SCALE, ONE_OVER_2PI, SCALE)]);
    side(&mut b, n, |d, a| row_shift(d, a, 0x101), 1, SUM, COUNT);
    side(&mut b, n, |d, a| row_shift(d, a, 0x111), 1, SUM, COUNT);
    side(&mut b, n, |d, a| swizzle(d, a, 8), 0x1_0000, SUM_Y, COUNT_Y);
    side(&mut b, n, |d, a| swizzle(d, a, 24), 0x1_0000, SUM_Y, COUNT_Y);
    for (sum, count) in [(SUM, COUNT), (SUM_Y, COUNT_Y)] {
        // the mean of one or two; the count to 0 or 1
        b.extend([vop2(MAX, TURN[0], ONE, count), 0x7E00_5400 | TURN[0] << 17 | v(TURN[0])]); // v_rcp_f32
        b.extend([vop2(MUL, sum, v(TURN[0]), sum), vop2(MIN, count, ONE, count)]);
    }
    // one of the two ways: twice; both: once
    b.extend([vop2(ADD, COUNT, v(COUNT_Y), COUNT), vop2(SUB, COUNT, LITERAL, COUNT), 0x4040_0000]);
    b.extend([vop2(ADD, SUM, v(SUM_Y), SUM), vop2(MUL, SUM, v(COUNT), SUM), vop2(MUL, SUM, v(SCALE), SUM)]);
    b.extend([vop2(MIN, SUM, LITERAL, SUM), 0x3E38_51EC, 0x7E00_6600 | SUM << 17 | v(SUM)]); // v_sqrt_f32
    b.extend([0xD503_8000 | r, v(SUM) | v(r) << 9]); // v_add_f32 r, SUM, r clamp
    b
}

/// Gives a hit program the street's widening; whether it is one that needs it. `stored`: the program's length before anything of
/// ours was put on.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.len as usize) < stored);
    let is = |at: u32, w: [u32; 2]| word(code, at) == Some(w[0]) && word(code, at + 4) == Some(w[1]);
    let holds = |r: &&Row| word(code, r.tell.0) == Some(r.tell.1) && is(r.material.0, r.material.1) && is(r.place.0, r.place.1);
    let Some(row) = ROWS[from..].iter().take_while(|r| r.len as usize == stored).find(holds) else {
        return false;
    };
    let (at, own, begin, strength) = row.material;
    let b = if strength == 0 { vec![mov(STRENGTH, ONE)] } else { [&load(own[0], strength, begin)[..], &[WAIT, mov(STRENGTH, S)]].concat() };
    detour(code, at, own, &b);
    detour(code, row.place.0, row.place.1, &widening(row));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(row: &Row) -> Vec<u8> {
        let mut c = vec![0u8; row.len as usize];
        put(&mut c, row.tell.0, &[row.tell.1]);
        put(&mut c, row.material.0, &row.material.1);
        put(&mut c, row.place.0, &row.place.1);
        c
    }

    #[test]
    fn every_row_finds_its_program_and_comes_back() {
        assert!(ROWS.is_sorted_by_key(|r| r.len));
        for row in ROWS {
            let mut c = code(row);
            assert!(!patch(&mut c.clone(), row.len as usize + 4));
            assert!(patch(&mut c, row.len as usize));
            let mut end = row.len;
            for (at, own) in [(row.material.0, row.material.1), (row.place.0, row.place.1)] {
                let to = word(&c, at).unwrap();
                assert_eq!(to >> 16, 0xBF82);
                assert_eq!(at + 4 + 4 * u32::from(to as u16), end);
                let mut i = end;
                while word(&c, i).unwrap() >> 16 != 0xBF82 || i64::from(i) + 4 + 4 * i64::from(word(&c, i).unwrap() as u16 as i16) != i64::from(at) + 8 {
                    i += 4;
                }
                assert_eq!([word(&c, i - 8).unwrap(), word(&c, i - 4).unwrap()], own);
                end = i + 4;
            }
            assert_eq!(end as usize, c.len());
            assert!(!patch(&mut c, row.len as usize));
        }
    }

    /// The first load is one out of the material's constants, without an offset of its own; the second the frame's words for r.
    #[test]
    fn the_places_are_what_they_should_be() {
        for row in ROWS {
            assert!(row.material.1[0] >> 24 == 0xF4 && row.material.1[1] & 0x1F_FFFF == 0 && row.material.2 < 104);
            assert_eq!((row.place.1[0] >> 18, row.place.1[1]), (0xF428_0000 >> 18, 0xFA00_0634));
            assert!(row.n.iter().all(|&n| n != row.r && u32::from(n) < STRENGTH));
        }
    }
}
