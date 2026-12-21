//! (local, never commit) Test spots for repeatable A/B runs, build 1.0.2.1 only: the player put
//! at a saved place and heading, the camera held at a saved matrix and field of view, the time
//! of day held and the weather locked, the same every time. Off unless asked for:
//!
//! - `LARP_DBG_TELE=1`: the hooks, the save key and the command file.
//! - `LARP_DBG_TELE_ON_LOAD=<spot>`: the same, and that spot is taken once the world runs.
//! - `LARP_DBG_TELE_FILE=<path>`: the spots (default `<larp root>\dbg-tele.txt`).
//! - `LARP_DBG_TELE_SPOTS_JS=<path>`: a copy of the spots file as a script (`window.SPOT_DATA`
//!   with the file's text), written once the play is up and whenever the spots file changes,
//!   for the issue tracker page, which reads it again by itself.
//! - `LARP_DBG_TELE_KEY=<vk>`: the save key (default `0x7A`, F11): saves `spot-<n>`.
//! - `LARP_DBG_TELE_SETTLE_MS=<ms>`: how long the player is held frozen at a spot while the
//!   world around it loads (default 5000).
//! - `LARP_DBG_TELE_FREEZE=1`: the world stopped (game time stands still, the picture is
//!   still drawn) once a spot is ready, or once the play is up with no spot asked for.
//! - `LARP_DBG_TELE_CAM_KEY=<vk>`: the free camera's key (default `0x72`, F3; not F7, which
//!   is larp's own first-person key).
//! - `LARP_DBG_TELE_FREEZE_KEY=<vk>`, `LARP_DBG_TELE_HIDE_KEY=<vk>`: the keys that turn the
//!   stopped world and the hidden player on and off (defaults `0x75`, F6, and `0x74`, F5).
//!
//! Waypoint travel (`LARP_DBG_TELE_WP_KEY`, default `0x73`, F4, or `wp on|off`): while on, a
//! marker put on the map takes the player (or the vehicle driven) there, to the ground under
//! it, as soon as the map is closed. `wp` alone goes to the marker there is, once.
//!
//! `[` and `]` step the held time of day back and forward an hour (ten minutes with Shift),
//! from the time it is when none is held.
//!
//! The free camera (its key, or `freecam on|off`): the camera leaves the player and is flown,
//! the title gets no input meanwhile. Keys: W A S D, Q / E down / up, the arrows look, Shift
//! fast, Ctrl slow, `-` / `=` field of view, T brings the player to the camera. Pad: left
//! stick, triggers down / up, right stick looks, right / left shoulder fast / slow, D-pad up /
//! down field of view, Y brings the player. The save key saves what the free camera shows.
//! - `LARP_DBG_TELE_HIDE=1`: the player not drawn.
//!
//! The command file is `<larp root>\dbg-tele.ctl`, read and deleted about four times a second,
//! one command a line:
//!
//! ```text
//! go <spot>            player, camera, time and weather of the spot
//! save <spot>          the spot as things are now (replaces one of that name)
//! cam off              the camera back to the game (`cam on` holds it where it is)
//! time <h>[:<m>[:<s>]] holds that time of day; `time off` lets it run
//! weather <id>         locks that weather; `weather off` unlocks
//! freeze on|off        stops the world (lifted while a `go` is under way, then put back)
//! freecam on|off       the free camera
//! wp | wp on|off       go to the map's marker once | whenever one is put down
//! idle on|off          lets the title's idle camera start again | keeps it away (the default
//!                      while the toolkit is on: with nobody at the pad it cuts in after a
//!                      while and a measurement of a still view is lost)
//! hide on|off          the player not drawn
//! ```
//!
//! What happened last is in `<larp root>\dbg-tele.status` (`ready <spot>`, `saved <spot>`,
//! `error ...`) and in the log (`dbg tele: ...`).
//!
//! A spot is one line of the spots file, `#` starts a comment:
//!
//! ```text
//! <name> | P <x> <y> <z> <heading> | C <x> <y> <z> <right 3> <forward 3> <up 3> <fov> | T <h> <m> <s> | W <id>
//! ```
//!
//! The addresses and the calls are those of the Menyoo DX12 trainer's `rvas.json` for this
//! build (MIT, `D:\larp-mb\ref\menyoo`): the ped teleport, the entity's own set-matrix, the
//! physics freeze, the camera matrix written after the camera update, the weather set.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use larp_loader::callhook::{self, Regs};

const BUILD_1_0_2_1: &str = "b99f876b74d4a77f";

const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const CURRENT_VEHICLE: usize = 0x0ab7_60c8;
/// Right, forward, up (four floats each), then the position, sector packed.
const CAM_MAT: usize = 0x0a02_cf40;
/// Vertical field of view, degrees.
const CAM_FOV: usize = 0x0a02_cf90;
/// The game clock: year at +0xc, hour, minute, second from +0x10 (dwords).
const CLOCK: usize = 0x0ab5_cdc0;
const WEATHER: usize = 0x0ab4_5e80;
const WEATHER_NEXT_TYPE: usize = 0x314;
const WEATHER_FORCE_LOCK: usize = 0x350;

/// `call update_dynamic` in the main update: where the trainer runs its main-thread work.
const MAIN_TICK_CALL_SITE: usize = 0x00b0_c9bd;
const MAIN_TICK: usize = 0x0237_0f50;
/// `call` of the camera update; the viewport's projection is made after it returns.
const CAM_UPDATE_CALL_SITE: usize = 0x00a8_1960;
const CAM_UPDATE: usize = 0x0054_89f0;

/// `CPed::TeleportInner(ped, &pos, heading, set_heading, warp, flag6, reset_cam_portal)`.
const PED_TELEPORT: usize = 0x01ca_ad90;
const PHYS_FREEZE: usize = 0x02ff_4790;
const PHYS_UNFREEZE: usize = 0x02ff_4850;
/// `SetWeatherNow(id, flags)`, bit 0 of the flags locks it.
const WEATHER_SET_NOW: usize = 0x0237_1e60;

/// The three bytes the title's photo mode sets while it is up and clears as it closes (read
/// from the running game 12-18, in and out twice): the game timer's user pause, the system
/// pause, and one beside it. NOT USED (`PAUSE_FAILED` starts true): set by us outside photo
/// mode, the title draws no frame and crashes within seconds (access violations at
/// title+0x4dd64da and +0x4dc9d5d, twice on 12-18); the user pause alone stops the frames
/// too and the title's watchdog ends it after half a minute. Photo mode sets more than this.
const PHOTO_PAUSE: [usize; 3] = [0x0abb_e2e0, 0x0744_6278, 0x0744_62f0];
/// How the world is stopped: `SetTimeScale(scale)`, the dword that says which of the asked
/// scales wins (0: the lowest), and the engine's smallest step, a float in its data that is
/// 1/3000 s (found 12-18 by trying each copy of that value: with it left alone the world
/// still runs at about 1%; with it at `FROZEN_STEP` a step is a few microseconds, game time
/// stands still and two pictures 10 s apart differ by temporal noise only).
const MIN_STEP: usize = 0x0684_7660;
const FROZEN_STEP: f32 = 1e-9;
const SET_TIME_SCALE: usize = 0x03e9_57b0;
const TIME_SCALE_MAX_MODE: usize = 0x0ab7_78b0;
const FROZEN_SCALE: f32 = 0.0001;
/// `call` of the function the main tick's call is in, made paused or not (the trainer's
/// "pause safe" tick).
const FRAME_CALL_SITE: usize = 0x00b0_bed4;
const FRAME: usize = 0x00b0_c990;
/// `SetEntityAlpha(ent, alpha, flag)` and its reset.
const SET_ENTITY_ALPHA: usize = 0x03c2_7ec0;
const RESET_ENTITY_ALPHA: usize = 0x03c2_8c50;
/// How long after a spot is ready the world is paused: the player's stance settles first.
const FREEZE_AFTER_READY: Duration = Duration::from_millis(1500);

/// `IsWaypointActive() -> bool` and `GetWaypointCoords(&mut out) -> &out` (the map's marker).
const IS_WAYPOINT_ACTIVE: usize = 0x00d8_a740;
const GET_WAYPOINT_COORDS: usize = 0x044f_6450;
/// The world height map at `(x, y)`: its highest (roofs, bridge decks) and lowest (the street
/// under them) values.
const WORLD_HEIGHT: usize = 0x04f4_6f90;
const WORLD_MIN_HEIGHT: usize = 0x04de_4b80;
/// `PlaceEntityOnGround(ent, flag) -> bool`.
const PLACE_ON_GROUND: usize = 0x05a1_9a90;

/// The gameplay camera director (a pointer slot), and in it the idle ("AFK") camera's two
/// timers and two flags, as the trainer's "disable AFK camera" clears them every tick.
const CAM_GAMEPLAY_DIRECTOR: usize = 0x099f_ece8;
const AFK_TIMERS: [usize; 2] = [0xa7c, 0xa74];
const AFK_FLAGS: [usize; 2] = [0xa90, 0xa91];

