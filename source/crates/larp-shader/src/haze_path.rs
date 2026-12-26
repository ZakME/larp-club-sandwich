//! The haze between a mirror and what it shows, by the street's rules for the light in the air.
//!
//! The street's gather (`CS_Gather_Classified_*`) walks from the eye and has, at each step, the sun's shadow, one phase for the clean air
//! (Rayleigh) and one for the dust (Cornette-Shanks), and the density's distance factor at the step. The hit programs
//! (`CS_RaytracingResolve_*`) take one sample per 200 m with no shadow, one even phase for both (1/4pi, in the picture's row they read) and the
//! factor of the stretch's beginning. This puts the three in, at each program's four samples (two copies of the haze, two stretches each):
//!
//! ```text
//! cosine   v_med3_f32 c, x, -1, 1            kept in v253
//! factor   v_mul_f32 d, s, start clamp       start -> start + half the length
//! altitude v_mul_f32 u, 1/8000, z            z and the scattering's green kept in v255 and v254
//! base     += tint colour scatter (sum of kind (phase - 1/4pi)) / (sum of kinds), then times the way's sun share
//! phase    the fog's own phase times the way's sun share
//! ```
//!
//! And the way is cut anew. The title takes a first stretch of length / round(length / 200) from the mirror on, and what lies beyond 200 m as
//! the second. So from 200 to 300 m both have the air beyond 200 m (a third too much just below 300 m), and from 300 to 400 m some of it
//! is in neither (a sixth too little just above 300 m). The first stretch is now 200 m or the whole way, whichever is less.
//!
//! The sun share comes from one ray of the reflections' sun pass (`shaders/replace/0873f80dd84a3c5c`), from a chance point of the way: bits 10
//! to 16 of the hit's second word with bit 6 on and bits 0 to 2 off (`lamp_bits` never makes that) mean shadow. `dim` carries them in a register.

/// One sample. (place, register..); the distance's place 0 where the start and the length are not both there.
struct S { cos: (u32, u8), dist: (u32, u8, u8), alt: (u32, u8, u8), base: (u32, [u8; 3]), phase: (u32, u8), tint: u8, quads: [u8; 2] }
const ROWS: &[(u32, [S; 4])] = include!("haze_path_rows.rs");

/// Whether the shade, the two phases and the distance factor go in. They belong to the sun pass's ray for the way: without its bits the
/// phases alone make green and blue 9 and 15 % brighter. The new cut of the way needs nothing and is always in.
const SHADED: bool = true;

const NOP: u32 = 0xBF80_0000;
const EVEN: u32 = 0x3DA2_F983; // 1/4pi
const PER_200_M: u32 = 0x3BA3_D70A; // 1/200
const CLOUDS: u32 = 0x3FAA_AAAB; // 4/3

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
fn branch(from: u32, to: u32) -> u32 { 0xBF82_0000 | ((i64::from(to) - i64::from(from) - 4) / 4) as u16 as u32 }

const fn v(n: u32) -> u32 { 256 + n }
const LIT: u32 = 255;
const ONE: u32 = 242;
const TWO: u32 = 244;
const MINUS_TWO: u32 = 245;
fn op1(op: u32, d: u32, a: u32) -> u32 { 0x7E00_0000 | d << 17 | op << 9 | a }
fn op2(op: u32, d: u32, a: u32, b: u32) -> u32 { op << 25 | d << 17 | b << 9 | a }
fn fma(d: u32, a: u32, b: u32, c: u32) -> [u32; 2] { [0xD54B_0000 | d, a | b << 9 | c << 18] }
const MOV: u32 = 1; const CVT_U: u32 = 6; const EXP: u32 = 0x25; const LOG: u32 = 0x27; const RCP: u32 = 0x2A;
const ADD: u32 = 3; const SUB: u32 = 4; const MUL: u32 = 8; const MIN: u32 = 0xF; const MIN_U: u32 = 0x13; const AND: u32 = 0x1B; const XOR: u32 = 0x1D; const FMAC: u32 = 0x2B;
const LEGACY: u32 = 7; const MAX: u32 = 0x10; const RNDNE: u32 = 0x23;

