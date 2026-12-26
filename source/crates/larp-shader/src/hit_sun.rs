//! The street's rule for rough surfaces, for what a reflection shows.
//!
//! In the street sun and lamps go through a rule that knows the roughness: Burley's, with the title's own numbers for the loss at the
//! rough end. The title has it for reflections too, where it shades what the screen shows (`sr_tracing_CS_ResolveGBuffer_Opaque`: the
//! sun, its lamps, the grid's lamp). Its hit programs (`CS_RaytracingResolve_*`), which shade the rest, take plain N.L: walls in the
//! sun come out 12 to 18 % too bright. Here they get the street's:
//!
//! ```text
//! FL = (1 - N.L)^5, FV = (1 - N.V)^5, RR = 2 (L.H)^2 a = (1 + V.L) a, k = a/2 - 1 (-0.5 where light goes through)
//! P  = (1 + k FL) (1 + k FV)                                                          times the light that goes through
//! fd = (P + RR (FL + FV + FL FV (RR - 1))) (1 - 0.33774835 a)                         times the light that comes back
//! ```
//!
//! For the sun the factors go to the program's own 1/pi and its light through, for a lamp and for the lamp of the far grid to what
//! the table of the area lights gives. L is the way to the point of the lamp that the diffuse light is taken from: the cone's tip
//! moved back for a spot, the nearest point for a tube, the middle for the others.
//!
//! And the cloud. Where it lets `c` of the sun through, the street has `shade c (sun (1 - w (1 - c)) + w (1 - c) sky s / c)`, with w
//! and s the frame's (1 and 1) and the sky's light from the sun's side out of the title's sky picture (seven layers around the eye,
//! 20 km wide). The hit programs have only `shade c sun`, so what a reflection shows did not go dark and blue enough under a cloud.
//! They have the picture in their table for the light of far points.
//!
//! And the sun's size in the sky. For the sun, diffuse light and highlight both, the street makes the roughness r (a = r^2) wider,
//! under a cloud more than in the clear: `w = s49 + (s48 - s49) c`, `r' = r + w (1 - r)`, `a' = max(0.001, r'^2)` (the frame's
//! s48 and s49: 0.03 and 0.3). A clear coat gets the same with its own r, the one that `coat.rs` puts in too. Lamps, probes and the
//! rest keep the a of the surface.
//!
//! The words are put on at the program's end and reached with branches. The rows go by length and words and not by the key, as in
//! `dim.rs`, so they hold for our own copies too (`rtultra/paint.rs`). The registers of ours (`OWN` and up, `s105`) are in none of the
//! programs.

/// The registers of the lamps' part. A triple is in the order of N's.
struct Regs {
    /// Roughness (squared), N.V, the light through (kind `Through` only).
    a: u8, nv: u8, through: u8,
    n: [u8; 3], v: [u8; 3],
    /// Whether `v` is the way from the eye.
    from_eye: bool,
    /// The way to the lamp's middle and its N.L.
    l: [u8; 3], nl: u8,
    /// The way to the diffuse point and its square.
    spot: ([u8; 3], u8), tube: ([u8; 3], u8),
    /// What the lamp gives: back, through.
    gives: [u8; 2],
    /// The grid's lamp: N.L, the way to it, what it gives.
    grid_nl: u8, grid_l: [u8; 3], grid_gives: [u8; 2],
}

/// Colours are in the order red, green, blue.
struct Cloud {
    /// The `s_waitcnt` after the product that makes the cloud's shade.
    shade: u32,
    /// The first products of the shaded light with the sun's strength, and the colour that the first of them has, or 3 if all of
    /// the light is whole there.
    strength: ([u32; 2], u8),
    /// The first product with the tint: the sun's light is whole there.
    tint: u32,
    /// The registers: the shaded light, the sun's light, the place's x and y.
    light: [u8; 3], sun: [u8; 3], at: [u8; 2],
    /// Scalar registers without use at the tint: eight for the picture, four times four.
    free: [u8; 5],
}

enum Sun {
    No,
    /// A program with light through: `v_mov_b32 x, 0` at the place; N.L, N.V, L.H, a, light through, 1/pi; whether vcc has the points
    /// with light through (or the others).
    Through(u32, [u8; 6], bool),
    /// One without: `v_mov_b32 d, 1/pi` at the place; the three products with 1/pi - F/pi and the copy of d for each.
    Plain(u32, [u8; 6], [(u32, u8); 3]),
    /// `grass_sun.rs` has the rule. The first product of the highlight with a (as `by_hash/code.rs` puts it there); a and N.V.
    Other(u32, [u8; 2]),
}

