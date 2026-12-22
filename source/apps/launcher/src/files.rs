//! The files the game and the launcher share: `settings.ini` and `menu_style.ini` (what F10 changes is
//! written there), the game's folder, and which settings this build put in last.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::ours::{self, MenuKey};
use crate::pc::Pc;

/// The game's executable, in the folder the player picks.
pub const GAME_EXE: &str = "game_scarlett_master.exe";
/// The game's folder under the data folder, by its id.
const TITLE: &str = "7952987A";
/// The output sizes the game knows (`settings.ini`, `resolution`).
pub const SIZES: [(u32, u32); 10] =
    [(5120, 2160), (3840, 2160), (5120, 1440), (3840, 1600), (3440, 1440), (2560, 1440), (2560, 1080), (1920, 1080), (1664, 936), (1280, 720)];

/// What `launcher_settings.ini` calls a key of the menu's file.
const OF_MENU: &str = "menu.";

/// An ini file as its lines, so that comments stay where they are.
#[derive(Clone, Default)]
pub struct Ini {
    lines: Vec<String>,
    /// It was saved in an encoding the game does not read.
    odd: bool,
}

/// A file's text in the encodings an editor may have saved it in, and whether it was not plain UTF-8.
fn decode(bytes: &[u8]) -> (String, bool) {
    let wide = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|c| of([c[0], c[1]])).collect::<Vec<u16>>());
    match bytes {
        [0xff, 0xfe, ..] => (wide(u16::from_le_bytes), true),
        [0xfe, 0xff, ..] => (wide(u16::from_be_bytes), true),
        [0xef, 0xbb, 0xbf, text @ ..] => (String::from_utf8_lossy(text).into_owned(), true),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_owned(), false),
            Err(_) => (bytes.iter().map(|&b| char::from(b)).collect(), true),
        },
    }
}

/// An error that says which file it is about.
fn about(path: &Path, what: &str, e: &io::Error) -> io::Error {
    io::Error::new(e.kind(), format!("{} {what}: {e}", path.display()))
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next().unwrap_or("").trim()))
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        Ini { lines: text.lines().map(str::to_owned).collect(), odd: false }
    }

    /// The file at `path`, empty when it is not there.
    pub fn load(path: &Path) -> io::Result<Ini> {
        match std::fs::read(path) {
            Ok(bytes) => {
                let (text, odd) = decode(&bytes);
                Ok(Ini { odd, ..Ini::parse(&text) })
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Ini::default()),
            Err(e) => Err(about(path, "can't be read", &e)),
        }
    }

    /// Every key with its value, in the file's order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.lines.iter().filter_map(|l| entry(l))
    }

    /// A key's value: its last line's, as the game reads it. None when it is empty or not there.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries().filter(|(k, _)| k.eq_ignore_ascii_case(key)).last().map(|e| e.1).filter(|v| !v.is_empty())
    }

    /// `key = value` in the key's last line, or at the end of the `[picture]` section.
    pub fn set(&mut self, key: &str, value: &str) {
        let at = self.lines.iter().rposition(|l| entry(l).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)));
        if let Some(at) = at {
            let comment = self.lines[at].split_once('=').and_then(|(_, v)| v.find([';', '#']).map(|i| v[i..].trim_end().to_owned()));
            self.lines[at] = match comment {
                Some(comment) => format!("{key} = {value} {comment}"),
                None => format!("{key} = {value}"),
            };
            return;
        }
        let section = self.lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[picture]")).unwrap_or_else(|| {
            self.lines.push("[picture]".to_owned());
            self.lines.len() - 1
        });
        let next = self.lines[section + 1..].iter().position(|l| l.trim().starts_with('['));
        self.lines.insert(next.map_or(self.lines.len(), |n| section + 1 + n), format!("{key} = {value}"));
    }

    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|l| entry(l).is_none_or(|(k, _)| !k.eq_ignore_ascii_case(key)));
    }

    /// `key = value` in a file without sections, as the menu's own is.
    fn set_flat(&mut self, key: &str, value: &str) {
        self.remove(key);
        self.lines.push(format!("{key} = {value}"));
    }

    /// Written beside the file first, so a crash never leaves half of it.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let new = path.with_extension("ini.new");
        let write = || {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let mut file = File::create(&new)?;
            file.write_all((self.lines.join("\r\n") + "\r\n").as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&new, path)
        };
        write().map_err(|e: io::Error| {
            let _ = std::fs::remove_file(&new);
            about(path, "can't be written, is it read-only?", &e)
        })
    }
}