const ENT_TYPE: usize = 0x30;
const ENT_RIGHT: usize = 0x40;
const ENT_FORWARD: usize = 0x50;
const ENT_UP: usize = 0x60;
const ENT_POS: usize = 0x70;
const ENT_TYPE_PED: u8 = 3;
/// `CEntity::SetMatrix(ent, &mat, update_physics, update_world, warp)` in the vtable.
const VT_SET_MATRIX: usize = 0x170;

/// The title's first in-game tick comes while its loading screens still show (measured
/// 12-18: loading context and faded out for 10 s, a fade in, a 6 s swoop down to the player,
/// a fade out and in, then play). The spot asked for at load (and a pause asked for from the
/// start) waits until the play is "up": no front end, no system pause, no loading screen or
/// spinner, no fade, for `LOAD_CALM` after the second fade in, or for `LOAD_CALM_ALONE` with
/// fewer fades. (The scripted camera flag stays on after loading and is only logged.)
const LOAD_CALM: Duration = Duration::from_millis(1000);
const LOAD_CALM_ALONE: Duration = Duration::from_secs(12);
const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
const SYS_PAUSE: usize = 0x0744_6278;
/// A dword, not 0 while a loading screen has a context; then a byte whose bit 0 says one is on.
const LOADING_SCREEN_CTX: usize = 0x0745_3ed0;
const LOADING_SCREEN_ACTIVE: usize = 0x0745_3ed4;
/// Bit 0 of the camera fade's flags: a fade is under way.
const CAM_FADE_FLAGS: usize = 0x098c_1444;
/// `IsScreenFadedOut() -> bool`.
const IS_SCREEN_FADED_OUT: usize = 0x04f8_62f0;
/// `IsUiAppRunning(hash) -> bool`, and the loading front end's hash (the spinner).
const IS_UIAPP_RUNNING: usize = 0x0403_21e0;
const UIAPP_LOADING: u32 = 0xbaab_6434;
/// Two bytes: a cutscene or cinematic camera is on, the script director is rendering.
const CAM_FLAGS: usize = 0x0801_29dc;

static BASE: AtomicUsize = AtomicUsize::new(0);
static CAM_AFTER: AtomicUsize = AtomicUsize::new(0);
/// Whether the camera is held, and at what: right, forward, up, position (3 each), fov.
static PIN_ON: AtomicBool = AtomicBool::new(false);
/// (trial, `vp on|off`) While the camera is held: the renderer's view struct copied over the
/// game's own after each camera update ([`cam_returned`]).
static VIEW_COPY: AtomicBool = AtomicBool::new(false);
/// The renderer's first view struct, the game's own view struct (same layout: identity, view,
/// camera, the same again for the frame before, the camera-relative forms, the frustum), and
/// their size. With the camera held the game's own keeps the game's camera as "now" and the
/// held one as "before".
const RENDER_VIEW: usize = 0x0a94_bbb0;
const GAME_VIEW: usize = 0x0a15_1af0;
const VIEW_SIZE: usize = 0x730;
static PIN: [AtomicU32; 13] = [const { AtomicU32::new(0) }; 13];
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Frames counted by `State::frame`; whether the photo-mode pause bytes are ours right now;
/// whether that pause once gave no frames (the watchdog then lifted it for good).
static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PAUSE_OURS: AtomicBool = AtomicBool::new(false);
static PAUSE_FAILED: AtomicBool = AtomicBool::new(true);

/// Writes the photo-mode pause bytes.
///
/// # Safety
/// `base` is the mapped title image.
unsafe fn write_pause(base: usize, on: bool) {
    for rva in PHOTO_PAUSE {
        // SAFETY: flag bytes in the image's data.
        unsafe { ((base + rva) as *mut u8).write_volatile(u8::from(on)) };
    }
}

/// A thread of ours: should the pause ever stop the frames (and with them the hook that
/// would lift it), it is lifted from here after three seconds and not used again.
fn pause_watchdog() {
    let (mut seen, mut since) = (0u64, Instant::now());
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let frames = FRAMES.load(Ordering::Relaxed);
        if frames != seen || !PAUSE_OURS.load(Ordering::Acquire) {
            (seen, since) = (frames, Instant::now());
        } else if since.elapsed() >= Duration::from_secs(3) {
            PAUSE_FAILED.store(true, Ordering::Release);
            PAUSE_OURS.store(false, Ordering::Release);
            // SAFETY: the mapped title image's flag bytes.
            unsafe { write_pause(BASE.load(Ordering::Acquire), false) };
            tracing::warn!("dbg tele: the pause gave no frame for 3 s, lifted; the world is slowed through the time scale instead from now on");
            since = Instant::now();
        }
    }
}

/// Whether the free camera is flown, and pad 0 as the input poll last read it: buttons, then
/// left x, left y, right x, right y, left trigger, right trigger.
static FREECAM_ON: AtomicBool = AtomicBool::new(false);
static PAD: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];
const PAD_Y: u32 = 0x20;
const PAD_UP: u32 = 0x40;
const PAD_DOWN: u32 = 0x80;
const PAD_LEFT_SHOULDER: u32 = 0x400;
const PAD_RIGHT_SHOULDER: u32 = 0x800;

/// (`aim <spot>`) The right stick the input poll gives the title while the game's own camera
/// is being turned to a spot's view: on, then x and y as float bits.
static AIM_ON: AtomicBool = AtomicBool::new(false);
static AIM_STICK: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// The right stick for pad 0 while `aim` turns the game's own camera, else `None`.
pub fn aim_stick() -> Option<(f32, f32)> {
    AIM_ON.load(Ordering::Acquire).then(|| (f32::from_bits(AIM_STICK[0].load(Ordering::Relaxed)), f32::from_bits(AIM_STICK[1].load(Ordering::Relaxed))))
}

/// Yaw and pitch (radians) of a view direction.
fn yaw_pitch(f: [f32; 3]) -> (f32, f32) {
    (f[1].atan2(f[0]), f[2].clamp(-1.0, 1.0).asin())
}

/// One stick axis for an angle still to turn: nothing inside the tolerance, else past the
/// title's dead zone and growing with the angle.
fn aim_axis(err: f32, sign: f32) -> f32 {
    const TOLERANCE: f32 = 0.012;
    if err.abs() < TOLERANCE { 0.0 } else { sign * err.signum() * (0.3 + err.abs() * 1.6).min(1.0) }
}

/// The game's own camera being turned to a view by the right stick.
struct Aim {
    name: String,
    want: (f32, f32),
    sign: [f32; 2],
    /// The angles still to turn when the signs were last judged, and the frame of it.
    was: (f32, f32),
    judged: u64,
    since: Instant,
}

/// From the input poll, with pad 0's buttons, sticks and triggers: kept for the free camera.
/// True while the free camera is flown: the title then gets no input.
pub fn pad_polled(pad: Option<(u32, [f32; 6])>) -> bool {
    let on = FREECAM_ON.load(Ordering::Acquire);
    if on {
        let (buttons, axes) = pad.unwrap_or_default();
        PAD[0].store(buttons, Ordering::Relaxed);
        for (slot, v) in PAD[1..].iter().zip(axes) {
            slot.store(v.to_bits(), Ordering::Relaxed);
        }
    }
    on
}

/// The free camera: where it is, where it looks (radians), its field of view.
struct Free {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    fov: f32,
    last: Instant,
    bring_was: bool,
}

thread_local! {
    /// Return addresses of the camera updates this thread is inside of.
    static CAM_CALLS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
    fn MessageBeep(kind: u32) -> i32;
}

#[repr(C, align(16))]
struct Vec4A([f32; 4]);

