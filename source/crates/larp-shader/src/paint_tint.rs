//! The tint of paint with one layer in a reflection: dirt and wear on roads that the street has dark.
//!
//! The street's pixel program of `standard_decal`, `standard_decal_blend` and their kin (`PS_DeferredTextured_c5fd36bb`) has the picture's
//! colour times
//!
//! ```text
//! a = 1 - n[0x90] * (1 - w);  s = smooth(saturate(2 * a));  a = a + n[0x94] * (s - a)
//! mix(1 + a * (corners' colour - 1), linear(n[0xa0..0xac]), n[0x94] * smooth(saturate(2 * a0 - 1)))        a0: the first a
//! ```
//!
//! with w the fourth channel of the picture for it, and the numbers n of the material. The hit program of paint is `standard_tnt`'s with other
//! places (`larp-hle`'s `paint.rs`). It has the first line alone, with n[0x98] for n[0x90]: that is right for `standard_pxm_decal`, whose
//! numbers lie 8 further, but here it is always 0. So no tint, the corners' colour everywhere, and, by the same number, `1 - w` as how far
//! light goes through, which `standard_tnt` has and paint has not.
//!
//! The program does not know its material's kind, so `larp-hle`'s `paint_layers.rs` writes [`MARK`] into a word of the part's record that
//! nothing else has for paint. One hit's material is one for all lanes there (the title goes round by it), so scalars do.
//!
//! The words are put on at the program's end and reached with branches. v180 to v190 are not in the program.

/// The good copy of `standard_tnt` with paint's places in it: its length, and the words of `paint.rs` that no other of its copies has together.
const LEN: usize = 89280;
/// (Stains have another at the last.)
const OURS: [(usize, u32); 4] = [(0x1de4, 0x6C), (0x1dec, 0x98), (0x1df0, 0x8108_841E), (0x24e0, 0xD54B_0029)];

/// `s_add_i32 s12, s8, 0x6c; s_add_i32 s3, s8, 0x98` (s8: the material's numbers in the buffer s[20:23]; s38: the record in s[12:15]).
const NUMBERS: (usize, [u32; 4]) = (0x1de0, [0x810C_FF08, 0x6C, 0x8103_FF08, 0x98]);
/// `v_sub_f32 v47, v38, s3 clamp`: how far light goes through.
const THROUGH: (usize, [u32; 2]) = (0x249c, [0xD504_802F, 0x0000_0726]);
/// `v38, v39, v22 = v41 * (v39, v40, v22) + 1`: v41 is `a`, the three are the corners' colour less 1 and then the factors.
const FACTORS: (usize, [u32; 6]) = (0x250c, [0xD54B_0026, 0x03CA_4F29, 0xD54B_0027, 0x03CA_5129, 0xD54B_0016, 0x03CA_2D29]);
const A: u32 = 41;
const COLOUR: [(u32, u32); 3] = [(22, 22), (38, 39), (39, 40)];

/// In a record's +0x5c: the material has its numbers as above ("TINT").
pub const MARK: u32 = 0x544E_4954;

/// n[0x94], the tint, 0 for a marked material and 1 else.
const AMOUNT: u32 = 186;
const TINT: [u32; 3] = [187, 188, 189];
const KEEP: u32 = 190;
const T: u32 = 180;
/// All the registers here.
#[cfg(test)]
const OWN: std::ops::Range<u32> = T..KEEP + 1;

const LITERAL: u32 = 255;
const ONE: u32 = 242;
const TWO: u32 = 244;
const MINUS_ONE: u32 = 243;
const MINUS_TWO: u32 = 245;
const WAIT: u32 = 0xBF8C_C07F;

pub(crate) const fn v(reg: u32) -> u32 {
    256 + reg
}

pub(crate) const fn mov(d: u32, a: u32) -> u32 {
    0x7E00_0200 | d << 17 | a
}

pub(crate) const fn vop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    op << 25 | d << 17 | b << 9 | a
}

pub(crate) const fn vop3(op: u32, clamp: bool, d: u32, a: u32, b: u32, c: u32) -> [u32; 2] {
    [0xD400_0000 | op << 16 | (clamp as u32) << 15 | d, a | b << 9 | c << 18]
}

const SUB: u32 = 4;
const MUL: u32 = 8;
const MUL_LEGACY: u32 = 7;
const ADD: u32 = 3;
const FMA: u32 = 0x14B;

pub(crate) const fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | (((to as i64 - from as i64 - 4) / 4) as i16 as u16) as u32
}

/// `s[d] = numbers at s8 + at`, `count` of them (their base in s16).
fn number(b: &mut Vec<u32>, at: u32, op: u32) {
    b.extend([0x8110_FF08, at, op | 16 << 6 | 20 / 2, 16 << 25, WAIT]);
}

