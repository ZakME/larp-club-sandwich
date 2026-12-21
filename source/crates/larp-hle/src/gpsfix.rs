//! (local, never commit) The minimap's route and zoom, build 1.0.2.1 only. Off unless
//! `LARP_GPS_FIX=1`.
//!
//! What the title does (read from its code and from the running game, 12-18): the route on
//! the minimap is one of four search slots of a route module (a static object, its settings
//! at fixed offsets). A tracker measures the car against the route every frame; outside the
//! lane's width and more than 4 m from the line for 800 ms, a new search is asked for. The
//! search takes about half a second and starts at the road link a query scores best:
//! `200 - metres away + 6 * (heading . link direction, if positive) + min(10, speed) * (how
//! far along the link the car is)`. A link with lanes both ways is turned to the car's
//! heading first; a one-way link is not. So against the traffic on a divided road the
//! oncoming carriageway, a metre or two away, beats the right one ten metres away (the
//! heading is worth 6 m at most): the new route points backwards, the car is off it at once,
//! and the same search runs again and again until the car is back on the right side.
//!
//! What this changes, all of it from `<larp root>\gps-fix.ini` (written with its defaults the
//! first time, read again whenever it changes, so values can be tried while playing):
//!
//! - `zoom`: the radar's range multiplier, applied after the title's own cap (`0`: the
//!   title's own range). Left alone while a script has set a zoom of its own.
//! - `offroute_ms`: how long off the route before a new search (title: 800).
//! - `lane_ms`: how long in another lane before the route moves to it (title: 1500).
//! - `fit_w`: what a link in the car's direction is worth in the start's score, in metres
//!   of distance, once the car moves at `FAST` or more (title: 6 at any speed; at `SLOW` or
//!   less it stays 6, a parked car's heading says little).
//! - `dist_w`, `head_max`: points lost per metre (title 1), the cap of the weight of how far
//!   along the link the car is (title 10).
//! - `near_m`: how far from the line still counts as on the route (title 4); the wider value
//!   only while the car heads along the route, the title's when it drives the other way.
//!
//! These four are constants in the title's code or shared read-only data, so the four
//! instructions that load them are pointed at a page of ours instead (before the title
//! runs; each is checked to be the instruction expected first).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use larp_loader::callhook;

const BUILD_1_0_2_1: &str = "b99f876b74d4a77f";

/// The route module and the vtable its constructor leaves in it.
const ROUTER: usize = 0x0745_7d40;
const ROUTER_VTABLE: usize = 0x0630_eb80;
/// Milliseconds, dwords: off the route (two, by the kind of route), in another lane.
const ROUTER_OFFROUTE_MS: [usize; 2] = [0x44, 0x4c];
const ROUTER_LANE_MS: usize = 0x48;
/// The radar's range multiplier (a float, -1: none) and the byte that says it goes in before
/// the title's cap of the range rather than after it.
const RADAR_ZOOM: usize = 0x06d3_1440;
const RADAR_ZOOM_BEFORE_CAP: usize = 0x06d3_1444;
/// The route module's four search slots (a pointer in the module, one after the other), and in
/// a slot: the kind of destination (a byte, 0: slot not in use) and the tracker's byte that
/// says the car is heading for the next point of the route.
const ROUTER_SLOTS: usize = 0x30;
const SLOT_SIZE: usize = 0x2_fb90;
const SLOT_COUNT: usize = 4;
const SLOT_KIND: usize = 0x2_f990;
const SLOT_HEADING_ALONG: usize = 0x2_fa60;
/// The player and the vehicle driven (pointer slots); an entity's position, sector packed.
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const CURRENT_VEHICLE: usize = 0x0ab7_60c8;
const ENT_POS: usize = 0x70;

/// `vmovsd xmm0, [rip+..]`: bias and weight of the distance term of the start's score.
const DIST_SITE: usize = 0x0294_9463;
const DIST_CODE: [u8; 8] = [0xc5, 0xfb, 0x10, 0x05, 0x85, 0xb1, 0x81, 0x03];
/// `vmovss xmm1, [rip+..]`: the cap of the along-the-link term's weight.
const HEAD_SITE: usize = 0x0294_94c1;
const HEAD_CODE: [u8; 8] = [0xc5, 0xfa, 0x10, 0x0d, 0x07, 0x07, 0x81, 0x03];
/// `vmovss xmm0, [rip+..]`: the distance from the line that still counts as on the route.
const NEAR_SITE: usize = 0x02a7_a83d;
const NEAR_CODE: [u8; 8] = [0xc5, 0xfa, 0x10, 0x05, 0x43, 0xc7, 0x54, 0x03];
/// `movabs rcx, 0x70_40c00000`: the heading term's weight (6.0) and the field it reads, stored
/// as one qword by the next instruction. Becomes `mov rcx, [rip+..]` and three `nop`.
const FIT_SITE: usize = 0x0294_949e;
const FIT_CODE: [u8; 10] = [0x48, 0xb9, 0x00, 0x00, 0xc0, 0x40, 0x70, 0x00, 0x00, 0x00];
const FIT_FIELD: u32 = 0x70;

