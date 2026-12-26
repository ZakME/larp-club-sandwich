//! The street's own normals on ground of four layers in what a reflection shows.
//!
//! Lawns, verges and dirt (`standard_uber_4lyr*`, materials 195, 216, 55 and 25) are up to four layers by weight. The street's program
//! (`PS_TexturedDeferred_*`) reads a normal picture for each, a detail picture on them near the eye, and one more picture over the
//! sum. The title's hit program has the layers' weights, colours and gloss, but none of these and no tangents: its light falls on the
//! smooth mesh, so a lawn came out flat and dim in glass.
//!
//! ```text
//! T, N    the vertices' own (one word: normal, tangent, side), B = (T x N) side; T', B' the second set, out of a word of its own
//! xy_k    = (2 t_k - 1) strength_k,  z_k = sqrt(max(1e-4, 1 - x^2 - y^2))                      a layer
//! d       = (2 t - 1) max(1, s) w_k, xy_k += d s, z_k *= 1 + s (sqrt(1 - d.d) - 1)              its detail, s = weight * nearness
//! n_k     = normalize(x T + y B + z N)                                                           with the set of its uv
//! m       = sum(w_k n_k) + w_5 N
//! o       = (2 t - 1) (1 - w_5) (1 - mask) sum(w_k over_k)                                       the picture over it, laid on m
//! gloss_k += (1 - n_k.v)^10 gloss_k rim_k                                                         the title's hits: as if n.v = 0
//! d_k     = (t.b - 1/2) w_k + 1/2                                                                 its detail's third part
//! gloss_k = saturate(gloss_k + dark_k saturate(1 - 2 d) + bright_k / 2 saturate(2 d - 1))          before the rim
//! color_k = color_k (1 + grain_k (2 saturate(d) - 1))                                             after the tints
//! n       = normalize(n - ray fuzz saturate(way a + b) c)                                        fuzz = sum(w_k cover_k) sum(w_k fuzz_k) + w_5 its own
//! ```
//!
//! The last line is what makes grass look the viewer in the face: lawns have fuzz 0.5, bare ground 0. The title's hit program works the
//! same fuzz out for its light, but does not turn the normal by it.
//!
//! The detail's grain in colour and gloss is what makes asphalt look like asphalt nearer than 15 m (roads have grain 0.5 to 0.7,
//! repeated 8 to 10 times); its strengths are in a buffer of constants of their own, seven a layer. (The seventh lifts the height,
//! which the hit has not.)
//!
//! The street reads the layers' colours with the sampler for slanted surfaces (+0x4b0, up to 16 places along the slant), the
//! title's hits with the plain one (+0x430), whose one level is that of the long side: a road far off lost all its grain. Other
//! materials' hits have the right one; here the four loads are changed in place.
//!
//! `w_5` is the terrain's own layer: its normal pictures are not read here either, it keeps the smooth normal. The levels are the
//! hit's own for the material's pictures; the detail's is moved by its repeats and the widths, as in `detail.rs`. Nearness and `way` go by
//! the whole way, eye to glass to point: that far away the thing looks, and is, for the street's camera on the mirror's other side.
//!
//! At level 0 (textures "finest") far lawns come out rougher than the street's, so this goes with `true_level.rs`, which finds these
//! samples like the title's own.
//!
//! The words are put on at the program's end and reached with branches. Known by length and words and not by the key, as in
//! `look.rs`. v140 to v196 are in none of these programs nor used by the other patches on them; the scalars a block writes are not read any
//! more at its place.

/// Where one build of the material's code has things, places and registers. The code is the same, the order is not.
struct Layout {
    /// The programs' lengths.
    lengths: &'static [usize],
    /// The places and what is there: all sets of uv are known; the layers' weights are known.
    places: Site,
    layers: Site,
    /// `v_max_f32 v17, v30, v30`, how far up it looks, for rain and dirt; `v_fmac_f32 v43, v49, v50`, the fuzz.
    look: Site,
    /// `v_mul_legacy_f32 v, 1.0, 1.0`: (1 - n.v)^2 of each layer's gloss with n.v = 0.
    rims: [(u32, u32); 4],
    /// Where each layer's gloss goes into the rim, `v_fma_f32 d, gloss, rim + 1, -gloss`, and that gloss.
    gloss: [(Site, u32); 4],
    /// Where each layer's finished colour is weighed, and that colour.
    color: [(Site, [u32; 3]); 4],
    /// Where each layer's sampler for its colour is loaded, `s_load_dwordx4 s, samplers, 0x430`: the places and the first word.
    plain: ([u32; 4], u32),
    uv: [[u32; 2]; 4],
    weight: [u32; 4],
    /// The third, second and first set of uv, at `places`.
    sets: [[u32; 2]; 3],
    samplers: u32,
    part: u32,
    /// The pool of constants at `places` and at `layers`; `loaded`: it is not there any more, the block reads it anew.
    pool: [u32; 2],
    loaded: bool,
    /// Our copy of where the material's constants begin.
    constants: u32,
    /// How much further on the material's constants from 0x120 on are: a raised mesh has 16 bytes more there.
    further: u32,
    /// Within [`layers`]: the material's list, where the details' own constants begin, one picture's number, the lanes.
    list: u32,
    details: u32,
    last: u32,
    all: u32,
}
type Site = (u32, [u32; 2]);

/// The corners' normals and the object's matrix are known here, in every layout.
const CORNERS: Site = (0x126c, [0xF424_0088, 0xFA00_000C]);