/// What the sun's highlight reads next to a and N.V, all made before the sun: a^2, 1 - a^2, the root for N.V, the coat's a (0:
/// what it needs of that it makes itself).
struct Wide {
    /// Where all points are on again behind the highlight, or the word behind that.
    end: u32,
    square: u8, rest: u8, root: u8, coat: u8,
    /// Whether `coat.rs` puts a second highlight in: it takes the word where all are on again for itself, and has its coat's a, a^2,
    /// 1 - a^2 and root in `COAT` for sun and lamps both.
    two: bool,
}

/// (Sorted by length; of one length those with the least to ask for are last.)
struct Row {
    len: u32,
    cloud: Option<Cloud>,
    sun: Sun,
    /// (Only with a cloud: the width needs its shade.)
    wide: Option<Wide>,
    /// Index into `REGS`; the last products of N.L, of the spot's square, of the tube's; where the amounts are whole.
    lamps: Option<(u8, [u32; 4])>,
    /// Where all points are on again behind the lamps, the root of N.L, `v_mov_b32 d, 1/pi`.
    grid: Option<[u32; 3]>,
}

include!("hit_sun_rows.rs");

/// What `dim.rs` puts on.
const DIM: u32 = crate::dim::ROOM as u32;
/// First register of ours: N.L, V.L, six for the sums, a and N.V kept for the grid.
const OWN: u32 = 240;
const NL: u32 = OWN;
const VL: u32 = OWN + 1;
const T: [u32; 6] = [OWN + 2, OWN + 3, OWN + 4, OWN + 5, OWN + 6, OWN + 7];
const KEPT_A: u32 = OWN + 8;
const KEPT_NV: u32 = OWN + 9;
/// For the cloud: the shade, the shaded light. Behind the tint `CLOUD` has the width for the sun, and the five from `LIGHT` on keep
/// the surface's own values while the sun has the wide ones.
const CLOUD: u32 = OWN + 10;
const LIGHT: u32 = OWN + 11;
/// `coat.rs`: its coat's roughness and the four made of it; where those wait (not used before the lamps).
const COAT_ROUGH: u32 = 148;
const COAT: u32 = 153;
const COAT_KEPT: [u32; 4] = [OWN + 15, NL, VL, KEPT_A];
const MASK: u32 = 105;

const NOP: u32 = 0xBF80_0000;
const WAIT: u32 = 0xBF8C_C07F;
const ONE_OVER_PI: u32 = 0x3EA2_F983;
const ONE_OVER_255: u32 = 0x3B80_8081;
/// -0.33774835, what the rough end loses.
const LOSS: u32 = 0xBEAC_ED5A;
const LITERAL: u32 = 255;
const ZERO: u32 = 128;
const HALF: u32 = 240;
const MINUS_HALF: u32 = 241;
const ONE: u32 = 242;
const MINUS_ONE: u32 = 243;
const VCC: u32 = 106;
/// The hit programs' table, and in it (bytes): the scene, the sky's scale, the sky's picture.
const TABLE: u32 = 4;
const SCENE: u32 = 0x620;
/// In the scene: the width in the clear, the one under a cloud, the sky's scale for the cloud, the cloud's.
const WIDTH: u32 = 0x108;
const SKY_SCALE: u32 = 0x540;
const SKY: u32 = 0xD80;

const CNDMASK: u32 = 0x01;
const ADD: u32 = 0x03;
const SUB: u32 = 0x04;
const MUL_LEGACY: u32 = 0x07;
const MUL: u32 = 0x08;
const SUBREV: u32 = 0x05;
const MAX: u32 = 0x10;
const FMAC: u32 = 0x2B;
const FMAMK: u32 = 0x2C;
const FMA: u32 = 0x14B;

const fn v(reg: u32) -> u32 {
    256 + reg
}

/// `op d, a, v[b]`.
const fn vop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    op << 25 | d << 17 | b << 9 | a
}

/// `op d, a, b, c`; a VOP2's number is 0x100 on.
const fn vop3(op: u32, d: u32, a: u32, b: u32, c: u32) -> [u32; 2] {
    [0xD400_0000 | op << 16 | d, a | b << 9 | c << 18]
}

const fn mov(d: u32, a: u32) -> u32 {
    0x7E00_0200 | d << 17 | a
}

/// `v_sqrt_f32 d, v[a]`.
const fn sqrt(d: u32, a: u32) -> u32 {
    0x7E00_6600 | d << 17 | v(a)
}

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// `s_mov_b32 exec_lo, s` or `s_or_b32 exec_lo, exec_lo, s`.
fn is_on_again(word: u32) -> bool {
    word & 0xFFFF_FF80 == 0xBEFE_0300 || word & 0xFFFF_80FF == 0x887E_007E
}

