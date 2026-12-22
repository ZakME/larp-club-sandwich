//! Starting the game: its environment, its command line and its log.

use std::fs::File;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::files::{Files, GAME_EXE};
use crate::pc::{Pc, monitor};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The three pipelines of the heat over roads, which F10 can turn off.
const HEAT_HAZE: &str = "0ae87df57872cddb,a9f81cb27f8acf70,731a39171b568298";

/// What is started, and where its files are.
pub struct Plan {
    pub root: PathBuf,
    pub game: PathBuf,
    /// The folder of the settings and saves.
    pub data: PathBuf,
    /// The folder of the built shaders.
    pub cache: PathBuf,
    /// The program in `bin`.
    pub exe: String,
    pub log: PathBuf,
    /// `NAME = value` files read last, the later ones win; one that is not there is passed over.
    pub env_files: Vec<PathBuf>,
}

type Env = Vec<(String, String)>;

/// Adds a variable or replaces its value; none at all when `to` is empty.
fn put(env: &mut Env, name: &str, to: &str) {
    match env.iter_mut().find(|e| e.0.eq_ignore_ascii_case(name)) {
        Some(e) => e.1 = to.to_owned(),
        None => env.push((name.to_owned(), to.to_owned())),
    }
}

/// `NAME = value` lines. A line with no value takes the variable away; `#` and `;` start a comment.
fn put_lines(env: &mut Env, text: &str) {
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split(['#', ';']).next().unwrap_or("").trim();
        if let Some((name, value)) = line.split_once('=') {
            let name = name.trim();
            if !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                put(env, name, value.trim());
            }
        }
    }
}

