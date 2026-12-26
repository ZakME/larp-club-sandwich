//! Two numbers of the light around that a reflection shows, which the title has other than in the street.
//!
//! The hit programs (`CS_RaytracingResolve_*`) look the irradiance cache up a little in front of the surface: `min(0.05 + 0.2
//! sat(4 t), t)`, a quarter of a metre from the first metre of way `t` on. The cache's cells grow with the distance (1 to 16 m), so
//! on a far wall the corners it takes lie in the wall or behind it and give little light or none. Here the step grows with the way:
//! `min(0.25 + 0.02 t, t)`. Leaves and trunks (`trees*`, `trunk*`) keep the title's.
//!
//! And the tint that light gets from the ground below: the street has the scene's strength at +0x7a4, the hit programs take the one
//! at +0x7c0, twice as strong. The other is in a register already.
//!
//! The rows go by the length and the words, not by the key, so they hold for our own copies too (`rtultra/paint.rs`).

/// (length, the step: `v_mul_f32 x, way, 4.0 clamp`, the literals 0.2 and 0.05 (0: the title's stays), the tint: where, its word,
/// ours).
type Row = (u32, [u32; 3], (u32, u32, u32));
const ROWS: &[Row] = include!("around_rows.rs");

const FIFTH: u32 = 0x3E4C_CCCD;
const TWENTIETH: u32 = 0x3D4C_CCCD;
const PER_METRE: u32 = 0x3CA3_D70A; // 0.02
const FIRST: u32 = 0x3E80_0000; // 0.25
const CLAMP: u32 = 1 << 15;
const FOUR: u32 = 246;
const ONE: u32 = 242;

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put(code: &mut [u8], at: u32, w: u32) {
    code[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
}

fn holds(code: &[u8], &(_, [way, per, first], (tint, old, _)): &Row) -> bool {
    let step = way == 0
        || word(code, way) & (0xFC00_0000 | CLAMP) == 0xD400_0000 | CLAMP
            && word(code, way + 4) >> 9 & 511 == FOUR
            && word(code, per) == FIFTH
            && word(code, first) == TWENTIETH;
    step && word(code, tint) == old
}

/// `stored`: the program's length before anything of ours was put on.
pub(crate) fn patch(code: &mut [u8], stored: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.0 as usize) < stored);
    let Some(&(_, [way, per, first], (tint, _, ours))) =
        ROWS[from..].iter().take_while(|r| r.0 as usize == stored).find(|r| holds(code, r))
    else {
        return false;
    };
    if way != 0 {
        let (a, b) = (word(code, way), word(code, way + 4));
        put(code, way, a & !CLAMP);
        put(code, way + 4, b & !(511 << 9) | ONE << 9);
        put(code, per, PER_METRE);
        put(code, first, FIRST);
    }
    put(code, tint, ours);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_changes_its_words_and_no_other() {
        assert!(ROWS.is_sorted_by_key(|r| r.0));
        for &(len, [way, per, first], (tint, old, ours)) in ROWS {
            let mut c = vec![0u8; len as usize];
            if way != 0 {
                put(&mut c, way, 0xD507_8041);
                put(&mut c, way + 4, 0x0001_ED08);
                put(&mut c, per, FIFTH);
                put(&mut c, first, TWENTIETH);
            }
            put(&mut c, tint, old);
            let before = c.clone();
            assert!(!patch(&mut c.clone(), len as usize + 4));
            assert!(patch(&mut c, len as usize));
            assert_eq!(word(&c, tint), ours);
            if way != 0 {
                assert_eq!((word(&c, way), word(&c, way + 4)), (0xD507_0041, 0x0001_E508));
                assert_eq!((word(&c, per), word(&c, first)), (PER_METRE, FIRST));
            }
            let changed = (0..len).step_by(4).filter(|&at| word(&c, at) != word(&before, at)).count();
            assert_eq!(changed, if way == 0 { 1 } else { 5 });
            assert!(!patch(&mut c, len as usize));
        }
    }
}