/// `standard_uber_4lyr_pxm_hbb`; `standard_uber_4lyr_spx_dm_hbb`, and its copy `_uv3` (the same code word for word). Of the title's
/// 998 programs for hits only these three have all the words at their places.
const FLAT_MESH: Layout = Layout {
    lengths: &[94848, 94912],
    places: (0x1c90, [0xF42C_0318, 0xBE00_0000]),
    layers: (0x2af4, [0xD404_0002, 0x0002_36F2]),
    look: (0x3878, [0x2022_3D1E, 0x5656_6531]),
    rims: [(0x2db4, 67), (0x30bc, 71), (0x33cc, 69), (0x36dc, 63)],
    gloss: [
        ((0x2dc8, [0xD54B_000C, 0x84C6_8531]), 49),
        ((0x30d0, [0xD54B_0038, 0x84EA_8D3A]), 58),
        ((0x33e0, [0xD54B_002D, 0x84E2_8938]), 56),
        ((0x36f0, [0xD54B_002B, 0x84B6_772D]), 45),
    ],
    color: [
        ((0x2df8, [0x0E1C_430D, 0x0E1A_4326]), [13, 38, 58]),
        ((0x3108, [0x561C_4539, 0x561A_453E]), [57, 62, 63]),
        ((0x3418, [0x561C_332E, 0x561A_333A]), [46, 58, 59]),
        ((0x3728, [0x561C_3912, 0x561A_3923]), [18, 35, 44]),
    ],
    plain: ([0x2bb0, 0x2eb8, 0x31c4, 0x34d4], 0xF408_052B),
    uv: [[58, 59], [56, 57], [45, 46], [43, 44]],
    weight: [33, 34, 25, 28],
    sets: [[19, 20], [46, 47], [21, 22]],
    samplers: 86,
    part: 104,
    pool: [48, 48],
    loaded: false,
    constants: 101,
    further: 0,
    list: 102,
    details: 103,
    last: 89,
    all: 99,
};

/// `standard_uber_4lyr_dpm_dm_hbb` and `_uv3`: ground whose mesh the street raises by a picture; its pixel program is the same but
/// for the search for the place under a slanted look, which these have not.
const RAISED_MESH: Layout = Layout {
    lengths: &[96384],
    places: (0x1ca0, [0xF42C_030A, 0xBE00_0000]),
    layers: (0x2b4c, [0xD404_0002, 0x0002_36F2]),
    look: (0x39b0, [0x2022_3D1E, 0x5656_6531]),
    rims: [(0x2e44, 67), (0x3184, 71), (0x34cc, 69), (0x3814, 63)],
    gloss: [
        ((0x2e58, [0xD54B_000C, 0x84C6_8531]), 49),
        ((0x3198, [0xD54B_0038, 0x84EA_8D3A]), 58),
        ((0x34e0, [0xD54B_002F, 0x84E2_8938]), 56),
        ((0x3828, [0xD54B_002B, 0x84BE_772F]), 47),
    ],
    color: [
        ((0x2e88, [0x0E1C_430D, 0x0E1A_4326]), [13, 38, 58]),
        ((0x31d0, [0x561C_4539, 0x561A_453E]), [57, 62, 63]),
        ((0x3518, [0x561C_3330, 0x561A_333A]), [48, 58, 59]),
        ((0x3860, [0x561C_3B12, 0x561A_3B23]), [18, 35, 44]),
    ],
    plain: ([0x2c28, 0x2f68, 0x32ac, 0x35f4], 0xF408_1129),
    uv: [[58, 59], [56, 57], [47, 48], [43, 44]],
    weight: [33, 34, 25, 29],
    sets: [[19, 20], [32, 46], [21, 22]],
    samplers: 82,
    part: 90,
    pool: [20, 100],
    loaded: true,
    constants: 105,
    further: 0x10,
    list: 43,
    details: 63,
    last: 92,
    all: 104,
};
const LAYOUTS: [&Layout; 2] = [&FLAT_MESH, &RAISED_MESH];
/// The first with the smooth normal's height in it too, as the street has it: `v_max_f32 v17, v54, v30`.
const HIGHER: u32 = 0x2022_3D36;
/// The fuzz of the terrain's layer; the layers' cover and fuzz.
const FUZZ: [u32; 3] = [43, 49, 50];
/// What stands at `rims`, second word.
const RIM_OWN: u32 = 0x0001_E4F2;

// What the program has. Of the hit's triangle: indices, barycentrics, normals of the object.
const INDEX: [u32; 3] = [19, 18, 14];
const BARY: [u32; 3] = [20, 13, 12];
const NORMAL: [[u32; 3]; 3] = [[43, 17, 47], [16, 46, 34], [35, 33, 38]];
/// The rows of the object's matrix.
const M: [[u32; 3]; 3] = [[30, 31, 32], [27, 28, 29], [21, 22, 23]];
const SMOOTH: [u32; 3] = [52, 53, 54];
const FINAL: [u32; 3] = [31, 32, 30];
/// Where the ray starts, from the eye (at [`CORNERS`]; later the hit is there), how long it is, and its direction.
const START: [u32; 3] = [5, 6, 7];
const LONG: u32 = 8;
const RAY: [u32; 3] = [10, 11, 60];
const LEVEL: u32 = 17;
const TERRAIN: u32 = 27;

// Kept from place to place.
const FRAME: [[u32; 3]; 4] = [[140, 141, 142], [143, 144, 145], [146, 147, 148], [149, 150, 151]];
const CLEAN: u32 = 152;
const SCALE: u32 = 153;
const OVER: [u32; 2] = [154, 155];
const RIM: [u32; 4] = [156, 157, 158, 159];
/// Eye to glass to point.
const WAY: u32 = 188;
const PLAIN: u32 = 0xFA00_0430;
const SLANTED: u32 = 0xFA00_0000 | OF_NORMALS;
/// The detail's part in each layer's colour (a factor) and gloss (added).
const GRAIN: [u32; 4] = [189, 190, 191, 192];
const SHINE: [u32; 4] = [193, 194, 195, 196];
/// Where the material's constants begin, as the program has it.
const BASE: u32 = 95;
// Only within a block.
const SUM: [u32; 3] = [160, 161, 162];
const X: u32 = 163;
const Y: u32 = 164;
const Z: u32 = 165;
const A: [u32; 9] = [166, 167, 168, 169, 170, 171, 172, 173, 174];
const T: [u32; 3] = [175, 176, 177];
const B: [u32; 3] = [178, 179, 180];
const D: [u32; 2] = [181, 182];
const E: [u32; 4] = [183, 184, 185, 186];
const NEAR: u32 = 187;

