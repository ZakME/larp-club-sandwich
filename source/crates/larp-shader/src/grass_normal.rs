//! The normal of a blade of grass in reflections. The street makes most kinds of grass shorter and not narrower, and so do we now for the rays
//! (`rtultra/grass.rs` in `larp-hle`): the third column of such a blade's matrix is shorter than the first. The hit program takes a normal through
//! the matrix as it is, and it came out turned: 19 to 31 degrees for a blade of .3 of its height. The street takes it through the turn alone, without
//! a scale (its mesh program, df4b2c7798c14c90, 0x3b48-0x3bac). The same here: the third column times |first| / |third|, before the program takes
//! the normal through the matrix. Grass's rows of `by_hash/code.rs` lean the normal to that same column right after (0x125d8), so it has to be the
//! column and not the normal's own part: with the lean half as strong blades got a fifth too dark (measured, 2026-12-24).
//! Only what has grass's mask (0x02); 1 for a blade scaled evenly. `standard_albedo` alone: the plain program (244d33bb) shades the street's own
//! screen probes, whose rays do not ask for our grass, and ground cover of `standard_batch` (0xDE) is scaled evenly on the street too.
//! Found by the stored length and the words; the block goes to the end, so after `hit_sun` and those that know programs by their length.

const STORED: usize = 75392;
/// `v_mul_legacy_f32 v33, v35, v34`: the last part of the model's normal (v41, v32, v33), of length 1.
const AT: usize = 0x12c8;
/// The word there, and those around it: the other two parts before, the matrix's first products after.
const AROUND: [u32; 7] = [0x0E52_3F22, 0x0E40_4122, 0x0E42_4523, 0x0E26_2729, 0x0E2C_2D29, 0x0E3E_2129, 0x5626_4114];
/// v31, v34, v35 and vcc are written before they are read behind it, the third column is read by nothing but that; scc is not touched.
const BLOCK: [u32; 16] = [
    0x0E42_4523, // v_mul_legacy_f32 v33, v35, v34     (as it was)
    0x103E_2D16, // v_mul_f32 v31, v22, v22            first column: v22, v19, v16
    0x563E_2713, // v_fmac_f32 v31, v19, v19
    0x563E_2110, // v_fmac_f32 v31, v16, v16
    0x1046_3118, // v_mul_f32 v35, v24, v24            third: v24, v21, v18
    0x5646_2B15, // v_fmac_f32 v35, v21, v21
    0x5646_2512, // v_fmac_f32 v35, v18, v18
    0x7E46_5523, // v_rcp_f32 v35, v35
    0x103E_471F, // v_mul_f32 v31, v31, v35
    0x7E3E_671F, // v_sqrt_f32 v31, v31
    0x2C46_1E98, // v_lshrrev_b32 v35, 24, v15         the instance's mask
    0x7D84_4682, // v_cmp_eq_u32 vcc, 2, v35
    0x023E_3EF2, // v_cndmask_b32 v31, 1.0, v31, vcc
    0x1030_311F, // v_mul_f32 v24, v31, v24
    0x102A_2B1F, // v_mul_f32 v21, v31, v21
    0x1024_251F, // v_mul_f32 v18, v31, v18
];

/// `s_branch` from one place to another.
fn branch(from: usize, to: usize) -> u32 {
    0xBF82_0000 | u32::from(((to as i64 - from as i64 - 4) / 4) as u16)
}

