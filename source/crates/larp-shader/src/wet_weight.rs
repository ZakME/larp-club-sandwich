//! The street's weight of the painted wetness for the layered grounds a reflection shows.
//!
//! The layered grounds are wet where the mesh says so. The street's programs (`PS_DeferredTextured_4dbafe93` of the seven
//! `standard_*lyr*_ground`) take that weight from the second byte of the vertices' second colour. The title's hit programs
//! (`CS_RaytracingResolve_18a17e12_*`) take the green of the palette's tint there, which is near 1 on anything pale: dry kerbs and
//! pavements came out as wet as they can be, so half as bright as in the street, and too smooth.
//!
//! The three corners' second colour is at hand, its second byte is only not read. A block at the program's end, reached with a
//! branch, mixes it for the point hit, and the five places that read the weight read that. The tint stays as it is for the colour.
//! The rows go by length and words and not by the key, as in `look.rs`. v218 to v220 are in none of the programs.

/// Where the block goes in and the two words it takes the place of; the corners' second colour with their shares of the point;
/// the register of the tint's green; the five places that read it as the weight, with their first word.
struct Row {
    len: u32,
    at: u32,
    own: [u32; 2],
    colour: [u8; 3],
    share: [u8; 3],
    tint: u8,
    uses: [(u32, u32); 5],
}

const ROWS: &[Row] = include!("wet_weight_rows.rs");

const WEIGHT: u32 = 218;
/// Every count at 0: the colours are there.
const WAIT: u32 = 0xBF8C_0000;
const LITERAL: u32 = 255;
const ONE_OVER_255: u32 = 0x3B80_8081;
const MUL_LEGACY: u32 = 0x07;
const FMAC: u32 = 0x2B;

const fn v(reg: u32) -> u32 {
    256 + reg
}

/// `op d, a, v[b]`.
const fn vop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    op << 25 | d << 17 | b << 9 | a
}

/// `v_cvt_f32_ubyte1 d, v[a]`.
const fn second_byte(d: u32, a: u32) -> u32 {
    0x7E00_2400 | d << 17 | v(a)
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

fn block(row: &Row) -> Vec<u32> {
    let mut b = vec![WAIT];
    b.extend((WEIGHT..).zip(row.colour).map(|(d, c)| second_byte(d, u32::from(c))));
    let share = row.share.map(u32::from);
    b.push(vop2(MUL_LEGACY, WEIGHT, v(WEIGHT), share[0]));
    b.extend([1, 2].map(|i| vop2(FMAC, WEIGHT, v(WEIGHT + i), share[i as usize])));
    b.extend([vop2(MUL_LEGACY, WEIGHT, LITERAL, WEIGHT), ONE_OVER_255]);
    b.extend(row.own);
    b
}

/// Gives a hit program the street's weight; whether it is one that needs it. `stored`: the program's length before anything of
/// ours was put on.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let holds = |r: &&Row| {
        r.len as usize == stored
            && word(code, r.at) == Some(r.own[0])
            && word(code, r.at + 4) == Some(r.own[1])
            && r.uses.iter().all(|&(at, w)| word(code, at) == Some(w))
            && word(code, r.uses[4].0 + 4) == Some(LITERAL | v(u32::from(r.tint)) << 9)
    };
    let Some(row) = ROWS.iter().find(holds) else {
        return false;
    };
    let mut b = block(row);
    let to = code.len() as u32;
    b.push(branch(to + 4 * b.len() as u32, row.at + 8));
    code.resize(code.len() + 4 * b.len(), 0);
    put(code, to, &b);
    put(code, row.at, &[branch(row.at, to), 0xBF80_0000]);
    let (last, first) = row.uses.split_last().unwrap();
    for &(at, w) in first {
        put(code, at, &[w & !(255 << 9) | WEIGHT << 9]);
    }
    // the fifth is of the long form, its factor before it: the weight is in its second word
    put(code, last.0 + 4, &[LITERAL | v(WEIGHT) << 9]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(row: &Row) -> Vec<u8> {
        let mut c = vec![0u8; row.len as usize];
        put(&mut c, row.at, &row.own);
        for (at, w) in row.uses {
            put(&mut c, at, &[w]);
        }
        put(&mut c, row.uses[4].0 + 4, &[LITERAL | v(u32::from(row.tint)) << 9]);
        c
    }

    #[test]
    fn every_row_finds_its_program_and_comes_back() {
        assert!(ROWS.is_sorted_by_key(|r| r.len));
        for row in ROWS {
            let mut c = code(row);
            assert!(!patch(&mut c.clone(), row.len as usize + 4));
            assert!(patch(&mut c, row.len as usize));
            let to = word(&c, row.at).unwrap();
            assert_eq!((to >> 16, row.at + 4 + 4 * u32::from(to as u16)), (0xBF82, row.len));
            let end = c.len() as u32 - 4;
            let back = word(&c, end).unwrap();
            assert_eq!((back >> 16, i64::from(end) + 4 + 4 * i64::from(back as u16 as i16)), (0xBF82, i64::from(row.at) + 8));
            assert_eq!([word(&c, end - 8).unwrap(), word(&c, end - 4).unwrap()], row.own);
            assert!(!patch(&mut c, row.len as usize));
        }
    }

    /// The first four read the tint's green as their second operand; the fifth, with its factor, is the one that ends the block.
    #[test]
    fn the_places_read_the_tint() {
        for row in ROWS {
            assert!(row.uses[..4].iter().all(|&(_, w)| w >> 9 & 255 == u32::from(row.tint) && w >> 31 == 0));
            assert_eq!(row.uses[4].1, 0xD507_8000 | u32::from(row.tint));
            assert!(row.uses.is_sorted() && row.at + 8 <= row.uses[0].0);
        }
    }
}