/// Where in our page each value sits.
const PAGE_DIST: usize = 0x00;
const PAGE_HEAD: usize = 0x10;
const PAGE_NEAR: usize = 0x20;
const PAGE_FIT: usize = 0x30;

/// Metres a second: the heading counts as the title has it up to `SLOW`, in full from `FAST`.
const SLOW: f32 = 2.0;
const FAST: f32 = 8.0;

static PAGE: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Values {
    zoom: f32,
    offroute_ms: u32,
    lane_ms: u32,
    fit_w: f32,
    dist_w: f32,
    head_max: f32,
    near_m: f32,
}

impl Values {
    /// The title's own behaviour.
    const TITLE: Self = Self { zoom: 0.0, offroute_ms: 800, lane_ms: 1500, fit_w: 6.0, dist_w: 1.0, head_max: 10.0, near_m: 4.0 };
    /// What the file is first written with.
    const DEFAULT: Self = Self { zoom: 1.6, offroute_ms: 300, fit_w: 40.0, near_m: 8.0, ..Self::TITLE };

    fn parse(text: &str) -> Self {
        let mut v = Self::DEFAULT;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else { continue };
            let Ok(x) = value.trim().parse::<f32>() else { continue };
            if !x.is_finite() {
                continue;
            }
            match key.trim().to_ascii_lowercase().as_str() {
                "zoom" => v.zoom = if x <= 0.0 { 0.0 } else { x.clamp(0.25, 8.0) },
                "offroute_ms" => v.offroute_ms = x.clamp(0.0, 10_000.0) as u32,
                "lane_ms" => v.lane_ms = x.clamp(0.0, 3_600_000.0) as u32,
                "fit_w" => v.fit_w = x.clamp(0.0, 1000.0),
                "dist_w" => v.dist_w = x.clamp(0.0, 10.0),
                "head_max" => v.head_max = x.clamp(0.0, 1000.0),
                "near_m" => v.near_m = x.clamp(0.0, 100.0),
                _ => {}
            }
        }
        v
    }

    fn file_text(&self) -> String {
        format!(
            "# Minimap route and zoom (LARP_GPS_FIX = 1 in env.ini). Read again whenever it is saved, also while playing.\n\
             # The game's own values are in brackets; put those back to get the game's behaviour.\n\
             \n\
             # zoom: how much more of the map the minimap shows (1 = the game's, 0 = leave it to the game)\n\
             zoom = {}\n\
             # offroute_ms: how long off the route before a new one is worked out [800]\n\
             offroute_ms = {}\n\
             # near_m: this close to the line counts as on the route while driving along it, in metres [4]\n\
             near_m = {}\n\
             # fit_w: a new route starts on the road that is nearest, and a road going the car's way counts as this many\n\
             # metres nearer once the car is moving [6]. Low: on the wrong side of a divided road the route flips to the\n\
             # oncoming side. High: the route sticks to the car's direction.\n\
             fit_w = {}\n\
             # lane_ms: how long in another lane before the line moves to it [1500]\n\
             lane_ms = {}\n\
             # dist_w, head_max: the rest of the start's score, points lost per metre away [1] and the cap on how much\n\
             # being further along a road counts [10]\n\
             dist_w = {}\n\
             head_max = {}\n",
            self.zoom, self.offroute_ms, self.near_m, self.fit_w, self.lane_ms, self.dist_w, self.head_max
        )
    }

    /// The heading's weight at `speed` m/s: the title's up to `SLOW`, `fit_w` from `FAST`.
    fn fit_at(&self, speed: f32) -> f32 {
        let t = ((speed - SLOW) / (FAST - SLOW)).clamp(0.0, 1.0);
        Self::TITLE.fit_w + (self.fit_w - Self::TITLE.fit_w) * t
    }
}

/// Where the player (or the vehicle driven) is, in metres.
///
/// # Safety
/// `base` is the mapped title image.
unsafe fn player_position(base: usize) -> Option<[f32; 3]> {
    // SAFETY: pointer slots of the title's image; an entity they name stays mapped (pooled).
    unsafe {
        let vehicle = ((base + CURRENT_VEHICLE) as *const usize).read_volatile();
        let entity = if vehicle > 0x1_0000 { vehicle } else { ((base + LOCAL_PLAYER) as *const usize).read_volatile() };
        if entity <= 0x1_0000 || entity % 8 != 0 {
            return None;
        }
        let local = ((entity + ENT_POS) as *const [f32; 3]).read_volatile();
        let sector = ((entity + ENT_POS + 12) as *const [i16; 2]).read_volatile();
        Some([local[0] + f32::from(sector[0]) * 32.0, local[1] + f32::from(sector[1]) * 32.0, local[2]])
    }
}