/// One setting F10 changed from what this build starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub key: String,
    pub ours: String,
    pub now: String,
}

/// The settings files of one data folder.
pub struct Files {
    folder: PathBuf,
    pub settings: Ini,
    pub menu: Ini,
    ours: Vec<(&'static str, &'static str)>,
    menu_ours: Vec<MenuKey>,
}

impl Files {
    /// Reads the files under `data` and brings them up to this build: everything on the first start with
    /// this launcher, later only what a newer build changed and the player did not. Without `keep`
    /// nothing is written.
    pub fn open(data: &Path, pc: &Pc, keep: bool) -> io::Result<Files> {
        let folder = data.join(TITLE);
        let mut files = Files {
            settings: Ini::load(&folder.join("settings.ini"))?,
            menu: Ini::load(&folder.join("menu_style.ini"))?,
            ours: ours::settings(pc),
            menu_ours: ours::menu(pc),
            folder,
        };
        let last = files.folder.join("launcher_settings.ini");
        // An empty settings.ini (deleted, or cut off by a power cut) is a first start again.
        let had_settings = files.settings.entries().next().is_some();
        let applied = (had_settings && last.is_file()).then(|| Ini::load(&last)).transpose()?;
        let (settings, menu) = (files.settings.clone(), files.menu.clone());
        match &applied {
            Some(applied) => {
                let keys: Vec<String> = applied.entries().map(|e| e.0.to_owned()).filter(|k| !k.starts_with(OF_MENU)).chain(files.ours.iter().map(|o| o.0.to_owned())).collect();
                for key in keys {
                    let (was, new) = (applied.get(&key).unwrap_or("default"), files.ours_of(&key));
                    if was != new && files.value(&key).eq_ignore_ascii_case(was) {
                        files.settings.set(&key, new);
                    }
                }
            }
            None => files.all_ours(),
        }
        for m in files.menu_ours.clone() {
            let Some(without) = m.without else { continue };
            // Not in the file and never put in by this launcher: nobody picked anything yet.
            let untouched = match applied.as_ref().and_then(|a| a.get(&format!("{OF_MENU}{}", m.key))) {
                Some(was) => was != m.ours && files.menu.get(m.key).unwrap_or(without).eq_ignore_ascii_case(was),
                None => files.menu.get(m.key).is_none(),
            };
            if untouched {
                files.menu_to_ours(m);
            }
        }
        if !keep {
            return Ok(files);
        }
        if files.settings.lines != settings.lines || settings.odd {
            if applied.is_none() && had_settings {
                let _ = std::fs::copy(files.folder.join("settings.ini"), files.folder.join("settings.before-launcher.ini"));
            }
            files.save_settings()?;
        }
        if files.menu.lines != menu.lines || menu.odd {
            files.save_menu()?;
        }
        let mut now = Ini::parse("; What this build set in settings.ini and menu_style.ini, for the launcher to know what F10 changed since.");
        now.lines.extend(files.ours.iter().map(|(k, v)| format!("{k} = {v}")));
        now.lines.extend(files.menu_ours.iter().filter(|m| m.without.is_some()).map(|m| format!("{OF_MENU}{} = {}", m.key, m.ours)));
        if applied.is_none_or(|a| a.lines != now.lines) {
            now.save(&last)?;
        }
        Ok(files)
    }

