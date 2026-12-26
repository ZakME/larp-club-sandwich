//! The street's detail pictures in what a reflection shows.
//!
//! Most materials name a slice of one array of 32 small pictures (512 texels, repeated 1 to 15 times as often as the material's own):
//! grain of concrete, asphalt, plaster, bark. The street's programs (`PS_DeferredTextured*`) lay it over albedo, normal, gloss and
//! height. Of the title's hit programs (`CS_RaytracingResolve_*`) none does, so ground, walls and trunks came out smooth in glass.
//! The six programs here (trunk_vehicle_clip has the one of trunk) cover nearly all of what has a detail picture switched on (the others' materials have it off, 24 repeats).
//!
//! ```text
//! uv     = turned(the layer's uv) * repeats * scale of the object
//! w      = weight (below 0: the mask picture's red)
//! slice  = slice (below 0: out of a table of 16, by the mask picture's green)
//! t      = the array at uv; with `mixed` two places of it, set off by a noise picture, so that the repeats do not show
//! d      = (t.b - 1/2) w + 1/2,  n = (2 t.rg - 1) w normal
//! normal = n + (2 - (2 N - 1).n) (N - 1/2)              N the layer's normal picture
//! gloss  = saturate(gloss + dark saturate(1 - 2 d) + bright / 2 saturate(2 d - 1))
//! height = lerp(height, overlay(height, d), rise)       only the `_ground` programs read one
//! albedo = albedo (1 + strength (2 saturate(d) - 1))    of two layers: the mix of both factors, as the layers mix
//! ```
//!
//! The level is the hit's own for the layer, moved by the repeats and the two pictures' widths. From level 9 on (one texel left)
//! one sample does for all.
//!
//! The words are put on at the program's end and reached with branches. The rows go by length and words and not by the key, as in
//! `look.rs`. v221 to v238, s100 to s103, s105, v216 and v217 are in none of the programs (`rough.rs` and `hit_sun.rs` use the last
//! three within blocks of their own, as here); v218 to v220 and v239 belong to others. What else a block writes (s12 to s27, s60 to
//! s63, the sampler at `quad`) is loaded again behind it.

/// A layer: its last sample's place and words, the registers with u, v and level, where its constants begin, the places of its
/// detail, mask and albedo pictures in the material's list, and the registers with its albedo, normal, gloss and height (0: none).
struct Layer {
    at: u32,
    own: [u32; 3],
    uv: [u32; 3],
    constants: u32,
    pictures: [u32; 3],
    base: [u32; 3],
    n: [u32; 2],
    gloss: u32,
    height: u32,
}

struct Row {
    len: u32,
    /// A word that no other hit program of this length and these words has.
    tell: (u32, u32),
    /// Behind the load of the object's matrix, and the registers of its first axis.
    matrix: (u32, [u32; 2], [u32; 3]),
    /// Behind the load of the material's record, and the registers with where its pictures' list and its constants begin.
    bases: (u32, [u32; 2], [u32; 2]),
    /// The table of samplers, and four registers that hold the one of the masks at the layers' places.
    samplers: u32,
    quad: u32,
    /// With two layers: the first one's finished albedo, and the share of the second.
    first: [u32; 3],
    blend: u32,
    layers: &'static [Layer],
}

const ROWS: &[Row] = include!("detail_rows.rs");

// Kept from place to place.
const LIST: u32 = 100;
const CONSTANTS: u32 = 101;
const SCALE: u32 = 221;
const FACTOR: u32 = 222;
// Only within a block.
const U: u32 = 223;
const V: u32 = 224;
const LEVEL: u32 = 225;
const W: u32 = 226;
const SLICE: u32 = 227;
const R: u32 = 228;
const Q: u32 = 231;
const PART: u32 = 234;
const T: [u32; 3] = [235, 236, 237];
const D: u32 = 238;
const N: [u32; 2] = [216, 217];
const DETAIL: u32 = 102;
const MASK: u32 = 103;
const S: u32 = 105;
/// The constants: normal, repeats, repeats, weight, slice, mixed, turn (degrees), strength.
const K: u32 = 12;
/// Then: dark, bright, -, -, -, -, rise, table, table, table.
const L: u32 = 20;
const PICTURE: u32 = 20;
const POOL: u32 = 60;

