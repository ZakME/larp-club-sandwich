//! (local) `LARP_LIVE_DIR=<dir>`: live controls from files in a directory, read every 300 ms, for
//! finding which draws make a picture wrong while the game runs (from the LarpFast tree's module;
//! the lists tied to that tree's replacement variants are left out):
//! - `skip.txt`: shader hashes (16 hex digits each, anything else between them ignored); a draw or
//!   dispatch with any of them in its pipeline is dropped, as with `LARP_SKIP_PIPELINES`, but the
//!   list is re-read when the file changes.
//! - `dump` (any content): the draws and dispatches of the next half second are listed in
//!   `drawn.txt`, one line per pipeline (its stages and hashes) with how many it had; the trigger
//!   file is removed.
//! - `variant.txt`: lines of a shader hash and a number (1 without one); dispatches and draws of a
//!   pipeline with that shader run a second translation of it, made with the translator's live
//!   variant set to the number (`larp_shader::emit::live_variant`), in place of the stock one.
//!   Emptying the file puts the stock translation back at once; a variant is made once per
//!   pipeline and number and kept for the run. Not for pixel programs drawn through their quad
//!   mask variant.
//! - `set.txt`: lines of a settings key and a choice (`rt_dynamic_shadows off`, `bvh_quality ultra`,
//!   `default` for the title's own); each time the file changes its lines are given to the F10
//!   menu's own change path ([`take_sets`], taken by `larp-hle`), for this run only: nothing is
//!   written to settings.ini. What each came to is appended to `set.log`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::Duration;

static SKIP: RwLock<Vec<String>> = RwLock::new(Vec::new());
static ANY_SKIP: AtomicBool = AtomicBool::new(false);
static VARIANT: RwLock<Vec<(String, u32)>> = RwLock::new(Vec::new());
static ANY_VARIANT: AtomicBool = AtomicBool::new(false);
static DUMPING: AtomicBool = AtomicBool::new(false);
/// `switch.txt`: lines of a name and a whole number (`rr_sun 0`), read like the other files; a
/// switch a part of the layer asks for by name ([`switch`]) while the game runs.
static SWITCHES: RwLock<Vec<(String, i64)>> = RwLock::new(Vec::new());
static ANY_SWITCH: AtomicBool = AtomicBool::new(false);

/// `switch.txt`'s pairs.
fn switches_in(text: &str) -> Vec<(String, i64)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split('#').next().unwrap_or("").split_whitespace();
            let name = words.next()?.to_ascii_lowercase();
            let value = words.next().and_then(|v| v.parse().ok()).unwrap_or(1);
            Some((name, value))
        })
        .collect()
}

/// The live value of the switch `name` in `switch.txt`, if the file names it now.
pub(crate) fn switch(name: &str) -> Option<i64> {
    if !ANY_SWITCH.load(Relaxed) {
        return None;
    }
    SWITCHES.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(n, _)| n == name).map(|(_, v)| *v)
}
static DRAWN: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
static SETS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static ANY_SET: AtomicBool = AtomicBool::new(false);

/// `set.txt`'s pairs: a key and the rest of its line.
fn sets_in(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.split('#').next().unwrap_or("").trim();
            let (key, value) = line.split_once(char::is_whitespace)?;
            Some((key.trim().trim_end_matches('=').to_ascii_lowercase(), value.trim().trim_start_matches('=').trim().to_owned()))
        })
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// Whether `set.txt` has lines not yet taken (one load).
pub fn any_set() -> bool {
    ANY_SET.load(Relaxed)
}

/// The settings `set.txt` asked for since the last call.
pub fn take_sets() -> Vec<(String, String)> {
    ANY_SET.store(false, Relaxed);
    std::mem::take(&mut *SETS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// What a `set.txt` line came to, for `set.log` in the folder.
pub fn set_said(line: &str) {
    tracing::info!("live controls: set {line} (local)");
    if let Some(dir) = std::env::var_os("LARP_LIVE_DIR").map(PathBuf::from) {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("set.log")) {
            let _ = writeln!(f, "{line}");
        }
    }
}

pub(crate) fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let Some(dir) = std::env::var_os("LARP_LIVE_DIR").map(PathBuf::from) else {
            return;
        };
        let _ = std::fs::create_dir_all(&dir);
        tracing::info!(dir = %dir.display(), "live controls: skip.txt and dump read every 300 ms (local)");
        let _ = std::thread::Builder::new().name("larp live".into()).spawn(move || poll(&dir));
    });
}

fn hashes_in(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_hexdigit()).filter(|w| w.len() == 16).map(str::to_ascii_lowercase).collect()
}

/// `variant.txt`'s pairs: each 16-digit hash with the number after it on its line (1 without one).
fn variants_in(text: &str) -> Vec<(String, u32)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
            let hash = words.find(|w| w.len() == 16 && w.bytes().all(|b| b.is_ascii_hexdigit()))?;
            let n = words.find_map(|w| w.parse::<u32>().ok()).unwrap_or(1);
            (n != 0).then(|| (hash.to_ascii_lowercase(), n))
        })
        .collect()
}

