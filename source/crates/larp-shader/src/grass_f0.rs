//! The share of light a blade of grass mirrors straight on (F0) in reflections: 0.017, not 0.04. The street draws plants in a pass that has no F0 of
//! its own; `CS_2GBufFixupAndClearTemp` (565cc0b38920b229) puts the root constant 0x3C8B4396 in for all of them. `standard_albedo` is not only
//! grass, so only lanes whose second texture was read (grass's rows of `by_hash/code.rs`: v117) get
//! it: their strength times .017/.04 before the program makes F0 = .04 s and F90 = 1.98 s of it. The trees have it as two words each in `code.rs`.
//! The plain programs (ae7b7f3c) keep .04 on purpose: the street's own screen probes are shaded by them.
//! Found by the stored length and the words; the block goes to the end, so after `hit_sun` and `grass_sun`, which know programs by their length.

/// Stored length, place, `v_mul_legacy_f32 d, 0.04, s`, the block without the way back.
type Row = (usize, usize, [u32; 2], [u32; 6]);
const ROWS: [Row; 1] = [
    // v_mul_f32 v42, .425, v48; v_cmp_ne_u32 vcc, 0, v117; v_cndmask_b32 v48, v48, v42, vcc; the old product
    (75392, 0x18a8, [0x0E3A_60FF, 0x3D23_D70A], [0x1054_60FF, 0x3ED9_999A, 0x7D8A_EA80, 0x0260_5530, 0x0E3A_60FF, 0x3D23_D70A]),
];

pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let word = |c: &[u8], at: usize| u32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]);
    // the last word: F90 made of the same register right after, which no other program of these lengths has there
    let Some((_, at, _, block)) = ROWS.iter().find(|r| r.0 == stored && code.len() >= stored && word(code, r.1) == r.2[0] && word(code, r.1 + 4) == r.2[1] && word(code, r.1 + 16) == 0x3FFD_70A3) else {
        return false;
    };
    let branch = |from: usize, to: usize| 0xBF82_0000 | ((to as i64 - from as i64 - 4) / 4) as u16 as u32;
    let to = code.len();
    let last = to + 4 * block.len();
    if (last - at) / 4 > 0x7FFF {
        return false;
    }
    let mut put = |at: usize, w: u32| {
        if code.len() < at + 4 {
            code.resize(at + 4, 0);
        }
        code[at..at + 4].copy_from_slice(&w.to_le_bytes());
    };
    for (i, w) in block.iter().enumerate() {
        put(to + 4 * i, *w);
    }
    put(last, branch(last, at + 8));
    put(*at, branch(*at, to));
    put(at + 4, 0xBF80_0000);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_f0_goes_out_and_comes_back_behind_what_is_there() {
        for (stored, at, old, block) in ROWS {
            for more in [0usize, 1236] {
                let mut c = vec![0u8; stored + more];
                for (i, w) in [old[0], old[1], 0, 0, 0x3FFD_70A3].iter().enumerate() {
                    c[at + 4 * i..at + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
                }
                assert!(patch(&mut c, stored) && !patch(&mut c, stored));
                let w = |at: usize| u32::from_le_bytes(c[at..at + 4].try_into().unwrap());
                let go = |at: usize| (at as i64 + 4 + 4 * i64::from(w(at) as u16 as i16)) as usize;
                assert_eq!((w(at) >> 16, go(at), w(at + 4)), (0xBF82, stored + more, 0xBF80_0000));
                assert!((0..6).all(|i| w(stored + more + 4 * i) == block[i]));
                assert_eq!((w(c.len() - 4) >> 16, go(c.len() - 4)), (0xBF82, at + 8));
            }
        }
        assert!(!patch(&mut vec![0u8; 75392], 75392));
    }
}