    fn ours_of(&self, key: &str) -> &'static str {
        self.ours.iter().find(|o| o.0.eq_ignore_ascii_case(key)).map_or("default", |o| o.1)
    }

    /// A setting as the file has it; not in it is the game's own.
    pub fn value(&self, key: &str) -> &str {
        self.settings.get(key).unwrap_or("default")
    }

    /// A key of the menu's file: what it says, else what the game does without it, else this build's.
    pub fn menu_value(&self, key: &str) -> &str {
        let ours = self.menu_ours.iter().find(|m| m.key == key);
        self.menu.get(key).or(ours.and_then(|m| m.without)).or(ours.map(|m| m.ours)).unwrap_or("")
    }

    /// Whether a switch of the menu's file is on. Other launchers wrote words there.
    pub fn menu_on(&self, key: &str) -> bool {
        ["1", "on", "true", "yes"].iter().any(|w| w.eq_ignore_ascii_case(self.menu_value(key)))
    }

    /// `settings.ini` where this build sets it, but for the resolution, which is the player's.
    fn all_ours(&mut self) {
        let others: Vec<String> = self.settings.entries().filter(|(k, _)| *k != "resolution").map(|e| e.0.to_owned()).collect();
        for key in others.iter().map(String::as_str).chain(self.ours.clone().iter().map(|o| o.0)) {
            let to = self.ours_of(key);
            if !self.value(key).eq_ignore_ascii_case(to) {
                self.settings.set(key, to);
            }
        }
    }

    /// Out of the file where the game does the same without it, as F10 leaves it.
    fn menu_to_ours(&mut self, m: MenuKey) {
        if m.without.is_none_or(|without| without == m.ours) {
            self.menu.remove(m.key);
        } else {
            self.menu.set_flat(m.key, m.ours);
        }
    }

    /// What is not as this build starts, in either file.
    pub fn changes(&self) -> Vec<Change> {
        let mut changes: Vec<Change> = Vec::new();
        let mut note = |key: &str, ours: &str, now: &str| {
            if !changes.iter().any(|c| c.key.eq_ignore_ascii_case(key)) {
                changes.push(Change { key: key.to_owned(), ours: ours.to_owned(), now: now.to_owned() });
            }
        };
        for key in self.settings.entries().map(|e| e.0).chain(self.ours.iter().map(|o| o.0)).filter(|k| *k != "resolution") {
            let (ours, now) = (self.ours_of(key), self.value(key));
            if !now.eq_ignore_ascii_case(ours) {
                note(key, ours, now);
            }
        }
        for m in &self.menu_ours {
            let now = self.menu_value(m.key);
            if !m.also.iter().chain([&m.ours]).any(|w| w.eq_ignore_ascii_case(now)) {
                note(m.key, m.ours, now);
            }
        }
        changes
    }

    /// Everything F10 changed back to how this build starts.
    pub fn reset(&mut self) -> io::Result<()> {
        self.all_ours();
        self.save_settings()?;
        for m in self.menu_ours.clone() {
            self.menu_to_ours(m);
        }
        self.save_menu()
    }

    /// One setting, in the file it belongs to.
    pub fn set(&mut self, key: &str, to: &str) {
        if self.menu_ours.iter().any(|m| m.key == key) {
            self.menu.set_flat(key, to);
        } else {
            self.settings.set(key, to);
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_settings()?;
        self.save_menu()
    }

    fn save_settings(&self) -> io::Result<()> {
        self.settings.save(&self.folder.join("settings.ini"))
    }

    fn save_menu(&self) -> io::Result<()> {
        self.menu.save(&self.folder.join("menu_style.ini"))
    }

    /// The picked output size; without one the monitor's, or the biggest it shows in its own shape.
    pub fn size(&self, monitor: (u32, u32)) -> (u32, u32) {
        let picked = self.settings.get("resolution").and_then(|v| v.split_once(['x', 'X'])).and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)));
        let shape = |s: (u32, u32)| f64::from(s.0) / f64::from(s.1.max(1));
        // The list goes from big to small, and the first of the closest shapes is taken.
        let fits = SIZES.into_iter().filter(|s| s.0 <= monitor.0 && s.1 <= monitor.1).min_by_key(|s| ((shape(*s) - shape(monitor)).abs() * 20.0).round() as u32);
        picked.or(SIZES.into_iter().find(|s| *s == monitor)).or(fits).unwrap_or((1920, 1080))
    }

    pub fn set_size(&mut self, (w, h): (u32, u32)) -> io::Result<()> {
        self.settings.set("resolution", &format!("{w}x{h}"));
        self.save_settings()
    }

    /// The look of the menu in the game, which the launcher takes too.
    pub fn look_file(&self) -> PathBuf {
        self.folder.join("imgui_style.ini")
    }
}

