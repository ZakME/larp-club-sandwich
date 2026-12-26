//! How much there is of paint with two layers where a reflection's ray meets it: white and yellow lines on roads, worn ones.
//!
//! The street's pixel program (`PS_DeferredTextured_0c91b99b` of every `standard_2lyr_*decal*`) has two colours, each with its alpha. The
//! upper one is the bare or worn road, the lower one the paint. A picture of its own (the mask) and the red of the corners' second
//! colour say how much of the lower one there is:
//!
//! ```text
//! v = saturate(c + c * mask);  r = 1 / max(sharp * sharp, 0.001);  m = saturate(v / max(0.01, r + (1 - r) * v)) * lower.a
//! alpha = scale * (corners' alpha * lerp(upper.a, lower.a, m)) ^ power
//! ```
//!
//! The title's table has one colour of a material for where a ray goes through, the lower one (`larp-hle`'s `paint.rs`), so in glass
//! every line was as whole as on the day it was painted. Here the traces ask the other two pictures as well, for parts whose
//! record has them: `larp-hle`'s `paint_layers.rs` writes two of its words that nothing else has for paint.
//!
//! - +0x3c: the upper colour's place on the heap (20 bits); 20: it lies by the first place on the texture, else the second; 21: it is the
//!   lower one that lies by the second, and the upper one by the first; 31: the two words are there.
//! - +0x5c: the mask's place on the heap (20 bits), `sharp` in 12.
//!
//! The walks of rays that leave water are left as they are: they know no chance, only whether the alpha is over 0.1 (`emit/by_hash/code.rs`),
//! and half of the words is theirs, which would bring three of the programs over 100 KB.
//!
//! In every other walk of a trace there are two places: behind the corners' alpha, and behind the loop that asks the lower colour. The words
//! are put on at the program's end and reached with branches. v112 to v136 are in none of the traces. (Not higher: the host's ray
//! queries take 111 registers behind the last one that is used, `emit/sites.rs`.) Of the scalars they have only vcc and the two that the title's loop has itself.

/// The traces' lengths, and how many walks each has. Half of them are water's.
const TRACES: [(usize, usize); 6] = [(57152, 6), (30464, 2), (34048, 2), (65216, 6), (65472, 6), (34240, 2)];

const UPPER: u32 = 112;
const MASK: u32 = 113;
const RED: u32 = 114;
const PLACE: [u32; 2] = [115, 116];
const T: u32 = 117;
const LOWER: u32 = 111;

const HEAP: u32 = 0xF_FFFF;
const LOWER_IS_SECOND: u32 = 1 << 21;

const LITERAL: u32 = 255;
const ONE: u32 = 242;
const VCC: u32 = 106;
const EXEC: u32 = 126;
const WAIT: u32 = 0xBF8C_3F70;
const IDXEN: u32 = 0x2000;
const OFFEN: u32 = 0x1000;

const CNDMASK: u32 = 1;
const SUB: u32 = 4;
const MUL: u32 = 8;
const MAX: u32 = 0x10;
const LSHRREV: u32 = 0x16;
const LSHLREV: u32 = 0x1A;
const AND: u32 = 0x1B;
const SUB_NC: u32 = 0x26;
const FMAC: u32 = 0x2B;
const U32_TO_F32: u32 = 6;
const BYTE0_TO_F32: u32 = 0x11;
const RCP: u32 = 0x2A;
const MAD_U24: u32 = 0x143;
const FMA: u32 = 0x14B;
const GT_I32: u32 = 0x84;
const EQ_U32: u32 = 0xC2;
const NE_U32: u32 = 0xC5;

const fn v(reg: u32) -> u32 {
    256 + reg
}

const fn small(n: u32) -> u32 {
    128 + n
}

const fn vop1(op: u32, d: u32, a: u32) -> u32 {
    0x7E00_0000 | d << 17 | op << 9 | a
}

const fn vop2(op: u32, d: u32, a: u32, b: u32) -> u32 {
    op << 25 | d << 17 | b << 9 | a
}

/// To vcc.
const fn compare(op: u32, a: u32, b: u32) -> u32 {
    0x7C00_0000 | op << 17 | b << 9 | a
}

const fn vop3(op: u32, clamp: bool, d: u32, a: u32, b: u32, c: u32) -> [u32; 2] {
    [0xD400_0000 | op << 16 | (clamp as u32) << 15 | d, a | b << 9 | c << 18]
}

const fn s_mov(d: u32, a: u32) -> u32 {
    0xBE80_0300 | d << 16 | a
}