fn put(code: &mut [u8], at: u32, words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        let at = at as usize + 4 * i;
        code[at..at + 4].copy_from_slice(&w.to_le_bytes());
    }
}

/// `s_branch` at `from` to `to`.
fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | ((i64::from(to) - i64::from(from) - 4) / 4) as u16 as u32
}

/// Puts `block` on at the end; the `words` words at `at` go there, and it comes back behind them.
fn detour(code: &mut Vec<u8>, at: u32, words: u32, block: &[u32]) {
    let to = code.len() as u32;
    code.resize(code.len() + 4 * (block.len() + 1), 0);
    put(code, to, block);
    let end = to + 4 * block.len() as u32;
    put(code, end, &[branch(end, at + 4 * words)]);
    put(code, at, &[branch(at, to), NOP][..words as usize]);
}

/// `s_load_dword` and `s_buffer_load_dword` of 1, 4, 8 words: `op` 0, 2, 3 and 8, 10.
const fn load(op: u32, d: u32, base: u32, offset: u32) -> [u32; 2] {
    [0xF400_0000 | op << 18 | d << 6 | base / 2, 0xFA00_0000 | offset]
}

/// The sky's light on the sun's side as the street takes it, onto the sun's light; as a block for the tint.
fn sky_block(c: &Cloud) -> Vec<u32> {
    let [picture, few, buffer, map, to_sun] = c.free.map(u32::from);
    let [x, y, layer, texel, sum] = [OWN, OWN + 1, OWN + 2, OWN + 3, OWN + 7];
    let [f, g] = [OWN + 14, OWN + 15];
    let mut b = Vec::with_capacity(170);
    // Only the points under a cloud.
    b.extend(vop3(0x004, MASK, ONE, v(CLOUD), 0)); // v_cmp_gt_f32
    b.push(0xBE80_3C00 | MASK << 16 | MASK); // s_and_saveexec_b32
    b.push(0);
    let skip = b.len();
    b.extend(load(2, buffer, TABLE, SCENE));
    b.push(WAIT);
    b.extend([load(10, map, buffer, 0x7CC), load(10, to_sun, buffer, 0xEC), load(10, few, buffer, WIDTH)].concat());
    b.push(WAIT);
    b.extend([load(2, buffer, TABLE, SKY_SCALE), load(3, picture, TABLE, SKY)].concat());
    b.push(WAIT);
    b.extend(load(8, map + 3, buffer, 8));
    b.push(WAIT);
    // z = w (1 - c); sun (1 - z); light z s / max(0.001, c)
    let [z, part] = [texel, texel + 1];
    b.extend([vop2(SUB, z, ONE, CLOUD), vop2(MUL, z, few + 3, z)]);
    b.extend([vop2(MAX, part, LITERAL, CLOUD), 0x3A83_126F, 0x7E00_5400 | part << 17 | v(part)]); // v_rcp_f32
    b.extend([vop2(MUL, part, few + 2, part), vop2(MUL, part, v(z), part), vop2(SUB, z, ONE, z)]);
    for i in 0..3 {
        b.extend([vop2(MUL, c.sun[i].into(), v(z), c.sun[i].into()), vop2(MUL, LIGHT + i as u32, v(part), LIGHT + i as u32)]);
    }
    for (i, w) in [0x92, 0x00C0_0000, 0x1450_0000, 0].into_iter().enumerate() {
        b.extend([0xBE80_03FF | (few + i as u32) << 16, w]); // s_mov_b32
    }
    for (i, d) in [x, y].into_iter().enumerate() {
        b.extend(vop3(FMA, d, map + 2, v(c.at[i].into()), map + i as u32));
    }
    // Per layer: what its colours are times, all three; and which colour its fourth channel goes to, times what.
    const FIRST: u32 = 0x3F82_FC67;
    const SECOND: u32 = 0x3F5B_AB79;
    let product = |d: u32, a: u32, with: u32, b_: u32| [mov(d, to_sun + a), vop2(MUL, d, LITERAL, d), with, vop2(MUL, d, to_sun + b_, d)];
    let line = |d: u32, a: u32| [mov(d, to_sun + a), vop2(MUL, d, LITERAL, d), FIRST];
    for i in 0..7 {
        let sample = [0xF09C_0F28 | 1 << 1, (texel << 8) | (few / 4) << 21 | (picture / 4) << 16 | x, layer << 8 | y];
        b.push(mov(layer, if i == 0 { ZERO } else { ZERO + i }));
        b.push(0x7E00_0A00 | layer << 17 | v(layer)); // v_cvt_f32_i32
        b.extend(sample);
        b.push(0xBF8C_0000); // s_waitcnt
        match i {
            0 => b.extend([mov(f, LITERAL), 0x3F62_DFCF]),
            1 => b.extend(line(f, 1)),
            2 => b.extend(line(f, 2)),
            3 => b.extend(product(f, 0, SECOND, 2)),
            4 => b.extend(product(f, 1, SECOND, 2)),
            5 => b.extend(product(f, 1, SECOND, 0)),
            _ => {
                b.extend(product(f, 2, 0x3F3E_3D6F, 2));
                b.extend([vop2(ADD, f, LITERAL, f), 0xBE7D_A73E]);
            }
        }
        for j in 0..3 {
            b.push(vop2(if i == 0 { MUL } else { FMAC }, sum + j, v(f), texel + j));
        }
        match i {
            0 => b.extend(line(g, 0)),
            3 => {
                b.extend([mov(f, to_sun), vop2(MUL, f, to_sun, f), mov(g, to_sun + 1), vop2(MUL, g, to_sun + 1, g)]);
                b.extend([vop2(SUB, g, v(f), g), vop2(MUL, g, LITERAL, g), 0x3EDB_AB79]);
            }
            _ => {}
        }
        if i < 6 {
            b.push(vop2(FMAC, sum + i % 3, v(g), texel + 3));
        }
    }
    for i in 0..3 {
        b.extend([vop2(MUL, sum + i, map + 3, sum + i), vop2(MAX, sum + i, ZERO, sum + i)]);
        b.push(vop2(FMAC, c.sun[i as usize].into(), v(LIGHT + i), sum + i));
    }
    b[skip - 1] = 0xBF88_0000 | (b.len() - skip) as u32; // s_cbranch_execz
    b.push(0xBEFE_0300 | MASK); // s_mov_b32 exec_lo
    b
}

