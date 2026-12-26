//! Metal paint under a clear coat in reflections, lit as in the street.
//!
//! The title's vehicle hit programs (`CS_RaytracingResolve_*` of the two-layer body, wheel, reflector, brake disc, interior and props) melt the paint and its
//! coat into one surface: as smooth as the coat, as strong and as coloured as the metal. So the sun and the lamps make a small hard spot in the
//! metal's colour where the street shows a wide soft glow of the metal and a small faint spot of the coat. The street's program
//! (`TL_PS_PBR_MATERIAL_CLEARCOAT`) keeps the two apart, and that is what is put in here, with its own numbers:
//!
//! ```text
//! rough     the paint's own, or the coat's where that is rougher:  lerp(rough, max(rough, coat rough), w)
//! F0        lerp(F0, F0 as seen from inside the coat, w)
//! around    k = w (x + 0.04 (y - x)) of the table at the coat's roughness; paint x (1 - k) + k
//! sun, lamp Fc = w (0.04 + 0.96 (1 - V.H)^5);  (paint's highlight + its diffuse) (1 - Fc) + the coat's own highlight Fc
//! ```
//!
//! `mirror.rs` (`COATS`) reads the table's two values where it did; with the coat's roughness there its share of the coat is exact.
//! The body and its `_secmo` have the room in a block that the title never enters (0xeb84, its gate is set to 0 at 0xeb74; 8 bytes on in the other). The others get a block put on at the
//! end; the reflector's row holds for `standard_vehicle_2lyr_clearcoat` too, which has its code. Free registers: v147 to v161 (v129, v130, v145 and
//! v146 are `dim.rs`'s).
//!
//! Pearl paint (the street's `TL_PS_PBR_MATERIAL_CLEARCOAT_IRIDESCENCE`) has a thin film under the coat. The street puts the film's
//! colour in place of the paint's Fresnel for sun, lamps and the light around; the body and its `_secmo` do the same here:
//!
//! ```text
//! film      thickness (um) and ior of each paint layer, byte 1 and byte 0 of its record's +68, times the layer's weight; it counts from 0.01 um on
//! d         thickness * cos2, cos2 = sqrt(1 - (1 - c^2) / ior^2), c = V.H (around: its mean over the lobe, a polynomial for the street's table)
//! R         R12 + Rs + (Rs - T) sqrt(q) (S1(d) + S2(d) sqrt(q)), T = 1 - R12, q = R12 R23, Rs = T^2 R23 / (1 - q), to RGB with the title's matrix
//! ```
//!
//! S1 and S2 are the sums of waves that the title makes its table of. Registers v172 to v206. The other rows have no film. Paint with glints is another kind (17).

/// One program, found by its length and what stands at the places.
struct Row {
    len: u32,
    /// (where, the word that has to stand there, what goes there)
    words: &'static [(u32, u32, &'static [u32])],
    /// What is put on at the end, made for an end at `len`.
    block: &'static [u32],
    /// Branches to the block, by where they stand; branches from the block back into the program, by their place in it.
    into: &'static [u32],
    back: &'static [u32],
}
const ROWS: &[Row] = include!("coat_rows.rs");

fn word(code: &[u8], at: usize) -> u32 {
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put(code: &mut [u8], at: usize, w: u32) {
    code[at..at + 4].copy_from_slice(&w.to_le_bytes());
}

/// An `s_branch` that goes `by` words further (or less far).
fn moved(w: u32, by: i32) -> u32 {
    debug_assert!(w >> 16 == 0xBF82);
    w & 0xFFFF_0000 | (i32::from(w as u16 as i16) + by) as u16 as u32
}

/// Gives a vehicle's hit program the two highlights; whether it is one of them. `len`: the length of the title's own code. To be called after `dim::patch` and `hit_sun::patch`,
/// which know their programs by that length and put words on.
pub(crate) fn patch(len: usize, code: &mut Vec<u8>) -> bool {
    let Some(row) = ROWS.iter().find(|r| r.len as usize == len && r.words.iter().all(|&(at, old, _)| word(code, at as usize) == old)) else {
        return false;
    };
    let end = code.len();
    let by = ((end - len) / 4) as i32;
    for &(at, _, new) in row.words {
        for (i, &w) in new.iter().enumerate() {
            put(code, at as usize + 4 * i, w);
        }
    }
    for &at in row.into {
        let w = word(code, at as usize);
        put(code, at as usize, moved(w, by));
    }
    code.resize(end + 4 * row.block.len(), 0);
    for (i, &w) in row.block.iter().enumerate() {
        put(code, end + 4 * i, if row.back.contains(&(i as u32)) { moved(w, -by) } else { w });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code that has the words a row asks for, and nothing else.
    fn code(row: &Row, more: usize) -> Vec<u8> {
        let mut c = vec![0u8; row.len as usize + more];
        for &(at, old, _) in row.words {
            put(&mut c, at as usize, old);
        }
        c
    }

    fn target(code: &[u8], from: usize) -> usize {
        let w = word(code, from);
        assert_eq!(w >> 16, 0xBF82);
        (from as i64 + 4 + 4 * i64::from(w as u16 as i16)) as usize
    }

    /// `hit_sun.rs` goes first. Where it took a word that a row asks for here, the row would never be found again.
    #[test]
    fn the_sun_leaves_every_row_its_words() {
        for row in ROWS {
            let ends = crate::hit_sun::sun_ends(row.len);
            let fits = |&(end, two): &(u32, bool)| two && row.words.iter().any(|w| w.0 + 4 == end);
            assert!(ends.iter().any(fits), "{} {ends:x?}", row.len);
        }
    }

    #[test]
    fn the_block_is_reached_and_left_wherever_it_stands() {
        assert_eq!(ROWS.len(), 10);
        for row in ROWS {
            // (48: what `dim.rs` puts on)
            let [mut plain, mut long] = [0, 48].map(|more| code(row, more));
            assert!(patch(row.len as usize, &mut plain) && patch(row.len as usize, &mut long));
            let end = row.len as usize;
            for &at in row.into {
                assert_eq!(target(&plain, at as usize) + 48, target(&long, at as usize));
                assert!((end..plain.len()).contains(&target(&plain, at as usize)));
            }
            for &i in row.back {
                let at = end + 4 * i as usize;
                assert_eq!(target(&plain, at), target(&long, at + 48));
                assert!(target(&plain, at) < end);
            }
            let mut other = code(row, 0);
            put(&mut other, row.words[0].0 as usize, 1);
            let before = other.clone();
            assert!(!patch(row.len as usize, &mut other) && other == before);
        }
    }
}
