//! What cars and people take from the light around of what a sharp reflection shows.
//!
//! In the street the ground under and beside a car is darker in a building's shade too: the screen probes' rays, which bring
//! the light around, meet the car. What a reflection shows takes that light from the irradiance cache, whose rays never do.
//! The sun ray pass of the reflections (`shaders/replace/car_shade.hlsli`) counts for every sharp hit how much of it is
//! stopped and leaves it in bits 10 to 16 of the hit's second word, which are 0 in the title: up to 63 it is in 63rds, from
//! 64 on bits 3 to 5 have it in sevenths and the low three what the lamps lose (`lamp_share.rs`). Here the hit
//! programs (`CS_RaytracingResolve_*`) take it off.
//!
//! All of them read the word near their beginning and take it apart, `v_and_b32 g, 0x3ff, word` and `v_lshrrev_b32 i, 17,
//! word`, and end the light around with three products with 1/pi, one for a colour. The bits go from the one place to the
//! other in a register that the program does not have, by way of words put on at the program's end:
//!
//! ```text
//! at 0x18          v_mov_b32 n, 0                      (s_inst_prefetch, which means nothing here)
//! at the and       s_branch one                        one:  the and; v_bfe_u32 n, word, 10, 7; s_branch back
//! at product 1     s_branch two                        two:  f = 1/pi - (n / 63 or bits 3 to 5 / 7) / pi; product 1 with f; s_branch back
//! at 2 and 3       the same product with f
//! ```
//!
//! With the bits 0 the light stays what it was, bit for bit. The rows go by the code's length and its words at these places and
//! not by its key: so they hold for our own copies of a program too (`rtultra/paint.rs`).

/// (length, (the `v_and_b32`, the register of the word), the three products, the first of two free registers).
type Row = (u32, (u32, u8), [u32; 3], u8);
const ROWS: &[Row] = include!("dim_rows.rs");

const NOP: u32 = 0xBF80_0000;
const ONE_OVER_PI: u32 = 0x3EA2_F983;
const ONE_OVER_63_PI: u32 = 0x3BA5_8FC2;
const START: u32 = 0x18;
/// What is put on: the words of the two stubs.
pub(crate) const ROOM: usize = 19 * 4;

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put(code: &mut [u8], at: u32, words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        let at = at as usize + 4 * i;
        code[at..at + 4].copy_from_slice(&w.to_le_bytes());
    }
}

/// `s_branch` at `from` to `to`.
fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | ((to as i64 - i64::from(from) - 4) / 4) as u16 as u32
}

/// Whether the code reads the hit's word in register `reg` as a geometry's number at `at`: `v_and_b32 g, 0x3ff, v[reg]`.
fn geometry(code: &[u8], (at, reg): (u32, u8)) -> bool {
    word(code, at) & 0xFE01_FFFF == 0x3600_00FF | u32::from(reg) << 9 && word(code, at + 4) == 0x3FF
}

/// The bits into `v[n]`: what stands at 0x18 and at the `v_and_b32`, and the stub at `to`; where the next may stand.
fn carry(code: &mut [u8], (at, reg): (u32, u8), n: u32, to: u32) -> u32 {
    let own = [word(code, at), word(code, at + 4)];
    put(code, START, &[0x7E00_0280 | n << 17]);
    put(code, at, &[branch(at, to), NOP]);
    let pick = [0xD548_0000 | n, (256 + u32::from(reg)) | (128 + 10) << 9 | (128 + 7) << 18];
    put(code, to, &[own[0], own[1], pick[0], pick[1], branch(to + 16, at + 8)]);
    to + 20
}

/// The register that `patch` has the seven bits in, if it was here.
pub(crate) fn register(code: &[u8]) -> Option<u32> {
    let w = word(code, START);
    (w & 0xFE01_FFFF == 0x7E00_0280).then_some(w >> 17 & 0xFF)
}

/// Where the three products of a program are once [`patch`] is through: the first in the stub, the others in their places.
pub(crate) fn products(code: &[u8]) -> Option<[u32; 3]> {
    let len = code.len() as u32;
    let r = ROWS.iter().find(|r| {
        r.0 == len && word(code, START) >> 16 == 0xBFA0 && geometry(code, r.1)
            && r.2.iter().all(|&at| word(code, at) & 0x1FF == 0xFF && word(code, at + 4) == ONE_OVER_PI)
    })?;
    Some([len + 20 + 48, r.2[1], r.2[2]])
}

