//! Raw reflections at GI Ultra: the resolve that runs in place of the filters and
//! `CS_TemporalResolve2_Opaque_FrameStatistics` when the reflections are resolved
//! directly (4031c6c05fa7ec48), and the `BilateralBlur` after it (dce085c07b9414b6),
//! by the rules of `code.rs` that name `s97`.
//!
//! Ported from Fidelity's `reflection_raw.rs` (its GI Ultra tests; GPL-3.0-or-later).
//! Our `reflection_filter.rs` and `reflection_cache.rs` cover the filters' and the
//! opaque resolve's rules, so only the two programs added with Foxhound's RR work
//! are tested here. The layout of `code.rs` is assumed as there (`Code {`,
//! `fnv: 0x..,`, `from: 0x..,` and `to: 0x..,` each on one line, `words: &[` closed
//! by `]` outside comments).

use std::path::Path;

const ULTRA: &str = "0xe827_beb1_db4e_c962"; // 4031c6c05fa7ec48, the resolve at GI Ultra
const BLUR: &str = "0x6721_298c_9635_0f88"; // dce085c07b9414b6, BilateralBlur, after it

/// A rule of `code.rs`: the bytes it
/// replaces and its words.
struct Rule {
    from: usize,
    to: usize,
    words: Vec<u32>,
}

impl Rule {
    /// Its instructions ([`text_at`]).
    fn text(&self) -> Vec<String> {
        text_at(self.from, &self.words)
    }

    /// Whether it is one of the raw reflections': it names `s97`.
    fn raw(&self) -> bool {
        self.text().iter().any(|t| t.contains("s97"))
    }
}

/// The rules of `code.rs` whose `fnv` is `fnv`, in table order.
fn rules(fnv: &str) -> Vec<Rule> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/code.rs");
    let text = std::fs::read_to_string(path).unwrap();
    let field = |rule: &str, name: &str| {
        let value = rule.split(&format!("{name}: 0x")).nth(1).unwrap().split(',').next().unwrap();
        usize::from_str_radix(value, 16).unwrap()
    };
    let mut rules = Vec::new();
    for rule in text.split("Code {").skip(1) {
        if !rule.contains(&format!("fnv: {fnv},")) {
            continue;
        }
        let mut words = Vec::new();
        let list = rule.split("words: &[").nth(1).unwrap();
        for line in list.lines().map(|l| l.split("//").next().unwrap().trim()) {
            let (line, end) = match line.split_once(']') {
                Some((line, _)) => (line, true),
                None => (line, false),
            };
            for word in line.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                let hex = word.trim_start_matches("0x").replace('_', "");
                words.push(u32::from_str_radix(&hex, 16).unwrap());
            }
            if end {
                break;
            }
        }
        rules.push(Rule { from: field(rule, "from"), to: field(rule, "to"), words });
    }
    assert!(!rules.is_empty(), "no rule with fnv {fnv}");
    rules
}

/// The raw reflections' rules of a program, in table order: the one that keeps the
/// word and the one that shifts by it.
fn raw_rules(fnv: &str) -> [Rule; 2] {
    let raw: Vec<Rule> = rules(fnv).into_iter().filter(Rule::raw).collect();
    raw.try_into().unwrap_or_else(|r: Vec<Rule>| panic!("{fnv}: {} rules name s97", r.len()))
}

/// `words`, which start at `at` in their program, in SP3 syntax (the programs are of
/// 64-lane waves), with a branch as its name and its target's place in the program: a
/// branch's word holds the distance in words from the instruction after it, and the
/// decoder takes no branch out of what it is given.
fn text_at(at: usize, words: &[u32]) -> Vec<String> {
    const S_NOP: u32 = 0xBF80_0000;
    let own = |w: u32| matches!(w >> 16, 0xBF81 | 0xBF82 | 0xBF84 | 0xBF85 | 0xBF88);
    let plain: Vec<u32> = words.iter().map(|&w| if own(w) { S_NOP } else { w }).collect();
    let mut bytes: Vec<u8> = plain.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm, so the decoder ends there
    let insts = larp_shader::gfx10::decode(&bytes).unwrap();
    let mut out: Vec<String> = insts[..insts.len() - 1].iter().map(|i| i.text(true)).collect();
    if words.iter().any(|&w| own(w)) {
        // A line a word: no instruction of two words beside a branch.
        assert_eq!(out.len(), words.len(), "a branch among instructions of two words");
        for (k, &w) in words.iter().enumerate().filter(|(_, w)| own(**w)) {
            let to = (at + 4 * k + 4).wrapping_add_signed(4 * isize::from(w as u16 as i16));
            out[k] = match w >> 16 {
                0xBF81 => "s_endpgm".to_owned(),
                0xBF82 => format!("s_branch {to:#x}"),
                0xBF84 => format!("s_cbranch_scc0 {to:#x}"),
                0xBF85 => format!("s_cbranch_scc1 {to:#x}"),
                _ => format!("s_cbranch_execz {to:#x}"),
            };
        }
    }
    out
}

