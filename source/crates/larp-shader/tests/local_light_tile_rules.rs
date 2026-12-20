//! The local-light shadow tile programs' wave rules in `emit/by_hash/whole.rs`.
//!
//! With 0x2620618869072a85 as `WaveWide` and 0xf0c91b4d2578f5bf as `LanePairs`, the
//! ray-traced local shadows above Low showed black squares on NVIDIA (32-lane host waves).
//! The mapping that does not: 2620 as `LanePairs` (each host thread two console lanes, the
//! tile's 64 lanes one host wave), f0c9 and eb9a057a81d18c42 as `WaveWide` (the two host
//! waves exchange the tile's values). From Fidelity (808squigg, GPL-3.0), ported from
//! Amelo32/larp larp-more-better 1.6.6-pre.4.
//!
//! Here, not in `src/`: a test in `emit/by_hash.rs` would change `larp_shader::sources()`
//! and so the key of every kept translation. Read from the text of `whole.rs`, one
//! `(0x<hash>, Rule::<Name>),` entry a line.

use std::path::Path;

/// Every rule `whole.rs` gives the program `hash` (lower-case hex, no `0x`, no `_`).
fn rules(hash: &str) -> Vec<String> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/whole.rs")).unwrap();
    text.lines()
        .map(|l| l.split("//").next().unwrap().replace(['_', ' '], "").to_ascii_lowercase())
        .filter_map(|l| {
            let rest = l.strip_prefix(&format!("(0x{hash},rule::"))?;
            Some(rest.trim_end_matches(&[')', ','][..]).to_owned())
        })
        .collect()
}

#[test]
fn local_light_tiles_take_the_mapping_without_black_squares() {
    for (hash, rule) in [
        ("2620618869072a85", "lanepairs"),
        ("f0c91b4d2578f5bf", "wavewide"),
        ("eb9a057a81d18c42", "wavewide"),
    ] {
        assert_eq!(rules(hash), [rule], "{hash}: exactly one entry, {rule}");
    }
}
