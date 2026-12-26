//! The even light the hit programs lay on everything a ray meets: left out, as the street has none.
//!
//! The last thing `CS_RaytracingResolve_*` does is to add one colour, (.0015, .0018, .0020) (`+0x778` of the frame's constants), to every hit,
//! whatever it is made of: times clamp(.0633 way - .0127), so nothing in the first 0.2 m and all of it from 16 m on, and times
//! clamp(1 - d / 30)^2, d the way from the camera to the mirror. The street's own light has no such part. By day it is lost
//! in the light; by night it is more than the light of a dark wall. The three `v_fmac_f32` that add it become `v_nop`.
//!
//! Only the programs of the mirrors' own rays are in the rows. The plain ones, which light the street's probes, keep theirs. Made by
//! gen_rs.py; checked by the old words, so a program that differs stays as it is.

const ROWS: &[[(u32, u32); 3]] = include!("even_light_rows.rs");
const NOP: u32 = 0x7E00_0000;

/// `len`: of the title's own code.
pub(crate) fn patch(code: &mut [u8], len: usize) -> bool {
    let word = |at: u32| code[..len].get(at as usize..at as usize + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let Some(row) = ROWS.iter().find(|r| r.iter().all(|&(at, w)| word(at) == Some(w))) else { return false };
    for &(at, _) in row {
        code[at as usize..at as usize + 4].copy_from_slice(&NOP.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three words of a program change, and nothing in one that differs by a word.
    #[test]
    fn three_words_or_none() {
        for row in ROWS {
            let mut c = vec![0; row[2].0.max(row[0].0) as usize + 64];
            for &(at, w) in row {
                assert_eq!(w >> 25, 0x2B);
                c[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
            }
            let (n, mut other) = (c.len(), c.clone());
            other[row[1].0 as usize] ^= 1;
            let was = other.clone();
            assert!(!patch(&mut other, n) && other == was);
            assert!(patch(&mut c, n) && c.iter().filter(|b| **b != 0).count() == 3);
            assert!(!patch(&mut c, n));
        }
    }
}