/// The width for the sun out of the cloud's shade, for all points; behind the sky's light.
fn width_block(c: &Cloud) -> Vec<u32> {
    let [_, few, buffer, ..] = c.free.map(u32::from);
    let mut b = load(2, buffer, TABLE, SCENE).to_vec();
    b.push(WAIT);
    b.extend(load(9, few, buffer, WIDTH));
    b.extend([WAIT, mov(LIGHT, few), vop2(SUBREV, LIGHT, few + 1, LIGHT)]);
    b.extend([vop2(MUL, CLOUD, v(LIGHT), CLOUD), vop2(ADD, CLOUD, few + 1, CLOUD)]);
    b
}

impl Wide {
    /// a and what is made of it, without the coat (0).
    fn regs(&self, a: u8) -> impl Iterator<Item = (u32, u32)> {
        (LIGHT..).zip([a, self.square, self.rest, self.root, self.coat].map(u32::from)).filter(|&(_, r)| r != 0)
    }

    /// Keeps the surface's values and makes the wide ones.
    fn on(&self, a: u8, nv: u8) -> Vec<u32> {
        let [t, u, ..] = T;
        let mut b: Vec<u32> = self.regs(a).map(|(keep, r)| mov(keep, v(r))).collect();
        // (t is the roughness)
        let wide = |b: &mut Vec<u32>, a: u32| {
            b.extend([vop2(SUB, u, ONE, t), vop2(FMAC, t, v(CLOUD), u), vop2(MUL, a, v(t), t), vop2(MAX, a, LITERAL, a), 0x3A83_126F]);
        };
        let rest = |b: &mut Vec<u32>, [a, square, rest, root]: [u32; 4]| {
            b.extend([vop2(MUL, square, v(a), a), vop2(SUB, rest, ONE, square), vop2(MUL, t, v(nv.into()), nv.into())]);
            b.extend(vop3(FMA, t, v(t), v(rest), v(square)));
            b.push(sqrt(root, t));
        };
        for a in [a, self.coat].map(u32::from).into_iter().filter(|&a| a != 0) {
            b.push(sqrt(t, a));
            wide(&mut b, a);
        }
        rest(&mut b, [a, self.square, self.rest, self.root].map(u32::from));
        if self.two {
            b.extend((COAT..).zip(COAT_KEPT).map(|(r, keep)| mov(keep, v(r))));
            b.push(mov(t, v(COAT_ROUGH)));
            wide(&mut b, COAT);
            rest(&mut b, [COAT, COAT + 1, COAT + 2, COAT + 3]);
        }
        b
    }

