//! The light around that the street gives to people and a reflection does not.
//!
//! The title's deferred passes (`TL_PS_PBR_MATERIAL_*`) take the light around of a person, matt part and highlight both, times 1 + g:
//!
//! ```text
//! g = 2 * sat(depth / 50) * sat(1 + normal.z) * (1 - 0.5 * sat(1 - n.v))
//! ```
//!
//! So a person far off stands out from the ground: 1.6 times at 15 m, 2 to 3 times from 30 m on. The numbers are the title's, from the
//! record of 180 bytes that the passes read at +0x580 of their table (strength +0x18, metres +0x90, and +0x94, +0x98, +0x9c, +0xa4,
//! +0xa8, +0xac). The hit programs (`CS_RaytracingResolve_*`) neither do this nor have that record in their table. They know what is
//! a person (`(type & 3) == 1`, for the cars' and people's shade), so g goes on right before they use the light around, with the
//! ray's way for the depth.
//!
//! For everything else g is 0 and the light stays what it was, bit for bit. The rows go by the length and the words, not by the key,
//! so they hold for our own copies too (`rtultra/paint.rs`).

/// (length, where the way without the far sky comes in: `s_mov_b32 exec_lo, s`, that word, the word before, the registers of normal.z,
/// n.v and the way, the mask of people, the light around).
type Row = (u32, u32, u32, u32, [u8; 3], u8, [u8; 3]);
const ROWS: &[Row] = &include!("person_rows.rs");

/// Three registers that no hit program has, for a moment.
const FREE: u32 = 236;
const ONE: u32 = 242;
const MINUS_HALF: u32 = 241;
const PER_50_METRES: u32 = 0x3CA3_D70A;

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | ((i64::from(to) - i64::from(from) - 4) / 4) as u16 as u32
}

fn block(&(_, at, own, _, [z, facing, way], mask, light): &Row, to: u32) -> [u32; 19] {
    let v = |r: u32| 256 + r;
    let (a, b, c) = (FREE, FREE + 1, FREE + 2);
    let add = |e: u8| 0x5600_0000 | u32::from(e) << 17 | u32::from(e) << 9 | v(a);
    [
        own,
        0xD504_8000 | a, ONE | v(facing.into()) << 9 | 128 << 18,                    // v_sub_f32 a, 1.0, n.v clamp
        0xD54B_0000 | a, v(a) | MINUS_HALF << 9 | ONE << 18,                  // v_fma_f32 a, a, -0.5, 1.0
        0xD503_8000 | b, v(z.into()) | ONE << 9 | 128 << 18,                     // v_add_f32 b, normal.z, 1.0 clamp
        0x1000_00FF | c << 17 | u32::from(way) << 9, PER_50_METRES,           // v_mul_f32 c, 1/50, way
        0x1E00_0000 | c << 17 | c << 9 | ONE,                                 // v_min_f32 c, 1.0, c
        0x1000_0000 | b << 17 | c << 9 | v(b),                                // v_mul_f32 b, b, c
        0xD508_0000 | a, v(a) | v(b) << 9 | 128 << 18 | 1 << 27,                    // v_mul_f32 a, a, b mul:2
        0xD501_0000 | a, 128 | v(a) << 9 | u32::from(mask) << 18,             // v_cndmask_b32 a, 0, a, mask
        add(light[0]),                                                        // v_fmac_f32 e, a, e
        add(light[1]),
        add(light[2]),
        branch(to + 72, at + 4),
    ]
}

/// Whether the code is a hit program that can meet people, and now lights them like the street. `len`: the length of the title's own
/// code. To be called after the patches that know their programs by the length.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.0 as usize) < len);
    let Some(row) = ROWS[from..]
        .iter()
        .take_while(|r| r.0 as usize == len)
        .find(|r| word(code, r.1) == r.2 && word(code, r.1 - 4) == r.3)
    else {
        return false;
    };
    let (at, to) = (row.1, code.len() as u32);
    if (to - at) / 4 + 20 > 0x7FFF {
        return false;
    }
    for w in block(row, to) {
        code.extend_from_slice(&w.to_le_bytes());
    }
    code[at as usize..at as usize + 4].copy_from_slice(&branch(at, to).to_le_bytes());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ped_standard_muv`, from an assembler.
    #[test]
    fn the_words_are_an_assemblers() {
        let row = ROWS.iter().find(|r| r.0 == 0x1CCC0 && r.1 == 0x10954).unwrap();
        assert_eq!(block(row, 0x1CCC0), [
            0xBEFE0308, 0xD50480EC, 0x020250F2, 0xD54B00EC, 0x03C9E3EC, 0xD50380ED, 0x0201E517, 0x11DC10FF, 0x3CA3D70A, 0x1FDDDCF2,
            0x11DBDDED, 0xD50800EC, 0x0A03DBEC, 0xD50100EC, 0x0057D880, 0x568687EC, 0x568C8DEC, 0x568A8BEC, 0xBF82CF13,
        ]);
        assert_eq!(branch(0x10954, 0x1CCC0), 0xBF82_30DA);
    }

    #[test]
    fn every_program_goes_to_its_block_and_comes_back() {
        assert!(ROWS.is_sorted_by_key(|r| (r.0, r.1)));
        for (i, r) in ROWS.iter().enumerate() {
            assert!(!ROWS[..i].iter().any(|q| (q.0, q.1, q.2, q.3) == (r.0, r.1, r.2, r.3)));
            assert!(r.2 >> 8 == 0xBE_FE03 && r.4.iter().chain(&r.6).all(|&v| u32::from(v) < FREE) && r.5 < 104);
            let mut c = vec![0u8; r.0 as usize];
            for (at, w) in [(r.1, r.2), (r.1 - 4, r.3)] {
                c[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
            }
            let before = c.clone();
            assert!(!patch(&mut c.clone(), r.0 as usize + 4));
            assert!(patch(&mut c, r.0 as usize));
            assert_eq!((c.len(), word(&c, r.1), word(&c, r.0)), (r.0 as usize + 76, branch(r.1, r.0), r.2));
            let changed = (0..r.0).step_by(4).filter(|&at| word(&c, at) != word(&before, at)).count();
            assert_eq!(changed, 1);
            assert!(!patch(&mut c, r.0 as usize));
        }
    }
}