#[repr(C, align(16))]
struct Mat34V {
    right: [f32; 4],
    forward: [f32; 4],
    up: [f32; 4],
    pos: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cam {
    pos: [f32; 3],
    right: [f32; 3],
    forward: [f32; 3],
    up: [f32; 3],
    fov: f32,
}

#[derive(Clone, Debug, PartialEq, Default)]
struct Spot {
    name: String,
    /// Position and heading in degrees.
    player: Option<([f32; 3], f32)>,
    cam: Option<Cam>,
    time: Option<[u32; 3]>,
    weather: Option<i32>,
}

/// The position in the title's 32 m sector form, sector indices cut toward zero.
fn pack_pos(world: [f32; 3]) -> [u32; 4] {
    let sx = (world[0] / 32.0).trunc().clamp(-32000.0, 32000.0) as i16;
    let sy = (world[1] / 32.0).trunc().clamp(-32000.0, 32000.0) as i16;
    let lx = world[0] - f32::from(sx) * 32.0;
    let ly = world[1] - f32::from(sy) * 32.0;
    [lx.to_bits(), ly.to_bits(), world[2].to_bits(), u32::from(sx as u16) | (u32::from(sy as u16) << 16)]
}

fn unpack_pos(raw: [u32; 4]) -> [f32; 3] {
    let sx = (raw[3] & 0xffff) as u16 as i16;
    let sy = (raw[3] >> 16) as u16 as i16;
    [f32::from_bits(raw[0]) + f32::from(sx) * 32.0, f32::from_bits(raw[1]) + f32::from(sy) * 32.0, f32::from_bits(raw[2])]
}

fn floats(words: &[&str]) -> Option<Vec<f32>> {
    let v: Vec<f32> = words.iter().map(|w| w.parse::<f32>().ok().filter(|f| f.is_finite())).collect::<Option<_>>()?;
    Some(v)
}

fn parse_spot(line: &str) -> Option<Spot> {
    let line = line.split('#').next()?.trim();
    let mut parts = line.split('|');
    let name = parts.next()?.trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    let mut spot = Spot { name: name.to_owned(), ..Spot::default() };
    for part in parts {
        let words: Vec<&str> = part.split_whitespace().collect();
        let Some((kind, rest)) = words.split_first() else { continue };
        match kind.to_ascii_uppercase().as_str() {
            "P" => {
                let v = floats(rest)?;
                if v.len() != 4 {
                    return None;
                }
                spot.player = Some(([v[0], v[1], v[2]], v[3]));
            }
            "C" => {
                let v = floats(rest)?;
                if v.len() != 13 {
                    return None;
                }
                spot.cam = Some(Cam {
                    pos: [v[0], v[1], v[2]],
                    right: [v[3], v[4], v[5]],
                    forward: [v[6], v[7], v[8]],
                    up: [v[9], v[10], v[11]],
                    fov: v[12],
                });
            }
            "T" => {
                let v: Vec<u32> = rest.iter().map(|w| w.parse().ok()).collect::<Option<_>>()?;
                if v.len() != 3 || v[0] > 23 || v[1] > 59 || v[2] > 59 {
                    return None;
                }
                spot.time = Some([v[0], v[1], v[2]]);
            }
            "W" => spot.weather = Some(rest.first()?.parse().ok()?),
            _ => return None,
        }
    }
    Some(spot)
}

fn format_spot(s: &Spot) -> String {
    let mut out = s.name.clone();
    if let Some((p, h)) = s.player {
        out += &format!(" | P {} {} {} {}", p[0], p[1], p[2], h);
    }
    if let Some(c) = s.cam {
        out += &format!(" | C {} {} {}", c.pos[0], c.pos[1], c.pos[2]);
        for v in [c.right, c.forward, c.up] {
            out += &format!(" {} {} {}", v[0], v[1], v[2]);
        }
        out += &format!(" {}", c.fov);
    }
    if let Some(t) = s.time {
        out += &format!(" | T {} {} {}", t[0], t[1], t[2]);
    }
    if let Some(w) = s.weather {
        out += &format!(" | W {w}");
    }
    out
}

fn parse_time(word: &str) -> Option<[u32; 3]> {
    let v: Vec<u32> = word.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let t = [*v.first()?, v.get(1).copied().unwrap_or(0), v.get(2).copied().unwrap_or(0)];
    (v.len() <= 3 && t[0] <= 23 && t[1] <= 59 && t[2] <= 59).then_some(t)
}

/// The time now as the page wants it, `2026-12-18T23:10:00Z` (days to a date: Howard Hinnant's
/// `civil_from_days`).
fn iso_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// `text` as a JSON string (and safe inside a script).
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if (c as u32) < 0x20 || c == '<' || c == '\u{2028}' || c == '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

enum Phase {
    Start,
    Settle(Instant),
}

struct Going {
    spot: Spot,
    phase: Phase,
    asked: Instant,
    /// A place from the map, its height from the height map: once the world there has
    /// loaded, the title puts the entity on the ground itself.
    ground: bool,
    /// (`goaim`) The spot's camera is not held: once there, the game's own camera is turned to
    /// its view ([`Aim`]), so history-based passes see an ordinary camera.
    plain: bool,
}

struct State {
    file: PathBuf,
    ctl: PathBuf,
    status: PathBuf,
    on_load: Option<String>,
    /// The on-load spot is taken as `goaim` takes one (a `goaim` sent before the play was up).
    on_load_plain: bool,
    world_at: Option<Instant>,
    /// Front end, system pause, loading screen, faded: as last seen; since when all are off;
    /// whether they have been off for `LOAD_CALM` once.
    load_flags: [bool; 8],
    calm_since: Option<Instant>,
    fade_ins: u32,
    up: bool,
    settle: Duration,
    key: i32,
    key_was: bool,
    ticks: u64,
    hold_time: Option<[u32; 3]>,
    going: Option<Going>,
    aim: Option<Aim>,
    /// The world paused when nothing else is under way, not before `freeze_from`; whether the
    /// pause flag is ours at the moment; the spot whose "ready" waits for the pause.
    freeze: bool,
    freeze_from: Instant,
    pause: bool,
    frozen: bool,
    /// The engine's smallest step as it was before the world was stopped.
    min_step_was: Option<f32>,
    free: Option<Free>,
    cam_key: i32,
    cam_key_was: bool,
    /// The script copy of the spots file, and the spots file's change time it was last made at.
    spots_js: Option<PathBuf>,
    spots_seen: Option<Option<std::time::SystemTime>>,
    /// Waypoint travel: on or not, its key and whether that was down, a single go asked for,
    /// and the marker last gone to (not gone to again while it stays).
    wp: bool,
    wp_key: i32,
    wp_key_was: bool,
    wp_once: bool,
    wp_done: Option<[f32; 2]>,
    wp_arm: bool,
    /// Whether the title's idle camera may start (`idle on`).
    idle_allowed: bool,
    /// The freeze and hide keys, and whether each was down at the last frame.
    more_keys: [i32; 2],
    more_keys_were: [bool; 2],
    /// `[` and `]` as they were at the last frame; main ticks a pause is still lifted for, so
    /// that a changed time of day reaches the picture.
    time_keys_were: [bool; 2],
    time_ticks: u8,
    /// Where the main tick still has to put the player (the free camera's "bring").
    bring: Option<([f32; 3], f32)>,
    ready_waits: Option<String>,
    /// The player not drawn; the change the main tick still has to make.
    hide: bool,
    hide_pending: Option<bool>,
}

/// The player's vehicle when in one, else the player's ped.
///
/// # Safety
/// `base` is the mapped title image, on the title's main thread.
unsafe fn active_entity(base: usize) -> Option<usize> {
    // SAFETY: both are pointer slots in the image's data.
    let (veh, ped) = unsafe {
        (((base + CURRENT_VEHICLE) as *const usize).read_unaligned(), ((base + LOCAL_PLAYER) as *const usize).read_unaligned())
    };
    [veh, ped].into_iter().find(|&e| e > 0x10000)
}

/// # Safety
/// `ent` is a live entity of the title's.
unsafe fn read_entity(ent: usize) -> ([f32; 3], f32) {
    // SAFETY: the entity's matrix.
    unsafe {
        let f = ((ent + ENT_FORWARD) as *const [f32; 3]).read_unaligned();
        let pos = unpack_pos(((ent + ENT_POS) as *const [u32; 4]).read_unaligned());
        let h = (-f[0]).atan2(f[1]).to_degrees();
        (pos, if h < 0.0 { h + 360.0 } else { h })
    }
}

/// Puts the entity at `pos` facing `heading` degrees, through the title's own calls.
///
/// # Safety
/// `ent` is a live entity, on the title's main thread.
unsafe fn place(base: usize, ent: usize, pos: [f32; 3], heading: f32) {
    let (s, c) = heading.to_radians().sin_cos();
    // SAFETY: the entity's type byte, its matrix and its vtable; the calls as the trainer makes them.
    unsafe {
        if ((ent + ENT_TYPE) as *const u8).read() == ENT_TYPE_PED {
            let teleport: extern "system" fn(usize, *const Vec4A, f32, u8, u8, u8, u8) = std::mem::transmute(base + PED_TELEPORT);
            let at = Vec4A([pos[0], pos[1], pos[2], 0.0]);
            // The scale the matrix carries in its fourth column, which the teleport may zero.
            let w = [((ent + ENT_FORWARD + 0xc) as *const f32).read(), ((ent + ENT_UP + 0xc) as *const f32).read()];
            teleport(ent, &at, heading.to_radians(), 1, 1, 1, 1);
            for (off, was) in [(ENT_FORWARD + 0xc, w[0]), (ENT_UP + 0xc, w[1])] {
                let p = (ent + off) as *mut f32;
                if was.is_finite() && was.abs() > 1e-4 && p.read().abs() < 1e-4 {
                    p.write(was);
                }
            }
            return;
        }
        let vtable = (ent as *const usize).read();
        if vtable < 0x10000 {
            return;
        }
        let set_matrix_at = ((vtable + VT_SET_MATRIX) as *const usize).read();
        if set_matrix_at < 0x10000 {
            return;
        }
        let w = |off: usize| {
            let v = ((ent + off + 0xc) as *const f32).read();
            if v.is_finite() && (-0.95..=5.0).contains(&v) { v } else { 0.0 }
        };
        let mat = Mat34V {
            right: [c, s, 0.0, w(ENT_RIGHT)],
            forward: [-s, c, 0.0, w(ENT_FORWARD)],
            up: [0.0, 0.0, 1.0, w(ENT_UP)],
            pos: pack_pos(pos),
        };
        let set_matrix: extern "system" fn(usize, *const Mat34V, u8, u8, u8) = std::mem::transmute(set_matrix_at);
        set_matrix(ent, &mat, 1, 1, 1);
    }
}

/// # Safety
/// `ent` is a live entity, on the title's main thread.
unsafe fn freeze(base: usize, ent: usize, on: bool) {
    // SAFETY: the title's physics freeze / unfreeze of an entity.
    unsafe {
        let f: extern "system" fn(usize) = std::mem::transmute(base + if on { PHYS_FREEZE } else { PHYS_UNFREEZE });
        f(ent);
    }
}

/// # Safety
/// `base` is the mapped title image.
unsafe fn read_cam(base: usize) -> Option<Cam> {
    // SAFETY: the camera matrix and the field of view in the image's data.
    unsafe {
        let m = (base + CAM_MAT) as *const [f32; 4];
        let (r, f, u) = (m.read_unaligned(), m.add(1).read_unaligned(), m.add(2).read_unaligned());
        let pos = unpack_pos(((base + CAM_MAT + 0x30) as *const [u32; 4]).read_unaligned());
        let fov = ((base + CAM_FOV) as *const f32).read_unaligned();
        let len = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
        let fine = (0.5..=1.5).contains(&len) && pos.iter().chain(&r[..3]).chain(&u[..3]).all(|v| v.is_finite()) && pos.iter().all(|v| v.abs() < 80_000.0);
        fine.then_some(Cam { pos, right: [r[0], r[1], r[2]], forward: [f[0], f[1], f[2]], up: [u[0], u[1], u[2]], fov })
    }
}

/// Whether the camera is held at a spot's (the unattended boot's pad then keeps the title's
/// idle camera, with its black bars, from starting).
pub fn camera_held() -> bool {
    PIN_ON.load(Ordering::Acquire)
}

/// While the camera is held (a spot's, or the free camera): true for a moment every few
/// seconds. The input poll then pushes pad 0's right stick, which the title takes for input
/// (its idle camera, with its black bars, does not start) and which shows nothing, the
/// camera being ours.
///
/// Off since 12-18: with the world stopped for a while the idle camera started all the same
/// (bars and its depth of field over a measurement). `State::frame` now clears the idle
/// camera's own timers instead (`AFK_TIMERS`).
pub fn idle_nudge() -> bool {
    false
}

/// Whether the unattended boot's pad should nudge the stick (see [`idle_nudge`]: no longer).
pub fn idle_nudge_wanted() -> bool {
    false
}

fn pin(cam: Cam) {
    let vals = cam.right.iter().chain(&cam.forward).chain(&cam.up).chain(&cam.pos).chain(std::iter::once(&cam.fov));
    for (slot, v) in PIN.iter().zip(vals) {
        slot.store(v.to_bits(), Ordering::Relaxed);
    }
    PIN_ON.store(true, Ordering::Release);
}

/// # Safety
/// `base` is the mapped title image, on the title's main thread.
unsafe fn write_clock(base: usize, t: [u32; 3]) {
    // SAFETY: the game clock's dwords in the image's data; only the title's main thread writes them.
    unsafe {
        let p = (base + CLOCK + 0x10) as *mut u32;
        if !(1900..=2200).contains(&p.sub(1).read_volatile()) {
            return;
        }
        p.write_volatile(t[0]);
        p.add(1).write_volatile(t[1]);
        p.add(2).write_volatile(t[2]);
    }
}

/// # Safety
/// `base` is the mapped title image.
unsafe fn read_clock(base: usize) -> Option<[u32; 3]> {
    // SAFETY: as `write_clock`.
    let t = unsafe { ((base + CLOCK + 0x10) as *const [u32; 3]).read_volatile() };
    (t[0] <= 23 && t[1] <= 59 && t[2] <= 59).then_some(t)
}

/// # Safety
/// `base` is the mapped title image, on the title's main thread.
unsafe fn set_weather(base: usize, id: Option<i32>) {
    // SAFETY: the title's weather set, and the lock byte of its weather state.
    unsafe {
        match id {
            Some(id) if id >= 0 => {
                let set_now: extern "system" fn(i32, u32) = std::mem::transmute(base + WEATHER_SET_NOW);
                set_now(id, 1);
            }
            _ => ((base + WEATHER + WEATHER_FORCE_LOCK) as *mut u8).write_volatile(0),
        }
    }
}

impl State {
    fn say(&self, text: &str) {
        tracing::info!("dbg tele: {text}");
        let _ = std::fs::write(&self.status, format!("{text}\n"));
    }