fn poll(dir: &std::path::Path) {
    let mut last: Option<String> = None;
    let mut last_variant: Option<String> = None;
    let mut last_switch: Option<String> = None;
    // What is in the file at the start is not asked for again: only a change of it is.
    let mut last_set: Option<String> = Some(std::fs::read_to_string(dir.join("set.txt")).unwrap_or_default());
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let text = std::fs::read_to_string(dir.join("switch.txt")).unwrap_or_default();
        if last_switch.as_deref() != Some(text.as_str()) {
            let list = switches_in(&text);
            tracing::info!(count = list.len(), switches = ?list, "live controls: switch list read (local)");
            let said: String = list.iter().map(|(n, v)| format!("{n} {v}
")).collect();
            ANY_SWITCH.store(!list.is_empty(), Relaxed);
            *SWITCHES.write().unwrap_or_else(|e| e.into_inner()) = list;
            let _ = std::fs::write(dir.join("switch.applied"), said);
            last_switch = Some(text);
        }
        let text = std::fs::read_to_string(dir.join("set.txt")).unwrap_or_default();
        if last_set.as_deref() != Some(text.as_str()) {
            let list = sets_in(&text);
            if !list.is_empty() {
                SETS.lock().unwrap_or_else(|e| e.into_inner()).extend(list);
                ANY_SET.store(true, Relaxed);
            }
            last_set = Some(text);
        }
        let text = std::fs::read_to_string(dir.join("skip.txt")).unwrap_or_default();
        if last.as_deref() != Some(text.as_str()) {
            let list = hashes_in(&text);
            tracing::info!(count = list.len(), hashes = ?list, "live controls: skip list read (local)");
            *SKIP.write().unwrap_or_else(|e| e.into_inner()) = list.clone();
            ANY_SKIP.store(!list.is_empty(), Relaxed);
            let _ = std::fs::write(dir.join("skip.applied"), list.join("\n"));
            last = Some(text);
        }
        let text = std::fs::read_to_string(dir.join("variant.txt")).unwrap_or_default();
        if last_variant.as_deref() != Some(text.as_str()) {
            let list = variants_in(&text);
            tracing::info!(count = list.len(), variants = ?list, "live controls: variant list read (local)");
            let said: String = list.iter().map(|(h, n)| format!("{h} {n}\n")).collect();
            *VARIANT.write().unwrap_or_else(|e| e.into_inner()) = list.clone();
            ANY_VARIANT.store(!list.is_empty(), Relaxed);
            let _ = std::fs::write(dir.join("variant.applied"), said);
            last_variant = Some(text);
        }
        let trigger = dir.join("dump");
        if trigger.exists() {
            let _ = std::fs::remove_file(&trigger);
            *DRAWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(HashMap::new());
            DUMPING.store(true, Relaxed);
            std::thread::sleep(Duration::from_millis(500));
            DUMPING.store(false, Relaxed);
            let drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
            let mut rows: Vec<(String, u64)> = drawn.into_iter().collect();
            rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let out: String = rows.iter().map(|(k, n)| format!("{n}\t{k}\n")).collect();
            let _ = std::fs::write(dir.join("drawn.txt"), out);
            tracing::info!(pipelines = rows.len(), "live controls: drawn.txt written (local)");
        }
    }
}

/// Whether the live controls have anything to do for a draw or dispatch now (one load each).
pub(crate) fn busy() -> bool {
    ANY_SKIP.load(Relaxed) || DUMPING.load(Relaxed)
}

/// Whether the live list names `hash`.
pub(crate) fn skipped(hash: &str) -> bool {
    ANY_SKIP.load(Relaxed) && SKIP.read().unwrap_or_else(|e| e.into_inner()).iter().any(|h| h == hash)
}

/// Whether `variant.txt` names any shader now (one load).
pub(crate) fn any_variant() -> bool {
    ANY_VARIANT.load(Relaxed)
}

/// The live variant `variant.txt` gives the shader `hash`.
pub(crate) fn variant(hash: &str) -> Option<u32> {
    if !ANY_VARIANT.load(Relaxed) {
        return None;
    }
    VARIANT.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(h, _)| h == hash).map(|&(_, n)| n)
}

/// What a variant's making came to, for `variant.log` in the folder.
pub(crate) fn say(line: &str) {
    tracing::info!("live controls: {line} (local)");
    if let Some(dir) = std::env::var_os("LARP_LIVE_DIR").map(PathBuf::from) {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("variant.log")) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// A draw or dispatch about to run, while `dump` is listing them: `key` makes its line.
pub(crate) fn note(key: impl FnOnce() -> String) {
    if DUMPING.load(Relaxed) {
        let k = key();
        if let Some(map) = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            *map.entry(k).or_default() += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hashes_are_the_16_digit_words() {
        assert_eq!(
            super::hashes_in("0C028454B58543F0, junk 12 191ecaed66eea3b1\n# abc"),
            vec!["0c028454b58543f0".to_owned(), "191ecaed66eea3b1".to_owned()]
        );
    }

    #[test]
    fn sets_are_a_key_and_the_rest_of_the_line() {
        assert_eq!(
            super::sets_in("rt_dynamic_shadows off
# note
BVH_Quality = ultra+
alone
"),
            vec![("rt_dynamic_shadows".to_owned(), "off".to_owned()), ("bvh_quality".to_owned(), "ultra+".to_owned())]
        );
    }

    #[test]
    fn variants_are_a_hash_and_its_number() {
        assert_eq!(
            super::variants_in("BE6CE5D849D51127 2\n# note\n191ecaed66eea3b1\n0c028454b58543f0 0\n"),
            vec![("be6ce5d849d51127".to_owned(), 2), ("191ecaed66eea3b1".to_owned(), 1)]
        );
    }
}