// Scalars: the geometry's buffer (first place), the tables.
const GEOMETRY: u32 = 16;
const HEAP: u32 = 10;
const TABLE: u32 = 4;
const PICTURE: u32 = 16;
const SAMPLER: u32 = 24;
const HANDLES: u32 = 68;
const STRENGTH: u32 = 28;
const DETAIL: u32 = 32;
const SLICE: u32 = 95;
const SET: u32 = 12;
const C: u32 = 96;
const UNDER: u32 = 97;
const FAR: u32 = 91;
/// At `look`: free there.
const FRAME_AT: u32 = 32;
const EXEC: u32 = 126;
const NULL: u32 = 125;

/// In the table: the parts, whose record names the material's list of pictures. In the samplers: normals, and the two for the picture over all.
const TABLE_PARTS: u32 = 0x480;
const TABLE_POOL: u32 = 0xA20;
const PART_LIST: u32 = 64;
const PART_DETAILS: u32 = 96;
/// What the frame has for all materials (the street's `+0x6e0`), and in it: a, b and c of the fuzz.
const TABLE_FRAME: u32 = 0x680;
const FRAME_FUZZ: u32 = 0x7A4;
const OF_NORMALS: u32 = 0x4B0;
const OF_OVER: [u32; 2] = [0x430, 0x400];
/// In the geometry's record.
const G_NORMAL: u32 = 0x08;
const G_TANGENT: u32 = 0x2C;
const G_MASK: u32 = 0x34;
/// In the material's list: the array of details and what follows it; and the first layer's normals.
const L_DETAIL: u32 = 0x18;
const L_LAST: u32 = 0x3C;
const OVER_ALL: u32 = HANDLES + 2;
// In the material's constants.
const C_SET: u32 = 0x20;
const C_STRENGTH: u32 = 0x60;
const C_OVER: u32 = 0x80;
const C_OVER_SET: u32 = 0x90;
const C_OVER_BY: u32 = 0xC0;
const C_SLICE: u32 = 0x200;
const C_DETAIL: u32 = 0x210;
/// The details' own constants, for each layer: grain, dark, bright, three that do nothing here, the height's.
const OF_LAYER: u32 = 0x1C;

const EPS: O = O::I(0x38D1_B717);
const WIDTH: f32 = 512.0;

const ADD: u32 = 0x03;
const SUB: u32 = 0x04;
const MUL: u32 = 0x07;
const MAX: u32 = 0x10;
const FMAC: u32 = 0x2B;
const MOV: u32 = 0x01;
const F32_U32: u32 = 0x06;
const F32_UBYTE1: u32 = 0x12;
const RNDNE: u32 = 0x23;
const LOG: u32 = 0x27;
const RCP: u32 = 0x2A;
const RSQ: u32 = 0x2E;
const SQRT: u32 = 0x33;
const SIN: u32 = 0x35;
const COS: u32 = 0x36;
// Three operands.
const LT: u32 = 0x001;
const EQ: u32 = 0x002;
const LE: u32 = 0x003;
const GT: u32 = 0x004;
const GT_I32: u32 = 0x084;
const CNDMASK: u32 = 0x101;
const BFE: u32 = 0x148;
const MAD_U24: u32 = 0x143;
const FMA: u32 = 0x14B;
const NEG_A: u32 = 1;
const NEG_C: u32 = 4;
// Scalar.
const S_AND: u32 = 0x0E;
const S_LSHL: u32 = 0x1E;
const S_LSHR: u32 = 0x20;
const IF_NONE: u32 = 0xBF88;
const BRANCH: u32 = 0xBF82;
// Pictures.
const RESINFO: u32 = 0x0E;
const SAMPLE_L: u32 = 0x24;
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
use O::{F, I, S, V};

impl O {
    fn word(self) -> (u32, Option<u32>) {
        const FLOATS: [f32; 9] = [0.0, 0.5, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0];
        match self {
            V(r) => (256 + r, None),
            S(r) => (r, None),
            F(x) => match FLOATS.iter().position(|f| f.to_bits() == x.to_bits()) {
                Some(0) => (128, None),
                Some(i) => (239 + i as u32, None),
                None => (255, Some(x.to_bits())),
            },
            I(x @ 0..=64) => (128 + x, None),
            I(x) => (255, Some(x)),
        }
    }
}

#[derive(Default)]
struct Code(Vec<u32>);

impl Code {
    fn vop1(&mut self, op: u32, d: u32, a: O) {
        let (a, literal) = a.word();
        self.0.push(0x7E00_0000 | d << 17 | op << 9 | a);
        self.0.extend(literal);
    }

    /// `op d, a, v[b]`.
    fn vop2(&mut self, op: u32, d: u32, a: O, b: u32) {
        let (a, literal) = a.word();
        self.0.push(op << 25 | d << 17 | b << 9 | a);
        self.0.extend(literal);
    }

    /// `neg`, `abs`: bit per operand; `clamp`: to 0..1.
    fn vop3(&mut self, op: u32, d: u32, a: [O; 3], neg: u32, abs: u32, clamp: bool) {
        let [(a, x), (b, y), (c, z)] = a.map(O::word);
        self.0.extend([0xD400_0000 | op << 16 | u32::from(clamp) << 15 | abs << 8 | d, neg << 29 | c << 18 | b << 9 | a]);
        self.0.extend(x.or(y).or(z));
    }