    fn off(&self, a: u8) -> Vec<u32> {
        let mut b: Vec<u32> = self.regs(a).map(|(keep, r)| mov(r, v(keep))).collect();
        if self.two {
            b.extend((COAT..).zip(COAT_KEPT).map(|(r, keep)| mov(r, v(keep))));
        }
        b
    }
}

/// Of a program of this length: where its sun is over, and whether that leaves room for the two highlights of `coat.rs`.
#[cfg(test)]
pub(crate) fn sun_ends(len: u32) -> Vec<(u32, bool)> {
    ROWS.iter().filter(|r| r.len == len).filter_map(|r| r.wide.as_ref()).map(|w| (w.end, w.two)).collect()
}

/// Where the points with light through are.
enum Split {
    None,
    Vcc(bool),
    Reg(u32),
}

/// (1 - x)^5 for N.L and N.V into `T[2]` and `T[3]`, k into `T[4]`, P into `T[0]`.
fn grazing(b: &mut Vec<u32>, one_minus_nl: &[u32], nv: u32, a: u32, split: Split) {
    let [p, q, fl, fv, k, _] = T;
    b.extend(one_minus_nl);
    b.push(vop2(SUB, q, ONE, nv));
    b.extend([vop2(MUL, fl, v(p), p), vop2(MUL, fv, v(q), q), vop2(MUL, fl, v(fl), fl), vop2(MUL, fv, v(fv), fv)]);
    b.extend([vop2(MUL, fl, v(fl), p), vop2(MUL, fv, v(fv), q)]);
    b.extend(vop3(FMA, k, v(a), HALF, MINUS_ONE));
    match split {
        Split::None => {}
        Split::Vcc(true) => b.extend(vop3(0x100 + CNDMASK, k, v(k), MINUS_HALF, VCC)),
        Split::Vcc(false) => b.push(vop2(CNDMASK, k, MINUS_HALF, k)),
        Split::Reg(s) => {
            b.extend(vop3(0x001, MASK, ZERO, v(s), 0)); // v_cmp_lt_f32
            b.extend(vop3(0x100 + CNDMASK, k, v(k), MINUS_HALF, MASK));
        }
    }
    b.extend(vop3(FMA, p, v(k), v(fl), ONE));
    b.extend(vop3(FMA, q, v(k), v(fv), ONE));
    b.push(vop2(MUL, p, v(p), q));
}

/// With RR in `T[1]`: fd without the loss into `T[0]`.
fn back(b: &mut Vec<u32>) {
    let [p, rr, fl, fv, k, m] = T;
    b.extend([vop2(ADD, k, MINUS_ONE, rr), vop2(MUL, m, v(fl), fv), vop2(ADD, fl, v(fl), fv), vop2(FMAC, fl, v(m), k)]);
    b.push(vop2(FMAC, p, v(rr), fl));
}

/// The copy for a lantern's glass (`rtultra/paint.rs`), by a word that only it has. On the street light through that goes to all
/// sides, without the factor.
fn is_pane(code: &[u8], len: u32) -> bool {
    // (Its plain form has no row here.)
    len == 89280 && word(code, 0x1df0) == 0x8108_9C22
}

fn sun_block(r: [u8; 6], split: Split, pane: bool) -> Vec<u32> {
    let [nl, nv, lh, a, tr, d] = r.map(u32::from);
    let [p, rr, ..] = T;
    let through = !matches!(split, Split::None);
    let mut b = Vec::with_capacity(36);
    grazing(&mut b, &[vop2(SUB, p, ONE, nl)], nv, a, split);
    if through && !pane {
        b.push(vop2(MUL, tr, v(tr), p));
    }
    b.extend([vop2(MUL, rr, v(lh), lh), vop2(ADD, rr, v(rr), rr), vop2(MUL, rr, v(rr), a)]);
    back(&mut b);
    if through {
        b.push(vop2(MUL, d, v(d), p));
    } else {
        b.extend([vop2(MUL, d, LITERAL, p), ONE_OVER_PI]);
    }
    b.extend([vop2(MUL, rr, v(d), a), vop2(FMAMK, d, v(rr), d), LOSS]);
    b
}

/// N.L and V.L of a lamp from the way to it, over the root of `square` if it is not of length 1. To be put behind the program's own.
fn dots(r: &Regs, l: [u8; 3], square: Option<u8>, b: &mut Vec<u32>) {
    let l = l.map(u32::from);
    for (d, with) in [(NL, r.n), (VL, r.v)] {
        for (i, w) in with.into_iter().enumerate() {
            b.push(vop2(if i == 0 { MUL_LEGACY } else { FMAC }, d, v(w.into()), l[i]));
        }
    }
    if let Some(square) = square {
        b.push(0x7E00_5C00 | T[0] << 17 | v(square.into())); // v_rsq_f32
        b.extend([NL, VL].map(|d| vop2(MUL_LEGACY, d, v(T[0]), d)));
    }
}