/// The tables of the title: heap, frame.
const HEAP: u32 = 10;
const FRAME: u32 = 4;
/// In the frame's table: the pool of constants, and the noise (the street's programs have it at 0x13c0; same register, t53).
const FRAME_POOL: u32 = 0xA20;
const FRAME_NOISE: u32 = 0x12A0;
/// In the table of samplers.
const OF_NOISE: u32 = 0x420;
const OF_NORMALS: u32 = 0x4B0;

const REPEATS_OFF: f32 = 24.0;
/// How far the noise sets the two places apart: sin(3 i), as turns.
const STEP: u32 = 0x3EF4_7644;
const EXEC: u32 = 126;

const ADD: u32 = 0x03;
const SUB: u32 = 0x04;
const MUL: u32 = 0x07;
const MAX: u32 = 0x10;
const LSHLREV: u32 = 0x1A;
const FMAC: u32 = 0x2B;
const MOV: u32 = 0x01;
const F32_U32: u32 = 0x06;
const U32_F32: u32 = 0x07;
const FRACT: u32 = 0x20;
const TRUNC: u32 = 0x21;
const RNDNE: u32 = 0x23;
const FLOOR: u32 = 0x24;
const LOG: u32 = 0x27;
const RCP: u32 = 0x2A;
const SQRT: u32 = 0x33;
const SIN: u32 = 0x35;
const COS: u32 = 0x36;
// Three operands.
const LT: u32 = 0x001;
const GE: u32 = 0x006;
const CNDMASK: u32 = 0x101;
const MAX3: u32 = 0x110;
const BFE: u32 = 0x148;
const FMA: u32 = 0x14B;
const OR3: u32 = 0x372;
const NEG_A: u32 = 1;
const NEG_C: u32 = 4;
// Scalar.
const S_AND: u32 = 0x0E;
const S_LSHL: u32 = 0x1E;
const BRANCH: u32 = 0xBF82;
const IF_NOT: u32 = 0xBF84;
const IF: u32 = 0xBF85;
// Pictures.
const RESINFO: u32 = 0x0E;
const SAMPLE_L: u32 = 0x24;
const SAMPLE_LZ: u32 = 0x27;
const FLAT: u32 = 1;
const ARRAY: u32 = 5;

/// An operand: a vector or scalar register, a float, an integer or bits.
#[derive(Clone, Copy)]
enum O {
    V(u32),
    S(u32),
    F(f32),
    I(u32),
}