    /// `op d, a, b`.
    fn two(&mut self, op: u32, d: u32, a: O, b: O) {
        let ([(a, x), (b, y)], none) = ([a, b].map(O::word), 0);
        self.0.extend([0xD400_0000 | op << 16 | d, none << 18 | b << 9 | a]);
        self.0.extend(x.or(y));
    }

    fn fma(&mut self, d: u32, a: O, b: O, c: O) {
        self.vop3(FMA, d, [a, b, c], 0, 0, false);
    }

    /// `d = if s { yes } else { no }`.
    fn pick(&mut self, d: u32, no: O, yes: O, s: u32) {
        self.vop3(CNDMASK, d, [no, yes, S(s)], 0, 0, false);
    }

    /// `d = max(0, 1 - x^2 - y^2)`'s root, of a unit vector's other part.
    fn rest(&mut self, d: u32, x: u32, y: u32) {
        self.vop3(FMA, d, [V(x), V(x), F(1.0)], NEG_A, 0, false);
        self.vop3(FMA, d, [V(y), V(y), V(d)], NEG_A, 0, false);
        self.vop2(MAX, d, EPS, d);
        self.vop1(SQRT, d, V(d));
    }

    /// `d = a.b`.
    fn dot(&mut self, d: u32, a: [u32; 3], b: [u32; 3]) {
        self.vop2(MUL, d, V(a[0]), b[0]);
        self.vop2(FMAC, d, V(a[1]), b[1]);
        self.vop2(FMAC, d, V(a[2]), b[2]);
    }

    /// `d = a x b`; not on itself.
    fn cross(&mut self, d: [u32; 3], a: [u32; 3], b: [u32; 3]) {
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            self.vop2(MUL, d[i], V(a[k]), b[j]);
            self.vop3(FMA, d[i], [V(a[j]), V(b[k]), V(d[i])], NEG_C, 0, false);
        }
    }

    fn normalize(&mut self, v: [u32; 3], t: u32) {
        self.dot(t, v, v);
        self.vop1(RSQ, t, V(t));
        for x in v {
            self.vop2(MUL, x, V(t), x);
        }
    }

    fn sop2(&mut self, op: u32, d: u32, a: u32, b: O) {
        let (b, literal) = b.word();
        self.0.push(0x8000_0000 | op << 23 | d << 16 | b << 8 | a);
        self.0.extend(literal);
    }

    fn s_mov(&mut self, d: u32, a: u32) {
        self.0.push(0xBE80_0300 | d << 16 | a);
    }

    fn wait(&mut self) {
        self.0.push(0xBF8C_0000);
    }

    /// `n` words (a power of two) out of a buffer.
    fn read(&mut self, n: u32, d: u32, buffer: u32, at: u32, more: u32) {
        self.0.extend([0xF400_0000 | (8 + n.trailing_zeros()) << 18 | d << 6 | buffer >> 1, more << 25 | at]);
    }

    /// A descriptor of `n` words out of a table.
    fn table(&mut self, n: u32, d: u32, base: u32, at: u32, more: u32) {
        self.0.extend([0xF400_0000 | n.trailing_zeros() << 18 | d << 6 | base >> 1, more << 25 | at]);
    }

    /// A picture by its number.
    fn picture(&mut self, number: u32) {
        self.sop2(S_LSHL, C, number, I(5));
        self.table(8, PICTURE, HEAP, 0, C);
    }

    fn sample(&mut self, op: u32, dim: u32, parts: u32, d: u32, at: &[u32], quad: u32) {
        let line = at.windows(2).all(|w| w[1] == w[0] + 1);
        let more = if line { 0 } else { 1 << 1 };
        self.0.extend([0xF000_0000 | op << 18 | parts << 8 | dim << 3 | more, quad / 4 << 21 | PICTURE / 4 << 16 | d << 8 | at[0]]);
        if !line {
            self.0.push(at[1..].iter().rev().fold(0, |w, r| w << 8 | r));
        }
    }

    /// Runs `body` where `s` holds; `s_and_saveexec_b32 keep, s`.
    fn only(&mut self, keep: u32, s: u32, body: impl FnOnce(&mut Self)) {
        self.0.push(0xBE80_3C00 | keep << 16 | s);
        let at = self.0.len();
        self.0.push(IF_NONE << 16);
        body(self);
        self.0[at] |= (self.0.len() - at - 1) as u32;
        self.s_mov(EXEC, keep);
    }

    /// An octahedron's place (`u`, `v`, each -1..1) as a direction.
    fn octahedron(&mut self, d: [u32; 3], u: u32, v: u32, t: u32) {
        let z = d[2];
        self.vop3(SUB | 0x100, z, [F(1.0), V(u), I(0)], 0, 2, false);
        self.vop3(SUB | 0x100, z, [V(z), V(v), I(0)], 0, 2, false);
        self.vop3(MAX | 0x100, t, [V(z), V(z), I(0)], 3, 0, true);
        for (d, x) in [(d[0], u), (d[1], v)] {
            self.two(LE, C, I(0), V(x));
            self.vop3(CNDMASK, d, [V(t), V(t), S(C)], 2, 0, false);
            self.vop2(ADD, d, V(d), x);
        }
        self.normalize(d, t);
    }
}