    /// Writes the script copy of the spots file when that file has changed (or was never copied).
    fn sync_spots_js(&mut self) {
        let Some(js) = self.spots_js.clone() else { return };
        let changed = std::fs::metadata(&self.file).and_then(|m| m.modified()).ok();
        if self.spots_seen == Some(changed) {
            return;
        }
        self.spots_seen = Some(changed);
        let text = std::fs::read_to_string(&self.file);
        let body = format!(
            "/* spots.js: the test spots file as it is, written by the game (LARP_DBG_TELE_SPOTS_JS) whenever it changes. */\nwindow.SPOT_DATA =\n{{\"source\": {}, \"read\": \"{}\", \"missing\": {}, \"text\": {}}}\n;\n",
            json_string(&self.file.display().to_string()),
            iso_now(),
            text.is_err(),
            json_string(text.as_deref().unwrap_or("")),
        );
        let tmp = js.with_extension("js.tmp");
        if std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, &js)).is_err() {
            tracing::warn!("dbg tele: the spots' script copy {} was not written", js.display());
        }
    }

    fn spots(&self) -> Vec<Spot> {
        std::fs::read_to_string(&self.file).map(|t| t.lines().filter_map(parse_spot).collect()).unwrap_or_default()
    }

    /// # Safety
    /// As [`State::save`].
    unsafe fn set_free(&mut self, base: usize, on: bool) {
        if on == self.free.is_some() {
            return;
        }
        if !on {
            self.free = None;
            FREECAM_ON.store(false, Ordering::Release);
            PIN_ON.store(false, Ordering::Release);
            // SAFETY: a system sound.
            unsafe { MessageBeep(0x30) };
            return self.say("free camera off");
        }
        // SAFETY: the caller's promise.
        match unsafe { read_cam(base) } {
            Some(c) => {
                self.free = Some(Free {
                    pos: c.pos,
                    yaw: c.forward[1].atan2(c.forward[0]),
                    pitch: c.forward[2].clamp(-1.0, 1.0).asin(),
                    fov: if (5.0..=150.0).contains(&c.fov) { c.fov } else { 50.0 },
                    last: Instant::now(),
                    bring_was: false,
                });
                FREECAM_ON.store(true, Ordering::Release);
                // SAFETY: a system sound.
                unsafe { MessageBeep(0x40) };
                self.say("free camera on");
            }
            None => self.say("error no camera to fly"),
        }
    }

    /// The free camera moved by what is held, for the time since the last frame.
    fn fly(&mut self, focused: bool) {
        let Some(f) = self.free.as_mut() else { return };
        let dt = f.last.elapsed().as_secs_f32().min(0.1);
        f.last = Instant::now();
        // SAFETY: plain key state queries.
        let key = |vk: i32| focused && unsafe { GetAsyncKeyState(vk) } < 0;
        let keys = |neg: i32, pos: i32| f32::from(u8::from(key(pos))) - f32::from(u8::from(key(neg)));
        let buttons = PAD[0].load(Ordering::Relaxed);
        let axis = |i: usize| {
            let v = f32::from_bits(PAD[i].load(Ordering::Relaxed));
            if v.is_finite() && v.abs() >= 0.15 { v.clamp(-1.0, 1.0) } else { 0.0 }
        };
        let held = |bit: u32| buttons & bit != 0;
        let ahead = keys(0x53, 0x57) + axis(2);
        let aside = keys(0x41, 0x44) + axis(1);
        let lift = keys(0x51, 0x45) + axis(6) - axis(5);
        let look_x = keys(0x25, 0x27) + axis(3);
        let look_y = keys(0x28, 0x26) + axis(4);
        let zoom = keys(0xbd, 0xbb) + f32::from(u8::from(held(PAD_DOWN))) - f32::from(u8::from(held(PAD_UP)));
        let pace = if key(0x10) || held(PAD_RIGHT_SHOULDER) {
            6.0
        } else if key(0x11) || held(PAD_LEFT_SHOULDER) {
            0.15
        } else {
            1.0
        };
        let turn = 1.6 * (f.fov / 50.0).clamp(0.2, 1.5) * if pace < 1.0 { 0.3 } else { 1.0 } * dt;
        f.yaw -= look_x * turn;
        f.pitch = (f.pitch + look_y * turn).clamp(-1.55, 1.55);
        f.fov = (f.fov + zoom * 20.0 * dt).clamp(10.0, 120.0);
        let (sy, cy) = f.yaw.sin_cos();
        let (sp, cp) = f.pitch.sin_cos();
        let (forward, right, up) = ([cp * cy, cp * sy, sp], [sy, -cy, 0.0], [-sp * cy, -sp * sy, cp]);
        let step = 6.0 * pace * dt;
        for i in 0..3 {
            f.pos[i] += (forward[i] * ahead + right[i] * aside) * step;
        }
        f.pos[2] += lift * step;
        let bring = key(0x54) || held(PAD_Y);
        if bring && !f.bring_was {
            let h = (-forward[0]).atan2(forward[1]).to_degrees();
            self.bring = Some(([f.pos[0] - cy * 1.5, f.pos[1] - sy * 1.5, f.pos[2]], if h < 0.0 { h + 360.0 } else { h }));
        }
        f.bring_was = bring;
        pin(Cam { pos: f.pos, right, forward, up, fov: f.fov });
    }

    /// (`aim <spot>`) Turns the game's own camera to the spot's view direction with the right
    /// stick: nothing is held, so the title's history-based passes see an ordinary camera.
    /// The stick's direction is found by trying: an axis whose angle grew is turned around.
    ///
    /// # Safety
    /// `base` is the mapped title image, on the title's main thread.
    unsafe fn aim_step(&mut self, base: usize) {
        let Some(aim) = self.aim.as_mut() else { return };
        // SAFETY: the caller's promise.
        let Some(cam) = (unsafe { read_cam(base) }) else { return };
        let (yaw, pitch) = yaw_pitch(cam.forward);
        let turn = (aim.want.0 - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let err = (turn, aim.want.1 - pitch);
        if self.ticks >= aim.judged + 12 {
            if err.0.abs() > aim.was.0.abs() + 0.004 { aim.sign[0] = -aim.sign[0]; }
            if err.1.abs() > aim.was.1.abs() + 0.004 { aim.sign[1] = -aim.sign[1]; }
            aim.was = err;
            aim.judged = self.ticks;
        }
        let stick = (aim_axis(err.0, aim.sign[0]), aim_axis(err.1, aim.sign[1]));
        let over = aim.since.elapsed() > Duration::from_secs(25);
        if stick == (0.0, 0.0) || over {
            let line = format!("{} {} (game camera, off by {:.1} and {:.1} degrees)", if over { "error aim gave up" } else { "aimed" }, aim.name, err.0.to_degrees(), err.1.to_degrees());
            self.aim = None;
            AIM_ON.store(false, Ordering::Release);
            self.say(&line);
            return;
        }
        AIM_STICK[0].store(stick.0.to_bits(), Ordering::Relaxed);
        AIM_STICK[1].store(stick.1.to_bits(), Ordering::Relaxed);
        AIM_ON.store(true, Ordering::Release);
    }

    fn go(&mut self, name: &str, plain: bool) {
        // Not while the save is still loading: a spot taken then drops the player from the sky
        // (2026-12-20). It is taken as the on-load spot once the play is up.
        if !self.up {
            self.on_load = Some(name.to_owned());
            self.on_load_plain = plain;
            self.say(&format!("waiting for the play to be up before {name}"));
            return;
        }
        self.free = None;
        FREECAM_ON.store(false, Ordering::Release);
        match self.spots().into_iter().find(|s| s.name.eq_ignore_ascii_case(name)) {
            Some(spot) => {
                tracing::info!("dbg tele: going to {}", spot.name);
                self.going = Some(Going { spot, phase: Phase::Start, asked: Instant::now(), ground: false, plain });
            }
            None => self.say(&format!("error no spot {name} in {}", self.file.display())),
        }
    }

    /// # Safety
    /// On the title's main thread, the world running.
    unsafe fn save(&mut self, base: usize, name: Option<&str>) {
        // SAFETY: the caller's promise.
        let (ent, cam, time, weather) = unsafe {
            (
                active_entity(base),
                read_cam(base),
                read_clock(base),
                ((base + WEATHER + WEATHER_NEXT_TYPE) as *const i32).read_volatile(),
            )
        };
        let Some(ent) = ent else {
            return self.say("error not saved, no player yet");
        };
        // SAFETY: a live entity.
        let player = unsafe { read_entity(ent) };
        let mut lines: Vec<String> = std::fs::read_to_string(&self.file).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default();
        let taken = |n: &str, lines: &[String]| lines.iter().filter_map(|l| parse_spot(l)).any(|s| s.name.eq_ignore_ascii_case(n));
        let name = match name {
            Some(n) => n.to_owned(),
            None => (1..).map(|i| format!("spot-{i}")).find(|n| !taken(n, &lines)).unwrap_or_default(),
        };
        if name.is_empty() || name.contains(|c: char| c.is_whitespace() || c == '|' || c == '#') {
            return self.say("error not saved, a spot's name has no spaces, | or #");
        }
        let spot = Spot { name: name.clone(), player: Some(player), cam, time, weather: (0..4096).contains(&weather).then_some(weather) };
        lines.retain(|l| parse_spot(l).is_none_or(|s| !s.name.eq_ignore_ascii_case(&name)));
        lines.push(format_spot(&spot));
        match std::fs::write(&self.file, lines.join("\n") + "\n") {
            Ok(()) => {
                self.say(&format!("saved {name}"));
                // SAFETY: a system sound, the only sign in the game that the key took.
                unsafe { MessageBeep(0) };
            }
            Err(e) => self.say(&format!("error not saved to {}: {e}", self.file.display())),
        }
    }

    /// # Safety
    /// As [`State::save`].
    unsafe fn command(&mut self, base: usize, line: &str) {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let Some((cmd, rest)) = words.split_first() else { return };
        let arg = rest.first().copied();
        // SAFETY: the caller's promise.
        unsafe {
            match (cmd.to_ascii_lowercase().as_str(), arg) {
                ("go", Some(name)) => self.go(name, false),
                ("goaim", Some(name)) => self.go(name, true),
                ("save", name) => self.save(base, name),
                ("cam", Some(a)) if a.eq_ignore_ascii_case("off") => {
                    PIN_ON.store(false, Ordering::Release);
                    self.say("camera released");
                }
                ("cam", Some(a)) if a.eq_ignore_ascii_case("on") => match read_cam(base) {
                    Some(cam) => {
                        pin(cam);
                        self.say("camera held");
                    }
                    None => self.say("error no camera to hold"),
                },
                ("time", Some(a)) if a.eq_ignore_ascii_case("off") => {
                    self.hold_time = None;
                    self.say("time runs");
                }
                ("time", Some(a)) => match parse_time(a) {
                    Some(t) => {
                        self.hold_time = Some(t);
                        self.time_ticks = 6;
                        self.say(&format!("time held at {:02}:{:02}:{:02}", t[0], t[1], t[2]));
                    }
                    None => self.say(&format!("error time {a}: not h[:m[:s]]")),
                },
                ("wp", None) => {
                    self.wp_once = true;
                    self.wp_done = None;
                }
                ("wp", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    self.wp = a.eq_ignore_ascii_case("on");
                    // The marker there is now is not gone to: only one put down from here on.
                    self.wp_done = Some([f32::NAN; 2]);
                    self.wp_arm = true;
                    self.say(if self.wp { "waypoint travel on" } else { "waypoint travel off" });
                }
                ("aim", Some(a)) if a.eq_ignore_ascii_case("off") => {
                    self.aim = None;
                    AIM_ON.store(false, Ordering::Release);
                    self.say("aim off");
                }
                ("aim", Some(name)) => match self.spots().into_iter().find(|s| s.name.eq_ignore_ascii_case(name)).and_then(|s| s.cam.map(|c| (s.name, c))) {
                    Some((name, cam)) => {
                        PIN_ON.store(false, Ordering::Release);
                        self.say(&format!("aiming {name}"));
                        self.aim = Some(Aim { name, want: yaw_pitch(cam.forward), sign: [1.0, 1.0], was: (9.0, 9.0), judged: self.ticks, since: Instant::now() });
                    }
                    None => self.say(&format!("error no spot {name} with a camera")),
                },
                ("vp", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    VIEW_COPY.store(a.eq_ignore_ascii_case("on"), Ordering::Relaxed);
                    self.say(if a.eq_ignore_ascii_case("on") { "view struct copy on" } else { "view struct copy off" });
                }
                ("idle", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    self.idle_allowed = a.eq_ignore_ascii_case("on");
                    self.say(if self.idle_allowed { "idle camera allowed" } else { "idle camera kept away" });
                }
                ("freecam", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    self.set_free(base, a.eq_ignore_ascii_case("on"));
                }
                ("freeze", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    self.freeze = a.eq_ignore_ascii_case("on");
                    self.freeze_from = Instant::now();
                    self.say(if self.freeze { "world stopped" } else { "world runs" });
                }
                ("hide", Some(a)) if a.eq_ignore_ascii_case("on") || a.eq_ignore_ascii_case("off") => {
                    self.hide = a.eq_ignore_ascii_case("on");
                    self.hide_pending = Some(self.hide);
                    self.say(if self.hide { "player hidden" } else { "player shown" });
                }
                ("weather", Some(a)) if a.eq_ignore_ascii_case("off") => {
                    set_weather(base, None);
                    self.say("weather unlocked");
                }
                ("weather", Some(a)) => match a.parse::<i32>() {
                    Ok(id) if id >= 0 => {
                        set_weather(base, Some(id));
                        self.say(&format!("weather {id} locked"));
                    }
                    _ => self.say(&format!("error weather {a}: not an id")),
                },
                _ => self.say(&format!("error command not known: {line}")),
            }
        }
    }

    /// # Safety
    /// As [`State::save`].
    unsafe fn step_going(&mut self, base: usize) {
        let Some(going) = self.going.as_mut() else { return };
        // SAFETY: the caller's promise.
        let Some(ent) = (unsafe { active_entity(base) }) else {
            if going.asked.elapsed() > Duration::from_secs(60) {
                let name = going.spot.name.clone();
                self.going = None;
                self.say(&format!("error {name}: no player after 60 s"));
            }
            return;
        };
        match going.phase {
            Phase::Start => {
                if let Some(t) = going.spot.time {
                    self.hold_time = Some(t);
                    // SAFETY: the caller's promise.
                    unsafe { write_clock(base, t) };
                }
                if let Some(w) = going.spot.weather {
                    // SAFETY: the caller's promise.
                    unsafe { set_weather(base, Some(w)) };
                }
                match going.spot.cam {
                    Some(cam) if !going.plain => pin(cam),
                    _ => PIN_ON.store(false, Ordering::Release),
                }
                if let Some((pos, heading)) = going.spot.player {
                    // SAFETY: a live entity on the main thread.
                    unsafe {
                        place(base, ent, pos, heading);
                        freeze(base, ent, true);
                    }
                    going.phase = Phase::Settle(Instant::now() + self.settle);
                } else {
                    let name = going.spot.name.clone();
                    self.going = None;
                    self.ready(name);
                }
            }
            Phase::Settle(until) => {
                if Instant::now() < until {
                    return;
                }
                if let Some((pos, heading)) = going.spot.player {
                    // SAFETY: a live entity on the main thread; the title's own ground placing.
                    unsafe {
                        freeze(base, ent, false);
                        place(base, ent, pos, heading);
                        if going.ground {
                            let on_ground: extern "system" fn(usize, u8) -> u8 = std::mem::transmute(base + PLACE_ON_GROUND);
                            on_ground(ent, 0);
                        }
                    }
                }
                let name = going.spot.name.clone();
                let aim = going.spot.cam.filter(|_| going.plain).map(|c| yaw_pitch(c.forward));
                self.going = None;
                self.ready(name.clone());
                if let Some(want) = aim {
                    self.aim = Some(Aim { name, want, sign: [1.0, 1.0], was: (9.0, 9.0), judged: self.ticks, since: Instant::now() });
                }
            }
        }
    }

    /// The map's marker, when there is one.
    ///
    /// # Safety
    /// On the title's main thread.
    unsafe fn waypoint(base: usize) -> Option<[f32; 2]> {
        // SAFETY: two of the title's own queries, the second filling the four floats given.
        unsafe {
            let active: extern "system" fn() -> u8 = std::mem::transmute(base + IS_WAYPOINT_ACTIVE);
            if active() == 0 {
                return None;
            }
            let mut out = Vec4A([0.0; 4]);
            let coords: extern "system" fn(*mut Vec4A) -> *mut Vec4A = std::mem::transmute(base + GET_WAYPOINT_COORDS);
            coords(&mut out);
            let [x, y, ..] = out.0;
            (x.is_finite() && y.is_finite() && x.abs() < 20_000.0 && y.abs() < 20_000.0 && (x.abs() > 1.0 || y.abs() > 1.0)).then_some([x, y])
        }
    }

    /// Starts the way to the map's marker: above the street there by the height map (the deck
    /// of a bridge over water), held frozen while the world loads, then put on the ground.
    ///
    /// # Safety
    /// On the title's main thread, the world running.
    unsafe fn go_waypoint(&mut self, base: usize, [x, y]: [f32; 2]) {
        // SAFETY: the caller's promise; the height map's two plain queries.
        let (ent, low, high) = unsafe {
            let height = |rva: usize| {
                let f: extern "system" fn(f32, f32) -> f32 = std::mem::transmute(base + rva);
                Some(f(x, y)).filter(|h| h.is_finite() && (-30.0..=1500.0).contains(h))
            };
            (active_entity(base), height(WORLD_MIN_HEIGHT), height(WORLD_HEIGHT))
        };
        let Some(ent) = ent else {
            return self.say("error no player to take to the marker");
        };
        // SAFETY: a live entity.
        let (at, heading) = unsafe { read_entity(ent) };
        // The trainer's rule for a marker without a height: a roof over solid ground means the
        // street is the low value; open ground, or a bridge over water, is the high one.
        let z = match (low, high) {
            (Some(low), Some(high)) if high - low > 6.0 && low > 0.5 => low,
            (_, Some(high)) => high,
            (Some(low), None) => low,
            (None, None) => at[2],
        }
        .max(1.5)
            + 1.8;
        self.free = None;
        FREECAM_ON.store(false, Ordering::Release);
        self.wp_done = Some([x, y]);
        tracing::info!("dbg tele: going to the map's marker at {x:.1} {y:.1}, height {z:.1} (height map low {low:?}, high {high:?})");
        let spot = Spot { name: "marker".to_owned(), player: Some(([x, y, z], heading)), ..Spot::default() };
        self.going = Some(Going { spot, phase: Phase::Start, asked: Instant::now(), ground: true, plain: false });
    }

    /// A spot is in place: said at once, or once the world is paused when that is asked for.
    fn ready(&mut self, name: String) {
        if self.hide {
            self.hide_pending = Some(true);
        }
        if self.freeze {
            self.freeze_from = Instant::now() + FREEZE_AFTER_READY;
            self.ready_waits = Some(name);
        } else if PIN_ON.load(Ordering::Acquire) {
            // 12-20: away from the game's own camera a held one breaks what keeps a history (the
            // ray-traced shadows' trace throws its own away each frame: jumping blobs on RR).
            self.say(&format!("ready {name} (camera held: history-based effects are not to be trusted here; `cam off` for the game's own)"));
        } else {
            self.say(&format!("ready {name}"));
        }
    }

    /// Every frame, paused or not: the commands, the save key, the pause itself.
    ///
    /// # Safety
    /// As [`State::save`].
    unsafe fn frame(&mut self, base: usize) {
        self.ticks += 1;
        FRAMES.fetch_add(1, Ordering::Relaxed);
        let at = *self.world_at.get_or_insert_with(Instant::now);
        if !self.up {
            // SAFETY: flag bytes and a dword in the image's data; two of the title's own
            // argument-free state queries, on its main thread.
            let flags = unsafe {
                let byte = |rva: usize| ((base + rva) as *const u8).read_volatile();
                let faded_out: extern "system" fn() -> u8 = std::mem::transmute(base + IS_SCREEN_FADED_OUT);
                let app_running: extern "system" fn(u32) -> u8 = std::mem::transmute(base + IS_UIAPP_RUNNING);
                [
                    byte(UI_FRONTEND_ACTIVE) != 0,
                    byte(SYS_PAUSE) != 0,
                    ((base + LOADING_SCREEN_CTX) as *const u32).read_volatile() != 0,
                    byte(LOADING_SCREEN_ACTIVE) & 1 != 0,
                    faded_out() != 0,
                    byte(CAM_FADE_FLAGS) & 1 != 0,
                    app_running(UIAPP_LOADING) != 0,
                    byte(CAM_FLAGS) != 0 || byte(CAM_FLAGS + 1) != 0,
                ]
            };
            // SAFETY: the player's ped slot.
            let player = unsafe { ((base + LOCAL_PLAYER) as *const usize).read_unaligned() } > 0x10000;
            if flags != self.load_flags {
                tracing::info!(
                    "dbg tele: front end {}, system pause {}, loading context {}, loading screen {}, faded out {}, fading {}, loading app {}, scripted camera {}, {:.1} s after the first in-game tick",
                    flags[0], flags[1], flags[2], flags[3], flags[4], flags[5], flags[6], flags[7], at.elapsed().as_secs_f64()
                );
                // A fade that ends with the picture in.
                if self.load_flags[5] && !flags[5] && !flags[4] {
                    self.fade_ins += 1;
                }
                self.load_flags = flags;
            }
            if flags[..7] != [false; 7] || !player {
                self.calm_since = None;
            } else if self.calm_since.is_none() {
                self.calm_since = Some(Instant::now());
            }
            let calm_for = if self.fade_ins >= 2 { LOAD_CALM } else { LOAD_CALM_ALONE };
            if self.calm_since.is_some_and(|c| c.elapsed() >= calm_for) {
                self.up = true;
                self.freeze_from = Instant::now();
                tracing::info!("dbg tele: the play is up, {:.1} s after the first in-game tick", at.elapsed().as_secs_f64());
            }
        }
        if self.up && let Some(name) = self.on_load.take() {
            // `LARP_DBG_TELE_ON_LOAD_AIM=1`: as `goaim`.
            let plain = self.on_load_plain || std::env::var("LARP_DBG_TELE_ON_LOAD_AIM").is_ok_and(|v| v.trim() == "1");
            self.go(&name, plain);
        }
        if self.up && self.ticks % 64 == 0 {
            self.sync_spots_js();
        }
        if self.ticks % 8 == 0 {
            if let Ok(text) = std::fs::read_to_string(&self.ctl)
                && std::fs::remove_file(&self.ctl).is_ok()
            {
                for line in text.lines() {
                    // SAFETY: the caller's promise.
                    unsafe { self.command(base, line) };
                }
            }
        }
        // SAFETY: plain key and window state queries.
        let (focused, down, cam_down) = unsafe {
            let mut pid = 0u32;
            let window = GetForegroundWindow();
            let focused = window != 0 && GetWindowThreadProcessId(window, &mut pid) != 0 && pid == std::process::id();
            (focused, focused && GetAsyncKeyState(self.key) < 0, focused && GetAsyncKeyState(self.cam_key) < 0)
        };
        if down && !self.key_was {
            // SAFETY: the caller's promise.
            unsafe { self.save(base, None) };
        }
        self.key_was = down;
        if cam_down && !self.cam_key_was && self.up {
            // SAFETY: the caller's promise.
            unsafe { self.set_free(base, self.free.is_none()) };
        }
        self.cam_key_was = cam_down;
        // SAFETY: plain key state queries.
        let more = self.more_keys.map(|vk| focused && unsafe { GetAsyncKeyState(vk) } < 0);
        if more[0] && !self.more_keys_were[0] && self.up {
            self.freeze = !self.freeze;
            self.freeze_from = Instant::now();
            // SAFETY: a system sound.
            unsafe { MessageBeep(if self.freeze { 0x40 } else { 0x30 }) };
            self.say(if self.freeze { "world stopped" } else { "world runs" });
        }
        if more[1] && !self.more_keys_were[1] && self.up {
            self.hide = !self.hide;
            self.hide_pending = Some(self.hide);
            // SAFETY: a system sound.
            unsafe { MessageBeep(if self.hide { 0x40 } else { 0x30 }) };
            self.say(if self.hide { "player hidden" } else { "player shown" });
        }
        self.more_keys_were = more;
        // SAFETY: plain key state queries.
        let (step, shift) = unsafe {
            ([0xdb, 0xdd].map(|vk| focused && GetAsyncKeyState(vk) < 0), GetAsyncKeyState(0x10) < 0)
        };
        for (i, sign) in [(0, -1i32), (1, 1)] {
            if step[i] && !self.time_keys_were[i] && self.up {
                // SAFETY: the caller's promise.
                let now = self.hold_time.or_else(|| unsafe { read_clock(base) }).unwrap_or([12, 0, 0]);
                let minutes = (now[0] * 60 + now[1]) as i32 + sign * if shift { 10 } else { 60 };
                let minutes = minutes.rem_euclid(24 * 60) as u32;
                let t = [minutes / 60, minutes % 60, 0];
                self.hold_time = Some(t);
                self.time_ticks = 6;
                self.say(&format!("time held at {:02}:{:02}:{:02}", t[0], t[1], t[2]));
            }
        }
        self.time_keys_were = step;
        // SAFETY: a plain key state query.
        let wp_down = focused && unsafe { GetAsyncKeyState(self.wp_key) } < 0;
        if wp_down && !self.wp_key_was && self.up {
            self.wp = !self.wp;
            self.wp_done = Some([f32::NAN; 2]);
            self.wp_arm = true;
            // SAFETY: a system sound.
            unsafe { MessageBeep(if self.wp { 0x40 } else { 0x30 }) };
            self.say(if self.wp { "waypoint travel on" } else { "waypoint travel off" });
        }
        self.wp_key_was = wp_down;
        self.fly(focused);
        // SAFETY: the caller's promise.
        unsafe { self.aim_step(base) };
        if !self.idle_allowed {
            // SAFETY: the gameplay director's pointer slot and, in a live director (its
            // metadata pointer set), the idle camera's timers and flags.
            unsafe {
                let director = ((base + CAM_GAMEPLAY_DIRECTOR) as *const usize).read_unaligned();
                if director > 0x10000 && ((director + 0x270) as *const usize).read_unaligned() > 0x10000 {
                    for off in AFK_TIMERS {
                        ((director + off) as *mut u32).write_volatile(0);
                    }
                    for off in AFK_FLAGS {
                        ((director + off) as *mut u8).write_volatile(0);
                    }
                }
            }
        }
        // Lifted while something the main tick does is still to come: a pause stops that tick.
        self.pause = self.up
            && self.freeze
            && self.going.is_none()
            && self.on_load.is_none()
            && self.bring.is_none()
            && self.hide_pending.is_none()
            && self.time_ticks == 0
            && !self.wp_once
            && Instant::now() >= self.freeze_from;
        if !PAUSE_FAILED.load(Ordering::Acquire) {
            if self.pause {
                PAUSE_OURS.store(true, Ordering::Release);
                // SAFETY: the caller's promise; every frame while the pause is ours.
                unsafe { write_pause(base, true) };
                self.frozen = true;
            } else if PAUSE_OURS.swap(false, Ordering::AcqRel) {
                // SAFETY: the caller's promise; once as it ends.
                unsafe { write_pause(base, false) };
                self.frozen = false;
            }
        }
        if self.pause && self.frozen && let Some(name) = self.ready_waits.take() {
            self.say(&format!("ready {name} (world stopped)"));
        }
    }

    /// The title's main tick, which a pause stops: what changes the world.
    ///
    /// # Safety
    /// As [`State::save`].
    unsafe fn tick(&mut self, base: usize) {
        if let Some(t) = self.hold_time {
            // SAFETY: the caller's promise.
            unsafe { write_clock(base, t) };
        }
        self.time_ticks = self.time_ticks.saturating_sub(1);
        if PAUSE_FAILED.load(Ordering::Acquire) && (self.pause || self.frozen) {
            // SAFETY: the title's time scale call and its mode dword, on the main thread: asked
            // every tick while the world is stopped (scripts ask too), put back once after.
            unsafe {
                ((base + TIME_SCALE_MAX_MODE) as *mut u32).write_volatile(0);
                let set: extern "system" fn(f32) = std::mem::transmute(base + SET_TIME_SCALE);
                set(if self.pause { FROZEN_SCALE } else { 1.0 });
                let min_step = (base + MIN_STEP) as *mut f32;
                if self.pause {
                    let now = min_step.read_volatile();
                    if now != FROZEN_STEP && now.is_finite() && now > 0.0 && now < 0.01 {
                        self.min_step_was = Some(now);
                    }
                    if self.min_step_was.is_some() {
                        min_step.write_volatile(FROZEN_STEP);
                    }
                } else if let Some(was) = self.min_step_was.take() {
                    min_step.write_volatile(was);
                }
            }
            self.frozen = self.pause;
        }
        if (self.wp || self.wp_once) && self.going.is_none() {
            // SAFETY: the caller's promise.
            let marker = unsafe { Self::waypoint(base) };
            if self.wp_arm {
                // Switched on with a marker already there: that one is left alone.
                self.wp_arm = false;
                self.wp_done = marker;
            }
            let once = std::mem::take(&mut self.wp_once);
            match marker {
                Some(m) if once || self.wp_done.is_none_or(|d| (d[0] - m[0]).abs() > 1.0 || (d[1] - m[1]).abs() > 1.0) => {
                    // SAFETY: the caller's promise.
                    unsafe { self.go_waypoint(base, m) };
                }
                Some(_) => {}
                None => {
                    self.wp_done = None;
                    if once {
                        self.say("error no marker on the map");
                    }
                }
            }
        }
        if let Some((pos, heading)) = self.bring.take() {
            // SAFETY: the caller's promise; a live entity on the main thread.
            unsafe {
                if let Some(ent) = active_entity(base) {
                    place(base, ent, pos, heading);
                }
            }
        }
        if let Some(hide) = self.hide_pending.take() {
            // SAFETY: the player's ped slot, and the title's alpha calls on a live ped.
            unsafe {
                let ped = ((base + LOCAL_PLAYER) as *const usize).read_unaligned();
                if ped > 0x10000 {
                    if hide {
                        let f: extern "system" fn(usize, u32, u8) = std::mem::transmute(base + SET_ENTITY_ALPHA);
                        f(ped, 0, 0);
                    } else {
                        let f: extern "system" fn(usize) = std::mem::transmute(base + RESET_ENTITY_ALPHA);
                        f(ped);
                    }
                }
            }
        }
        // SAFETY: the caller's promise.
        unsafe { self.step_going(base) };
    }
}