/// What the even phase leaves out, onto the base light's three registers.
fn phase(o: &mut Vec<u32>, s: &S) {
    let (a, b) = (u32::from(s.quads[0]), u32::from(s.quads[1]));
    let load = |at: u32| [0xF408_0000 | a << 6 | 2, 0xFA00_0000 | at];
    let four = |at: u32| [0xF428_0000 | b << 6 | a >> 1, 0xFA00_0000 | at];
    let f = f32::to_bits;
    o.extend(load(0x1640));
    o.extend(four(0x30));
    o.extend([op2(MUL, 240, LIT, 255), f(-0.001_442_695_04), op2(MIN, 240, 128, 240)]); // -altitude in km, for 2^x
    for (first, d) in [(242, 241), (246, 245)] {
        if first == 246 { o.extend(four(0x40)); }
        o.extend([op1(RCP, d, b), op2(MUL, d, v(240), d), op1(EXP, d, v(d))]);
        for c in 0..3 { o.push(op2(MUL, first + c, b + 1 + c, d)); }
    }
    o.extend([0xF420_0000 | b << 6 | a >> 1, 0xFA00_006C]); // the dust's g
    o.extend(fma(249, v(253), v(253), ONE));
    o.extend([op1(MOV, 245, b), op2(MUL, 251, v(245), 245), op2(ADD, 252, TWO, 251), op1(RCP, 252, v(252)), op2(SUB, 250, ONE, 251)]);
    o.extend([op2(MUL, 252, v(250), 252), op2(MUL, 252, v(249), 252), op2(MUL, 252, LIT, 252), f(0.119_366_2)]);
    o.extend([op2(ADD, 251, ONE, 251), op2(MUL, 245, v(253), 245)]);
    o.extend(fma(251, MINUS_TWO, v(245), v(251)));
    o.extend([op1(LOG, 251, v(251)), op2(MUL, 251, LIT, 251), f(-1.5), op1(EXP, 251, v(251)), op2(MUL, 251, v(252), 251)]);
    o.extend([op2(ADD, 251, LIT, 251), EVEN | 1 << 31, op2(MUL, 249, LIT, 249), f(0.059_683_1), op2(ADD, 249, LIT, 249), EVEN | 1 << 31]);
    o.extend([op2(ADD, 252, v(243), 247), op1(RCP, 252, v(252)), op2(MUL, 252, v(254), 252)]);
    o.extend(load(0x16E0));
    o.extend(four(0xA20));
    for c in 0..3 {
        let t = u32::from(s.tint) + c;
        o.extend([op2(MUL, 250, v(242 + c), 249), op2(FMAC, 250, v(246 + c), 251), op2(MUL, 250, v(252), 250), op2(MUL, 250, v(t), 250)]);
        o.push(op2(FMAC, u32::from(s.base.1[c as usize]), b + c, 250));
    }
}

/// 0 where the way's chance point is in shadow, else 1, into v250.
fn share(o: &mut Vec<u32>, n: u32) {
    o.extend([op2(AND, 250, LIT, n), 0x47, op2(XOR, 250, LIT, 250), 0x40, op2(MIN_U, 250, 129, 250), op1(CVT_U, 250, v(250))]);
}

fn fits(code: &[u8], s: &S) -> bool {
    let product = |(at, reg): (u32, u8), k: u32| word(code, at) & 0xFFFE_01FF == op2(MUL, 0, LIT, 0) & 0xFFFE_01FF & !0x1FE_0000 | u32::from(reg) << 17 && word(code, at + 4) == k;
    let legacy = |(at, reg): (u32, u8), k: u32| word(code, at) & 0xFFFE_01FF == 7 << 25 | u32::from(reg) << 17 | LIT && word(code, at + 4) == k;
    let any = |p, k| product(p, k) || legacy(p, k);
    word(code, s.cos.0) == 0xD557_0000 | u32::from(s.cos.1)
        && word(code, s.alt.0) & 0x1FF == LIT && word(code, s.alt.0) >> 9 & 0xFF == u32::from(s.alt.1) && word(code, s.alt.0 + 4) == 0x3903_126F
        && any(s.phase, EVEN)
        && (s.base.0 == s.phase.0 || word(code, s.base.0) >> 26 == 0x35 && word(code, s.base.0 + 8) == CLOUDS)
        && (s.dist.0 == 0 || word(code, s.dist.0) >> 26 == 0x35 && word(code, s.dist.0 + 4) >> 9 & 0x1FF == v(u32::from(s.dist.2)))
}

/// The two places (one in each copy of the haze) where the first stretch's length is made, `v_mul x, 0.005, length`; `v_rndne x, x`;
/// `v_max x, 1.0, x`; `v_rcp y, x`; `v_mul x, length, y`, with the register of x. (y is x, or written anew right after.)
fn cuts(code: &[u8], len: usize) -> Vec<(u32, u32)> {
    (0..len.saturating_sub(28) as u32 / 4).map(|i| 4 * i).filter_map(|at| {
        let w = word(code, at);
        let (x, n, y) = (w >> 17 & 0xFF, w >> 9 & 0xFF, word(code, at + 16) >> 17 & 0xFF);
        (word(code, at + 4) == PER_200_M
            && w == op2(LEGACY, x, LIT, n)
            && word(code, at + 8) == op1(RNDNE, x, v(x))
            && word(code, at + 12) == op2(MAX, x, ONE, x)
            && word(code, at + 16) == op1(RCP, y, v(x))
            && word(code, at + 20) == op2(LEGACY, x, v(n), y)
            && (y == x || word(code, at + 24) >> 25 == MAX && word(code, at + 24) >> 17 & 0xFF == y)).then_some((at, x))
    }).collect()
}