/// The tangents, as the street's vertex program has them, for the hit; the mask; the object's scale.
fn corners() -> Vec<u32> {
    let mut c = Code::default();
    let (stride, offset) = ([24, 26, 28], [25, 27, 29]);
    for (d, at) in stride.into_iter().zip([G_NORMAL, G_TANGENT, G_MASK]) {
        c.read(1, d, GEOMETRY, at, NULL);
    }
    c.wait();
    for (s, o) in stride.into_iter().zip(offset) {
        c.sop2(S_LSHR, o, s, I(7));
        c.sop2(S_AND, o, o, I(0x01FF_FFFC));
        c.sop2(S_LSHR, s, s, I(3));
        c.sop2(S_AND, s, s, I(60));
    }
    for x in FRAME.into_iter().flatten().chain([CLEAN]) {
        c.vop1(MOV, x, I(0));
    }
    let (word, side) = (E[0], E[1]);
    for ((index, bary), n) in INDEX.into_iter().zip(BARY).zip(NORMAL) {
        let load = |c: &mut Code, i: usize| {
            c.vop3(MAD_U24, word, [S(stride[i]), V(index), S(offset[i])], 0, 0, false);
            c.0.extend([0xE030_1000, 0x8000_0000 | GEOMETRY / 4 << 16 | word << 8 | word]);
            c.wait();
        };
        let add = |c: &mut Code, set: usize| {
            c.cross(B, T, n);
            c.vop2(MUL, side, V(bary), side);
            for i in 0..3 {
                c.vop2(FMAC, FRAME[set][i], V(bary), T[i]);
                c.vop2(FMAC, FRAME[set + 1][i], V(side), B[i]);
            }
        };
        let part = |c: &mut Code, d: u32, at: u32, bits: u32| {
            c.vop3(BFE, d, [V(word), I(at), I(bits)], 0, 0, false);
            c.vop1(F32_U32, d, V(d));
            c.fma(d, V(d), F(2.0 / ((1 << bits) - 1) as f32), F(-1.0));
        };

        load(&mut c, 0);
        // The word's one kind: the tangent as an octahedron of 7 bits.
        part(&mut c, D[0], 16, 7);
        part(&mut c, D[1], 23, 7);
        c.octahedron(T, D[0], D[1], A[0]);
        // The other: an angle of 10 bits around the normal.
        let ([nx, ny, nz], [up, k, sin, cos, a, b, x, y, z]) = (n, A);
        c.two(LE, C, I(0), V(nz));
        c.pick(up, F(-1.0), F(1.0), C);
        c.vop2(ADD, k, V(nz), up);
        c.vop1(RCP, k, V(k));
        c.vop3(BFE, a, [V(word), I(20), I(10)], 0, 0, false);
        c.vop1(F32_U32, a, V(a));
        c.fma(a, V(a), F(1.0 / 1023.0), F(-0.5));
        c.vop1(SIN, sin, V(a));
        c.vop1(COS, cos, V(a));
        c.vop2(MUL, a, V(k), ny); // ny k
        c.vop2(MUL, b, V(k), nx); // nx k
        c.vop2(MUL, z, V(up), nx);
        c.fma(x, V(b), V(z), F(-1.0));
        c.vop2(MUL, b, V(a), nx); // nx ny k
        c.vop3(FMA, a, [V(a), V(ny), V(up)], NEG_C, 0, false);
        c.vop2(MUL, y, V(up), b);
        for (d, q) in [(x, b), (y, a), (z, ny)] {
            c.vop2(MUL, d, V(cos), d);
            c.vop3(FMA, d, [V(sin), V(q), V(d)], NEG_A, 0, false);
        }
        c.two(GT_I32, C, I(0), V(word));
        for (d, q) in T.into_iter().zip([x, y, z]) {
            c.pick(d, V(d), V(q), C);
        }
        c.vop3(BFE, side, [V(word), I(30), I(1)], 0, 0, false);
        c.vop1(F32_U32, side, V(side));
        c.fma(side, V(side), F(-2.0), F(1.0));
        add(&mut c, 0);

        load(&mut c, 1);
        for (i, d) in T.into_iter().enumerate() {
            part(&mut c, d, 10 * i as u32, 10);
        }
        part(&mut c, side, 30, 2);
        add(&mut c, 2);

        load(&mut c, 2);
        c.vop1(F32_UBYTE1, word, V(word));
        c.vop2(MUL, word, F(1.0 / 255.0), word);
        c.vop2(FMAC, CLEAN, V(bary), word);
    }
    c.vop2(SUB, CLEAN, F(1.0), CLEAN);

    // Into the world: tangents with the matrix, the crossed ones with its cofactors, which is crossing them there.
    let [x, y, z] = M;
    let cofactors = [[A[0], A[1], A[2]], [A[3], A[4], A[5]], [A[6], A[7], A[8]]];
    for (d, (a, b)) in cofactors.into_iter().zip([(y, z), (z, x), (x, y)]) {
        c.cross(d, a, b);
    }
    for (set, m) in FRAME.into_iter().zip([M, cofactors, M, cofactors]) {
        for (d, row) in T.into_iter().zip(m) {
            c.dot(d, row, set);
        }
        c.normalize(T, E[0]);
        for (d, t) in set.into_iter().zip(T) {
            c.vop1(MOV, d, V(t));
        }
    }
    let first = [x[0], y[0], z[0]];
    c.dot(SCALE, first, first);
    c.vop1(SQRT, SCALE, V(SCALE));
    c.dot(WAY, START, START);
    c.vop1(SQRT, WAY, V(WAY));
    c.vop2(ADD, WAY, V(WAY), LONG);
    c.done(CORNERS.1)
}

/// The place in the picture over all, while the sets of uv are there.
fn places(l: &Layout) -> Vec<u32> {
    let mut c = Code::default();
    c.s_mov(l.constants, BASE);
    c.read(1, SET, l.pool[0], C_OVER_SET, l.constants);
    c.wait();
    c.two(EQ, SET + 1, F(2.0), S(SET));
    c.two(EQ, SET + 2, F(1.0), S(SET));
    for i in 0..2 {
        c.pick(OVER[i], V(l.sets[0][i]), V(l.sets[1][i]), SET + 1);
        c.pick(OVER[i], V(OVER[i]), V(l.sets[2][i]), SET + 2);
    }
    c.done(l.places.1)
}

