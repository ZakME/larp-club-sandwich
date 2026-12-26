//! The light of the sky in the haze between a mirror and what it shows, from the world's light probes as in the street.
//!
//! The street's gather (`CS_Gather_Classified_*`) lights the air with a picture in depth in front of its camera (32 x 16 x 64, up to some
//! 250 m), which `CS_ShadeAlpha` (31c217a900ebdb80) makes: for each of its cells the mean of the up to eight light probes of the world around
//! it (their whole light, without direction), of those that see the cell's middle. That is about half of the open sky, for houses and trees
//! stand in the way of the other half. The hit programs (`CS_RaytracingResolve_*`) take the open sky by place instead (`+0xd80`, and `+0xce0`
//! high up), as the street does only beyond its picture. The probes lie around the camera on all sides, so a point of a reflected way has
//! them too. This asks them at the same point where the title asks for the open sky, by the words of `CS_ShadeAlpha`:
//!
//! ```text
//! lookup 1   own; then the probes' light p there; its result = p where there is one
//! lookup 2   own; its result = p where there is one
//! ```
//!
//! Both numbers have the same unit (what follows multiplies them by .8862 and the exposure). A point without a probe in the finest cascade
//! around it asks the next one, one that no probe sees at all asks 4, 12, 28 and 60 m lower, and only then keeps the open sky. The title fills
//! such a cell from its neighbours or by a ray, .4 to .7 of the open sky; the open sky itself would draw a hard edge across a far wall.
//!
//! `v221`..`v239` are in no program and only within blocks of `detail` before this, `v240`..`v252` only within `haze_path`'s and `hit_sun`'s own.