/// `d` = exec, exec = exec & `a`.
const fn and_save(d: u32, a: u32) -> u32 {
    0xBE80_3C00 | d << 16 | a
}

const fn load(d: u32, a: u32, buffer: u32, how: u32) -> [u32; 2] {
    [0xE030_0000 | how, 0x8000_0000 | buffer / 4 << 16 | d << 8 | a]
}

const fn load_two(d: u32, a: u32, buffer: u32) -> [u32; 2] {
    [0xE034_0000 | OFFEN, 0x8000_0000 | buffer / 4 << 16 | d << 8 | a]
}

/// Two numbers of 16 bits, -1 to 1.
const fn load_two_short(d: u32, a: u32, buffer: u32) -> [u32; 2] {
    [0xE8C1_1000, 0x8000_0000 | buffer / 4 << 16 | d << 8 | a]
}

fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | u32::from((to as i64 - from as i64 - 1) as i16 as u16)
}

/// What a walk has where.
struct Walk {
    /// Behind the corners' alpha, two words; and behind the loop that asks the lower colour, two.
    corners: usize,
    asked: usize,
    water: bool,
    /// The three corners and their weights.
    corner: [u32; 3],
    weight: [u32; 3],
    /// The model's buffer and the parts', and which part it is: no trace writes that one between its making and the two places.
    model: u32,
    parts: u32,
    part: u32,
    /// The loop's own scalars: exec before it, and what is left to do.
    exec: u32,
    left: u32,
    /// The loop, which of its words asks the picture, and by what.
    ask: Vec<u32>,
    image: usize,
    at: [u32; 2],
    level: u32,
}

/// The rows of `emit/by_hash/code.rs` are in every walk, and these words of theirs nowhere else.
const CORNERS: [u32; 3] = [0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964];
const NOT_NONE: [u32; 2] = [0x20C4_C4FF, 0x3A83_126F];
/// In a walk for water, a word behind them: `v_mul_f32 v98, 0.1, v98`. The others have the part's own limit there.
const FIXED_LIMIT: [u32; 2] = [0x10C4_C4FF, 0x3DCC_CCCD];

fn walks(w: &[u32]) -> Option<Vec<Walk>> {
    let corners: Vec<usize> = (16..w.len().saturating_sub(20)).filter(|&i| w[i..i + 3] == CORNERS).collect();
    let images: Vec<usize> = (16..w.len().saturating_sub(8)).filter(|&i| w[i] == 0xF090_090A && w[i + 1] >> 8 & 0xFF == LOWER - 1).collect();
    (corners.len() == images.len()).then_some(())?;
    corners.into_iter().zip(images).map(|(c, i)| walk(w, c, i)).collect()
}

fn walk(w: &[u32], c: usize, i: usize) -> Option<Walk> {
    let (corners, asked) = (c + 8, i + 5);
    // the three v_mad_u32_u24 before the three loads
    let corner: Vec<u32> = (c - 16..c).filter(|&k| w[k] >> 16 == 0xD543 && w[k + 1] >> 9 == 0x0582_C200 >> 9).map(|k| w[k + 1] & 0xFF).collect();
    let first = (c - 10..c).find(|&k| w[k] == 0xE030_1000)?;
    let weights = [w[c + 3] >> 8, w[c + 4] >> 8, w[c + 5] >> 8] == [0x10_C4C5, 0x56_C4C7, 0x56_C4C9];
    let start = (i - 9..i).rev().find(|&k| w[k] & 0xFE01_FE00 == 0x7E00_0400)?; // v_readfirstlane_b32
    let left = w[i + 3] & 0xFF;
    let record = (0..i).rev().find(|&k| w[k] == 0xE030_2034 || w[k] == 0xE034_2034)?;
    let is = weights
        && w[corners..corners + 2] == NOT_NONE
        && w[start + 1] & 0xFFFE_0000 == 0x7DA4_0000 // v_cmpx_eq_u32
        && w[i + 3] == 0xBE80_4700 | left << 16 | left
        && w[i + 4] >> 16 == 0xBF89
        && w[asked] == WAIT
        && w[asked + 1] & 0xFFFF_FF00 == 0xBEFE_0300;
    is.then_some(())?;
    Some(Walk {
        corners,
        asked,
        water: w[corners + 3..corners + 5] == FIXED_LIMIT,
        corner: corner.try_into().ok()?,
        weight: [w[c + 3] & 0xFF, w[c + 4] & 0xFF, w[c + 5] & 0xFF],
        model: (w[first + 1] >> 16 & 31) * 4,
        parts: (w[record + 1] >> 16 & 31) * 4,
        part: w[record + 1] & 0xFF,
        exec: w[asked + 1] & 0xFF,
        left,
        ask: w[start..asked].to_vec(),
        image: i - start,
        at: [w[i + 1] & 0xFF, w[i + 2] & 0xFF],
        level: w[i + 2] >> 8 & 0xFF,
    })
}