/// Whether `code` is one of the programs with the haze, as the title's rules leave it before the patches.
pub(crate) fn knows(code: &[u8]) -> bool {
    ROWS.iter().any(|r| r.0 as usize == code.len() && r.1.iter().all(|s| fits(code, s)))
}

/// `len`: how long the title's own code is. To be called after `dim::patch`, whose register has the bits.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let Some((_, sites)) = ROWS.iter().find(|r| r.0 as usize == len && r.1.iter().all(|s| fits(code, s))) else { return false };
    let cut = cuts(code, len);
    if cut.len() != 2 {
        return false;
    }
    for (at, x) in cut {
        put(code, at, &[op1(MOV, x, LIT), f32::to_bits(200.0), NOP, NOP, NOP, NOP]);
    }
    if !SHADED {
        return true;
    }
    let n = Some(word(code, 0x18)).filter(|w| w & 0xFE01_FFFF == 0x7E00_0280).map(|w| w >> 17 & 0xFF);
    // `words` in place of the `size` words at `at`
    let hook = |code: &mut Vec<u8>, at: u32, size: u32, mut words: Vec<u32>| {
        let to = code.len() as u32;
        words.push(branch(to + 4 * words.len() as u32, at + 4 * size));
        code.resize(code.len() + 4 * words.len(), 0);
        put(code, to, &words);
        put(code, at, &[branch(at, to)]);
        for i in 1..size { put(code, at + 4 * i, &[NOP]); }
    };
    let mut done = 0;
    for s in sites {
        if s.cos.0 != done {
            done = s.cos.0;
            let own = [word(code, s.cos.0), word(code, s.cos.0 + 4)];
            hook(code, s.cos.0, 2, vec![own[0], own[1], op1(MOV, 253, v(u32::from(s.cos.1)))]);
        }
        if s.dist.0 != 0 {
            let own = [word(code, s.dist.0), word(code, s.dist.0 + 4)];
            let at = fma(252, 240, v(u32::from(s.dist.1)), v(u32::from(s.dist.2)));
            hook(code, s.dist.0, 2, vec![at[0], at[1], own[0], own[1] & !(0x1FF << 9) | v(252) << 9]);
        }
        let own = [word(code, s.alt.0), word(code, s.alt.0 + 4)];
        hook(code, s.alt.0, 2, vec![op1(MOV, 255, v(u32::from(s.alt.1))), op1(MOV, 254, v(u32::from(s.alt.2))), own[0], own[1]]);
        let one = s.base.0 == s.phase.0;
        let size = if one { 2 } else { 3 };
        let mut o: Vec<u32> = (0..size).map(|i| word(code, s.base.0 + 4 * i)).collect();
        phase(&mut o, s);
        if let Some(n) = n {
            share(&mut o, n);
            for r in s.base.1.map(u32::from) { o.push(op2(MUL, r, v(250), r)); }
            if one { o.push(op2(MUL, u32::from(s.phase.1), v(250), u32::from(s.phase.1))); }
        }
        hook(code, s.base.0, size, o);
        if let (false, Some(n)) = (one, n) {
            let mut o = vec![word(code, s.phase.0), word(code, s.phase.0 + 4)];
            share(&mut o, n);
            o.push(op2(MUL, u32::from(s.phase.1), v(250), u32::from(s.phase.1)));
            hook(code, s.phase.0, 2, o);
        }
    }
    crate::haze_depth::patch(code, len, sites.each_ref().map(|s| s.phase.0));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_stretch_ends_where_the_second_begins() {
        let (x, n) = (41, 40);
        let own = [op2(LEGACY, x, LIT, n), PER_200_M, op1(RNDNE, x, v(x)), op2(MAX, x, ONE, x), op1(RCP, x, v(x)), op2(LEGACY, x, v(n), x)];
        assert_eq!(own, [0x0E52_50FF, 0x3BA3_D70A, 0x7E52_4729, 0x2052_52F2, 0x7E52_5529, 0x0E52_5328]); // billboard_nobump, 0xf77c
        let mut code = vec![0u8; 256];
        put(&mut code, 64, &own);
        assert_eq!(cuts(&code, 256), [(64, x)]);
        put(&mut code, 64, &[own[0], own[1], own[2], own[3], op1(RCP, 35, v(x)), op2(LEGACY, x, v(n), 35), op2(MAX, 35, LIT, n)]); // standard_pv
        assert_eq!(cuts(&code, 256), [(64, x)]);
        put(&mut code, 88, &[0]);
        assert!(cuts(&code, 256).is_empty());
    }

    #[test]
    fn other_code_is_left_alone() {
        let mut code = vec![0u8; ROWS[0].0 as usize];
        let before = code.clone();
        assert!(!patch(&mut code, before.len()) && code == before);
        assert!(ROWS.is_sorted_by_key(|r| r.0));
    }
}