/// Has a hit program take off its light around what the hit's second word says; whether it is one that does. To be called after the other
/// replacements of code (`by_hash::replace_code`), some of which use the room behind a program's last instruction.
pub(crate) fn patch(code: &mut Vec<u8>) -> bool {
    let len = code.len() as u32;
    let starts = word(code, START) >> 16 == 0xBFA0;
    let product = |code: &[u8], at: u32| word(code, at) & 0x1FF == 0xFF && word(code, at + 4) == ONE_OVER_PI;
    if let Some(&(_, first, sums, free)) = ROWS.iter().find(|r| {
        r.0 == len && starts && geometry(code, r.1) && r.2.iter().all(|&at| product(code, at))
    }) {
        code.resize(code.len() + ROOM, 0);
        let (n, f, h) = (u32::from(free), u32::from(free) + 1, crate::lamp_share::SPARE);
        let to = carry(code, first, n, len);
        let with = |w: u32| w & !0x1FF | (256 + f);
        let own = sums.map(|at| word(code, at));
        put(code, sums[0], &[branch(sums[0], to), NOP]);
        put(code, to, &[
            0xD548_0000 | h, (256 + n) | (128 + 3) << 9 | (128 + 3) << 18, // v_bfe_u32 h, n, 3, 3
            0x1600_0000 | h << 17 | h << 9 | (128 + 9),           // v_mul_u32_u24 h, 9, h
            0xD549_0000 | f, (256 + n) | (128 + 6) << 9 | (128 + 1) << 18, // v_bfe_i32 f, n, 6, 1
            0xD54A_0000 | f, (256 + f) | (256 + h) << 9 | (256 + n) << 18, // v_bfi_b32 f, f, h, n     (from 64 on h, else n)
            0x7E00_0C00 | f << 17 | (256 + f),                    // v_cvt_f32_u32 f, f
            0x1000_00FF | f << 17 | f << 9, ONE_OVER_63_PI,       // v_mul_f32 f, 1/(63 pi), f
            0x0800_00FF | f << 17 | f << 9, ONE_OVER_PI,          // v_sub_f32 f, 1/pi, f
            with(own[0]),
            branch(to + 52, sums[0] + 8),
        ]);
        put(code, sums[1], &[with(own[1]), NOP]);
        put(code, sums[2], &[with(own[2]), NOP]);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code that has what a row asks for, and nothing else.
    fn code(len: u32, (at, reg): (u32, u8), products: &[(u32, u32)]) -> Vec<u8> {
        let mut c = vec![0u8; len as usize];
        put(&mut c, START, &[0xBFA0_0003]);
        put(&mut c, at, &[0x3600_00FF | 20 << 17 | u32::from(reg) << 9, 0x3FF]);
        for &(at, w) in products {
            put(&mut c, at, &[w, ONE_OVER_PI]);
        }
        c
    }

    fn target(code: &[u8], from: u32) -> u32 {
        let w = word(code, from);
        assert_eq!(w >> 16, 0xBF82);
        (i64::from(from) + 4 + 4 * i64::from(w as u16 as i16)) as u32
    }

    #[test]
    fn every_program_goes_to_its_stubs_and_comes_back() {
        assert!(ROWS.is_sorted_by_key(|r| r.0));
        for &(len, first, sums, free) in ROWS {
            assert!(free < 255 && sums.is_sorted() && first.0 < sums[0] && len < 0x1_FFFC);
            let products = sums.map(|at| (at, 0x1000_00FF | 7 << 17 | 9 << 9));
            let mut c = code(len, first, &products);
            assert!(patch(&mut c));
            assert_eq!(c.len(), len as usize + ROOM);
            assert_eq!((target(&c, first.0), target(&c, len + 16)), (len, first.0 + 8));
            assert_eq!((target(&c, sums[0]), target(&c, len + 72)), (len + 20, sums[0] + 8));
            // (the word is read with the register the program had it in, and only the products' first operand changes)
            assert_eq!(word(&c, len + 12) & 0x1FF, 256 + u32::from(first.1));
            for at in &sums[1..] {
                assert_eq!((word(&c, *at) & 0x1FF, word(&c, *at) >> 9), (257 + u32::from(free), products[0].1 >> 9));
            }
        }
    }

    #[test]
    fn other_code_is_left_alone() {
        let (len, first, sums, _) = ROWS[0];
        let mut other = code(len, first, &[(sums[0], 0x1000_00FF)]);
        let before = other.clone();
        assert!(!patch(&mut other) && other == before);
    }
}
