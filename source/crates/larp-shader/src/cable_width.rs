//! The width of cables (power lines) in the ray structure, for the ones that stand behind the camera.
//!
//! `bvh_skinning:CSComputeCable*` makes a flat ribbon of every cable each frame, turned to the camera. Like the street's vertex program it
//! makes cables thinner than a pixel wider: x pixels become x + .5 * clamp01(x). It gets "pixels a metre" from the depth before the
//! camera, `max(.01, dot(r, forward))`. What a pane shows stands behind the camera as a rule: the depth is held at 1 cm, x is far too
//! large, and nothing is added. The ribbon is .9 wide as well, the street's is 1. A thin wire is then half a pixel, and one ray a pixel
//! misses it in every second column: dashes that crawl as the wire sways.
//!
//! Measured live: cables behind the camera get 1.66 times the pixels in glass, those before it 1.14; the gaps of a thin wire
//! at 16 m go from 45 to 12-15 % of its columns. The street's line is still about 1.5 times wider (not explained).
//!
//! ```text
//! v_max_f32 z, 0.01, z ; v_rcp_f32 z, z   ->   v_mov_b32 z, q ; s_nop ; s_nop     q = 1/|r|, made by the v_rsq_f32 q, q just before
//! +-0.9 (0x3f666666, 0xbf666666)          ->   +-1.0
//! ```

const RSQ: u32 = 0x7E00_5D00;

/// Whether the code is one of the two programs, and now has the width.
pub fn patch(code: &mut [u8], len: usize) -> bool {
    if len != 1920 && len != 2112 {
        return false;
    }
    let mut w: Vec<u32> = code.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let depth: Vec<usize> = (1..w.len() - 2)
        .filter(|&i| {
            let z = w[i] >> 17 & 0xFF;
            let q = w[i - 1] & 0xFF;
            w[i] == 0x2000_00FF | z << 17 | z << 9 && w[i + 1] == 0x3C23_D70A && w[i + 2] == 0x7E00_5500 | z << 17 | z && w[i - 1] == RSQ | q << 17 | q
        })
        .collect();
    let find = |x: u32| w.iter().enumerate().filter(|&(_, &a)| a == x).map(|(i, _)| i).collect::<Vec<_>>();
    let (plus, minus) = (find(0x3F66_6666), find(0xBF66_6666));
    let ([i], [p], [m]) = (&depth[..], &plus[..], &minus[..]) else { return false };
    let (i, p, m) = (*i, *p, *m);
    let (z, q) = (w[i] >> 17 & 0xFF, w[i - 1] & 0xFF);
    w[i] = 0x7E00_0300 | z << 17 | q;
    w[i + 1] = 0xBF80_0000;
    w[i + 2] = 0xBF80_0000;
    w[p] = 0x3F80_0000;
    w[m] = 0xBF80_0000;
    for (c, a) in code.chunks_exact_mut(4).zip(&w) {
        c.copy_from_slice(&a.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's programs, where `LARP_HIT_PROGRAMS` has them: both programs of the cables get it once, no other changes, and all are translated.
    #[test]
    fn real_programs() {
        let mut with = Vec::new();
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let mut code = native.code.clone();
            let changed = patch(&mut code, native.code.len());
            assert_eq!(changed, code != native.code, "{name}");
            if !changed {
                continue;
            }
            let differ = code.chunks_exact(4).zip(native.code.chunks_exact(4)).filter(|(a, b)| a != b).count();
            assert_eq!(differ, 5, "{name}");
            assert_eq!(native.patched_code(), code, "{name}: built in, and no other rule touches it");
            assert!(!patch(&mut code, native.code.len()), "{name}: twice");
            assert!(crate::emit::translate(&data).is_ok(), "{name}");
            println!("cable_width: {name} is translated");
            with.push(name);
        }
        assert!(with.is_empty() || with.len() == 2, "{with:?}");
    }
}