impl O {
    fn word(self) -> (u32, Option<u32>) {
        const FLOATS: [f32; 9] = [0.0, 0.5, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0];
        match self {
            O::V(r) => (256 + r, None),
            O::S(r) => (r, None),
            O::F(x) => match FLOATS.iter().position(|f| f.to_bits() == x.to_bits()) {
                Some(0) => (128, None),
                Some(i) => (239 + i as u32, None),
                None => (255, Some(x.to_bits())),
            },
            O::I(x @ 0..=64) => (128 + x, None),
            O::I(x) => (255, Some(x)),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum To {
    On,
    Off,
    Mix,
    Straight,
    Single,
    Have,
    End,
}

#[derive(Default)]
struct Code {
    words: Vec<u32>,
    jumps: Vec<(usize, To)>,
    marks: Vec<(To, usize)>,
}

impl Code {
    fn vop1(&mut self, op: u32, d: u32, a: O) {
        let (a, literal) = a.word();
        self.words.push(0x7E00_0000 | d << 17 | op << 9 | a);
        self.words.extend(literal);
    }

    /// `op d, a, v[b]`.
    fn vop2(&mut self, op: u32, d: u32, a: O, b: u32) {
        let (a, literal) = a.word();
        self.words.push(op << 25 | d << 17 | b << 9 | a);
        self.words.extend(literal);
    }

    /// `neg`: bit per operand; `clamp`: to 0..1.
    fn vop3(&mut self, op: u32, d: u32, a: [O; 3], neg: u32, clamp: bool) {
        let [(a, x), (b, y), (c, z)] = a.map(O::word);
        self.words.extend([0xD400_0000 | op << 16 | u32::from(clamp) << 15 | d, neg << 29 | c << 18 | b << 9 | a]);
        self.words.extend(x.or(y).or(z));
    }

    /// `op d, a, b`.
    fn two(&mut self, op: u32, d: u32, a: O, b: O) {
        let ([a, b], none) = ([a, b].map(|o| o.word().0), 0);
        self.words.extend([0xD400_0000 | op << 16 | d, none << 18 | b << 9 | a]);
    }

    fn fma(&mut self, d: u32, a: O, b: O, c: O) {
        self.vop3(FMA, d, [a, b, c], 0, false);
    }

    fn sop2(&mut self, op: u32, d: u32, a: u32, b: O) {
        self.words.push(0x8000_0000 | op << 23 | d << 16 | b.word().0 << 8 | a);
    }

    fn s_mov(&mut self, d: u32, a: u32) {
        self.words.push(0xBE80_0300 | d << 16 | a);
    }

    fn s_equal(&mut self, a: u32, b: O) {
        let (b, literal) = b.word();
        self.words.push(0xBF06_0000 | b << 8 | a);
        self.words.extend(literal);
    }

    fn wait(&mut self) {
        self.words.push(0xBF8C_0000);
    }

    fn smem(&mut self, op: u32, d: u32, base: u32, at: u32, more: u32) {
        self.words.extend([0xF400_0000 | op << 18 | d << 6 | base >> 1, more << 25 | at]);
    }

    /// A picture's words out of the heap (`more`: a register with where) or the frame's table.
    fn picture(&mut self, base: u32, at: u32, more: u32) {
        self.smem(3, PICTURE, base, at, more);
    }

    fn sampler(&mut self, row: &Row, at: u32) {
        self.smem(2, row.quad, row.samplers, at, NULL);
    }

    fn sample(&mut self, op: u32, dim: u32, parts: u32, d: u32, at: &[u32], quad: u32) {
        let line = at.windows(2).all(|w| w[1] == w[0] + 1);
        let more = if line { 0 } else { 1 << 1 };
        self.words.extend([0xF000_0000 | op << 18 | parts << 8 | dim << 3 | more, quad / 4 << 21 | PICTURE / 4 << 16 | d << 8 | at[0]]);
        if !line {
            self.words.push(at[1..].iter().rev().fold(0, |w, r| w << 8 | r));
        }
    }

    fn jump(&mut self, op: u32, to: To) {
        self.jumps.push((self.words.len(), to));
        self.words.push(op << 16);
    }

    fn mark(&mut self, to: To) {
        self.marks.push((to, self.words.len()));
    }

    fn done(mut self) -> Vec<u32> {
        for (at, to) in &self.jumps {
            let mark = self.marks.iter().find(|m| m.0 == *to).map_or(self.words.len(), |m| m.1);
            self.words[*at] |= (mark - at - 1) as u32 & 0xFFFF;
        }
        self.words
    }
}

const NULL: u32 = 125;
const POOL_1: u32 = 8;
const POOL_2: u32 = 9;
const POOL_8: u32 = 11;

/// The length of the object's first axis: how much larger the street lays the detail on it. And no factor yet.
fn matrix(row: &Row) -> Vec<u32> {
    let mut c = Code::default();
    let [x, y, z] = row.matrix.2;
    c.wait();
    c.vop2(MUL, SCALE, O::V(x), x);
    c.vop2(FMAC, SCALE, O::V(y), y);
    c.vop2(FMAC, SCALE, O::V(z), z);
    c.vop1(SQRT, SCALE, O::V(SCALE));
    c.vop1(MOV, FACTOR, O::F(1.0));
    c.done()
}

fn bases(row: &Row) -> Vec<u32> {
    let mut c = Code::default();
    c.s_mov(LIST, row.bases.2[0]);
    c.s_mov(CONSTANTS, row.bases.2[1]);
    c.done()
}

/// The layer's own last sample, then the detail on everything it has.
fn detail(row: &Row, l: &Layer) -> Vec<u32> {
    use O::{F, I, S as Sc, V as Ve};
    let (two, second) = (row.layers.len() == 2, l.at != row.layers[0].at);
    let mut c = Code::default();
    for (d, x) in [U, V, LEVEL].into_iter().zip(l.uv) {
        c.vop1(MOV, d, Ve(x));
    }
    c.words.extend(l.own);
    c.smem(2, POOL, FRAME, FRAME_POOL, NULL);
    c.wait();
    c.smem(POOL_8, K, POOL, l.constants, CONSTANTS);
    c.smem(POOL_8, L, POOL, l.constants + 0x20, CONSTANTS);
    for (d, at) in [DETAIL, MASK, S].into_iter().zip(l.pictures) {
        c.smem(POOL_1, d, POOL, at, LIST);
    }
    c.wait();
    c.s_equal(K + 1, F(REPEATS_OFF));
    c.jump(IF_NOT, To::On);
    c.s_equal(K + 2, F(REPEATS_OFF));
    c.jump(IF, if second { To::Off } else { To::End });
    c.mark(To::On);
    c.smem(POOL_2, L + 4, POOL, l.constants + 0x40, CONSTANTS);
    c.wait();
    for (i, s) in [L + 7, L + 4, L + 5].into_iter().enumerate() {
        c.vop1(MOV, Q + i as u32, Sc(s));
    }
    let (dark, bright, rise) = (POOL, POOL + 1, POOL + 2);
    c.s_mov(dark, L);
    c.s_mov(bright, L + 1);
    c.s_mov(rise, L + 6);

    // The mask picture: the weight and the number in the table. The width of the layer's own picture.
    for s in [MASK, S, DETAIL] {
        c.sop2(S_LSHL, s, s, I(5));
    }
    c.picture(HEAP, 0, MASK);
    c.wait();
    c.sample(SAMPLE_L, FLAT, 3, R, &[U, V, LEVEL], row.quad);
    c.wait();
    c.picture(HEAP, 0, S);
    c.vop1(MOV, T[1], I(0));
    c.wait();
    c.sample(RESINFO, FLAT, 1, T[0], &[T[1]], 0);
    c.wait();
    c.two(LT, S, Sc(K + 3), F(0.0));
    c.vop3(CNDMASK, W, [Sc(K + 3), Ve(R), Sc(S)], 0, false);
    c.vop2(MUL, R + 1, F(16.0), R + 1);
    c.vop1(U32_F32, R + 1, Ve(R + 1));
    c.vop2(LSHLREV, R + 1, I(1), R + 1);
    for q in Q..Q + 3 {
        c.vop3(BFE, q, [Ve(q), Ve(R + 1), I(2)], 0, false);
    }
    c.vop2(LSHLREV, Q + 1, I(2), Q + 1);
    c.vop2(LSHLREV, Q + 2, I(4), Q + 2);
    c.vop3(OR3, SLICE, [Ve(Q), Ve(Q + 1), Ve(Q + 2)], 0, false);
    c.vop1(F32_U32, SLICE, Ve(SLICE));
    c.two(GE, S, Sc(K + 4), F(0.0));
    c.vop3(CNDMASK, SLICE, [Ve(SLICE), Sc(K + 4), Sc(S)], 0, false);
    c.vop1(TRUNC, SLICE, Ve(SLICE));
    c.vop1(RNDNE, SLICE, Ve(SLICE));

    // Turned.
    c.s_equal(K + 6, I(0));
    c.jump(IF, To::Straight);
    c.vop1(MOV, T[1], Sc(K + 6));
    c.vop2(MUL, T[1], F(1.0 / 360.0), T[1]);
    c.vop1(FRACT, T[1], Ve(T[1]));
    c.vop1(SIN, T[2], Ve(T[1]));
    c.vop1(COS, T[1], Ve(T[1]));
    c.vop2(MUL, N[0], Ve(T[2]), U);
    c.vop2(MUL, N[1], Ve(T[2]), V);
    c.vop2(FMAC, N[0], Ve(T[1]), V);
    c.vop3(FMA, U, [Ve(T[1]), Ve(U), Ve(N[1])], NEG_C, false);
    c.vop1(MOV, V, Ve(N[0]));
    c.mark(To::Straight);

    // Repeated, and the level for it.
    c.vop2(MUL, T[1], Sc(K + 1), SCALE);
    c.vop2(MUL, T[2], Sc(K + 2), SCALE);
    c.vop2(MUL, U, Ve(T[1]), U);
    c.vop2(MUL, V, Ve(T[2]), V);
    c.vop2(MAX, T[1], Ve(T[1]), T[2]);
    c.vop1(F32_U32, T[0], Ve(T[0]));
    c.vop1(RCP, T[0], Ve(T[0]));
    c.vop2(MUL, T[1], F(512.0), T[1]);
    c.vop2(MUL, T[1], Ve(T[0]), T[1]);
    c.vop1(LOG, T[1], Ve(T[1]));
    c.vop2(ADD, LEVEL, Ve(T[1]), LEVEL);

    // Two places of the array, the noise says which and how much of each.
    c.s_equal(K + 5, I(0));
    c.jump(IF, To::Single);
    c.vop3(LT, S, [Ve(LEVEL), F(9.0), Sc(0)], 0, false);
    c.sop2(S_AND, S, S, Sc(EXEC));
    c.jump(IF_NOT, To::Single);
    c.picture(FRAME, FRAME_NOISE, NULL);
    c.sampler(row, OF_NOISE);
    c.vop2(MUL, T[0], F(0.02), U);
    c.vop2(MUL, T[1], F(0.02), V);
    c.vop1(MOV, T[2], I(0));
    c.wait();
    c.sample(SAMPLE_LZ, ARRAY, 1, PART, &T, row.quad);
    c.wait();
    c.picture(HEAP, 0, DETAIL);
    c.sampler(row, OF_NORMALS);
    c.vop2(MUL, PART, F(8.0), PART);
    c.vop1(FLOOR, T[0], Ve(PART));
    c.vop1(FRACT, PART, Ve(PART));
    c.vop2(ADD, T[1], F(1.0), T[0]);
    for t in [T[0], T[1]] {
        c.vop2(MUL, t, I(STEP), t);
        c.vop1(FRACT, t, Ve(t));
        c.vop1(SIN, t, Ve(t));
    }
    c.vop2(ADD, T[2], Ve(T[0]), U);
    c.vop2(ADD, N[0], Ve(T[0]), V);
    c.vop2(ADD, N[1], Ve(T[1]), U);
    c.vop2(ADD, T[1], Ve(T[1]), V);
    c.wait();
    c.sample(SAMPLE_L, ARRAY, 7, R, &[T[2], N[0], SLICE, LEVEL], row.quad);
    c.sample(SAMPLE_L, ARRAY, 7, Q, &[N[1], T[1], SLICE, LEVEL], row.quad);
    c.wait();
    for i in 0..3 {
        c.vop2(SUB, Q + i, Ve(Q + i), R + i);
    }
    c.vop2(ADD, T[0], Ve(Q), Q + 1);
    c.vop2(ADD, T[0], Ve(T[0]), Q + 2);
    c.vop3(FMA, PART, [Ve(T[0]), F(0.1), Ve(PART)], 0, true);
    for i in 0..3 {
        c.vop2(FMAC, R + i, Ve(Q + i), PART);
    }
    c.jump(BRANCH, To::Have);

    c.mark(To::Single);
    c.picture(HEAP, 0, DETAIL);
    c.sampler(row, OF_NORMALS);
    c.wait();
    c.sample(SAMPLE_L, ARRAY, 7, R, &[U, V, SLICE, LEVEL], row.quad);
    c.wait();

    c.mark(To::Have);
    c.fma(N[0], Ve(R), F(2.0), F(-1.0));
    c.fma(N[1], Ve(R + 1), F(2.0), F(-1.0));
    c.vop2(MUL, T[0], Sc(K), W);
    c.vop2(MUL, N[0], Ve(T[0]), N[0]);
    c.vop2(MUL, N[1], Ve(T[0]), N[1]);
    c.vop2(ADD, D, F(-0.5), R + 2);
    c.fma(D, Ve(D), Ve(W), F(0.5));

    // The normal, put back as the picture has it: the program takes 2 t - 1 of it.
    let [x, y] = l.n;
    c.fma(T[0], Ve(x), F(2.0), F(-1.0));
    c.fma(T[1], Ve(y), F(2.0), F(-1.0));
    c.vop3(FMA, T[2], [Ve(T[0]), Ve(N[0]), F(2.0)], NEG_A, false);
    c.vop3(FMA, T[2], [Ve(T[1]), Ve(N[1]), Ve(T[2])], NEG_A, false);
    c.vop2(ADD, T[0], F(-0.5), x);
    c.vop2(ADD, T[1], F(-0.5), y);
    c.vop2(FMAC, N[0], Ve(T[2]), T[0]);
    c.vop2(FMAC, N[1], Ve(T[2]), T[1]);
    c.fma(x, Ve(N[0]), F(0.5), F(0.5));
    c.fma(y, Ve(N[1]), F(0.5), F(0.5));

    c.vop3(FMA, T[0], [Ve(D), F(-2.0), F(1.0)], 0, true);
    c.vop3(FMA, T[1], [Ve(D), F(2.0), F(-1.0)], 0, true);
    c.vop2(MUL, T[1], F(0.5), T[1]);
    c.fma(l.gloss, Ve(T[0]), Sc(dark), Ve(l.gloss));
    c.vop3(FMA, l.gloss, [Ve(T[1]), Sc(bright), Ve(l.gloss)], 0, true);

    if l.height != 0 {
        let h = l.height;
        c.vop2(ADD, T[0], Ve(h), h);
        c.vop3(FMA, T[1], [Ve(T[0]), Ve(D), Ve(h)], NEG_C, false);
        c.vop3(FMA, T[2], [Ve(T[0]), Ve(D), F(1.0)], NEG_A, false);
        c.vop2(SUB, T[0], F(1.0), h);
        c.vop2(ADD, T[0], Ve(T[0]), T[0]);
        c.vop2(SUB, N[0], F(1.0), D);
        c.vop3(FMA, T[2], [Ve(T[0]), Ve(N[0]), Ve(T[2])], NEG_A, false);
        c.two(GE, S, Ve(h), F(0.5));
        c.vop3(CNDMASK, T[0], [I(0), Ve(T[2]), Sc(S)], 0, false);
        c.vop2(ADD, T[1], Ve(T[1]), T[0]);
        c.vop2(FMAC, h, Sc(rise), T[1]);
    }

    c.vop3(MAX3, D, [Ve(D), Ve(D), Sc(0)], 0, true);
    c.fma(D, Ve(D), F(2.0), F(-1.0));
    c.fma(D, Ve(D), Sc(K + 7), F(1.0));
    if !two {
        for x in l.base {
            c.vop2(MUL, x, Ve(D), x);
        }
    } else if !second {
        c.vop1(MOV, FACTOR, Ve(D));
    } else {
        c.jump(BRANCH, To::Mix);
        c.mark(To::Off);
        c.vop1(MOV, D, F(1.0));
        c.mark(To::Mix);
        c.vop2(SUB, D, Ve(D), FACTOR);
        c.fma(D, Ve(D), Ve(row.blend), Ve(FACTOR));
        for x in l.base.into_iter().chain(row.first) {
            c.vop2(MUL, x, Ve(D), x);
        }
    }
    c.done()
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
    BRANCH << 16 | u32::from(((i64::from(to) - i64::from(from) - 4) / 4) as u16)
}

/// Puts `block` on at the end; `at`, whose `own` words are in it, goes there, and it comes back behind them.
fn detour(code: &mut Vec<u8>, at: u32, own: usize, block: &[u32]) {
    let to = code.len() as u32;
    let end = to + 4 * block.len() as u32;
    code.resize(end as usize + 4, 0);
    put(code, to, block);
    put(code, end, &[branch(end, at + 4 * own as u32)]);
    put(code, at, &[branch(at, to)]);
    put(code, at + 4, &vec![0xBF80_0000; own - 1]);
}

/// Puts the detail pictures into a hit program of `stored` bytes; false if it is none of them.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.len as usize) < stored);
    let is = |at: u32, w: &[u32]| w.iter().enumerate().all(|(i, w)| word(code, at + 4 * i as u32) == Some(*w));
    let holds = |r: &&Row| {
        word(code, r.tell.0) == Some(r.tell.1)
            && is(r.matrix.0, &r.matrix.1)
            && is(r.bases.0, &r.bases.1)
            && r.layers.iter().all(|l| is(l.at, &l.own))
    };
    let Some(row) = ROWS[from..].iter().take_while(|r| r.len as usize == stored).find(holds) else {
        return false;
    };
    detour(code, row.matrix.0, 2, &[&matrix(row)[..], &row.matrix.1].concat());
    detour(code, row.bases.0, 2, &[&bases(row)[..], &row.bases.1].concat());
    for l in row.layers {
        detour(code, l.at, 3, &detail(row, l));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(row: &Row) -> Vec<u8> {
        let mut c = vec![0u8; row.len as usize];
        put(&mut c, row.tell.0, &[row.tell.1]);
        put(&mut c, row.matrix.0, &row.matrix.1);
        put(&mut c, row.bases.0, &row.bases.1);
        for l in row.layers {
            put(&mut c, l.at, &l.own);
        }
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
            let places = [(row.matrix.0, 2), (row.bases.0, 2)].into_iter().chain(row.layers.iter().map(|l| (l.at, 3)));
            for (at, own) in places {
                assert_eq!(word(&c, at), Some(branch(at, end)));
                while word(&c, end) != Some(branch(end, at + 4 * own)) {
                    end += 4;
                }
                end += 4;
            }
            assert_eq!(end as usize, c.len());
            assert!(!patch(&mut c, row.len as usize));
        }
    }

    /// Every instruction can be read, and the last sample of a layer is what its place holds.
    #[test]
    fn the_blocks_are_whole_instructions() {
        for row in ROWS {
            for l in row.layers {
                let b: Vec<u8> = detail(row, l).iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
                let code = crate::gfx10::decode(&b).unwrap();
                assert!(code.iter().all(|i| i.name().is_some()));
                assert_eq!(l.own[0] >> 18, 0xF090_0000 >> 18);
                assert!(l.pictures.iter().all(|p| p % 4 == 0 && *p < 0x60));
            }
        }
    }
}