/// Where the three corners have what `stream` is of a model's word for it, in v[T + 5] to v[T + 7].
fn corners_of(b: &mut Vec<u32>, q: &Walk, stream: u32) {
    b.extend([vop2(LSHRREV, T + 4, small(7), stream), vop2(AND, T + 4, LITERAL, T + 4), 0x01FF_FFFC]);
    b.extend([vop2(LSHRREV, T + 3, small(3), stream), vop2(AND, T + 3, small(60), T + 3)]);
    for (k, corner) in q.corner.into_iter().enumerate() {
        b.extend(vop3(MAD_U24, false, T + 5 + k as u32, v(corner), v(T + 3), v(T + 4)));
    }
}

fn weighed(b: &mut Vec<u32>, q: &Walk, d: u32, from: [u32; 3]) {
    b.push(vop2(MUL, d, v(q.weight[0]), from[0]));
    b.extend([vop2(FMAC, d, v(q.weight[1]), from[1]), vop2(FMAC, d, v(q.weight[2]), from[2])]);
}

/// Where a part has both words: them, the red of the corners' second colour and the place on the textures the first layer has not.
fn before(q: &Walk) -> Vec<u32> {
    let mut b = load(UPPER, q.part, q.parts, IDXEN | 0x3C).to_vec();
    b.extend([WAIT, compare(GT_I32, small(0), UPPER), and_save(q.exec, VCC), 0]);
    let skip = b.len();
    b.extend(load(MASK, q.part, q.parts, IDXEN | 0x5C));
    b.extend(load(T, 0, q.model, 0x30));
    // the place on the texture: the model's word at 12 for the first, 16 for the second; and how much its short numbers are
    b.extend([vop2(LSHRREV, T + 1, small(18), UPPER), vop2(AND, T + 1, small(4), T + 1), vop2(SUB_NC, T + 1, small(16), T + 1)]);
    b.extend(load(T + 1, T + 1, q.model, OFFEN));
    b.extend(load(T + 2, 0, q.model, 0x7C));
    b.push(WAIT);
    corners_of(&mut b, q, T);
    let red = [T + 5, T + 6, T + 7];
    for d in red {
        b.extend(load(d, d, q.model, OFFEN));
    }
    b.push(WAIT);
    b.extend(red.map(|d| vop1(BYTE0_TO_F32, d, v(d))));
    weighed(&mut b, q, RED, red);
    b.extend([vop2(MUL, RED, LITERAL, RED), 0x3B80_8081]);
    corners_of(&mut b, q, T + 1);
    for k in 0..3 {
        b.extend(load_two(T + 8 + 2 * k, T + 5 + k, q.model));
        b.extend(load_two_short(T + 14 + 2 * k, T + 5 + k, q.model));
    }
    b.extend([WAIT, vop2(AND, T + 3, small(15), T + 1), compare(EQ_U32, small(2), T + 3)]);
    for k in 0..6 {
        b.extend([vop2(MUL, T + 14 + k, v(T + 2), T + 14 + k), vop2(CNDMASK, T + 8 + k, v(T + 14 + k), T + 8 + k)]);
    }
    for (k, d) in (0..).zip(PLACE) {
        weighed(&mut b, q, d, [T + 8 + k, T + 10 + k, T + 12 + k]);
    }
    b[skip - 1] = 0xBF88_0000 | (b.len() - skip) as u32; // s_cbranch_execz
    b.push(s_mov(EXEC, q.exec));
    b
}

/// The title's own loop for the picture `heap`; exec is in vcc.
fn ask(b: &mut Vec<u32>, q: &Walk, heap: u32, d: u32, channel: u32, at: [u32; 2]) {
    b.push(s_mov(q.left, EXEC));
    let start = b.len();
    b.extend(&q.ask);
    let l = &mut b[start..];
    l[0] = l[0] & !0x1FF | v(heap);
    l[1] = l[1] & !0x1_FE00 | heap << 9;
    l[q.image] = 0xF090_000A | channel << 8;
    l[q.image + 1] = l[q.image + 1] & 0xFFFF_0000 | d << 8 | at[0];
    l[q.image + 2] = at[1] | q.level << 8;
    b.push(s_mov(EXEC, VCC));
}

