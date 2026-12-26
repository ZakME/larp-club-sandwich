//! By night, what the lamps lose on what a sharp reflection shows to things that stand close by.
//!
//! In the street the shadow of a lamp is its shadow map and a short march over the depth picture; the hit programs
//! (`CS_RaytracingResolve_*`) have the map alone. The sun ray pass of the reflections (`shaders/replace/lamp_march.hlsli`) does the
//! march and leaves what the lamps lose in the word that has the light around's (`dim.rs`, which brings its seven bits here in a
//! register: from 64 on the low three are the lamps' loss in sevenths).
//!
//! Every program with shadow maps for its lamps makes for each lamp `v_mul_legacy_f32 x, shadow, part` (the map's shadow, and what the
//! lamp gives for its room, planes and fade), and `x` times its light goes to the diffuse light and the highlight both. Here `x` is
//! taken times 1 - loss / 7. With the bits below 64 it stays what it was, bit for bit. The lamp of the far grid has no march in the
//! street and none here. To be called after the patches that know their programs by the length.

/// (length of the title's own code, place of the product, its word)
const ROWS: &[(u32, u32, u32)] = include!("lamp_share_rows.rs");

/// A register that no hit program has, for a moment.
pub(crate) const SPARE: u32 = 239;

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | ((i64::from(to) - i64::from(from) - 4) / 4) as u16 as u32
}

/// Whether the code is a program with such a product, and now takes the lamps' loss off. `len`: the length of the title's own code.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    // (what `dim::patch` puts at the beginning: the register of the bits)
    let Some(n) = crate::dim::register(code) else {
        return false;
    };
    let Some(&(_, at, own)) = ROWS.iter().find(|r| r.0 as usize == len && word(code, r.1) == r.2) else {
        return false;
    };
    let to = code.len() as u32;
    let (x, h, v) = (own >> 17 & 0xFF, SPARE, |r: u32| 256 + r);
    let block = [
        own,
        0xD549_0000 | h, v(n) | (128 + 6) << 9 | (128 + 1) << 18, // v_bfe_i32 h, n, 6, 1       (all bits from 64 on)
        0x3600_0000 | h << 17 | n << 9 | v(h),                    // v_and_b32 h, h, n
        0x3600_0000 | h << 17 | h << 9 | (128 + 7),               // v_and_b32 h, 7, h
        0x7E00_0C00 | h << 17 | v(h),                             // v_cvt_f32_u32 h, h
        0x1000_00FF | h << 17 | h << 9, 0xBE12_4925,              // v_mul_f32 h, -1/7, h
        0x0600_0000 | h << 17 | h << 9 | 242,                     // v_add_f32 h, 1.0, h
        0x1000_0000 | x << 17 | x << 9 | v(h),                    // v_mul_f32 x, h, x
        branch(to + 40, at + 4),
    ];
    if (to - at) / 4 + 12 > 0x7FFF {
        return false;
    }
    for w in block {
        code.extend_from_slice(&w.to_le_bytes());
    }
    code[at as usize..at as usize + 4].copy_from_slice(&branch(at, to).to_le_bytes());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program_goes_to_its_block_and_comes_back() {
        assert!(ROWS.is_sorted());
        for &(len, at, own) in ROWS {
            assert!(at + 4 < len && len % 4 == 0 && own >> 25 == 7 && own & 0x100 != 0);
            let mut c = vec![0u8; len as usize];
            c[at as usize..at as usize + 4].copy_from_slice(&own.to_le_bytes());
            let before = c.clone();
            assert!(!patch(&mut c, len as usize) && c == before); // (without the bits)
            c[0x18..0x1C].copy_from_slice(&(0x7E00_0280u32 | 89 << 17).to_le_bytes());
            c.resize(len as usize + 400, 0);
            assert!(patch(&mut c, len as usize));
            let to = |from: u32| (i64::from(from) + 4 + 4 * i64::from(word(&c, from) as u16 as i16)) as u32;
            assert_eq!((to(at), to(len + 440), c.len() as u32), (len + 400, at + 4, len + 444));
            assert_eq!((word(&c, len + 400), word(&c, len + 404) & 0xFF, word(&c, len + 408) & 0x1FF), (own, SPARE, 256 + 89));
        }
    }
}