/// The rule for a lamp, with N.L in `NL` and V.L in `VL`, onto what the lamp gives.
fn lamp_block(r: &Regs, a: u32, nv: u32, gives: [u8; 2], through: bool, pane: bool) -> Vec<u32> {
    let [p, rr, ..] = T;
    let gives = gives.map(u32::from);
    let mut b = Vec::with_capacity(44);
    let [first, second] = vop3(0x100 + SUB, p, ONE, v(NL), 0); // (clamped)
    grazing(&mut b, &[first | 1 << 15, second], nv, a, if through { Split::Reg(r.through.into()) } else { Split::None });
    if through && !pane {
        b.push(vop2(MUL, gives[1], v(gives[1]), p));
    }
    b.extend([vop2(if r.from_eye { SUB } else { ADD }, rr, ONE, VL), vop2(MUL, rr, v(rr), a)]);
    back(&mut b);
    b.extend([vop2(MUL, rr, v(p), a), vop2(FMAMK, p, v(rr), p), LOSS, vop2(MUL, gives[0], v(gives[0]), p)]);
    b
}

/// `v_fmac_f32 d, v[a], v[b]`, either way round.
fn is_fmac(code: &[u8], at: u32, d: u8, a: u8, b: u8) -> bool {
    let [d, a, b] = [d, a, b].map(u32::from);
    [vop2(FMAC, d, v(a), b), vop2(FMAC, d, v(b), a)].contains(&word(code, at))
}

fn is_one_over_pi(code: &[u8], at: u32) -> bool {
    word(code, at) & 0xFE01_FFFF == mov(0, LITERAL) && word(code, at + 4) == ONE_OVER_PI
}

impl Row {
    fn fits(&self, code: &[u8]) -> bool {
        let len = code.len() as u32;
        let through = matches!(self.sun, Sun::Through(..));
        (len == self.len || len == self.len + DIM)
            && self.cloud.as_ref().is_none_or(|c| {
                let product = |at: u32| word(code, at) >> 25 == MUL_LEGACY && word(code, at) & 0x1FF != LITERAL;
                word(code, c.shade) == WAIT && word(code, c.shade - 4) >> 25 == FMAC && product(c.strength.0[0]) && product(c.strength.0[1]) && product(c.tint)
            })
            && match self.sun {
                Sun::No => true,
                Sun::Other(at, [a, _]) => word(code, at) >> 25 == MUL_LEGACY && word(code, at) & 0x1FF == v(a.into()),
                Sun::Through(at, ..) => word(code, at) & 0xFE01_FFFF == mov(0, ZERO),
                Sun::Plain(at, r, cuts) => {
                    is_one_over_pi(code, at) && word(code, at) >> 17 & 0xFF == r[5].into()
                        && cuts.iter().all(|c| word(code, c.0) & 0xFE00_01FF == vop2(MUL_LEGACY, 0, LITERAL, 0) && word(code, c.0 + 4) == ONE_OVER_PI)
                }
            }
            && self.wide.as_ref().is_none_or(|w| is_on_again(word(code, if w.two { w.end - 4 } else { w.end })))
            && self.lamps.as_ref().is_none_or(|&(regs, [middle, spot, tube, whole])| {
                let r = &REGS[regs as usize];
                is_fmac(code, middle, r.nl, r.n[2], r.l[2])
                    && [(spot, &r.spot), (tube, &r.tube)].iter().all(|&(at, (l, w))| {
                        l.iter().any(|&x| is_fmac(code, at, *w, x, x))
                    })
                    && if through {
                        word(code, whole) & 0xFE01_FFFF == vop2(MUL_LEGACY, 0, LITERAL, r.gives[1].into()) && word(code, whole + 4) == ONE_OVER_255
                    } else {
                        is_one_over_pi(code, whole)
                    }
                    && self.grid.is_none_or(|[on, root, whole]| {
                        // (v_sqrt_f32 x, abs(n.l))
                        is_on_again(word(code, on))
                            && word(code, root) & 0xFFFF_FF00 == 0xD5B3_0100 && word(code, root + 4) == v(r.grid_nl.into())
                            && is_one_over_pi(code, whole)
                    })
            })
    }