/// One haze sample: the places of its two lookups and the first registers of their results.
/// `window`: eight scalar registers for a picture's words, `free`: five to work with, then one for scc and one for vcc where the title still
/// needs those (`keeps`, bits 0 and 1). It needs none of the others there.
struct S { at: [u32; 2], out: [u8; 2], window: u8, keeps: u8, free: &'static [u8] }
const ROWS: &[(u32, [S; 4])] = include!("air_sky_rows.rs");

const NOP: u32 = 0xBF80_0000;
const X: u32 = 221; // and y
const SUM: u32 = 223; // red, green, blue, weight; stays for the second lookup
const ROOM: u32 = 227;
const PART: u32 = 228;
const LOW: u32 = 231;
const STEP: u32 = 234; // across, up
const FROM: u32 = 236;
const T: u32 = 240;
/// `haze_path` leaves the height over the sea there, right before the first lookup; the probes want it from the camera (as x and y are).
const HEIGHT: u32 = 255;
/// In no program; `lamp_share` and `dim` have it only for a moment within their own blocks.
const Z: u32 = 239;
const CAMERA_HEIGHT: u32 = 0x3B8;

/// Scalar registers that are in none of the programs: the sampler, and a mask for the second lookup.
const SAMPLER: u32 = 100;
const MASK: u32 = 105;
/// How far down the next place is, in metres: the same register, before the mask is made.
const LOWER: u32 = MASK;
const VCC: u32 = 106;
const EXEC: u32 = 126;

const LIT: u32 = 255;
const ZERO: u32 = 128;
const ONE: u32 = 242;
const MINUS_FOUR: u32 = 247;

const fn v(n: u32) -> u32 { 256 + n }
const fn int(n: u32) -> u32 { 128 + n }

const MOV: u32 = 1; const CVT_F_U: u32 = 6; const CVT_U_F: u32 = 7; const CVT_F_F16: u32 = 0xB; const FRACT: u32 = 0x20; const FLOOR: u32 = 0x24; const RCP: u32 = 0x2A; const SQRT: u32 = 0x33;
const CNDMASK: u32 = 1; const ADD: u32 = 3; const SUB: u32 = 4; const MUL: u32 = 8; const MIN: u32 = 0xF; const MAX: u32 = 0x10; const MIN_U: u32 = 0x13; const SHR: u32 = 0x16; const AND: u32 = 0x1B; const XOR: u32 = 0x1D; const FMAC: u32 = 0x2B; const FMAMK: u32 = 0x2C; const FMAAK: u32 = 0x2D;
const LT_F: u32 = 1; const LT_I: u32 = 0x81; const GT_U: u32 = 0xC4;
const X_EQ_F: u32 = 0x12; const X_LE_F: u32 = 0x13; const X_GT_F: u32 = 0x14; const X_GE_F: u32 = 0x16; const X_EQ_U: u32 = 0xD2; const X_LE_U: u32 = 0xD3; const X_NE_U: u32 = 0xD5;
const FMA: u32 = 0x14B; const BFE: u32 = 0x148; const MIN3: u32 = 0x151; const MAX3: u32 = 0x154;

/// The words, one instruction a call; and the first of the eight registers.
struct Words(Vec<u32>, u32);
impl Words {
    fn put(&mut self, w: &[u32]) { self.0.extend(w) }
    fn one(&mut self, op: u32, d: u32, a: u32) { self.put(&[0x7E00_0000 | d << 17 | op << 9 | a]) }
    fn one_lit(&mut self, op: u32, d: u32, k: u32) { self.put(&[0x7E00_0000 | d << 17 | op << 9 | LIT, k]) }
    fn two(&mut self, op: u32, d: u32, a: u32, b: u32) { self.put(&[op << 25 | d << 17 | b << 9 | a]) }
    fn two_lit(&mut self, op: u32, d: u32, k: u32, b: u32) { self.put(&[op << 25 | d << 17 | b << 9 | LIT, k]) }
    /// `d = a * k + b` or `d = a * b + k`
    fn with(&mut self, op: u32, d: u32, a: u32, b: u32, k: f32) { self.put(&[op << 25 | d << 17 | b << 9 | a, k.to_bits()]) }
    fn cmp(&mut self, op: u32, a: u32, b: u32) { self.put(&[0x7C00_0000 | op << 17 | b << 9 | a]) }
    fn cmp_lit(&mut self, op: u32, k: u32, b: u32) { self.put(&[0x7C00_0000 | op << 17 | b << 9 | LIT, k]) }
    /// `abs`: a bit for each of the three
    fn three(&mut self, op: u32, d: u32, abs: u32, neg: u32, s: [u32; 3]) { self.put(&[0xD400_0000 | op << 16 | abs << 8 | d, s[0] | s[1] << 9 | s[2] << 18 | neg << 29]) }
    fn s_mov(&mut self, d: u32, a: u32) { self.put(&[0xBE80_0300 | d << 16 | a]) }
    fn s_two(&mut self, op: u32, d: u32, a: u32, b: u32) { self.put(&[0x8000_0000 | op << 23 | d << 16 | b << 8 | a]) }
    fn s_two_lit(&mut self, op: u32, d: u32, a: u32, k: u32) { self.put(&[0x8000_0000 | op << 23 | d << 16 | LIT << 8 | a, k]) }
    /// an entry of the title's table: 4 words of a buffer (2) or 8 of a picture (3)
    fn entry(&mut self, wide: u32, d: u32, at: u32) { self.put(&[0xF400_0000 | wide << 18 | d << 6 | 4 >> 1, 0xFA00_0000 | at]) }
    /// 1, 2 or 4 words (0, 1, 2) of the buffer in QUAD
    fn fixed(&mut self, wide: u32, d: u32, at: u32) { self.put(&[0xF420_0000 | wide << 18 | d << 6 | self.1 >> 1, 0xFA00_0000 | at]) }
    fn by(&mut self, wide: u32, d: u32, at: u32) { self.put(&[0xF420_0000 | wide << 18 | d << 6 | self.1 >> 1, at << 25]) }
    fn records(&mut self, op: u32, d: u32, index: u32) { self.put(&[0xE000_2000 | op << 18, 0x8000_0000 | (self.1 >> 2) << 16 | d << 8 | index]) }
    fn jump(&mut self, op: u32) -> usize { self.put(&[0xBF80_0000 | op << 16]); self.0.len() }
    fn land(&mut self, from: usize) { let n = (self.0.len() - from) as u32; self.0[from - 1] |= n }
    fn back(&mut self, op: u32, to: usize) { let n = to as i64 - self.0.len() as i64 - 1; self.put(&[0xBF80_0000 | op << 16 | n as u16 as u32]) }
}
const EXECZ: u32 = 8;
const SCC0: u32 = 4;
const SHL_S: u32 = 0x1E; const ADD_S: u32 = 2; const BFE_S: u32 = 0x27; const AND_S: u32 = 0xE; const SHR_S: u32 = 0x20;

/// The probes' light at (v[X], v[X + 1], v[z]), a place from the camera, into SUM..; its fourth register is over 0 where there is one.
fn probes(o: &mut Words, z: u32, free: &[u8]) {
    let [corner_s, cascade_s, all, inside, one_s] = [0, 1, 2, 3, 4].map(|i| u32::from(free[i]));
    let (quad, four_s) = (o.1, o.1 + 4);
    let f = f32::to_bits;
    for i in 0..5 { o.one(MOV, SUM + i, ZERO); } // and the room
    o.put(&[0xBE80_03FF | SAMPLER << 16, 0x92, 0xBE80_03FF | (SAMPLER + 1) << 16, 0x00C0_0000, 0xBE80_03FF | (SAMPLER + 2) << 16, 0x1850_0000]);
    o.s_mov(SAMPLER + 3, ZERO);
    o.s_mov(all, EXEC);
    o.s_mov(LOWER, int(2));
    let again = o.0.len();
    o.s_mov(cascade_s, ZERO);
    let cascade = o.0.len();
    o.s_mov(EXEC, all);
    o.cmp(X_EQ_F, ZERO, SUM + 3);
    let done = o.jump(EXECZ);
    // is it in the cascade?
    o.entry(2, quad, 0x620);
    o.s_two(SHL_S, inside, cascade_s, int(4));
    o.s_two_lit(ADD_S, one_s, inside, 0x4B0);
    o.by(2, four_s, one_s);
    o.s_two_lit(ADD_S, one_s, inside, 0x50C);
    o.by(0, one_s, one_s);
    o.three(FMA, T, 0, 0, [v(X), four_s + 3, four_s]);
    o.three(FMA, T + 1, 0, 0, [v(X + 1), four_s + 3, four_s + 1]);
    o.three(FMA, T + 2, 0, 0, [v(z), one_s, four_s + 2]);
    o.three(MAX3, T + 3, 7, 0, [v(T), v(T + 1), v(T + 2)]);
    // where its probes stand, less the place: cell * STEP + FROM
    o.s_two_lit(ADD_S, one_s, inside, 0x410);
    o.by(2, four_s, one_s);
    o.s_two_lit(ADD_S, one_s, inside, 0x46C);
    o.by(0, one_s, one_s);
    o.cmp(X_GE_F, ONE, T + 3);
    let outside = o.jump(EXECZ);
    o.one_lit(MOV, T + 3, f(16.0));
    for i in 0..3 {
        o.with(FMAAK, T + i, v(T + i), T + 3, 15.5);
        o.one(FLOOR, LOW + i, v(T + i));
        o.one(FRACT, PART + i, v(T + i));
    }
    o.one(MOV, T + 1, four_s + 3);
    o.one(MOV, T + 2, one_s);
    for (i, place) in [(0, X), (1, X + 1), (2, z)] {
        let half = if i == 2 { T + 2 } else { T + 1 };
        o.two_lit(MUL, FROM + i, f(-0.96875), half);
        o.two(ADD, FROM + i, four_s + i, FROM + i);
        o.two(SUB, FROM + i, v(FROM + i), place);
    }
    for i in 0..2 { o.two_lit(MUL, STEP + i, f(0.0625), T + 1 + i); }
    o.s_mov(inside, EXEC);
    o.s_mov(corner_s, ZERO);
    let corner = o.0.len();
    // the corner's cell and its share
    o.s_two(SHR_S, one_s, corner_s, int(2));
    o.one(CVT_F_U, T, one_s);
    o.s_two_lit(BFE_S, one_s, corner_s, 0x1_0001);
    o.one(CVT_F_U, T + 1, one_s);
    o.s_two(AND_S, one_s, corner_s, int(1));
    o.one(CVT_F_U, T + 2, one_s);
    for i in 0..3 {
        o.two(ADD, T + 3 + i, v(T + i), LOW + i);
        o.two(SUB, T + i, ONE, T + i);
        o.two(SUB, T + i, v(T + i), PART + i);
    }
    o.two(MUL, T, v(T), T + 1);
    o.two(MUL, T, v(T), T + 2);
    o.three(MIN3, T + 6, 0, 0, [v(T + 3), v(T + 4), v(T + 5)]);
    o.cmp(X_LE_F, ZERO, T + 6);
    o.three(MAX3, T + 6, 0, 0, [v(T + 3), v(T + 4), v(T + 5)]);
    o.cmp_lit(X_GT_F, f(32.0), T + 6);
    o.one(CVT_F_U, T + 6, cascade_s);
    for i in 0..3 { o.with(FMAMK, T + 6, v(T + 6), T + 3 + i, 32.0); }
    o.one(CVT_U_F, T + 6, v(T + 6));
    o.entry(2, quad, 0x660);
    o.records(0, T + 7, T + 6);
    // a probe is there (no bit 29), and not one without a room where one with a room was
    o.cmp(X_NE_U, 193, T + 7);
    o.two_lit(AND, T + 8, 1 << 29, T + 7);
    o.cmp(X_EQ_U, ZERO, T + 8);
    o.three(BFE, T + 8, 0, 0, [v(T + 7), int(17), int(12)]);
    o.one_lit(MOV, T + 9, 0x1FFD);
    o.put(&[0x7C00_0000 | LT_I << 17 | (T + 7) << 9 | 193]); // v_cmp_lt_i32 vcc, -1, word: bit 31 is off
    o.two(CNDMASK, T + 8, v(T + 9), T + 8);
    o.two(MIN_U, T + 9, int(1), T + 8);
    o.two(MIN_U, T + 10, int(1), ROOM);
    o.cmp(X_LE_U, v(T + 10), T + 9);
    // from the place to the probe, and how far
    for i in 0..3 { o.three(FMA, T + 1 + i, 0, 0, [v(T + 3 + i), v(STEP + i / 2), v(FROM + i)]); }
    o.two(MUL, T + 4, v(T + 1), T + 1);
    o.two(FMAC, T + 4, v(T + 2), T + 2);
    o.two(FMAC, T + 4, v(T + 3), T + 3);
    o.one(SQRT, T + 5, v(T + 4));
    o.one(RCP, T + 6, v(T + 5));
    for i in 0..3 { o.two(MUL, T + 1 + i, v(T + 1 + i), T + 6); }
    // that direction on the probe's square of distances
    o.three(0x100 + MAX, T + 4, 3, 0, [v(T + 1), v(T + 2), 0]);
    o.three(0x100 + MIN, T + 6, 3, 0, [v(T + 1), v(T + 2), 0]);
    o.two_lit(ADD, T + 4, 0x1F80_0000, T + 4);
    o.one(RCP, T + 4, v(T + 4));
    o.two(MUL, T + 4, v(T + 6), T + 4);
    o.one_lit(MOV, T + 6, 0xBCCD_F082);
    for k in [0x3D2B_A368, 0x3DB4_962E, 0xBE7D_450E, 0x3BC9_C25A, 0x3F22_DFBE, 0x3688_7C4B] { o.with(FMAAK, T + 6, v(T + 6), T + 4, f32::from_bits(k)); }
    o.three(LT_F, VCC, 3, 0, [v(T + 1), v(T + 2), 0]);
    o.two(SUB, T + 10, ONE, T + 6);
    o.two(CNDMASK, T + 6, v(T + 6), T + 10);
    o.three(0x100 + SUB, T + 4, 2, 0, [ONE, v(T + 3), 0]);
    o.one(SQRT, T + 4, v(T + 4));
    o.two(MUL, T + 10, v(T + 4), T + 6);
    o.two(SUB, T + 4, v(T + 4), T + 10);
    o.two(SUB, T + 11, ONE, T + 10);
    o.two(SUB, T + 12, ONE, T + 4);
    o.cmp(LT_F, ZERO, T + 3);
    o.two(CNDMASK, T + 4, v(T + 4), T + 11);
    o.two(CNDMASK, T + 10, v(T + 10), T + 12);
    for i in 0..2 {
        o.two_lit(AND, T + 1 + i, 1 << 31, T + 1 + i);
        o.two(XOR, [T + 4, T + 10][i as usize], v([T + 4, T + 10][i as usize]), T + 1 + i);
    }
    o.entry(2, quad, 0x620);
    o.fixed(1, four_s, 0x6D4);
    o.one_lit(MOV, T + 1, f(5.0));
    for (i, first, bits, side) in [(0, 0, 7, T + 4), (1, 7, 10, T + 10)] {
        o.three(BFE, T + 11 + i, 0, 0, [v(T + 7), int(first), int(bits)]);
        o.one(CVT_F_U, T + 11 + i, v(T + 11 + i));
        o.with(FMAMK, T + 11 + i, v(T + 11 + i), T + 1, 10.0);
        o.two(FMAC, T + 11 + i, MINUS_FOUR, side);
        o.two(MUL, T + 11 + i, four_s + i, T + 11 + i);
    }
    // does it see the place? all four distances there have to be at least as far (a back side's are negative; the hit programs take them so)
    o.entry(3, quad, 0x10E0);
    o.put(&[0xF11C_0108, (SAMPLER >> 2) << 21 | (quad >> 2) << 16 | (T + 1) << 8 | (T + 11)]);
    o.three(MIN3, T + 1, 7, 0, [v(T + 1), v(T + 2), v(T + 3)]);
    o.three(0x100 + MIN, T + 1, 2, 0, [v(T + 1), v(T + 4), 0]);
    o.cmp(X_GE_F, v(T + 1), T + 5);
    let none = o.jump(EXECZ);
    o.two_lit(AND, T + 1, 0x1_FFFF, T + 7);
    o.entry(2, quad, 0x280);
    o.records(0xD, T + 2, T + 1);
    // the first with a room throws out those without
    o.two(MIN_U, T + 10, int(1), ROOM);
    o.cmp(GT_U, v(T + 9), T + 10);
    o.one(MOV, T + 11, ZERO);
    for i in 0..4 { o.two(CNDMASK, SUM + i, v(SUM + i), T + 11); }
    o.two(CNDMASK, ROOM, v(ROOM), T + 8);
    o.three(0x100 + MAX, T, 0, 2, [v(T), v(T), 0]);
    o.one(CVT_F_F16, T + 4, v(T + 2));
    o.two(SHR, T + 2, int(16), T + 2);
    o.one(CVT_F_F16, T + 5, v(T + 2));
    o.one(CVT_F_F16, T + 6, v(T + 3));
    for i in 0..3 { o.two(FMAC, SUM + i, v(T), T + 4 + i); }
    o.two(ADD, SUM + 3, v(T), SUM + 3);
    o.land(none);
    o.s_mov(EXEC, inside);
    o.s_two(ADD_S, corner_s, corner_s, int(1));
    o.put(&[0xBF06_0000 | int(8) << 8 | corner_s]);
    o.back(SCC0, corner);
    o.land(outside);
    o.s_two(ADD_S, cascade_s, cascade_s, int(1));
    o.put(&[0xBF06_0000 | int(5) << 8 | cascade_s]);
    o.back(SCC0, cascade);
    o.land(done);
    o.s_mov(EXEC, all);
    // no probe sees it: ask 4, then 8, 16 and 32 m further down
    o.cmp(X_EQ_F, ZERO, SUM + 3);
    let all_have = o.jump(EXECZ);
    o.s_two(SHL_S, LOWER, LOWER, int(1));
    o.one(CVT_F_U, T, LOWER);
    o.two(SUB, z, v(z), T);
    o.put(&[0xBF06_0000 | int(64) << 8 | LOWER]);
    o.back(SCC0, again);
    o.land(all_have);
    o.s_mov(EXEC, all);
    o.one(RCP, T, v(SUM + 3));
    for i in 0..3 { o.two(MUL, SUM + i, v(SUM + i), T); }
}

/// The result in `out`.. becomes the probes' light where there is one.
fn take(o: &mut Words, out: u32, mask: u32) {
    o.three(LT_F, mask, 0, 0, [ZERO, v(SUM + 3), 0]);
    for i in 0..3 { o.three(0x100 + CNDMASK, out + i, 0, 0, [v(out + i), v(SUM + i), mask]); }
}

/// What stands for the first lookup (its three words are `own`).
fn first(own: [u32; 3], s: &S) -> Vec<u32> {
    let quad = u32::from(s.window);
    let mut o = Words(Vec::with_capacity(400), quad);
    o.one(MOV, X, v(own[1] & 0xFF));
    o.one(MOV, X + 1, v(own[2] & 0xFF));
    o.put(&own);
    // what the title still needs
    let mut spare = s.free[5..].iter().map(|&r| u32::from(r));
    let scc = if s.keeps & 1 != 0 { spare.next() } else { None };
    let vcc = if s.keeps & 2 != 0 { spare.next() } else { None };
    if let Some(r) = scc { o.put(&[0x8500_0000 | r << 16 | int(0) << 8 | int(1)]); } // s_cselect
    if let Some(r) = vcc { o.s_mov(r, VCC); }
    // back from the picture's coordinates to the place: (c - shift) / scale
    o.entry(2, quad, 0x620);
    o.fixed(2, quad + 4, 0x7CC);
    o.one(RCP, T, quad + 6);
    for i in 0..2 {
        o.two(5, X + i, quad + 4 + i, X + i); // v_subrev: X - shift
        o.two(MUL, X + i, v(X + i), T);
    }
    o.fixed(0, quad + 4, CAMERA_HEIGHT);
    o.two(5, Z, quad + 4, HEIGHT);
    probes(&mut o, Z, s.free);
    take(&mut o, u32::from(s.out[0]), MASK);
    if let Some(r) = vcc { o.s_mov(VCC, r); }
    if let Some(r) = scc { o.put(&[0xBF07_0000 | int(0) << 8 | r]); } // s_cmp_lg
    o.0
}
fn second(own: [u32; 3], s: &S) -> Vec<u32> {
    let mut o = Words(own.to_vec(), 0);
    take(&mut o, u32::from(s.out[1]), MASK);
    o.0
}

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

/// `image_sample_lz v[out:out + 2], [x, y, slice]` of an array of pictures
fn fits(code: &[u8], s: &S) -> bool {
    (0..2).all(|i| word(code, s.at[i]) == 0xF09C_072A && word(code, s.at[i] + 4) >> 8 & 0xFF == u32::from(s.out[i]))
        && word(code, s.at[0] + 4) & 0xFF == word(code, s.at[1] + 4) & 0xFF
        && word(code, s.at[0] + 8) == word(code, s.at[1] + 8)
}

/// `len`: how long the title's own code is.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let Some((_, sites)) = ROWS.iter().find(|r| r.0 as usize == len && r.1.iter().all(|s| fits(code, s))) else { return false };
    for s in sites {
        for i in 0..2 {
            let at = s.at[i];
            let own = [word(code, at), word(code, at + 4), word(code, at + 8)];
            let mut words = if i == 0 { first(own, s) } else { second(own, s) };
            let to = code.len() as u32;
            words.push(branch(to + 4 * words.len() as u32, at + 12));
            code.resize(code.len() + 4 * words.len(), 0);
            put(code, to, &words);
            put(code, at, &[branch(at, to), NOP, NOP]);
        }
    }
    true
}
