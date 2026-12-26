//! People who sit in a car lose the light around twice in a reflection, and the street not even once by a fixed number.
//!
//! The hit programs (`CS_RaytracingResolve_*`) take the light around times `1 + (c - 1) b`: `c` the scene's +0x740 (0.25), `b` a byte
//! of the thing, 1 for what is indoors (lamps that are for indoors or outdoors only go by the same byte). People in cars have it, on
//! every pixel. It stands for the walls that the irradiance cache is too coarse for. No program of the street reads that constant:
//! there the probes' own rays meet the car. Since the cars' shade ([`crate::dim`]) counts those rays for reflections too, a quarter of
//! what is left was left. So the factor is 1 for people (the mask of [`crate::person`]); everything else keeps the title's.
//!
//! ```text
//! at the factor    s_branch one; s_nop                 (v_fma_f32 d, c - 1, b, 1.0)
//! one:             the same; v_cndmask_b32 d, d, 1.0, people; s_branch back
//! ```
//!
//! The rows go by the length and the words, not by the key, so they hold for our own copies too (`rtultra/paint.rs`).

/// (length, where the factor is made, its two words, the mask of people).
type Row = (u32, u32, u32, u32, u8);
const ROWS: &[Row] = &include!("seat_rows.rs");

fn word(code: &[u8], at: u32) -> u32 {
    let at = at as usize;
    code.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn branch(from: u32, to: u32) -> u32 {
    0xBF82_0000 | ((i64::from(to) - i64::from(from) - 4) / 4) as u16 as u32
}

fn block(&(_, at, a, b, mask): &Row, to: u32) -> [u32; 5] {
    let d = a & 0xFF;
    [a, b, 0xD501_0000 | d, (256 + d) | 242 << 9 | u32::from(mask) << 18, branch(to + 16, at + 8)]
}

/// Whether the code is a hit program that can meet people, and now leaves them the light around. `len`: the length of the title's own
/// code.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let from = ROWS.partition_point(|r| (r.0 as usize) < len);
    let Some(row) = ROWS[from..].iter().take_while(|r| r.0 as usize == len).find(|r| word(code, r.1) == r.2 && word(code, r.1 + 4) == r.3)
    else {
        return false;
    };
    let (at, to) = (row.1, code.len() as u32);
    if (to - at) / 4 + 6 > 0x7FFF {
        return false;
    }
    for w in block(row, to) {
        code.extend_from_slice(&w.to_le_bytes());
    }
    for (at, w) in [(at, branch(at, to)), (at + 4, 0xBF80_0000)] {
        code[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ped_standard_muv`: v89 = v90 x v54 + 1, people in s21.
    #[test]
    fn the_words_are_the_right_ones() {
        let row = ROWS.iter().find(|r| r.0 == 0x1CCC0 && r.1 == 0x120A4).unwrap();
        assert_eq!(block(row, 0x1CD0C), [0xD54B_0059, 0x03CA_6D5A, 0xD501_0059, 0x0055_E559, 0xBF82_D4E3]);
    }

    #[test]
    fn every_program_goes_to_its_block_and_comes_back() {
        assert!(ROWS.is_sorted());
        for r in ROWS {
            assert!(r.2 >> 8 == 0xD5_4B00 && r.3 >> 18 == 242 && r.4 < 104);
            let mut c = vec![0u8; r.0 as usize];
            for (at, w) in [(r.1, r.2), (r.1 + 4, r.3)] {
                c[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
            }
            assert!(!patch(&mut c.clone(), r.0 as usize + 4));
            c.resize(r.0 as usize + 400, 0);
            assert!(patch(&mut c, r.0 as usize));
            let to = |from: u32| (i64::from(from) + 4 + 4 * i64::from(word(&c, from) as u16 as i16)) as u32;
            assert_eq!((to(r.1), to(r.0 + 416), c.len() as u32), (r.0 + 400, r.1 + 8, r.0 + 420));
            assert!(!patch(&mut c, r.0 as usize));
        }
    }

    /// With real programs (`LARP_SEAT_PROGRAMS`, a folder of .dxbc): who gets it, that all it changes are the two words and the end,
    /// and that every one still translates.
    #[test]
    fn real_programs() {
        let Ok(dir) = std::env::var("LARP_SEAT_PROGRAMS") else { return };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "dxbc")).collect();
        files.sort();
        let (mut with, mut without, mut persons) = (0, 0, 0);
        for f in files {
            let raw = std::fs::read(&f).unwrap();
            let native = crate::emit::translated_program(&crate::Container::parse(&raw).unwrap()).unwrap();
            let name = f.file_stem().unwrap().to_string_lossy().into_owned();
            let (code, len) = (native.patched_code(), native.code.len());
            let Some(r) = ROWS.iter().find(|r| r.0 as usize == len && word(&native.code, r.1) == r.2 && word(&native.code, r.1 + 4) == r.3) else {
                println!("without {name}");
                without += 1;
                continue;
            };
            let to = (i64::from(r.1) + 4 + 4 * i64::from(word(&code, r.1) as u16 as i16)) as u32;
            assert!(word(&code, r.1) >> 16 == 0xBF82 && to as usize >= len, "{name}");
            assert_eq!([0, 4, 8, 12, 16].map(|k| word(&code, to + k)), block(r, to), "{name}");
            persons += usize::from(to >= len as u32 + 76);
            with += 1;
            crate::ir::build(&code, native.wave64, native.vgprs).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            if std::env::var("LARP_SEAT_WHOLE").is_ok_and(|w| w.split(',').any(|w| name.ends_with(w))) {
                let made = crate::emit::translate(&raw).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                println!("translated {name}: {} bytes", made.dxil.len());
            }
        }
        println!("with {with}, without {without}, behind person.rs' block {persons}");
    }
}