    fn apply(&self, code: &mut Vec<u8>) {
        let pane = is_pane(code, self.len);
        if let Some(c) = &self.cloud {
            let shade = word(code, c.shade - 4) >> 17 & 0xFF;
            detour(code, c.shade, 1, &[WAIT, mov(CLOUD, v(shade))]);
            let keep = |i: u8| mov(LIGHT + u32::from(i), v(c.light[usize::from(i)].into()));
            let ([one, two], first) = c.strength;
            let (now, then): (Vec<u8>, Vec<u8>) = (0..3).partition(|&i| first == 3 || i == first);
            for (at, colours) in [(one, now), (two, then)] {
                if !colours.is_empty() {
                    let mut b: Vec<u32> = colours.into_iter().map(keep).collect();
                    b.push(word(code, at));
                    detour(code, at, 1, &b);
                }
            }
            let mut b = sky_block(c);
            if self.wide.is_some() {
                b.extend(width_block(c));
            }
            if let (Some(w), Sun::Other(_, [a, nv])) = (&self.wide, &self.sun) {
                b.extend(w.on(*a, *nv));
            }
            b.push(word(code, c.tint));
            detour(code, c.tint, 1, &b);
        }
        let through = matches!(self.sun, Sun::Through(..));
        let on = |r: [u8; 6]| self.wide.as_ref().map_or(vec![], |w| w.on(r[3], r[1]));
        match self.sun {
            Sun::No | Sun::Other(..) => {}
            Sun::Through(at, r, set) => {
                let mut b = on(r);
                b.extend(sun_block(r, Split::Vcc(set), pane));
                b.push(word(code, at));
                detour(code, at, 1, &b);
            }
            Sun::Plain(at, r, cuts) => {
                let mut b = on(r);
                b.extend(sun_block(r, Split::None, pane));
                detour(code, at, 2, &b);
                for (at, copy) in cuts {
                    let own = word(code, at);
                    put(code, at, &[own & !0x1FF | v(copy.into()), NOP]);
                }
            }
        }
        if let (Some(w), Sun::Through(_, [.., a, _, _], _) | Sun::Plain(_, [.., a, _, _], _) | Sun::Other(_, [a, _])) = (&self.wide, &self.sun) {
            let mut b = vec![word(code, w.end)];
            b.extend(w.off(*a));
            detour(code, w.end, 1, &b);
        }
        let Some((regs, [middle, spot, tube, whole])) = self.lamps else { return };
        let r = &REGS[regs as usize];
        for (at, l, square) in [(middle, r.l, None), (spot, r.spot.0, Some(r.spot.1)), (tube, r.tube.0, Some(r.tube.1))] {
            let mut b = vec![word(code, at)];
            dots(r, l, square, &mut b);
            detour(code, at, 1, &b);
        }
        let mut last = |at: u32, a: u32, nv: u32, gives: [u8; 2]| {
            let mut b = lamp_block(r, a, nv, gives, through, pane);
            b.extend([word(code, at), word(code, at + 4)]);
            detour(code, at, 2, &b);
        };
        last(whole, r.a.into(), r.nv.into(), r.gives);
        let Some([on, root, whole]) = self.grid else { return };
        last(whole, KEPT_A, KEPT_NV, r.grid_gives);
        let own = word(code, on);
        detour(code, on, 1, &[own, mov(KEPT_A, v(r.a.into())), mov(KEPT_NV, v(r.nv.into()))]);
        let mut b = Vec::with_capacity(9);
        dots(r, r.grid_l, None, &mut b);
        // (the program has made N.L already, and its registers of N may be gone)
        b.splice(..3, [mov(NL, v(r.grid_nl.into()))]);
        b.extend([word(code, root), word(code, root + 4)]);
        detour(code, root, 2, &b);
    }
}