impl Plan {
    fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }

    /// XeSS makes the pictures between two on an RTX card whose DLSS does not, unless the player picked
    /// something else in F10.
    fn xess_frames(&self, files: &Files, pc: &Pc) -> bool {
        let there = |dll: &str| self.bin().join("xess").join(dll).is_file();
        pc.rtx() && !pc.dlss_frame_generation() && files.value("frame_generation") == "default" && files.value("frame_generator") == "dlss" && there("libxess_fg.dll") && there("libxell.dll")
    }

    /// The game's environment. An empty value takes a variable away.
    pub fn environment(&self, files: &Files, pc: &Pc) -> io::Result<Env> {
        let mut env = Env::new();
        let bin = self.bin();
        for (name, path) in [
            ("LARP_GAME_DIR", self.game.clone()),
            ("LARP_CACHE_DIR", self.cache.clone()),
            ("LARP_DATA_DIR", self.data.clone()),
            ("LARP_SDL_PATH", bin.clone()),
            ("LARP_DLSS_PATH", bin.join("dlss")),
            ("LARP_STREAMLINE_DIR", bin.join("streamline")),
            ("LARP_FSR_PATH", bin.join("fsr")),
            ("LARP_XESS_PATH", bin.join("xess")),
            ("LARP_BIN_EXE", bin.join(&self.exe)),
            ("LARP_GAME_EXE", self.game.join(GAME_EXE)),
            ("LARP_LOG_OUT", self.log.clone()),
        ] {
            put(&mut env, name, &path.to_string_lossy());
        }
        for (name, to) in [
            ("LARP_UNFOCUSED_FPS", "0"),
            // DLSS 5 is off; these are how it looks when F10 turns it on.
            ("LARP_DLSS_NR_PRESET", "default"),
            ("LARP_DLSS_NR_SCALE", "0.85"),
            ("LARP_DLSS_NR_INTENSITY", "0.09"),
            ("LARP_DLSS_NR_STRUCTURE", "0.26"),
            ("LARP_DLSS_NR_TONE", "0.16"),
            ("LARP_DLSS_NR_SKIN", "0.18"),
            ("LARP_SKIP_INTRO", "1"),
            ("LARP_OVERLAY_LEGACY", "1"),
            ("LARP_CARD_CLOCK", "1"),
            // Above the game's own level trees vanish and pop.
            ("LARP_TREES_ABOVE_RETAIL", "0"),
            ("LARP_RT_SUN_ABOVE_LOW", "1"),
            ("LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL", "1"),
            ("LARP_WEATHER_FIX", "0"),
            ("LARP_RAIN_FIX", "1"),
            ("LARP_GPS_FIX", "1"),
            ("LARP_DS_SPEED_LIMITER", "1"),
            ("LARP_DS_SPEAKER", "0"),
            ("LARP_DS_POLICE_RADIO", "0"),
            ("LARP_LARGE_PAGES", "1"),
            ("LARP_MOVIE_GATE", "0"),
            ("LARP_MENU_FG_PAUSE", "0"),
            ("LARP_MOUSE_SMOOTH", "auto"),
            ("LARP_SL_BUFFERS", "3"),
            ("LARP_PREWARM_TIER", "full"),
            ("LARP_LOG", "info"),
        ] {
            put(&mut env, name, to);
        }
        // What `settings.ini` says, where the game reads a variable first.
        let (width, height) = files.size(monitor());
        put(&mut env, "LARP_RESOLUTION", &format!("{width}x{height}"));
        put(&mut env, "LARP_TEXTURE_BIAS", files.value("texture_bias"));
        put(&mut env, "LARP_DLSS_RR_PRESET", files.value("rr_preset"));
        // The menu's file goes first; without it there the game looks at this one.
        let focus = files.menu_on("depth_of_field") && (files.menu.get("depth_of_field").is_some() || !files.value("depth_of_field").eq_ignore_ascii_case("off"));
        put(&mut env, "LARP_DEPTH_OF_FIELD", if focus { "1" } else { "0" });
        put(&mut env, "LARP_DOF", if focus { "on" } else { "off" });
        if files.value("bvh_quality").eq_ignore_ascii_case("ultra+") {
            // Room for the geometry of the hidden detail; only what is used is taken.
            put(&mut env, "LARP_RT_POSITIONS_MB", "2048");
        }
        let frames = files.value("frame_generation");
        let made_by_dlss = matches!(files.value("frame_generator"), "dlss" | "skodar" | "default") && !matches!(frames, "off" | "default");
        let xess = self.xess_frames(files, pc);
        // 2x: XeSS makes no more than one on other makers' cards.
        put(&mut env, "LARP_XESS_FG", if xess { "2" } else { "" });
        // XeSS has a limiter of its own, which takes `frame_rate` as it is.
        if let Some(cap) = files.value("frame_rate").parse::<u32>().ok().filter(|_| !xess) {
            // One limiter, not two: the game runs free and what is shown is held.
            let times = frames.strip_suffix('x').and_then(|n| n.parse::<u32>().ok()).unwrap_or(1);
            put(&mut env, "LARP_FRAME_RATE", "unlimited");
            put(&mut env, "LARP_FRAME_CAP", &(cap * times).to_string());
            put(&mut env, "LARP_FRAME_PACING", "static");
        }
        // The game takes these from the menu's file unless a variable is set.
        put(&mut env, "LARP_DISPLAY_MODE", "");
        put(&mut env, "LARP_DLSS_PRESET", "");
        // Streamline costs a few percent even with nothing for it to do.
        put(&mut env, "LARP_FG_BACKEND", if made_by_dlss { "" } else { "ngx" });
        // This one it does not read there, and nothing means L3+R3.
        put(&mut env, "LARP_PAD_FIRST_PERSON", files.menu.get("pad_first_person").unwrap_or("off"));
        // Switches of that file, which other launchers wrote as words the game does not take at its start.
        let digit = |on: bool| if on { "1" } else { "0" };
        put(&mut env, "LARP_VSYNC", digit(files.menu_on("vsync")));
        put(&mut env, "LARP_VIGNETTE", digit(files.menu_on("vignette")));
        put(&mut env, "LARP_NO_VIGNETTE", digit(!files.menu_on("vignette")));
        put(&mut env, "LARP_SKIP_PIPELINES", if files.menu_on("heatwave") { "" } else { HEAT_HAZE });
        for file in &self.env_files {
            match std::fs::read(file) {
                Ok(bytes) => put_lines(&mut env, &String::from_utf8_lossy(&bytes)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(env)
    }

    /// The command line after the program.
    pub fn arguments(&self) -> Vec<String> {
        let mut args: Vec<String> = ["run".to_owned(), self.game.join(GAME_EXE).to_string_lossy().into_owned()].into();
        args.extend(["--execute", "--console", "series-x", "--", "-skipToIIS"].map(str::to_owned));
        args
    }

    /// Starts the game. It goes on without the launcher.
    pub fn start(&self, files: &Files, pc: &Pc) -> io::Result<Child> {
        let exe = self.bin().join(&self.exe);
        if !exe.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} isn't there. Build it first (see the README).", exe.display())));
        }
        for dir in [Some(self.data.as_path()), self.log.parent(), Some(self.cache.as_path())].into_iter().flatten() {
            std::fs::create_dir_all(dir)?;
        }
        let log = File::create(&self.log)?;
        let mut command = Command::new(exe);
        command.args(self.arguments()).current_dir(self.bin()).creation_flags(CREATE_NO_WINDOW);
        command.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
        for (name, to) in self.environment(files, pc)? {
            if to.is_empty() {
                command.env_remove(name);
            } else {
                command.env(name, to);
            }
        }
        command.spawn()
    }
}