fn numbers() -> Vec<u32> {
    // the record's +0x5c
    let mut b = vec![0x8110_FF26, 0x5C, 0xF420_0000 | 16 << 6 | 12 / 2, 16 << 25, WAIT];
    b.extend([0x810C_FF08, 0x6C]);
    // s3 = s8 + (0x90 or 0x98)
    b.extend([0xBE91_03FF, 0x98, 0xBF06_FF10, MARK, 0x8511_11FF, 0x90, 0x8103_1108]);
    b.extend([mov(AMOUNT, 128), mov(KEEP, ONE)]);
    b.extend(TINT.map(|d| mov(d, 128)));
    b.extend([0xBF06_FF10, MARK, 0]);
    let skip = b.len();
    b.push(mov(KEEP, 128));
    number(&mut b, 0x94, 0xF428_0000);
    b.extend([mov(AMOUNT, 16), mov(TINT[0], 19)]);
    number(&mut b, 0xa4, 0xF424_0000);
    b.extend([mov(TINT[1], 16), mov(TINT[2], 17)]);
    // from sRGB, as the street's program has it
    for d in TINT {
        b.extend([vop2(ADD, T, LITERAL, d), 0x3D61_47AE, vop2(MUL, T, LITERAL, T), 0x3F72_A76F, 0x7E00_4F00 | T << 17 | v(T)]); // log2
        b.extend([vop2(MUL, T, LITERAL, T), 0x4019_999A, 0x7E00_4B00 | T << 17 | v(T)]); // exp2
        b.extend([vop2(MUL, T + 1, LITERAL, d), 0x3D9E_8391]);
        b.extend([0xD401_0000 | 16, LITERAL | v(d) << 9, 0x3D25_AEE6]); // v_cmp_lt_f32 s16
        b.extend([0xD501_0000 | d, v(T + 1) | v(T) << 9 | 16 << 18]);
    }
    b[skip - 1] = 0xBF84_0000 | (b.len() - skip) as u32; // s_cbranch_scc0
    b
}

/// `d = x * x * (3 - 2 * x)`.
fn smooth(b: &mut Vec<u32>, d: u32, x: u32) {
    let t = T + 5;
    b.extend(vop3(FMA, false, t, v(x), MINUS_TWO, LITERAL));
    b.extend([0x4040_0000, vop2(MUL, d, v(x), x), vop2(MUL, d, v(d), t)]);
}

fn factors() -> Vec<u32> {
    let (more, a, s, tint) = (T, T + 1, T + 2, T + 3);
    let mut b = Vec::new();
    b.extend(vop3(0x103, true, more, v(A), v(A), 0));
    smooth(&mut b, s, more);
    b.push(vop2(SUB, s, v(s), A));
    b.extend(vop3(FMA, false, a, v(AMOUNT), v(s), v(A)));
    b.extend(vop3(FMA, true, more, v(A), TWO, MINUS_ONE));
    smooth(&mut b, s, more);
    b.push(vop2(MUL, tint, v(AMOUNT), s));
    for ((d, from), own) in COLOUR.into_iter().zip(TINT) {
        b.extend(vop3(FMA, false, d, v(a), v(from), ONE));
        b.push(vop2(SUB, s, v(own), d));
        b.extend(vop3(FMA, false, d, v(tint), v(s), v(d)));
    }
    b
}

/// Gives paint's hit program the street's tint; whether it is that. `stored`: the program's length before anything of ours was put on.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let is = |at: usize, w: &[u32]| code.get(at..at + 4 * w.len()).is_some_and(|c| c.chunks_exact(4).zip(w).all(|(c, w)| c == w.to_le_bytes()));
    let all = OURS.iter().all(|&(at, w)| is(at, &[w])) && is(NUMBERS.0, &NUMBERS.1) && is(THROUGH.0, &THROUGH.1) && is(FACTORS.0, &FACTORS.1);
    if stored != LEN || !all {
        return false;
    }
    let through = [&THROUGH.1[..], &[vop2(MUL_LEGACY, 47, v(47), KEEP)]].concat();
    for (at, own, block) in [(NUMBERS.0, 4, numbers()), (THROUGH.0, 2, through), (FACTORS.0, 6, factors())] {
        let to = code.len();
        code.extend(block.iter().flat_map(|w| w.to_le_bytes()));
        code.extend(branch(code.len(), at + 4 * own).to_le_bytes());
        code[at..at + 4].copy_from_slice(&branch(at, to).to_le_bytes());
        for at in (at + 4..at + 4 * own).step_by(4) {
            code[at..at + 4].copy_from_slice(&0xBF80_0000u32.to_le_bytes());
        }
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
        let mut put = |at: usize, w: &[u32]| w.iter().enumerate().for_each(|(k, w)| c[at + 4 * k..at + 4 * k + 4].copy_from_slice(&w.to_le_bytes()));
        put(NUMBERS.0, &NUMBERS.1);
        put(OURS[2].0, &[OURS[2].1]);
        put(OURS[3].0, &[OURS[3].1]);
        put(THROUGH.0, &THROUGH.1);
        put(FACTORS.0, &FACTORS.1);
        assert!(!patch(&mut c.clone(), LEN + 4));
        assert!(patch(&mut c, LEN));
        assert!(!patch(&mut c, LEN));
        let word = |at: usize| u32::from_le_bytes(c[at..at + 4].try_into().unwrap());
        let to = |at: usize| (at as i64 + 4 + 4 * i64::from(word(at) as u16 as i16)) as usize;
        let ends = [NUMBERS.0 + 16, THROUGH.0 + 8, FACTORS.0 + 24];
        let starts = [to(NUMBERS.0), to(THROUGH.0), to(FACTORS.0), c.len()];
        assert_eq!(starts[0], LEN);
        for (k, end) in ends.into_iter().enumerate() {
            assert_eq!(to(starts[k + 1] - 4), end);
        }
    }

    /// In the real program (`LARP_HIT_PROGRAMS`): nothing else, ours included, has the registers.
    #[test]
    fn nobody_else_has_the_registers() {
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let mut code = native.patched_code();
            // (without the ways to our words nothing gets there)
            if LEN != native.code.len() || code[NUMBERS.0 + 3] != 0xBF || code[0x1df0..0x1df4] != OURS[2].1.to_le_bytes() {
                continue;
            }
            let words = |(at, w): (usize, &[u32])| w.iter().enumerate().map(|(k, &w)| (at + 4 * k, w)).collect::<Vec<_>>();
            for (at, w) in [words((NUMBERS.0, &NUMBERS.1)), words((THROUGH.0, &THROUGH.1)), words((FACTORS.0, &FACTORS.1))].concat() {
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