/// What `v_lshrrev_b32 dst, s97, src` leaves in `dst` for `value` in `src` and `word`
/// in `s97`: the instruction shifts by the low five bits.
fn shifted(value: u32, word: u32) -> u32 {
    value >> (word & 31)
}

/// The word while Ray Reconstruction takes the frames (`larp_gpu`'s `rr::raw::ON`).
const ON: u32 = 31;

#[test]
fn at_ultra_each_program_keeps_the_word_as_it_is_entered() {
    // The resolve reads dword 6 itself (`s6` at 0x1080, the title's argument) and writes
    // `s7` at 0x38 before reading it: its word is at dword 7. The blur writes `s6` at
    // 0x1c before reading it: its word is at dword 6. Both in their first `v_nop`.
    let [keep, _] = raw_rules(ULTRA);
    assert_eq!((keep.from, keep.to), (0x0, 0xc));
    assert_eq!(keep.text(), ["s_mov_b32 s97, s7", "s_mov_b32 s98, lit(0x3f666666)"]);
    assert_eq!(keep.words[0], 0xBEE1_0307);
    let [keep, _] = raw_rules(BLUR);
    assert_eq!((keep.from, keep.to), (0x0, 0xc));
    assert_eq!(keep.words, [0xBEE1_0306, 0xBF80_0000, 0xBF80_0000]);
    assert_eq!(keep.text()[0], "s_mov_b32 s97, s6");
}

#[test]
fn at_ultra_the_resolve_mixes_no_earlier_frame_in_where_the_pixel_has_a_ray() {
    let [keep, shift] = raw_rules(ULTRA);
    assert_eq!((shift.from, shift.to), (0x1e70, 0x1e98));
    // The title's: the weight without a ray this frame, 1.0 or 0.9 (a literal), then
    // `1 - 1 / n` made in `v11`, which `v_cndmask_b32 v13, v4, v11, s[20:21]` at 0x1e98
    // (not replaced) takes where the pixel has a ray.
    let title = [
        0xD501_0004, 0x0011_FEF2, 0x3F66_6666, 0x0E12_1909, 0x0818_0F10, 0x2012_12F2, 0x7E12_1109, 0x7E16_0B09,
        0x7E16_570B, 0x0816_16F2,
    ];
    let was = text_at(0x1e70, &title);
    assert_eq!(was[0], "v_cndmask_b32 v4, 1.0, lit(0x3f666666), s[4:5]");
    assert_eq!(was[7], "v_sub_f32 v11, 1.0, v11");
    let now = shift.text();
    // The literal is in `s98`, the seven after it a word earlier, and the shift last.
    assert_eq!(now[0], was[0].replace("lit(0x3f666666)", "s98"));
    assert_eq!(keep.words[1..], [0xBEE2_03FF, 0x3F66_6666]);
    assert_eq!(now[1..8], was[1..8]);
    assert_eq!(shift.words[2..9], title[3..10]);
    assert_eq!(now[8], "v_lshrrev_b32 v11, s97, v11");
    // `1 - 1 / n` for n frames kept is a float from 0 to 1: by 31 it is 0.0, by 0 itself.
    for n in 1..=64u32 {
        let w = 1.0 - 1.0 / n as f32;
        assert_eq!(f32::from_bits(shifted(w.to_bits(), ON)), 0.0);
        assert_eq!(shifted(w.to_bits(), 0), w.to_bits());
    }
}

#[test]
fn at_ultra_the_blur_takes_no_mean_by_the_word() {
    let [_, rule] = raw_rules(BLUR);
    assert_eq!((rule.from, rule.to), (0x110, 0x11c));
    assert_eq!(rule.text(), ["v_and_or_b32 v2, v2, 4, s97", "s_mov_b64 s[52:53], exec"]);
    // The title's: bit 2 of the packed word, the mask the store branch (0x788) takes back,
    // and a wait, a no-op in translation.
    let was = text_at(0x110, &[0x3604_0484, 0xBEB4_047E, 0xBF8C_C07F]);
    assert_eq!(was, ["v_and_b32 v2, 4, v2", "s_mov_b64 s[52:53], exec", "s_waitcnt lgkmcnt(0)"]);
    // `v_cmpx_eq_u32 exec, 0, v2` at 0x124 keeps the pixels that take the mean: by 0 the
    // bit is the title's, by 31 no pixel is kept.
    let tested = |packed: u32, word: u32| (packed & 4) | word;
    for packed in [0u32, 1, 4, 5, 0xffff_fffb] {
        assert_eq!(tested(packed, 0), packed & 4);
        assert_ne!(tested(packed, ON), 0);
    }
}