pub(crate) fn patch(code: &mut Vec<u8>, stored: usize) -> bool {
    let word = |c: &[u8], at: usize| u32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]);
    if stored != STORED || code.len() < stored || !code.len().is_multiple_of(4) || AROUND.iter().enumerate().any(|(i, w)| word(code, AT - 8 + 4 * i) != *w) {
        return false;
    }
    let to = code.len();
    let last = to + 4 * BLOCK.len();
    if (last - AT) / 4 > 0x7FFF {
        return false;
    }
    for w in BLOCK {
        code.extend(w.to_le_bytes());
    }
    code.extend(branch(last, AT + 4).to_le_bytes());
    code[AT..AT + 4].copy_from_slice(&branch(AT, to).to_le_bytes());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's words from 0x12c0 to 0x130c: the model's normal made one long, through the matrix, made one long again.
    const WORDS: [u32; 19] = [
        0x0E52_3F22, 0x0E40_4122, 0x0E42_4523, 0x0E26_2729, 0x0E2C_2D29, 0x0E3E_2129, 0x5626_4114, 0x562C_4117, 0x563E_4111, 0x5626_4315, 0x562C_4318, 0x563E_4312,
        0x0E28_2713, 0x5628_2D16, 0x5628_3F1F, 0x7E22_5D14, 0x0E24_2711, 0x0E46_2D11, 0x0E22_3F11,
    ];

    fn stock() -> Vec<u8> {
        let mut c = vec![0u8; STORED];
        for (i, w) in WORDS.iter().enumerate() {
            c[AT - 8 + 4 * i..][..4].copy_from_slice(&w.to_le_bytes());
        }
        c
    }

    /// Runs `code` from 0x12c0 to 0x130c for one lane: the instructions of the two pieces, nothing else.
    fn run(code: &[u8], v: &mut [u32; 64]) {
        let (mut at, mut vcc) = (AT - 8, false);
        for _ in 0..64 {
            if at == 0x130c {
                return;
            }
            let w = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
            at += 4;
            if w >> 16 == 0xBF82 {
                at = (at as i64 + 4 * i64::from(w as u16 as i16)) as usize;
                continue;
            }
            let s = |v: &[u32; 64]| match w & 511 {
                n @ 128..=192 => n - 128,
                242 => 1f32.to_bits(),
                n @ 256..=511 => v[n as usize - 256],
                n => panic!("operand {n}"),
            };
            let f = |v: &[u32; 64]| f32::from_bits(s(v));
            let (d, b) = ((w >> 17 & 255) as usize, (w >> 9 & 255) as usize);
            let y = f32::from_bits(v[b]);
            match w >> 25 {
                0x3E if d == 0xC2 => vcc = s(v) == v[b],
                0x3F => {
                    v[d] = match b {
                        0x2A => 1.0 / f(v),
                        0x2E => 1.0 / f(v).sqrt(),
                        0x33 => f(v).sqrt(),
                        _ => panic!("{w:08x}"),
                    }
                    .to_bits()
                }
                0x01 => v[d] = if vcc { v[b] } else { s(v) },
                0x07 => v[d] = if f(v) == 0.0 || y == 0.0 { 0 } else { (f(v) * y).to_bits() },
                0x08 => v[d] = (f(v) * y).to_bits(),
                0x16 => v[d] = v[b] >> (s(v) & 31),
                0x2B => v[d] = f(v).mul_add(y, f32::from_bits(v[d])).to_bits(),
                _ => panic!("{w:08x}"),
            }
        }
        panic!("no way back");
    }

    /// The world's normal of the model's `n` for a turn, a scale for the width and one for the height, and a mask.
    fn normal(code: &[u8], r: [[f32; 3]; 3], wide: f32, high: f32, n: [f32; 3], mask: u32) -> [f32; 3] {
        let mut v = [0u32; 64];
        for (row, first) in [22, 19, 16].into_iter().enumerate() {
            for (column, scale) in [wide, wide, high].into_iter().enumerate() {
                v[first + column] = (r[row][column] * scale).to_bits();
            }
        }
        let l2 = n.iter().map(|x| x * x).sum::<f32>();
        (v[31], v[32], v[35], v[34]) = (n[0].to_bits(), n[1].to_bits(), n[2].to_bits(), (1.0 / l2.sqrt()).to_bits());
        v[15] = mask << 24 | 0x1234;
        run(code, &mut v);
        [v[35], v[18], v[17]].map(f32::from_bits)
    }

    #[test]
    fn the_axis_grass_leans_to_is_as_long_as_the_normal() {
        let mut c = stock();
        assert!(patch(&mut c, STORED));
        // Up to where grass's rows go on with both (0x12f0): the normal, and the third column.
        let end = 0x12f0;
        c[end..end + 4].copy_from_slice(&branch(end, 0x130c).to_le_bytes());
        for (wide, high) in [(1.0f32, 0.3f32), (1.0, 0.5), (0.5, 0.5), (1.0, 1.0)] {
            let r = turn(0.4, 0.3, 0.2);
            let mut v = [0u32; 64];
            for (row, first) in [22, 19, 16].into_iter().enumerate() {
                for (column, scale) in [wide, wide, high].into_iter().enumerate() {
                    v[first + column] = (r[row][column] * scale).to_bits();
                }
            }
            (v[31], v[32], v[35], v[34]) = (0.6f32.to_bits(), 0, 0.8f32.to_bits(), 1f32.to_bits());
            v[15] = 2 << 24;
            run(&c, &mut v);
            for (row, (normal, up)) in [(22, 24), (19, 21), (31, 18)].into_iter().enumerate() {
                assert!((f32::from_bits(v[normal]) - wide * (0.6 * r[row][0] + 0.8 * r[row][2])).abs() < 1e-6);
                assert!((f32::from_bits(v[up]) - wide * r[row][2]).abs() < 1e-6);
            }
        }
    }

    fn degrees(a: [f32; 3], b: [f32; 3]) -> f32 {
        let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        cross.iter().map(|x| x * x).sum::<f32>().sqrt().atan2((0..3).map(|i| a[i] * b[i]).sum()).to_degrees()
    }

    /// A turn from three angles.
    fn turn(a: f32, b: f32, c: f32) -> [[f32; 3]; 3] {
        let ((sa, ca), (sb, cb), (sc, cc)) = (a.sin_cos(), b.sin_cos(), c.sin_cos());
        [[ca * cb, ca * sb * sc - sa * cc, ca * sb * cc + sa * sc], [sa * cb, sa * sb * sc + ca * cc, sa * sb * cc - ca * sc], [-sb, cb * sc, cb * cc]]
    }

    #[test]
    fn a_blades_normal_is_turned_and_not_scaled() {
        let (old, mut new) = (stock(), stock());
        assert!(patch(&mut new, STORED));
        let mut most_before = 0f32;
        for i in 0..600 {
            let x = i as f32;
            let r = turn(x * 0.7, x * 0.031 % 0.6, x * 0.043 % 0.6);
            let n = [(x * 1.3).sin() * 0.7, (x * 2.1).cos() * 0.7, 1.0 - (i % 9) as f32 * 0.25];
            let street = [0, 1, 2].map(|k| (0..3).map(|j| r[k][j] * n[j]).sum::<f32>());
            let high = [1.0, 0.75, 0.5, 0.3, 0.12][i % 5];
            assert!(degrees(normal(&new, r, 1.0, high, n, 2), street) < 0.05, "{i}");
            most_before = most_before.max(degrees(normal(&old, r, 1.0, high, n, 2), street));
            // Scaled evenly: as it was.
            assert!(degrees(normal(&new, r, high, high, n, 2), street) < 0.05, "{i}");
            // All else: the same bits.
            for mask in [0u32, 1, 4, 0x40, 0x80, 0xC0, 0x42] {
                assert_eq!(normal(&new, r, 1.0, high, n, mask).map(f32::to_bits), normal(&old, r, 1.0, high, n, mask).map(f32::to_bits), "{i} {mask}");
            }
        }
        assert!(most_before > 19.0, "{most_before}");
    }

    #[test]
    fn it_goes_out_and_comes_back_behind_what_is_there() {
        for more in [0usize, 1236] {
            let mut c = stock();
            c.resize(STORED + more, 0x55);
            let before = c.clone();
            assert!(patch(&mut c, STORED) && !patch(&mut c, STORED));
            assert_eq!(c.len(), before.len() + 68);
            assert!((0..before.len()).all(|i| c[i] == before[i] || (AT..AT + 4).contains(&i)));
        }
        assert!(!patch(&mut vec![0u8; STORED], STORED));
        assert!(!patch(&mut stock(), 83008));
    }
}