/// Before the call the main tick's call is in, every frame: see [`State::frame`].
unsafe extern "C" fn frame_entered(_: *mut Regs) {
    if !crate::modules::gameinput::world_started() {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        let base = BASE.load(Ordering::Acquire);
        if let Ok(mut state) = STATE.try_lock()
            && let Some(state) = state.as_mut()
        {
            // SAFETY: the title's main thread, the world running.
            unsafe { state.frame(base) };
        }
    });
}

/// Before the title's main-thread update call: the toolkit's work for this tick.
unsafe extern "C" fn tick_entered(_: *mut Regs) {
    if !crate::modules::gameinput::world_started() {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        let base = BASE.load(Ordering::Acquire);
        if let Ok(mut state) = STATE.try_lock()
            && let Some(state) = state.as_mut()
        {
            // SAFETY: the title's main thread, the world running.
            unsafe { state.tick(base) };
        }
    });
}

/// Before the camera update: when the camera is held, its return is taken.
unsafe extern "C" fn cam_entered(regs: *mut Regs) {
    if !PIN_ON.load(Ordering::Acquire) {
        return;
    }
    // SAFETY: `callhook`'s saved registers and return slot.
    let regs = unsafe { &mut *regs };
    CAM_CALLS.with(|c| c.borrow_mut().push(regs.ret));
    regs.ret = CAM_AFTER.load(Ordering::Relaxed) as u64;
}