/// Gives a hit program the street's rule for sun and lamps and its cloud; whether it is one that takes them. To be called after
/// `dim::patch`, which knows its programs by their whole length.
pub(crate) fn patch(code: &mut Vec<u8>) -> bool {
    let Some(row) = ROWS.iter().find(|r| r.fits(code)) else { return false };
    row.apply(code);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code that has what a row asks for, and nothing else.
    fn code(row: &Row) -> Vec<u8> {
        let mut c = vec![0u8; row.len as usize];
        if let Some(o) = &row.cloud {
            put(&mut c, o.shade - 4, &[vop2(FMAC, 74, v(79), 84), WAIT]);
            for at in [o.strength.0[0], o.strength.0[1], o.tint] {
                put(&mut c, at, &[vop2(MUL_LEGACY, 81, 7, 81)]);
            }
        }
        match row.sun {
            Sun::No => {}
            Sun::Other(at, [a, _]) => put(&mut c, at, &[vop2(MUL_LEGACY, 57, v(a.into()), 65)]),
            Sun::Through(at, ..) => put(&mut c, at, &[mov(77, ZERO)]),
            Sun::Plain(at, r, cuts) => {
                put(&mut c, at, &[mov(r[5].into(), LITERAL), ONE_OVER_PI]);
                for (at, _) in cuts {
                    put(&mut c, at, &[vop2(MUL_LEGACY, 5, LITERAL, 6), ONE_OVER_PI]);
                }
            }
        }
        if let Some(w) = &row.wide {
            put(&mut c, if w.two { w.end - 4 } else { w.end }, &[0xBEFE_0307]);
        }
        if let Some((r, [middle, spot, tube, whole])) = row.lamps {
            let r = &REGS[r as usize];
            put(&mut c, middle, &[vop2(FMAC, r.nl.into(), v(r.n[2].into()), r.l[2].into())]);
            for (at, (l, w)) in [(spot, r.spot), (tube, r.tube)] {
                put(&mut c, at, &[vop2(FMAC, w.into(), v(l[2].into()), l[2].into())]);
            }
            match row.sun {
                Sun::Through(..) => put(&mut c, whole, &[vop2(MUL_LEGACY, 9, LITERAL, r.gives[1].into()), ONE_OVER_255]),
                _ => put(&mut c, whole, &[mov(9, LITERAL), ONE_OVER_PI]),
            }
            if let Some([on, root, whole]) = row.grid {
                put(&mut c, on, &[0xBEFE_0343]);
                put(&mut c, root, &[0xD5B3_0139, v(r.grid_nl.into())]);
                put(&mut c, whole, &[mov(9, LITERAL), ONE_OVER_PI]);
            }
        }
        c
    }

    /// Follows the branch at `from`; the place behind the block it goes to must lead back behind `words` words.
    fn round(code: &[u8], from: u32, words: u32) {
        let target = |from: u32| (i64::from(from) + 4 + 4 * i64::from(word(code, from) as u16 as i16)) as u32;
        assert_eq!(word(code, from) >> 16, 0xBF82);
        let mut at = target(from);
        while word(code, at) >> 16 != 0xBF82 {
            at += 4;
        }
        assert_eq!(target(at), from + 4 * words);
    }

    #[test]
    fn every_program_goes_to_its_blocks_and_comes_back() {
        assert!(ROWS.is_sorted_by_key(|r| r.len));
        for row in ROWS {
            for more in [0, DIM] {
                let mut c = code(row);
                c.resize((row.len + more) as usize, 0);
                assert!(patch(&mut c));
                assert!(c.len() < 0x1_FFFC);
                if let Some(o) = &row.cloud {
                    [o.shade, o.strength.0[0], o.tint].iter().for_each(|&at| round(&c, at, 1));
                }
                match row.sun {
                    Sun::No | Sun::Other(..) => {}
                    Sun::Through(at, ..) => round(&c, at, 1),
                    Sun::Plain(at, ..) => round(&c, at, 2),
                }
                if let Some(w) = &row.wide {
                    round(&c, w.end, 1);
                    assert!(row.cloud.is_some());
                }
                if let Some((_, [middle, spot, tube, whole])) = row.lamps {
                    [middle, spot, tube].iter().for_each(|&at| round(&c, at, 1));
                    round(&c, whole, 2);
                }
                if let Some([on, root, whole]) = row.grid {
                    round(&c, on, 1);
                    [root, whole].iter().for_each(|&at| round(&c, at, 2));
                }
                // (a second time finds nothing)
                assert!(!patch(&mut c));
            }
        }
    }

    #[test]
    fn a_lanterns_glass_keeps_its_light_through() {
        let mut seen = 0;
        for row in ROWS.iter().filter(|r| r.len == 89280 && matches!(r.sun, Sun::Through(..)) && r.lamps.is_some()) {
            let [mut other, mut pane] = [code(row), code(row)];
            put(&mut pane, 0x1df0, &[0x8108_9C22]);
            assert!(row.fits(&pane));
            row.apply(&mut other);
            row.apply(&mut pane);
            // One product less for the sun, the lamps and the far grid's lamp each.
            assert_eq!(other.len() - pane.len(), if row.grid.is_some() { 12 } else { 8 });
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn other_code_is_left_alone() {
        for row in ROWS {
            let mut c = code(row);
            if let Sun::Through(at, ..) | Sun::Plain(at, ..) = row.sun {
                put(&mut c, at, &[NOP]);
            }
            if let Some(o) = &row.cloud {
                put(&mut c, o.shade, &[NOP]);
            }
            if let Some(w) = &row.wide {
                put(&mut c, w.end - 4, &[NOP, NOP]);
            }
            let before = c.clone();
            assert!(!patch(&mut c) && c == before);
        }
    }
}