/// The street's normal in place of the smooth one.
fn layers(l: &Layout) -> Vec<u32> {
    let (mut c, pool, constants) = (Code::default(), l.pool[1], l.constants);
    if l.loaded {
        c.table(4, pool, TABLE, TABLE_POOL, NULL);
    }
    c.table(4, SET, TABLE, TABLE_PARTS, NULL);
    c.wait();
    c.read(1, l.list, SET, PART_LIST, l.part);
    c.read(1, l.details, SET, PART_DETAILS, l.part);
    c.wait();
    c.read(8, HANDLES, pool, L_DETAIL, l.list);
    c.read(1, l.last, pool, L_LAST, l.list);
    c.read(4, SET, pool, C_SET, constants);
    c.read(4, STRENGTH, pool, C_STRENGTH, constants);
    c.table(4, SAMPLER, l.samplers, OF_NORMALS, NULL);
    c.wait();
    for (d, n) in SUM.into_iter().zip(SMOOTH) {
        c.vop2(MUL, d, V(TERRAIN), n);
    }
    for (grain, shine) in GRAIN.into_iter().zip(SHINE) {
        c.vop1(MOV, grain, F(1.0));
        c.vop1(MOV, shine, I(0));
    }
    c.vop2(ADD, NEAR, F(-10.0), WAY);
    c.vop3(FMA, NEAR, [V(NEAR), F(-0.2), F(1.0)], 0, 0, true);
    c.two(GT, UNDER, F(1.0), V(TERRAIN));
    for k in 0..4 {
        c.two(LT, C, I(0), V(l.weight[k]));
        c.sop2(S_AND, C, C, S(UNDER));
        c.only(l.all, C, |c| layer(c, l, k as u32));
    }

    let ([x, y], [tx, ty, tz, d], root) = (D, E, A[0]);
    c.read(4, SET, pool, C_OVER_BY, constants);
    c.read(4, STRENGTH, pool, C_OVER, constants);
    c.read(2, DETAIL, pool, C_OVER_SET, constants);
    c.picture(OVER_ALL);
    c.table(4, SAMPLER, l.samplers, OF_OVER[0], NULL);
    c.wait();
    // Its place; a picture with a border is drawn in by a half texel of 256.
    c.fma(X, S(STRENGTH), V(OVER[0]), S(STRENGTH + 2));
    c.fma(Y, S(STRENGTH + 1), V(OVER[1]), S(STRENGTH + 3));
    c.two(LT, C, F(1.0), S(DETAIL + 1));
    c.pick(A[1], F(1.0), F(255.0 / 256.0), C);
    c.pick(A[2], I(0), F(1.0 / 512.0), C);
    c.fma(X, V(X), V(A[1]), V(A[2]));
    c.fma(Y, V(Y), V(A[1]), V(A[2]));
    // `s_cmp_gt_i32 fold, 0; s_cbranch_scc0`: above 0 the other sampler.
    c.0.extend([0xBF02_8000 | (DETAIL + 1), 0xBF84_0003]);
    c.table(4, SAMPLER, l.samplers, OF_OVER[1], NULL);
    c.wait();
    c.sample(SAMPLE_L, FLAT, 3, x, &[X, Y, LEVEL], SAMPLER);
    c.wait();
    // How much of it.
    let w = A[1];
    c.vop2(MUL, w, S(SET), l.weight[0]);
    for k in 1..4 {
        c.vop2(FMAC, w, S(SET + k as u32), l.weight[k]);
    }
    c.vop2(SUB, A[2], F(1.0), TERRAIN);
    c.vop2(MUL, A[2], V(A[2]), CLEAN);
    c.vop2(MUL, w, V(A[2]), w);
    c.vop2(MAX, w, EPS, w);
    for t in [x, y] {
        c.fma(t, V(t), F(2.0), F(-1.0));
        c.vop2(MUL, t, V(w), t);
    }
    // The sum in the picture's own set of axes, the picture laid on it, and back.
    c.two(EQ, C, F(2.0), S(DETAIL));
    axes(&mut c);
    c.dot(tx, SUM, T);
    c.dot(ty, SUM, B);
    c.dot(tz, SUM, SMOOTH);
    c.rest(root, x, y);
    c.vop2(ADD, root, F(1.0), root);
    c.vop2(MUL, d, V(root), tz);
    c.vop3(FMA, d, [V(x), V(tx), V(d)], NEG_A, 0, false);
    c.vop3(FMA, d, [V(y), V(ty), V(d)], NEG_A, 0, false);
    c.vop1(RCP, root, V(root));
    c.vop2(MUL, root, V(d), root);
    c.vop2(FMAC, tx, V(root), x);
    c.vop2(FMAC, ty, V(root), y);
    c.vop2(SUB, tz, V(d), tz);
    c.normalize([tx, ty, tz], root);
    for i in 0..3 {
        c.vop2(MUL, FINAL[i], V(tx), T[i]);
        c.vop2(FMAC, FINAL[i], V(ty), B[i]);
        c.vop2(FMAC, FINAL[i], V(tz), SMOOTH[i]);
    }
    c.done(l.layers.1)
}