/// After the camera update, before the projection is made: the held camera written over it.
unsafe extern "C" fn cam_returned(_rax: u64, slot: *mut u64) {
    let Some(ret) = CAM_CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    // SAFETY: the after stub's return-address slot.
    unsafe { *slot = ret };
    if !PIN_ON.load(Ordering::Acquire) {
        return;
    }
    let v: [f32; 13] = std::array::from_fn(|i| f32::from_bits(PIN[i].load(Ordering::Relaxed)));
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: the camera matrix and field of view in the image's data, on the thread that
    // just updated them.
    unsafe {
        let m = (base + CAM_MAT) as *mut [f32; 4];
        m.write_unaligned([v[0], v[1], v[2], 0.0]);
        m.add(1).write_unaligned([v[3], v[4], v[5], 0.0]);
        m.add(2).write_unaligned([v[6], v[7], v[8], 0.0]);
        ((base + CAM_MAT + 0x30) as *mut [u32; 4]).write_unaligned(pack_pos([v[9], v[10], v[11]]));
        if v[12].is_finite() && (5.0..=150.0).contains(&v[12]) {
            ((base + CAM_FOV) as *mut f32).write_unaligned(v[12]);
        }
        if VIEW_COPY.load(Ordering::Relaxed) {
            std::ptr::copy_nonoverlapping((base + RENDER_VIEW) as *const u8, (base + GAME_VIEW) as *mut u8, VIEW_SIZE);
        }
    }
}

