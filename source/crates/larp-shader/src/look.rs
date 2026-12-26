//! The look at what a reflection shows: the way of its own ray, not the straight line from the camera.
//!
//! The title's hit programs (`CS_RaytracingResolve_*`) know the ray's direction and light with it. But the part of them that
//! was taken over from the street's programs makes its look out of the place alone, `P / |P|` with P the hit seen from the
//! camera. In the street that is the look. In a mirror it is not: of what stands between the camera and the glass one sees
//! the back, and the straight line comes from the front. What hangs on it in the title:
//!
//! - the roughness at flat angles, `r (1 + s (1 - N.V)^10)` (s is -0.3 nearly everywhere): 30 % too smooth where the line goes
//!   flat over a surface or comes from behind, too rough where the ray does;
//! - the colour by angle of vehicle paint (a picture that is looked up at N.V);
//! - the way into a window with a picture behind the pane (`standard_window`);
//! - which side of a leaf or a flag counts as the front (`*um_wind`, `*wind_batch`);
//! - the look at trees that turn to the camera.
//!
//! Here all of them take the ray's direction, which stands in three registers there. Distances (fog, shadows, fades) keep the
//! straight line: they are made of the squares, which stay. The rooms behind windows (`*_interior`) need more than this and have
//! rows of their own. The rows go by the length and the words, not by the key, so they hold for our own copies too
//! (`rtultra/paint.rs`).

/// (length, the words: where, the title's, ours).
type Row = (u32, &'static [(u32, u32, u32)]);
const ROWS: &[Row] = include!("look_rows.rs");

fn word(code: &[u8], at: u32) -> Option<u32> {
    let at = at as usize;
    code.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Gives a hit program the ray's direction as its look; whether it is one that needs it. `stored`: the program's length before
/// anything of ours was put on.
pub(crate) fn patch(code: &mut [u8], stored: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.0 as usize) < stored);
    let holds = |r: &&Row| r.1.iter().all(|&(at, old, _)| word(code, at) == Some(old));
    let Some(&(_, words)) = ROWS[from..].iter().take_while(|r| r.0 as usize == stored).find(holds) else {
        return false;
    };
    for &(at, _, ours) in words {
        code[at as usize..at as usize + 4].copy_from_slice(&ours.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: u32 = 256;

    /// The registers an instruction's word names, as (bit, register): one with a source of 9 bits and one of 8, or three of 9.
    fn code(row: &Row) -> Vec<u8> {
        let mut c = vec![0u8; row.0 as usize];
        for &(at, old, _) in row.1 {
            c[at as usize..at as usize + 4].copy_from_slice(&old.to_le_bytes());
        }
        c
    }

    #[test]
    fn every_row_changes_its_words_and_no_other() {
        assert!(ROWS.is_sorted_by_key(|r| r.0));
        for row in ROWS {
            let before = code(row);
            let mut c = before.clone();
            assert!(!patch(&mut c, row.0 as usize + 4) && c == before);
            assert!(patch(&mut c, row.0 as usize));
            assert!(row.1.iter().all(|&(at, old, ours)| old != ours && word(&c, at) == Some(ours)));
            let changed = (0..row.0).step_by(4).filter(|&at| word(&c, at) != word(&before, at)).count();
            assert_eq!(changed, row.1.len());
            assert!(!patch(&mut c, row.0 as usize));
        }
    }

    /// A product with 1/|P| becomes a plain copy into the same register; anything else (products too) keeps all but one source, a register.
    #[test]
    fn only_a_source_changes() {
        for &(_, words) in ROWS {
            for &(at, old, ours) in words {
                if ours >> 25 == 0x3F && old >> 25 == 7 {
                    assert_eq!(ours & 0xFE01_FE00, 0x7E00_0200, "{at:x}"); // v_mov_b32
                    assert_eq!(ours >> 17 & 255, old >> 17 & 255);
                    assert!(ours & 511 >= V);
                } else {
                    let changed = old ^ ours;
                    let place = [0x1FF, 0x1FF << 9, 0x1FF << 18].into_iter().find(|m| changed & !m == 0);
                    assert!(place.is_some_and(|m| (old & m) >> m.trailing_zeros() >= V && (ours & m) >> m.trailing_zeros() >= V)
                        || changed & !(0xFF << 9) == 0, "{at:x}");
                }
            }
        }
    }
}