/// Writes the values where the title reads them.
///
/// # Safety
/// `base` is the mapped title image; `page` our page, or 0 when the code was not repointed.
unsafe fn apply(base: usize, page: usize, v: &Values, speed: f32, last_zoom: &mut f32) {
    // SAFETY: plain data of the title's image and of our page; a torn read of one of these
    // by the title is a wrong number for a frame at worst.
    unsafe {
        let router_up = ((base + ROUTER) as *const usize).read_volatile() == base + ROUTER_VTABLE;
        if page != 0 {
            // The wider "near the line" only while the car heads along every route there is:
            // driving back down the road the route came up must still count as off it.
            let mut along = true;
            let slots = if router_up { ((base + ROUTER + ROUTER_SLOTS) as *const usize).read_volatile() } else { 0 };
            if slots > 0x1_0000 {
                for i in 0..SLOT_COUNT {
                    let slot = slots + i * SLOT_SIZE;
                    along &= ((slot + SLOT_KIND) as *const u8).read_volatile() == 0 || ((slot + SLOT_HEADING_ALONG) as *const u8).read_volatile() != 0;
                }
            }
            ((page + PAGE_DIST) as *mut [f32; 2]).write_volatile([200.0, -v.dist_w]);
            ((page + PAGE_HEAD) as *mut f32).write_volatile(v.head_max);
            ((page + PAGE_NEAR) as *mut f32).write_volatile(if along { v.near_m } else { v.near_m.min(Values::TITLE.near_m) });
            ((page + PAGE_FIT) as *mut f32).write_volatile(v.fit_at(speed));
            ((page + PAGE_FIT + 4) as *mut u32).write_volatile(FIT_FIELD);
        }
        // The route module's settings exist once its constructor has run.
        if router_up {
            for off in ROUTER_OFFROUTE_MS {
                ((base + ROUTER + off) as *mut u32).write_volatile(v.offroute_ms);
            }
            ((base + ROUTER + ROUTER_LANE_MS) as *mut u32).write_volatile(v.lane_ms);
        }
        // The zoom: ours unless a script has put one of its own there.
        let zoom = (base + RADAR_ZOOM) as *mut f32;
        let now = zoom.read_volatile();
        let ours = *last_zoom > 0.0 && now == *last_zoom;
        if v.zoom > 0.0 {
            if now <= 0.0 || ours {
                zoom.write_volatile(v.zoom);
                ((base + RADAR_ZOOM_BEFORE_CAP) as *mut u8).write_volatile(0);
                *last_zoom = v.zoom;
            }
        } else if ours {
            zoom.write_volatile(-1.0);
            ((base + RADAR_ZOOM_BEFORE_CAP) as *mut u8).write_volatile(1);
            *last_zoom = 0.0;
        }
    }
}

