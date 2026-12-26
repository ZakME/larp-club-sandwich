//! The haze between a mirror and what it shows is as long as the way is deep, as in the street's picture.
//!
//! The street's haze goes by the depth along the view, not by the way: at the picture's edge, where a pixel's way is 1.2 times as long as it is deep,
//! a wall has the haze of one that stands nearer. The hit programs (`CS_RaytracingResolve_*`) take the way itself, so what a mirror showed away from the
//! picture's middle had up to a third too much of it, which by day is blue. A mirror turns the view's axis with the ways, so the cosine between the pixel's
//! way and the axis is the same before and behind it, and the program has it: it is one over the length of the pixel's way at a depth of 1 m.
//!
//! ```text
//! near the beginning   v_rsq_f32 a, l        ->  a; v197 = a * -1.4427
//! at each stretch      v_mul x, -1.4427, way ->  v_mul x, v197, way         (x goes into the four samples' transmittance and into nothing else)
//! ```
//!
//! No register is free in all of them: `v197` is in the two programs of car paint alone, which have `v194` free ([`kept`]). Called by
//! [`crate::haze_path`], for the programs in its rows.

const NOP: u32 = 0xBF80_0000;
const MINUS_LOG2_E: u32 = 0xBFB8_AA3B;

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
fn target(w: u32) -> u32 { w >> 17 & 0xFF }

/// The register that keeps the cosine, by how long the title's own code is (standard_vehicle_2lyr and its _secmo have 107,648 and 107,968 bytes).
fn kept(len: usize) -> u32 {
    if matches!(len, 107_648 | 107_968) { 194 } else { 197 }
}

/// `v_rsq_f32 a, l` where `l` is the square of the pixel's own way: of its three parts two or more come from scalars, the view's matrix (the other
/// one of these near the beginning is the normal's).
fn own_way(code: &[u8]) -> Option<u32> {
    let from_scalar = |r: u32, before: u32| (0x304..before).step_by(4).any(|i| {
        let w = word(code, i);
        matches!(w >> 25, 3 | 0x1F | 0x2B) && target(w) == r && w & 0x1FF < 106
    });
    let mut all = (0x380..0x500).step_by(4).filter(|&at| {
        let w = word(code, at);
        if w & 0xFE01_FF00 != 0x7E00_5D00 { return false; }
        let mut parts: Vec<u32> = Vec::new();
        let mut i = at;
        while i > 0x304 && parts.len() < 3 {
            i -= 4;
            let p = word(code, i);
            let r = p >> 9 & 0xFF;
            if matches!(p >> 25, 7 | 8 | 0x1F | 0x2B) && target(p) == w & 0xFF && p & 0x1FF == 256 + r && !parts.contains(&r) { parts.push(r); }
        }
        parts.len() == 3 && parts.iter().filter(|&&r| from_scalar(r, at)).count() >= 2
    });
    all.next().filter(|_| all.next().is_none())
}

/// The place after `sample` where the stretch's length goes into the transmittance: `v_mul_legacy x, -1.4427, way`, then three products with x.
fn length(code: &[u8], sample: u32) -> Option<u32> {
    (sample..sample + 0x400).step_by(4).find(|&at| {
        let w = word(code, at);
        w & 0xFE00_01FF == 0x0E00_00FF && word(code, at + 4) == MINUS_LOG2_E
            && (at + 8..at + 160).step_by(4).filter(|&i| {
                let p = word(code, i);
                p >> 25 == 7 && p & 0x1FF != 255 && (p & 0x1FF == 256 + target(w) || p >> 9 & 0xFF == target(w))
            }).count() >= 3
    })
}

/// `len`: how long the title's own code is; `samples`: where the four samples' phases stand in the title's code ([`crate::haze_path`]'s rows).
pub(crate) fn patch(code: &mut Vec<u8>, len: usize, samples: [u32; 4]) -> bool {
    let kept = kept(len);
    let (Some(way), [Some(a), Some(b), Some(c), Some(d)]) = (own_way(code), samples.map(|s| length(code, s))) else { return false };
    let to = code.len() as u32;
    if (to - way) / 4 > 0x7FF0 || word(code, way) >> 25 != 0x3F { return false; }
    let own = word(code, way);
    let back = 0xBF82_0000 | ((i64::from(way) + 4 - i64::from(to) - 16) / 4) as u16 as u32;
    code.resize(code.len() + 16, 0);
    put(code, to, &[own, 0x1000_00FF | kept << 17 | target(own) << 9, MINUS_LOG2_E, back]);
    put(code, way, &[0xBF82_0000 | (to - way - 4) / 4]);
    for at in [a, b, c, d] {
        let w = word(code, at);
        put(code, at, &[w & !0x1FF | 256 + kept, NOP]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{emit, ir};

    /// In every program of `LARP_HIT_PROGRAMS`: one instruction writes the register, four read it, and nothing else has it.
    #[test]
    fn nobody_else_has_the_register() {
        for (name, data) in crate::standing::containers() {
            let native = emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let code = native.patched_code();
            if !crate::haze_path::knows(&native.code) { continue; }
            let p = ir::build(&code, native.wave64, native.vgprs).unwrap();
            let has = |l: &[(ir::Reg, ir::Value)]| l.iter().any(|r| r.0 == ir::Reg::V(kept(native.code.len()) as u8));
            let all: Vec<_> = p.blocks.iter().flat_map(|b| &b.insts).collect();
            let written = all.iter().filter(|i| has(&i.writes)).count();
            let read = all.iter().filter(|i| has(&i.reads) && !has(&i.writes)).count();
            assert_eq!((written, read), (1, 4), "{name}");
        }
    }
}