/// A line without the codes that colour it in a console.
fn plain(line: &str) -> String {
    let mut parts = line.split('\u{1b}');
    let mut out = parts.next().unwrap_or("").to_owned();
    for part in parts {
        out.push_str(part.strip_prefix('[').map_or(part, |code| code.trim_start_matches(|c: char| !('@'..='~').contains(&c)).get(1..).unwrap_or("")));
    }
    out
}

/// The last lines of the game's log, for when it closes right away.
pub fn log_end(log: &Path, lines: usize) -> Vec<String> {
    let text = std::fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut last: Vec<String> = text.lines().rev().map(plain).filter(|l| !l.trim().is_empty()).take(lines).collect();
    last.reverse();
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_set_and_take_away_variables() {
        let mut env = Env::new();
        put(&mut env, "LARP_LOG", "info");
        put_lines(&mut env, "\u{feff}# mine\nLARP_LOG = ; none\n LARP_X=D:/a b ; why\n1BAD = 1\nno line\nlarp_x = 2\n");
        assert_eq!(env, [("LARP_LOG".to_owned(), String::new()), ("LARP_X".to_owned(), "2".to_owned())]);
    }

    fn files(pc: &Pc, settings: &str, menu: &str) -> Files {
        // Nothing is there and nothing is written.
        let data = std::env::temp_dir().join(format!("larp-launch-test-{}", std::process::id()));
        let mut files = Files::open(&data, pc, false).unwrap();
        for (key, value) in crate::files::Ini::parse(settings).entries() {
            files.settings.set(key, value);
        }
        for (key, value) in crate::files::Ini::parse(menu).entries() {
            files.menu.set(key, value);
        }
        files
    }

    fn pc() -> Pc {
        Pc { gpu: "NVIDIA GeForce RTX 5070 Ti".to_owned(), vram_mb: 15_907 }
    }

    fn plan() -> Plan {
        Plan { root: "D:\\x".into(), game: "D:\\game".into(), data: "D:\\x\\data".into(), cache: "D:\\x\\cache".into(), exe: "larp.exe".to_owned(), log: "D:\\x\\logs\\play.log".into(), env_files: vec![] }
    }

    fn of(env: &Env, name: &str) -> String {
        env.iter().find(|e| e.0 == name).map(|e| e.1.clone()).unwrap_or_default()
    }

    #[test]
    fn f10s_picks_go_before_this_builds() {
        let ours = plan().environment(&files(&pc(), "resolution = 2560x1440", ""), &pc()).unwrap();
        assert_eq!((of(&ours, "LARP_VSYNC"), of(&ours, "LARP_FG_BACKEND"), of(&ours, "LARP_DOF"), of(&ours, "LARP_PAD_FIRST_PERSON")), ("0".into(), String::new(), "off".into(), "off".into()));
        assert_eq!((of(&ours, "LARP_FRAME_CAP"), of(&ours, "LARP_RT_POSITIONS_MB"), of(&ours, "LARP_XESS_FG")), (String::new(), "2048".into(), String::new()));
        let theirs = files(&pc(), "frame_rate = 60\nbvh_quality = high", "vsync = on\ndepth_of_field = on\nheatwave = 0\nvignette = 1\npad_first_person = steam_grip");
        let mut theirs = plan().environment(&theirs, &pc()).unwrap();
        assert_eq!((of(&theirs, "LARP_VSYNC"), of(&theirs, "LARP_PAD_FIRST_PERSON"), of(&theirs, "LARP_DOF")), ("1".into(), "steam_grip".into(), "on".into()));
        assert_eq!((of(&theirs, "LARP_VIGNETTE"), of(&theirs, "LARP_NO_VIGNETTE"), of(&ours, "LARP_NO_VIGNETTE")), ("1".into(), "0".into(), "1".into()));
        assert_eq!((of(&theirs, "LARP_FRAME_CAP"), of(&theirs, "LARP_RT_POSITIONS_MB"), of(&theirs, "LARP_SKIP_PIPELINES")), ("180".into(), String::new(), HEAT_HAZE.into()));
        // Out of the file is on, as F10 leaves it.
        let mut on = files(&pc(), "frame_generation = off", "");
        on.menu.remove("depth_of_field");
        theirs = plan().environment(&on, &pc()).unwrap();
        assert_eq!((of(&theirs, "LARP_DOF"), of(&theirs, "LARP_DEPTH_OF_FIELD"), of(&theirs, "LARP_FG_BACKEND")), ("on".into(), "1".into(), "ngx".into()));
    }

    #[test]
    fn xess_makes_frames_where_dlss_cannot_and_the_player_did_not_say_otherwise() {
        let old = Pc { gpu: "NVIDIA GeForce RTX 3080".to_owned(), vram_mb: 10_053 };
        let root = std::env::temp_dir().join(format!("larp-launch-xess-{}", std::process::id()));
        let xess = root.join("bin").join("xess");
        let plan = Plan { root: root.clone(), ..plan() };
        let of_old = |settings: &str| {
            let env = plan.environment(&files(&old, settings, ""), &old).unwrap();
            (of(&env, "LARP_XESS_FG"), of(&env, "LARP_FRAME_CAP"), of(&env, "LARP_FG_BACKEND"))
        };
        assert_eq!(of_old("frame_rate = 60"), (String::new(), "60".into(), "ngx".into()));
        std::fs::create_dir_all(&xess).unwrap();
        for dll in ["libxess_fg.dll", "libxell.dll"] {
            std::fs::write(xess.join(dll), "").unwrap();
        }
        assert_eq!(of_old("frame_rate = 60"), ("2".into(), String::new(), "ngx".into()));
        assert_eq!(of_old("frame_generation = off").0, "");
        assert_eq!(of_old("frame_generator = fsr\nframe_generation = 2x").0, "");
        assert_eq!(plan.environment(&files(&pc(), "", ""), &pc()).map(|e| of(&e, "LARP_XESS_FG")).unwrap(), "");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_log_line_loses_its_colours() {
        assert_eq!(plain("\u{1b}[2m12:00\u{1b}[0m \u{1b}[31;1mERROR\u{1b}[0m no [card]"), "12:00 ERROR no [card]");
        assert_eq!(plain("plain \u{1b}["), "plain ");
    }

    #[test]
    fn the_command_line_is_the_games() {
        assert_eq!(plan().arguments().join(" "), "run D:\\game\\game_scarlett_master.exe --execute --console series-x -- -skipToIIS");
    }
}