fn worker(base: usize, file: PathBuf) {
    let mut seen: Option<SystemTime> = None;
    let mut values = Values::DEFAULT;
    let mut last_zoom = 0.0f32;
    let mut first = true;
    let mut was: Option<([f32; 3], Instant)> = None;
    let mut speed = 0.0f32;
    let mut ticks = 0u32;
    loop {
        if ticks % 5 == 0 {
            let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            if first && stamp.is_none() {
                let _ = std::fs::write(&file, Values::DEFAULT.file_text());
            }
            if first || stamp != seen {
                if let Ok(text) = std::fs::read_to_string(&file) {
                    let new = Values::parse(&text);
                    if first || new != values {
                        tracing::info!(?new, "gps fix: values");
                    }
                    values = new;
                }
                seen = stamp;
                first = false;
            }
        }
        ticks = ticks.wrapping_add(1);
        // The car's speed, from where it was a moment ago (a jump is a teleport, not speed).
        // SAFETY: the mapped title image.
        let here = unsafe { player_position(base) };
        let now = Instant::now();
        if let (Some(p), Some((q, then))) = (here, was) {
            let dt = now.duration_since(then).as_secs_f32();
            let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            if dt > 0.02 && d / dt < 150.0 {
                speed += (d / dt - speed) * 0.5;
            }
        } else {
            speed = 0.0;
        }
        was = here.map(|p| (p, now));
        // SAFETY: the mapped title image and our page.
        unsafe { apply(base, PAGE.load(Ordering::Acquire), &values, speed, &mut last_zoom) };
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Points one `[rip + disp32]` load (8 bytes, the displacement last) at `target`.
///
/// # Safety
/// `site` is mapped title code that no thread runs yet.
unsafe fn repoint(site: usize, expected: &[u8; 8], target: usize) -> Result<(), String> {
    let disp = i32::try_from(target as i64 - (site as i64 + 8)).map_err(|_| "our page is out of reach".to_owned())?;
    let mut new = *expected;
    new[4..].copy_from_slice(&disp.to_le_bytes());
    // SAFETY: the caller's promise; refuses unless the bytes are the expected instruction.
    unsafe { callhook::patch_bytes(site, expected, &new) }.map_err(|e| e.to_string())
}

/// The heading term's `movabs rcx, imm64` as `mov rcx, [rip + disp32]` and three `nop`.
fn fit_load(site: usize, target: usize) -> Result<[u8; 10], String> {
    let disp = i32::try_from(target as i64 - (site as i64 + 7)).map_err(|_| "our page is out of reach".to_owned())?;
    let mut new = [0x48, 0x8b, 0x0d, 0, 0, 0, 0, 0x90, 0x90, 0x90];
    new[3..7].copy_from_slice(&disp.to_le_bytes());
    Ok(new)
}

/// Starts the fix when the environment asks for it and the image is build 1.0.2.1.
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    if !std::env::var("LARP_GPS_FIX").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes")) {
        return;
    }
    if !blake3_hex.to_ascii_lowercase().starts_with(BUILD_1_0_2_1) {
        tracing::warn!("gps fix: not for this build, off");
        return;
    }
    let root = std::env::current_exe().ok().and_then(|e| e.parent().and_then(|b| b.parent()).map(PathBuf::from)).unwrap_or_default();
    let file = root.join("gps-fix.ini");
    // The score's constants: a page of ours holding the title's values, then the code pointed at it.
    let repointed = callhook::near_data(base).map_err(|e| e.to_string()).and_then(|page| {
        let page = page as usize;
        // SAFETY: our fresh page; the title's code, checked by `patch_bytes`.
        unsafe {
            apply(base, page, &Values::TITLE, 0.0, &mut 0.0);
            repoint(base + DIST_SITE, &DIST_CODE, page + PAGE_DIST)?;
            repoint(base + HEAD_SITE, &HEAD_CODE, page + PAGE_HEAD)?;
            repoint(base + NEAR_SITE, &NEAR_CODE, page + PAGE_NEAR)?;
            callhook::patch_bytes(base + FIT_SITE, &FIT_CODE, &fit_load(base + FIT_SITE, page + PAGE_FIT)?).map_err(|e| e.to_string())?;
        }
        Ok::<usize, String>(page)
    });
    match repointed {
        Ok(page) => PAGE.store(page, Ordering::Release),
        Err(e) => tracing::warn!(error = %e, "gps fix: some of the start's score and near_m stay the title's (code not as expected)"),
    }
    tracing::info!(file = %file.display(), "gps fix: on");
    let _ = std::thread::Builder::new().name("gps-fix".to_owned()).spawn(move || worker(base, file));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_it_writes_reads_back_the_same() {
        let v = Values { zoom: 2.5, offroute_ms: 150, lane_ms: 900, fit_w: 35.0, dist_w: 0.5, head_max: 40.0, near_m: 9.0 };
        assert_eq!(Values::parse(&v.file_text()), v);
        assert_eq!(Values::parse(&Values::DEFAULT.file_text()), Values::DEFAULT);
        assert_eq!(Values::parse(&Values::TITLE.file_text()), Values::TITLE);
    }

    #[test]
    fn bad_lines_keep_the_defaults_and_values_are_clamped() {
        let v = Values::parse("zoom = banana\noffroute_ms = -5\nnear_m = NaN\nhead_max = 1e9\nzoom=-3 # off\n");
        assert_eq!(v.zoom, 0.0);
        assert_eq!(v.offroute_ms, 0);
        assert_eq!(v.near_m, Values::DEFAULT.near_m);
        assert_eq!(v.head_max, 1000.0);
    }

    #[test]
    fn the_heading_counts_as_the_title_has_it_when_slow_and_in_full_when_fast() {
        let v = Values { fit_w: 60.0, ..Values::TITLE };
        assert_eq!(v.fit_at(0.0), 6.0);
        assert_eq!(v.fit_at(SLOW), 6.0);
        assert_eq!(v.fit_at(FAST), 60.0);
        assert_eq!(v.fit_at(40.0), 60.0);
        assert_eq!(v.fit_at((SLOW + FAST) / 2.0), 33.0);
        assert_eq!(Values::TITLE.fit_at(30.0), 6.0);
    }

    #[test]
    fn the_heading_load_reaches_its_value_and_keeps_the_length() {
        let new = fit_load(0x1000, 0x1000 + 7 + 0x1234).unwrap();
        assert_eq!(new, [0x48, 0x8b, 0x0d, 0x34, 0x12, 0, 0, 0x90, 0x90, 0x90]);
        assert_eq!(new.len(), FIT_CODE.len());
        assert!(fit_load(0, 1 << 40).is_err());
    }
}