/// In place of the wait and the exec behind the title's loop. v111 is the lower colour's alpha, and what the title goes on with.
fn after(q: &Walk) -> Vec<u32> {
    let heap = |b: &mut Vec<u32>, word: u32| b.extend([vop2(AND, T, LITERAL, word), HEAP, vop2(LSHLREV, T, small(5), T)]);
    let mut b = vec![WAIT, s_mov(EXEC, q.exec), compare(GT_I32, small(0), UPPER), and_save(q.exec, VCC), 0];
    let skip = b.len();
    b.push(s_mov(VCC, EXEC));
    let (mask, upper, own) = (T + 1, T + 2, [T + 6, T + 7]);
    heap(&mut b, MASK);
    ask(&mut b, q, T, mask, 4, q.at);
    b.extend([vop2(AND, T, LITERAL, UPPER), LOWER_IS_SECOND, compare(NE_U32, small(0), T)]);
    for k in 0..2 {
        b.push(vop2(CNDMASK, own[k], v(q.at[k]), PLACE[k]));
    }
    for k in 0..2 {
        b.push(vop2(CNDMASK, PLACE[k], v(PLACE[k]), q.at[k]));
    }
    b.push(s_mov(VCC, EXEC));
    heap(&mut b, UPPER);
    ask(&mut b, q, T, upper, 8, PLACE);
    ask(&mut b, q, q.ask[0] & 0xFF, LOWER, 8, own);
    b.push(WAIT);
    // m
    let (m, r, s) = (T + 3, T + 4, T + 5);
    b.extend(vop3(FMA, true, m, v(RED), v(mask), v(RED)));
    b.extend([vop2(LSHRREV, r, small(20), MASK), vop1(U32_TO_F32, r, v(r)), vop2(MUL, r, LITERAL, r), 0x3980_0801]); // 1 / 4095
    b.extend([vop2(MUL, r, v(r), r), vop2(MAX, r, LITERAL, r), 0x3A83_126F, vop1(RCP, r, v(r)), vop2(SUB, s, ONE, r)]);
    b.extend(vop3(FMA, false, s, v(s), v(m), v(r)));
    // (`v` and `sharp` are 0 to 1, so r is 1 or more and what is divided by too: the street's 0.01 and its saturate change nothing)
    b.extend([vop1(RCP, s, v(s)), vop2(MUL, m, v(s), m), vop2(MUL, m, v(LOWER), m), vop2(SUB, r, v(LOWER), upper)]);
    b.extend(vop3(FMA, false, LOWER, v(m), v(r), v(upper)));
    b[skip - 1] = 0xBF88_0000 | (b.len() - skip) as u32;
    b.push(s_mov(EXEC, q.exec));
    b
}

/// Gives a reflection's trace both layers; whether it is one. `stored`: the program's length before anything of ours was put on.
pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let Some(&(_, count)) = TRACES.iter().find(|t| t.0 == stored) else { return false };
    let mut w: Vec<u32> = code.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let Some(walks) = walks(&w).filter(|l| l.len() == count && 2 * l.iter().filter(|q| q.water).count() == count) else { return false };
    let mut detour = |at: usize, block: Vec<u32>| {
        let to = w.len();
        w.extend(block);
        w.push(branch(w.len(), at + 2));
        w[at] = branch(at, to);
        w[at + 1] = 0xBF80_0000;
    };
    for q in walks.iter().filter(|q| !q.water) {
        detour(q.corners, [NOT_NONE.to_vec(), before(q)].concat());
        detour(q.asked, after(q));
    }
    *code = w.into_iter().flat_map(u32::to_le_bytes).collect();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With real programs (`LARP_HIT_PROGRAMS`): the six traces have it, no other program has, and all still parse.
    #[test]
    fn real_programs() {
        let mut with = Vec::new();
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let stored = native.code.len();
            let mut code = native.code.clone();
            crate::emit::by_hash::replace_code(&mut code);
            if !patch(&mut code, stored) {
                assert!(!name.ends_with("trace"), "{name}");
                continue;
            }
            assert!(!patch(&mut code, stored));
            let p = crate::ir::build(&code, native.wave64, native.vgprs).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert!(crate::emit::sites::substituted(&crate::Container::parse(&data).unwrap(), &native, &p).is_some(), "{name}: with its walks");
            with.push((name, stored));
        }
        println!("paint_layers: {with:?}");
        assert!(with.is_empty() || with.len() == TRACES.len());
    }
}