/// The game's folder: the one picked before, else a `game` folder beside this one.
pub fn game_dir(root: &Path) -> Option<PathBuf> {
    let picked = std::fs::read_to_string(root.join("game-dir.txt")).ok().map(|t| PathBuf::from(t.trim_start_matches('\u{feff}').trim()));
    picked.into_iter().chain([root.join("game")]).chain(root.parent().map(|p| p.join("game"))).find(|d| d.join(GAME_EXE).is_file())
}

/// Where the built shaders are kept: `cache` in this folder, or where the launcher before this one put
/// them, so that they are not all built again.
pub fn cache_dir(root: &Path) -> PathBuf {
    let used = |dir: &PathBuf| std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some());
    let here = root.join("cache");
    let picked = std::fs::read_to_string(root.join("launcher-settings.json")).ok().and_then(|text| {
        let value = text.split_once("\"CacheDir\"")?.1.split_once(':')?.1.split('"').nth(1)?;
        Some(PathBuf::from(value.replace("\\\\", "\\")))
    });
    let older = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("larp").join("cache-v06"));
    [Some(here.clone()), picked, older].into_iter().flatten().find(used).unwrap_or(here)
}

/// The folder with the game in it: `picked` or one right under it. Kept for the next start.
pub fn pick_game_dir(root: &Path, picked: &Path) -> Option<PathBuf> {
    let under = std::fs::read_dir(picked).into_iter().flatten().flatten().map(|e| e.path());
    let dir = std::iter::once(picked.to_owned()).chain(under).find(|d| d.join(GAME_EXE).is_file())?;
    let _ = std::fs::write(root.join("game-dir.txt"), dir.to_string_lossy().as_bytes());
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc() -> Pc {
        Pc { gpu: "NVIDIA GeForce RTX 5070 Ti".to_owned(), vram_mb: 15_907 }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("larp-launcher-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(TITLE)).unwrap();
        dir
    }

    #[test]
    fn a_value_is_changed_in_its_line_and_comments_stay() {
        let mut ini = Ini::parse("; top\r\n[picture]\r\n; about a\r\na = 1 ; why\r\n\r\n[untested]\r\nb = 2\r\n");
        ini.set("a", "3");
        ini.set("c", "4");
        ini.set("B", "5");
        assert_eq!(ini.lines, ["; top", "[picture]", "; about a", "a = 3 ; why", "", "c = 4", "[untested]", "B = 5"]);
        assert_eq!((ini.get("A"), ini.get("nothing")), (Some("3"), None));
        ini.remove("c");
        assert_eq!(ini.get("c"), None);
    }

    #[test]
    fn a_first_start_writes_this_builds_settings_and_later_ones_keep_f10s() {
        let data = folder("first");
        let mut files = Files::open(&data, &pc(), true).unwrap();
        assert_eq!((files.value("bvh_quality"), files.changes()), ("ultra+", vec![]));
        assert_eq!(files.size((2560, 1440)), (2560, 1440));
        files.set_size((1920, 1080)).unwrap();
        // F10 in the game.
        files.settings.set("reflection_quality", "medium");
        files.settings.set("language", "fr");
        files.save_settings().unwrap();
        let menu = data.join(TITLE).join("menu_style.ini");
        let seeded = std::fs::read_to_string(&menu).unwrap();
        assert_eq!(seeded.lines().collect::<Vec<_>>(), ["display_mode = borderless", "dlss_preset = l", "depth_of_field = off", "fg_backend = streamline", "card_budget = 12800"]);
        std::fs::write(&menu, seeded + "vsync = 1\npanel_scale = 80\n").unwrap();
        let mut files = Files::open(&data, &pc(), true).unwrap();
        let changed: Vec<String> = files.changes().into_iter().map(|c| format!("{} {} {}", c.key, c.ours, c.now)).collect();
        assert_eq!(changed, ["reflection_quality high medium", "language default fr", "vsync off 1"]);
        files.reset().unwrap();
        let files = Files::open(&data, &pc(), true).unwrap();
        assert_eq!((files.changes(), files.size((2560, 1440)), files.menu.get("panel_scale")), (vec![], (1920, 1080), Some("80")));
        std::fs::remove_dir_all(&data).unwrap();
    }

    /// F10 takes a key out when the game's own value is picked.
    #[test]
    fn the_games_own_value_picked_in_f10_stays_picked() {
        let data = folder("own");
        drop(Files::open(&data, &pc(), true).unwrap());
        let menu = data.join(TITLE).join("menu_style.ini");
        std::fs::write(&menu, "dlss_preset = k\nfg_backend = streamline\ncard_budget = 12800\n").unwrap();
        for _ in 0..2 {
            let files = Files::open(&data, &pc(), true).unwrap();
            assert_eq!((files.menu_value("display_mode"), files.menu_on("depth_of_field"), files.menu_value("dlss_preset")), ("windowed", true, "k"));
            let changed: Vec<String> = files.changes().into_iter().map(|c| format!("{} {} {}", c.key, c.ours, c.now)).collect();
            assert_eq!(changed, ["display_mode borderless windowed", "dlss_preset l k", "depth_of_field off on"]);
        }
        Files::open(&data, &pc(), true).unwrap().reset().unwrap();
        let files = Files::open(&data, &pc(), true).unwrap();
        assert_eq!((files.changes(), files.menu_value("display_mode"), files.menu_on("depth_of_field")), (vec![], "borderless", false));
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_lost_settings_file_is_a_first_start_and_a_look_writes_nothing() {
        let data = folder("lost");
        let title = data.join(TITLE);
        assert_eq!(Files::open(&data, &pc(), false).unwrap().value("bvh_quality"), "ultra+");
        assert_eq!(std::fs::read_dir(&title).unwrap().count(), 0);
        drop(Files::open(&data, &pc(), true).unwrap());
        std::fs::write(title.join("settings.ini"), "").unwrap();
        assert_eq!(Files::open(&data, &pc(), true).unwrap().changes(), []);
        assert!(std::fs::read_to_string(title.join("settings.ini")).unwrap().contains("bvh_quality = ultra+"));
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn other_encodings_are_read_and_saved_as_the_game_reads_them() {
        let data = folder("odd");
        let file = data.join(TITLE).join("settings.ini");
        drop(Files::open(&data, &pc(), true).unwrap());
        let text = std::fs::read_to_string(&file).unwrap() + "resolution = 1920x1080\r\n; gr\u{f6}sse\r\n";
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let narrow: Vec<u8> = text.chars().map(|c| c as u8).collect();
        for bytes in [wide, narrow, [b"\xef\xbb\xbf", text.as_bytes()].concat()] {
            std::fs::write(&file, bytes).unwrap();
            let files = Files::open(&data, &pc(), true).unwrap();
            assert_eq!((files.changes(), files.size((2560, 1440))), (vec![], (1920, 1080)));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_read_only_file_is_named_and_leaves_nothing_behind() {
        let data = folder("readonly");
        let file = data.join(TITLE).join("settings.ini");
        std::fs::write(&file, "[picture]\nbvh_quality = low\n").unwrap();
        let lock = |on: bool| {
            let mut may = std::fs::metadata(&file).unwrap().permissions();
            may.set_readonly(on);
            std::fs::set_permissions(&file, may).unwrap();
        };
        lock(true);
        let e = Files::open(&data, &pc(), true).err().unwrap().to_string();
        lock(false);
        assert!(e.contains("settings.ini") && e.contains("read-only"), "{e}");
        assert!(!data.join(TITLE).join("settings.ini.new").exists());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_old_launchers_shader_cache_is_used_while_there_is_none_here() {
        let root = folder("cache");
        let old = root.join("old cache");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("a"), "").unwrap();
        std::fs::write(root.join("launcher-settings.json"), format!("{{\r\n  \"CacheDir\":  \"{}\",\r\n  \"Console\": \"x\"}}", old.display().to_string().replace('\\', "\\\\"))).unwrap();
        assert_eq!(cache_dir(&root), old);
        std::fs::create_dir_all(root.join("cache")).unwrap();
        std::fs::write(root.join("cache").join("b"), "").unwrap();
        assert_eq!(cache_dir(&root), root.join("cache"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn another_launchers_settings_are_replaced_once_and_kept_aside() {
        let data = folder("other");
        let file = data.join(TITLE).join("settings.ini");
        std::fs::write(&file, "[picture]\nresolution = 3840x2160\nbvh_quality = high\ntree_quality = ultra\n").unwrap();
        let files = Files::open(&data, &pc(), true).unwrap();
        assert_eq!((files.value("bvh_quality"), files.value("tree_quality"), files.value("resolution")), ("ultra+", "default", "3840x2160"));
        assert!(std::fs::read_to_string(data.join(TITLE).join("settings.before-launcher.ini")).unwrap().contains("tree_quality = ultra"));
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_newer_builds_setting_comes_in_unless_the_player_changed_it() {
        let data = folder("newer");
        drop(Files::open(&data, &pc(), true).unwrap());
        // As an older build left it: two settings had other values, one of them changed in F10 since.
        let title = data.join(TITLE);
        let mut applied = Ini::load(&title.join("launcher_settings.ini")).unwrap();
        applied.set("pom_quality", "low");
        applied.set("decal_quality", "low");
        applied.save(&title.join("launcher_settings.ini")).unwrap();
        let mut settings = Ini::load(&title.join("settings.ini")).unwrap();
        settings.set("pom_quality", "low");
        settings.set("decal_quality", "medium");
        settings.save(&title.join("settings.ini")).unwrap();
        // The same for the menu's file.
        applied.set("menu.card_budget", "8200");
        applied.set("menu.dlss_preset", "default");
        applied.save(&title.join("launcher_settings.ini")).unwrap();
        std::fs::write(title.join("menu_style.ini"), "card_budget = 4096\ndisplay_mode = borderless\nfg_backend = streamline\ndepth_of_field = off\n").unwrap();
        let files = Files::open(&data, &pc(), true).unwrap();
        assert_eq!((files.value("pom_quality"), files.value("decal_quality")), ("high", "medium"));
        assert_eq!((files.menu_value("card_budget"), files.menu_value("dlss_preset")), ("4096", "l"));
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_size_without_a_pick_fits_the_monitor() {
        let files = Files { folder: PathBuf::new(), settings: Ini::default(), menu: Ini::default(), ours: vec![], menu_ours: vec![] };
        assert_eq!(files.size((3440, 1440)), (3440, 1440));
        assert_eq!(files.size((2560, 1600)), (2560, 1440));
        assert_eq!((files.size((5120, 2880)), files.size((3456, 2160))), ((3840, 2160), (2560, 1440)));
        assert_eq!((files.size((3840, 2400)), files.size((7680, 2160))), ((3840, 2160), (5120, 1440)));
        assert_eq!(files.size((800, 600)), (1920, 1080));
    }
}