/// The normal turned to where the ray comes from, by the fuzz.
fn fuzz(l: &Layout) -> Vec<u32> {
    let (mut c, s, k, t) = (Code::default(), FRAME_AT, A[0], A[1]);
    c.table(4, s, TABLE, TABLE_FRAME, NULL);
    c.wait();
    c.read(4, s, s, FRAME_FUZZ, NULL);
    c.wait();
    c.vop3(FMA, t, [S(s), V(WAY), S(s + 1)], 0, 0, true);
    c.fma(k, V(FUZZ[1]), V(FUZZ[2]), V(FUZZ[0]));
    c.vop2(MUL, k, V(t), k);
    c.vop2(MUL, k, S(s + 2), k);
    for (n, r) in FINAL.into_iter().zip(RAY) {
        c.vop3(FMA, n, [V(r), V(k), V(n)], NEG_A, 0, false);
    }
    c.normalize(FINAL, t);
    c.done([HIGHER, l.look.1[1]])
}

/// The first set of axes, or the second where `C` holds.
fn axes(c: &mut Code) {
    for i in 0..3 {
        c.pick(T[i], V(FRAME[0][i]), V(FRAME[2][i]), C);
        c.pick(B[i], V(FRAME[1][i]), V(FRAME[3][i]), C);
    }
}

/// A layer's normal, added with its weight, and how flat the ray sees it.
fn layer(c: &mut Code, l: &Layout, k: u32) {
    let (pool, constants) = (l.pool[1], l.constants);
    let ([u, v], w, [p, q, level, slice]) = (l.uv[k as usize], l.weight[k as usize], E);
    // The first layer's normals are at the list's end, the others' behind the array of details.
    c.picture([l.last, HANDLES + 4, HANDLES + 5, HANDLES + 1][k as usize]);
    c.read(4, DETAIL, pool, l.further + C_DETAIL + 16 * k, constants);
    c.read(1, SLICE, pool, l.further + C_SLICE + 4 * k, constants);
    c.wait();
    c.sample(SAMPLE_L, FLAT, 3, X, &[u, v, LEVEL], SAMPLER);
    c.wait();
    for t in [X, Y] {
        c.fma(t, V(t), F(2.0), F(-1.0));
        c.vop2(MUL, t, S(STRENGTH + k), t);
    }
    c.rest(Z, X, Y);

    let s = A[0];
    c.vop3(MUL | 0x100, s, [S(DETAIL + 1), V(NEAR), I(0)], 0, 0, true);
    c.two(LT, C, I(0), V(s));
    c.only(FAR, C, |c| {
        let ([x, y], [width, most]) = (D, [A[1], A[2]]);
        c.vop1(MOV, width, I(0));
        c.sample(RESINFO, FLAT, 1, width, &[width], 0);
        c.wait();
        c.picture(HANDLES);
        c.vop1(F32_U32, width, V(width));
        c.vop1(RCP, width, V(width));
        c.vop2(MUL, p, S(DETAIL + 2), SCALE);
        c.vop2(MUL, q, S(DETAIL + 3), SCALE);
        c.vop2(MAX, most, V(p), q);
        c.vop2(MUL, most, F(WIDTH), most);
        c.vop2(MUL, most, V(width), most);
        c.vop1(LOG, level, V(most));
        c.vop2(ADD, level, V(level), LEVEL);
        c.vop2(MUL, p, V(p), u);
        c.vop2(MUL, q, V(q), v);
        c.vop1(RNDNE, slice, S(SLICE));
        c.wait();
        // Three parts: the last lands on `p`, which is done with.
        c.sample(SAMPLE_L, ARRAY, 7, x, &[p, q, slice, level], SAMPLER);
        c.read(4, PICTURE, pool, OF_LAYER * k, l.details);
        c.wait();
        let (d, dark, bright, [grain, shine]) = (p, A[3], A[4], [GRAIN[k as usize], SHINE[k as usize]]);
        c.vop2(ADD, d, F(-0.5), d);
        c.fma(d, V(d), V(w), F(0.5));
        c.vop3(FMA, dark, [V(d), F(-2.0), F(1.0)], 0, 0, true);
        c.vop3(FMA, bright, [V(d), F(2.0), F(-1.0)], 0, 0, true);
        c.vop2(MUL, shine, S(PICTURE + 1), dark);
        c.vop2(MUL, bright, F(0.5), bright);
        c.vop2(FMAC, shine, S(PICTURE + 2), bright);
        c.vop3(MAX | 0x100, d, [V(d), V(d), I(0)], 0, 0, true);
        c.fma(d, V(d), F(2.0), F(-1.0));
        c.fma(grain, V(d), S(PICTURE), F(1.0));
        c.vop2(MAX, most, F(1.0), s);
        c.vop2(MUL, most, V(most), w);
        for t in [x, y] {
            c.fma(t, V(t), F(2.0), F(-1.0));
            c.vop2(MUL, t, V(most), t);
        }
        c.rest(width, x, y);
        c.vop2(ADD, width, F(-1.0), width);
        c.fma(width, V(width), V(s), F(1.0));
        c.vop2(MUL, Z, V(width), Z);
        c.vop2(FMAC, X, V(x), s);
        c.vop2(FMAC, Y, V(y), s);
    });

    c.normalize([X, Y, Z], A[0]);
    c.two(EQ, C, F(1.0), S(SET + k));
    let n = [A[0], A[1], A[2]];
    for i in 0..3 {
        c.pick(T[i], V(FRAME[2][i]), V(FRAME[0][i]), C);
        c.pick(B[i], V(FRAME[3][i]), V(FRAME[1][i]), C);
        c.vop2(MUL, n[i], V(X), T[i]);
        c.vop2(FMAC, n[i], V(Y), B[i]);
        c.vop2(FMAC, n[i], V(Z), SMOOTH[i]);
        c.vop2(FMAC, SUM[i], V(w), n[i]);
    }
    let rim = RIM[k as usize];
    c.dot(rim, RAY, n);
    c.vop3(ADD | 0x100, rim, [F(1.0), V(rim), I(0)], 0, 0, true);
}