fn wanted() -> (bool, Option<String>) {
    let on_load = std::env::var("LARP_DBG_TELE_ON_LOAD").ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let on = std::env::var("LARP_DBG_TELE").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    (on || on_load.is_some(), on_load)
}

/// Places the hooks when the environment asks for the toolkit and the image is build 1.0.2.1.
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    let (on, on_load) = wanted();
    if !on {
        return;
    }
    if !blake3_hex.to_ascii_lowercase().starts_with(BUILD_1_0_2_1) {
        tracing::warn!("dbg tele: not for this build, off");
        return;
    }
    let root = std::env::current_exe().ok().and_then(|e| e.parent().and_then(|b| b.parent()).map(PathBuf::from)).unwrap_or_default();
    let file = std::env::var_os("LARP_DBG_TELE_FILE").filter(|p| !p.is_empty()).map_or_else(|| root.join("dbg-tele.txt"), PathBuf::from);
    let number = |name: &str| {
        let raw = std::env::var(name).ok()?;
        let raw = raw.trim().to_ascii_lowercase();
        match raw.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).ok(),
            None => raw.parse().ok(),
        }
    };
    let key = number("LARP_DBG_TELE_KEY").filter(|k| (1..256).contains(k)).unwrap_or(0x7a) as i32;
    let cam_key = number("LARP_DBG_TELE_CAM_KEY").filter(|k| (1..256).contains(k)).unwrap_or(0x72) as i32;
    let settle = Duration::from_millis(number("LARP_DBG_TELE_SETTLE_MS").unwrap_or(5000).min(120_000));
    let flag = |name: &str| std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let (freeze, hide) = (flag("LARP_DBG_TELE_FREEZE"), flag("LARP_DBG_TELE_HIDE"));
    BASE.store(base, Ordering::Release);
    let stub = match callhook::after_stub(cam_returned) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "dbg tele: off, no stub for the camera hook");
            return;
        }
    };
    CAM_AFTER.store(stub, Ordering::Release);
    if !PAUSE_FAILED.load(Ordering::Acquire) {
        let _ = std::thread::Builder::new().name("dbg-tele-pause-watchdog".to_owned()).spawn(pause_watchdog);
    }
    // SAFETY: the caller's promise; `redirect_call` checks each site is that call first.
    let hooked = unsafe {
        callhook::redirect_call(base + MAIN_TICK_CALL_SITE, base + MAIN_TICK, tick_entered)
            .and_then(|()| callhook::redirect_call(base + FRAME_CALL_SITE, base + FRAME, frame_entered))
            .and_then(|()| callhook::redirect_call(base + CAM_UPDATE_CALL_SITE, base + CAM_UPDATE, cam_entered))
    };
    if let Err(e) = hooked {
        tracing::warn!(error = %e, "dbg tele: off, a call was not hooked");
        return;
    }
    tracing::info!(
        spots = %file.display(),
        on_load = on_load.as_deref().unwrap_or("-"),
        key = format_args!("{key:#x}"),
        settle_ms = settle.as_millis() as u64,
        freeze,
        hide,
        "dbg tele: on (commands in dbg-tele.ctl beside the spots' default place, F11 saves a spot, F3 is the free camera, F6 stops the world, F5 hides the player, F4 is waypoint travel, [ and ] step the time, unless set otherwise)"
    );
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(State {
        file,
        ctl: root.join("dbg-tele.ctl"),
        status: root.join("dbg-tele.status"),
        on_load,
        on_load_plain: false,
        world_at: None,
        load_flags: [true; 8],
        calm_since: None,
        fade_ins: 0,
        up: false,
        settle,
        key,
        key_was: false,
        ticks: 0,
        hold_time: None,
        going: None,
        aim: None,
        freeze,
        freeze_from: Instant::now(),
        pause: false,
        frozen: false,
        min_step_was: None,
        free: None,
        cam_key,
        cam_key_was: false,
        spots_js: std::env::var_os("LARP_DBG_TELE_SPOTS_JS").filter(|p| !p.is_empty()).map(PathBuf::from),
        spots_seen: None,
        wp: false,
        wp_key: number("LARP_DBG_TELE_WP_KEY").filter(|k| (1..256).contains(k)).unwrap_or(0x73) as i32,
        wp_key_was: false,
        wp_once: false,
        wp_done: None,
        wp_arm: false,
        idle_allowed: false,
        more_keys: [
            number("LARP_DBG_TELE_FREEZE_KEY").filter(|k| (1..256).contains(k)).unwrap_or(0x75) as i32,
            number("LARP_DBG_TELE_HIDE_KEY").filter(|k| (1..256).contains(k)).unwrap_or(0x74) as i32,
        ],
        more_keys_were: [false; 2],
        time_keys_were: [false; 2],
        time_ticks: 0,
        bring: None,
        ready_waits: None,
        hide,
        hide_pending: hide.then_some(true),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_reads_back_as_it_was_written() {
        let spot = Spot {
            name: "road-night".to_owned(),
            player: Some(([-711.7, 1246.03, 2.7], 210.5)),
            cam: Some(Cam { pos: [-715.25, 1250.5, 4.125], right: [0.5, -0.8660254, 0.0], forward: [0.8660254, 0.5, 0.0], up: [0.0, 0.0, 1.0], fov: 50.0 }),
            time: Some([23, 0, 0]),
            weather: Some(3),
        };
        assert_eq!(parse_spot(&format_spot(&spot)), Some(spot));
        assert_eq!(parse_spot("# a comment"), None);
        assert_eq!(parse_spot("here | P 1 2 3"), None);
        assert_eq!(parse_spot("here | P 1 2 3 90").unwrap().player, Some(([1.0, 2.0, 3.0], 90.0)));
    }

    #[test]
    fn a_position_packs_into_sectors_and_back() {
        for p in [[-711.7f32, 1246.03, 2.7], [31.9, -0.5, 100.0], [0.0, 0.0, 0.0], [4000.25, -3999.75, -12.5]] {
            let back = unpack_pos(pack_pos(p));
            assert!(p.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-3), "{p:?} -> {back:?}");
        }
    }
}