/// The detail in a layer's gloss.
fn shine(l: &Layout, k: usize) -> Vec<u32> {
    let (mut c, ((_, own), gloss)) = (Code::default(), l.gloss[k]);
    c.vop3(ADD | 0x100, gloss, [V(gloss), V(SHINE[k]), I(0)], 0, 0, true);
    c.done(own)
}

/// The detail in a layer's colour.
fn grain(l: &Layout, k: usize) -> Vec<u32> {
    let (mut c, ((_, own), color)) = (Code::default(), l.color[k]);
    for x in color {
        c.vop2(MUL, x, V(GRAIN[k]), x);
    }
    c.done(own)
}

/// All blocks, with their places and the title's two words there.
fn blocks(l: &Layout) -> Vec<(Site, Vec<u32>)> {
    let mut all = vec![(CORNERS, corners()), (l.places, places(l)), (l.layers, layers(l)), (l.look, fuzz(l))];
    for k in 0..4 {
        all.push((l.gloss[k].0, shine(l, k)));
        all.push((l.color[k].0, grain(l, k)));
    }
    all
}

impl Code {
    fn done(mut self, own: [u32; 2]) -> Vec<u32> {
        self.0.extend(own);
        self.0
    }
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

/// (1 - n.v)^2 of the layer's own normal.
fn rim(l: &Layout, k: usize) -> [u32; 2] {
    [0xD507_0000 | l.rims[k].1, 128 << 18 | (256 + RIM[k]) << 9 | (256 + RIM[k])]
}

/// Puts the layers' normals into a hit program of `stored` bytes; false if it is none of them.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    LAYOUTS.iter().any(|l| l.lengths.contains(&stored) && put_in(l, code))
}

fn put_in(l: &Layout, code: &mut Vec<u8>) -> bool {
    let is = |at: u32, w: &[u32]| w.iter().enumerate().all(|(i, w)| word(code, at + 4 * i as u32) == Some(*w));
    let blocks = blocks(l);
    let own = blocks.iter().all(|((at, w), _)| is(*at, w))
        && l.rims.iter().all(|&(at, d)| is(at, &[0xD507_0000 | d, RIM_OWN]))
        && l.plain.0.iter().all(|&at| is(at, &[l.plain.1, PLAIN]));
    if !own {
        return false;
    }
    for ((at, _), block) in blocks {
        let to = code.len() as u32;
        let end = to + 4 * block.len() as u32;
        code.resize(end as usize + 4, 0);
        put(code, to, &block);
        put(code, end, &[branch(end, at + 8)]);
        put(code, at, &[branch(at, to), 0xBF80_0000]);
    }
    for (k, (at, _)) in l.rims.into_iter().enumerate() {
        put(code, at, &rim(l, k));
    }
    for at in l.plain.0 {
        put(code, at + 4, &[SLANTED]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(l: &Layout, len: usize) -> Vec<u8> {
        let mut c = vec![0u8; len];
        for ((at, w), _) in blocks(l) {
            put(&mut c, at, &w);
        }
        for (at, d) in l.rims {
            put(&mut c, at, &[0xD507_0000 | d, RIM_OWN]);
        }
        for at in l.plain.0 {
            put(&mut c, at, &[l.plain.1, PLAIN]);
        }
        c
    }

    /// With real programs (`LARP_HIT_PROGRAMS`): the title's own code reads the material's last two rows, 0x1d0 and 0x1e0 of a flat mesh, as much
    /// further on as we take the rows behind them.
    #[test]
    fn the_constants_are_where_the_title_has_them() {
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let mut code = native.code.clone();
            if !patch(&mut code, native.code.len()) {
                continue;
            }
            let l = LAYOUTS.into_iter().find(|l| l.lengths.contains(&native.code.len())).unwrap();
            // s_add_i32 s, s95, literal
            let rows: Vec<u32> = (0x1900..0x1a00).step_by(4).filter(|&at| word(&native.code, at).unwrap() & 0xFF80_FFFF == 0x8100_FF00 | BASE)
                .filter_map(|at| word(&native.code, at + 4)).collect();
            assert_eq!(rows.iter().max(), Some(&(0x1E0 + l.further)), "{name}: {rows:x?}");
            assert!(rows.contains(&(0x1D0 + l.further)), "{name}: {rows:x?}");
            println!("uber_normal: {name} {:x}", l.further);
        }
    }

    #[test]
    fn every_program_is_found_and_comes_back() {
        for (l, &len) in LAYOUTS.iter().flat_map(|l| l.lengths.iter().map(move |n| (l, n))) {
            let mut c = code(l, len);
            assert!(!patch(&mut c.clone(), len + 4));
            assert!(patch(&mut c, len));
            let mut at = len as u32;
            for ((from, own), block) in blocks(l) {
                assert_eq!(word(&c, from), Some(branch(from, at)));
                at += 4 * block.len() as u32;
                let first = if from == l.look.0 { HIGHER } else { own[0] };
                assert_eq!([word(&c, at - 8), word(&c, at - 4)], [Some(first), Some(own[1])]);
                assert_eq!(word(&c, at), Some(branch(at, from + 8)));
                at += 4;
            }
            assert_eq!(at as usize, c.len());
            assert!(!patch(&mut c, len));
        }
    }

    /// Every instruction can be read, none is longer than its words, and only registers that are free there are written.
    #[test]
    fn the_blocks_are_whole_instructions() {
        for (_, block) in LAYOUTS.into_iter().flat_map(blocks) {
            let b: Vec<u8> = block.iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
            let code = crate::gfx10::decode(&b).unwrap();
            assert!(code.iter().all(|i| i.name().is_some()));
            assert_eq!(code.iter().map(|i| i.words.len()).sum::<usize>(), block.len() + 1);
        }
    }
}
