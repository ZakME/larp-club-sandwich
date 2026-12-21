//! RT Ultra: native tuning and correctness guards for the title's ray-traced reflections,
//! global illumination, and local shadows (RT Ultra quality preset overrides, GPL-3.0-or-later,
//! verified against retail build b99f876b).
//!
//! Three independent layers:
//! - **Always-on Q3 guards (bug fixes, never disabled):** patches the 5 degenerate `[1, 1, 1, 1]`
//!   roughness/remap vectors (`1 / (e1 - e0) = NaN`), keeps `+0x6B4DF58` (`SR_UPSCALE`) synchronized
//!   with active GI tier (eliminates the 8x8 blue/purple dot grid on cars/metal), and clears
//!   aliased tile-list pointers before `SR_DESTROY` (`+0x358D170`) to prevent double-free crashes.
//! - **Experimental RT (`LARP_RT_EXPERIMENTAL=default|on|off`):** strictly opt-in; off when unset
//!   or `default`/`auto` (always-on Q3/NaN/SR_DESTROY guards remain active); only `on`/`1`/`true`
//!   enables Q2+/Q3 experimental RT.
//! - **Live denoiser preset (`LARP_RT_ULTRA=auto|crisp|max|raw|rr|off`):** off when unset (always-on
//!   Q3/SR_DESTROY crash guards remain active); `auto`/`crisp`/`max`/`raw`/`rr` opt into tuning.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

mod ultra_plus;

// Retail build ray-tracing quality table (stride 0x100): High (Q2) and Ultra (Q3) rows.
const Q2: usize = 0x06B4_D960;
const Q3: usize = 0x06B4_DA60;
const Q3_PROBE_SPACING: usize = Q3;
const Q3_PROBE_MULT: usize = Q3 + 0x04;
const Q3_PROBE_SCALE: usize = Q3 + 0x0C;
const Q3_CAPS: [usize; 3] = [Q3 + 0x2C, Q3 + 0x30, Q3 + 0x38];
const Q3_ROUGH: [usize; 2] = [Q3 + 0x60, Q3 + 0x70];
const Q3_REMAP: [usize; 3] = [Q3 + 0x80, Q3 + 0x90, Q3 + 0xA0];
const LIVE_ROUGH: [usize; 3] = [0x06B4_DF70, 0x06B4_DF80, 0x06B4_DF90];
const LIVE_REMAP: [usize; 3] = [0x0876_E160, 0x0876_E170, 0x0876_E180];
const GI_TIER: usize = 0x06B4_DEF4;
const SR_UPSCALE: usize = 0x06B4_DF58;
// The ray-tracing quality table, low to ultra (stride 0x100), with the reflections' three
// resolution shifts (i32: 1 half the screen's resolution, 0 the screen's) at +0x20. With Ray
// Reconstruction asked for, the low, medium and high rows' shifts are made 0, as Ultra ships
// them, so every tier traces its reflections per pixel and Ray Reconstruction's raw reflections
// (`larp_gpu::rr_raw`) run at every tier (Fidelity/Foxhound's beer 0.13.0 "full grid").
const ROWS: usize = 0x06B4_D760;
const ROW: usize = 0x100;
const SHIFTS: usize = 0x20;
const HALF_GRID: [i32; 3] = [1, 1, 1];
const FULL_GRID: [i32; 3] = [0, 0, 0];
// The opaque reflections' pick of their ray pre-pass with screen-space steps (`setae al`), made
// `mov al, 0; nop` with Ray Reconstruction asked for: every opaque reflection ray is traced in the
// structure, whose hit words the guides read.
const SCREEN_SPACE: usize = 0x0359_2879;
const SCREEN_SPACE_BYTES: [u8; 3] = [0x0f, 0x93, 0xc0];
const NO_SCREEN_SPACE: [u8; 3] = [0xb0, 0x00, 0x90];
const PROBE_CLAMP: usize = 0x06B4_DC88;
const TILE_BUF_A: usize = 0x0876_E640;
const TILE_VIEW_A: usize = 0x0876_E660;
const TILE_BUF_B: usize = 0x0876_E680;
const TILE_VIEW_B: usize = 0x0876_E6A0;
const SR_RESET: usize = 0x01EE_A9E0;
const SR_RESET_ENTRY: [u8; 7] = [0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
const SR_DESTROY: usize = 0x0358_D170;
const SR_DESTROY_ENTRY: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
];
// Stochastic reflections.
const SR_MIN_ALPHA2: usize = 0x06B4_DF00;
const SR_CAP1: usize = 0x06B4_DF18;
const SR_CAP2: usize = 0x06B4_DF1C;
const SR_DENOISE: usize = 0x06B4_DF28;
const SR_MIN_BLEND: usize = 0x06B4_DF40;
const SR_RAMP: usize = 0x06B4_DF48;
const SR_TRACE4: usize = 0x06B4_E010;
const SR_SPATIAL: usize = 0x06B4_E030;
// RT global illumination.
const GI_SCREEN_WEIGHT: usize = 0x06B4_DC94;
const GI_SCREEN_HYST: usize = 0x06B4_DC98;
const GI_HYST1: usize = 0x06B4_DD94;
const GI_HYST2: usize = 0x06B4_DD9C;
const GI_ITERS: usize = 0x06B4_DE20;
const GI_BATCH: usize = 0x06B4_DE24;
const GI_HYST3: usize = 0x06B4_DE28;
// RT local shadows.
const LS_BLEND: usize = 0x06B5_31DC;
const LS_BASE1: usize = 0x06B5_321C;
const LS_BASE2: usize = 0x06B5_3224;

const STOCK_MIN_ALPHA2: [f32; 2] = [0.025, 0.05];
const STOCK_TRACE4: [f32; 4] = [75.0, 150.0, 75.0, 75.0];
const STOCK_LS: [f32; 3] = [1.0, 0.25, 0.75];
const SAFE_ROUGH: [f32; 4] = [1.0, 2.0, 1.0, 1.0];
const SAFE_REMAP: [f32; 4] = [0.0, 0.25, 0.0, 0.0];

#[cfg(test)]
const NVIDIA_VENDOR_ID: u32 = 0x10DE;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tune {
    denoise: bool,
    spatial: i32,
    cap: i32,
    ramp: f32,
    min_blend: f32,
    min_alpha_scale: f32,
    trace_scale: f32,
    screen_hyst: f32,
    screen_weight: f32,
    hyst: [f32; 3],
    iters: i32,
    batch: u32,
    ls: [f32; 3],
}

/// 2.0 default: 2-pass reflection denoiser, 1.5x trace distance, faster GI response.
const CRISP: Tune = Tune {
    denoise: true,
    spatial: 2,
    cap: 2,
    ramp: 3.0,
    min_blend: 0.15,
    min_alpha_scale: 2.0,
    trace_scale: 1.5,
    screen_hyst: 0.94,
    screen_weight: 5.0,
    hyst: [0.94, 0.90, 0.90],
    iters: 1,
    batch: 12,
    ls: STOCK_LS,
};

/// 1.x aggressive tuning preset.
const MAX: Tune = Tune {
    denoise: true,
    spatial: 1,
    cap: 1,
    ramp: 2.0,
    min_blend: 0.25,
    min_alpha_scale: 3.0,
    trace_scale: 3.0,
    screen_hyst: 0.86,
    screen_weight: 3.5,
    hyst: [0.90, 0.82, 0.85],
    iters: 3,
    batch: 24,
    ls: [0.88, 0.35, 0.82],
};

/// 2.0 raw bypass: reflection denoisers disabled, 1 sample straight to upscaler/RR.
const RAW: Tune = Tune {
    denoise: false,
    spatial: 0,
    cap: 1,
    ramp: 1.5,
    min_blend: 0.30,
    min_alpha_scale: 4.0,
    trace_scale: 1.5,
    screen_hyst: 0.94,
    screen_weight: 5.0,
    hyst: [0.94, 0.90, 0.90],
    iters: 1,
    batch: 12,
    ls: STOCK_LS,
};

const RR_LIGHT: Tune = Tune {
    denoise: true,
    spatial: 1,
    cap: 1,
    ramp: 2.0,
    min_blend: 0.25,
    min_alpha_scale: 3.0,
    trace_scale: 1.0,
    screen_hyst: 0.995,
    screen_weight: 8.0,
    hyst: [0.995, 0.95, 0.95],
    iters: 1,
    batch: 8,
    ls: STOCK_LS,
};

const NAMES: [&str; 5] = ["off", "crisp", "max", "raw", "auto"];

/// Parses `LARP_RT_ULTRA`: 0 off/stock/keep (default when unset), 1 crisp, 2 max, 3 raw/rr, 4 auto (Crisp).
pub(crate) fn parse_mode(value: Option<&str>) -> u32 {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("off" | "0" | "false" | "stock" | "keep") => 0,
        Some("auto") => 4,
        Some("crisp") => 1,
        Some("max") => 2,
        Some("raw" | "rr") => 3,
        Some(other) => {
            tracing::warn!("LARP_RT_ULTRA={other}: expected auto, crisp, max, raw, rr, stock, keep, or off; leaving off");
            0
        }
    }
}

pub(crate) fn explicit_env_set(value: Option<&str>) -> bool {
    value
        .map(|v| v.trim().to_ascii_lowercase())
        .is_some_and(|v| !v.is_empty() && !matches!(v.as_str(), "off" | "0" | "false"))
}

fn explicit_mode_configured() -> bool {
    static EXPLICIT: OnceLock<bool> = OnceLock::new();
    *EXPLICIT.get_or_init(|| explicit_env_set(std::env::var("LARP_RT_ULTRA").ok().as_deref()))
}

fn mode() -> u32 {
    static MODE: OnceLock<u32> = OnceLock::new();
    *MODE.get_or_init(|| parse_mode(std::env::var("LARP_RT_ULTRA").ok().as_deref()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RrDenoiser {
    Stock,
    Light,
    Raw,
}

fn parse_rr_denoiser(value: Option<&str>) -> RrDenoiser {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("light") => RrDenoiser::Light,
        Some("raw") => RrDenoiser::Raw,
        _ => RrDenoiser::Stock,
    }
}

fn rr_denoiser() -> RrDenoiser {
    static ASKED: OnceLock<RrDenoiser> = OnceLock::new();
    *ASKED.get_or_init(|| parse_rr_denoiser(std::env::var("LARP_RR_DENOISER").ok().as_deref()))
}

fn q3_probes() -> (i32, i32, f32) {
    static P: OnceLock<(i32, i32, f32)> = OnceLock::new();
    *P.get_or_init(|| match std::env::var("LARP_RT_Q3_PROBES").as_deref().map(str::trim) {
        Ok("16") => (16, 2, 2.0),
        Ok("8") => (8, 1, 4.0),
        Ok("" | "32") | Err(_) => (32, 4, 2.0),
        Ok(other) => {
            tracing::warn!("LARP_RT_Q3_PROBES={other}: expected 32, 16, or 8; defaulting to 32");
            (32, 4, 2.0)
        }
    })
}

/// Resolves `LARP_RT_EXPERIMENTAL` (`off` | `default` | `on`; strictly opt-in).
/// Only explicit `1`/`on`/`true` enables Q2+/Q3 experimental RT; unset, `default`,
/// and `auto` all keep experimental RT off while Layer 1 Q3/NaN/SR_DESTROY guards stay active.
pub(crate) fn experimental_for(env: Option<&str>, _adapter: Option<(u32, u64)>) -> bool {
    match env.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("0" | "off" | "false" | "default" | "auto") => false,
        Some("1" | "on" | "true") => true,
        Some(other) => {
            tracing::warn!("LARP_RT_EXPERIMENTAL={other}: expected on, off, or default; leaving off");
            false
        }
    }
}

fn experimental_asked() -> bool {
    let env = std::env::var("LARP_RT_EXPERIMENTAL").ok();
    let adapter = larp_gpu::adapter_info();
    let on = experimental_for(env.as_deref(), adapter);
    if let Some((vendor, vram)) = adapter {
        tracing::info!(
            vendor_id = format_args!("{vendor:#06x}"),
            vram_mb = vram >> 20,
            experimental_rt = on,
            "RT Ultra: native GPU adapter detection for LARP_RT_EXPERIMENTAL"
        );
    }
    on
}

static EXPERIMENTAL: AtomicBool = AtomicBool::new(false);
static Q3_READY: AtomicBool = AtomicBool::new(false);
static UPSCALE_OK: AtomicBool = AtomicBool::new(false);

/// Whether experimental ray tracing (Q2+) is active.
pub fn experimental() -> bool {
    EXPERIMENTAL.load(Relaxed)
}

/// Whether global illumination Ultra runs as full-res Q3 (otherwise clamped to High).
pub fn q3_ready() -> bool {
    Q3_READY.load(Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct StockGlobals {
    denoise: u8,
    spatial: i32,
    cap1: i32,
    cap2: i32,
    ramp: f32,
    min_blend: f32,
    min_alpha2: [f32; 2],
    trace4: [f32; 4],
    screen_hyst: f32,
    screen_weight: f32,
    hyst: [f32; 3],
    iters: i32,
    batch: u32,
    ls: [f32; 3],
}

static STOCK_GLOBALS: OnceLock<StockGlobals> = OnceLock::new();
static STOCK_OK: AtomicBool = AtomicBool::new(false);
static BASE: AtomicUsize = AtomicUsize::new(0);
static TUNING: AtomicBool = AtomicBool::new(false);
static WROTE: AtomicU32 = AtomicU32::new(0);
static LIVE_FIXES: AtomicU32 = AtomicU32::new(0);
static DOUBLE_FREES: AtomicU32 = AtomicU32::new(0);

fn at<T: Copy>(base: usize, rva: usize) -> *mut T {
    (base + rva) as *mut T
}

/// # Safety
/// `base` is the mapped title image and `rva` points to writable data of type `T`.
unsafe fn read<T: Copy>(base: usize, rva: usize) -> T {
    unsafe { at::<T>(base, rva).read_volatile() }
}

/// # Safety
/// As [`read`].
unsafe fn write<T: Copy + PartialEq>(base: usize, rva: usize, v: T) {
    unsafe {
        if at::<T>(base, rva).read_volatile() != v {
            at::<T>(base, rva).write_volatile(v);
        }
    }
}

fn degenerate(v: [f32; 4]) -> bool {
    (v[1] - v[0]).abs() < 1e-4 && v[0] > 0.5
}

unsafe fn stock_mismatches(base: usize) -> Vec<&'static str> {
    let mut bad = Vec::new();
    let f = |rva| unsafe { read::<f32>(base, rva) };
    let i = |rva| unsafe { read::<i32>(base, rva) };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    if i(Q2 + 0x40) != 24 { bad.push("Q2 SSR steps") }
    if i(Q2 + 0xF0) != 16 { bad.push("Q2 probe atlas") }
    if !near(f(Q2 + 0x70), 0.5) || !near(f(Q2 + 0x74), 0.75) { bad.push("Q2 roughness") }
    if !near(f(SR_RAMP), 8.0) { bad.push("SR ramp") }
    if !near(f(SR_MIN_BLEND), 0.05) { bad.push("SR min blend") }
    if !near(f(SR_MIN_ALPHA2), 0.025) || !near(f(SR_MIN_ALPHA2 + 4), 0.05) { bad.push("SR min alpha") }
    if !near(f(SR_TRACE4), 75.0) || !near(f(SR_TRACE4 + 4), 150.0) { bad.push("SR trace distance") }
    if !near(f(GI_SCREEN_HYST), 0.995) || !near(f(GI_SCREEN_WEIGHT), 8.0) { bad.push("screen probes") }
    if !near(f(GI_HYST1), 0.995) || !near(f(GI_HYST2), 0.95) || !near(f(GI_HYST3), 0.95) { bad.push("radiance cache") }
    if i(GI_ITERS) != 1 || i(GI_BATCH) != 8 { bad.push("radiance cache rate") }
    if !near(f(LS_BLEND), 1.0) || !near(f(LS_BASE1), 0.25) || !near(f(LS_BASE2), 0.75) { bad.push("local shadows") }
    bad
}

unsafe fn q3_mismatches(base: usize) -> Vec<&'static str> {
    let mut bad = Vec::new();
    let i = |rva| unsafe { read::<i32>(base, rva) };
    if i(Q3_PROBE_SPACING) != 8
        || i(Q3_PROBE_MULT) != 1
        || (unsafe { read::<f32>(base, Q3_PROBE_SCALE) } - 4.0).abs() > 1e-4
    {
        bad.push("Q3 screen probes");
    }
    if Q3_CAPS.iter().any(|&c| i(c) != 16) {
        bad.push("Q3 reflection passes");
    }
    if i(PROBE_CLAMP) != 32 {
        bad.push("probe spacing clamp");
    }
    bad
}

unsafe fn guard_q3(base: usize) -> u32 {
    let mut n = 0;
    unsafe {
        for (rvas, safe) in [
            (&Q3_ROUGH[..], SAFE_ROUGH),
            (&Q3_REMAP[..], SAFE_REMAP),
            (&LIVE_ROUGH[..], SAFE_ROUGH),
            (&LIVE_REMAP[..], SAFE_REMAP),
        ] {
            for &rva in rvas {
                if degenerate(read(base, rva)) {
                    write(base, rva, safe);
                    n += 1;
                }
            }
        }
    }
    n
}

unsafe fn sync_upscale(base: usize) {
    if UPSCALE_OK.load(Relaxed) {
        unsafe {
            let tier: i32 = read(base, GI_TIER);
            // Direct where the active tier traces on the full grid (Ultra as shipped, every tier
            // after `full_grid`), through the title's 2x upscaler elsewhere.
            let full = tier == 3
                || ((0..3).contains(&tier) && read::<[i32; 3]>(base, ROWS + tier as usize * ROW + SHIFTS) == FULL_GRID);
            write(base, SR_UPSCALE, u8::from(!full));
            larp_gpu::rrhit::set_full_res_reflections(full);
        }
    }
}

/// Opt-in override (`LARP_RT_PROBE_ATLAS_32=1`) for raising the radiance cache
/// probe atlas from stock 16 to 32. Off by default because 32 breaks interior
/// mirror reflections (render phase 43 neon pink/blue blowout).
fn parse_probe_atlas_32(raw: Option<&str>) -> bool {
    raw.map(str::trim)
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true"))
}

fn probe_atlas_32_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| parse_probe_atlas_32(std::env::var("LARP_RT_PROBE_ATLAS_32").ok().as_deref()))
}

unsafe fn write_q3_row(base: usize, reset_clamp: bool) {
    let (spacing, mult, scale) = q3_probes();
    let (cap, passes) = if denoise_active_now() { (2, 2) } else { (1, 0) };
    unsafe {
        write(base, Q3_PROBE_SPACING, spacing);
        write(base, Q3_PROBE_MULT, mult);
        write(base, Q3_PROBE_SCALE, scale);
        write(base, Q3_CAPS[0], cap);
        write(base, Q3_CAPS[1], cap);
        write(base, Q3_CAPS[2], passes);
        // Clamp Q3 probe atlas (Q3 + 0xF0, natively 32) to stock 16 unless
        // explicitly opted in so LARP_RT_GI_ULTRA=1 does not break mirrors.
        if !probe_atlas_32_enabled() {
            write(base, Q3 + 0xF0, 16i32);
        }
        if reset_clamp {
            write(base, PROBE_CLAMP, spacing.max(8));
        }
    }
}

unsafe extern "C" fn on_sr_reset(_regs: *mut larp_loader::callhook::Regs) {
    let base = BASE.load(Relaxed);
    unsafe {
        guard_q3(base);
        if Q3_READY.load(Relaxed) {
            write_q3_row(base, true);
        }
        sync_upscale(base);
    }
}

unsafe extern "C" fn on_sr_destroy(_regs: *mut larp_loader::callhook::Regs) {
    let base = BASE.load(Relaxed);
    let mut cleared = 0;
    unsafe {
        for (a, b) in [(TILE_BUF_A, TILE_BUF_B), (TILE_VIEW_A, TILE_VIEW_B)] {
            for k in 0..3 {
                let x: u64 = read(base, a + k * 8);
                if x != 0 && x == read::<u64>(base, b + k * 8) {
                    at::<u64>(base, a + k * 8).write_volatile(0);
                    cleared += 1;
                }
            }
        }
    }
    if cleared > 0 && DOUBLE_FREES.fetch_add(1, Relaxed) < 4 {
        tracing::info!(
            cleared,
            "RT Ultra: cleared aliased reflection tile pointers before SR_DESTROY to prevent double-free"
        );
    }
}

/// Installs always-on Q3 guards, SR_RESET/SR_DESTROY hooks, and optional Experimental RT / live preset.
/// Every tier's reflections on the full grid and the opaque ones without screen-space steps
/// (see [`ROWS`], [`SCREEN_SPACE`]), each only where the title's bytes are as shipped.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
unsafe fn full_grid(base: usize) {
    let mut tiers = Vec::new();
    for tier in 0..3usize {
        let rva = ROWS + tier * ROW + SHIFTS;
        // SAFETY: the image's data, compared with the title's before anything is written.
        let was = unsafe { read::<[i32; 3]>(base, rva) };
        if was == HALF_GRID {
            unsafe { write(base, rva, FULL_GRID) };
            tiers.push(tier);
        } else {
            tracing::warn!(?was, "RT Ultra: the reflections of tier {tier} stay as the title has them");
        }
    }
    // SAFETY: whole instructions of the same length, compared before they are written.
    let steps = match unsafe { larp_loader::callhook::patch_bytes(base + SCREEN_SPACE, &SCREEN_SPACE_BYTES, &NO_SCREEN_SPACE) } {
        Ok(()) => "the opaque ones without screen-space steps",
        Err(e) => {
            tracing::warn!("RT Ultra: the opaque reflections' screen-space pick not changed: {e}");
            "the opaque ones still with screen-space steps"
        }
    };
    tracing::info!(
        "RT Ultra: Ray Reconstruction asked for: the reflections of tiers {tiers:?} traced at the screen's resolution \
         and resolved directly, as Ultra's, and {steps}; its raw reflections run at each such tier"
    );
}

// (local, from Fidelity's `apps/larp/src/hooks.rs` `ultra_plus_structures`, GPL-3.0-or-later; found by
// sov87) The set-up of the title's ray-tracing structure pool (title+0x325e740) knows level 3 (Ultra)
// by `cmp ecx, 3; je`: the fifth level, 4 (`bvh_quality = ultra_plus`, which the title's menu does not
// offer), got what levels 1 and 2 get: tables of 384 entries for 1,024 and a 500 MiB arena for 700,
// with wider build radii to fill them, so objects that did not fit were left out of ray tracing.
// `jge` for the `je` gives level 4 level 3's pool; levels 0 to 3 take the branches they took.
const ULTRA_PLUS_POOL: usize = 0x0325_e744;
const ULTRA_PLUS_POOL_BYTES: [u8; 5] = [0x83, 0xf9, 0x03, 0x74, 0x3e];
const ULTRA_PLUS_POOL_FIXED: [u8; 5] = [0x83, 0xf9, 0x03, 0x7d, 0x3e];

// (local) `LARP_RT_LOD_RANGE`: how far from the camera the title's main ray-tracing structure (the
// one at title+0x8527dc8, whose settings title+0x5c137b0 writes per structure quality level, 0 to
// 4, from `bvh_quality`) keeps people and vehicles at their better models, which is what
// reflections of them show. Read in build 1.0.2.1 (b99f876b):
//
// - The structure's list is gathered at title+0x2601a20, which asks title+0x4e72170 for each
//   object's level of detail, 0 the best to 4 the stand-in. For a person (entity type 3), a vehicle
//   (type 2) and two more classes of moving object it is by distance (title+0x4e72700): level i + 1
//   past `table[i] * s + the object's size`, with `s` a float of the title's frame variables
//   (title+0xab48f54 for people, +0xab48f50 for vehicles, 1.0 else: not a setting, and not
//   `lod_scale`) and `table` four floats of the structure's settings: people's at +0xc0, vehicles'
//   at +0x90, the other class's (two used) at +0xb0.
// - The level function loads each table whole from the title's constants: per level, in metres,
//   people 0/4/8/12 (levels 0 and 1), 4/8/12/16 (2 and 3), 12/24/36/48 (4); vehicles
//   0/8/24/512, 4/8/24/512, 6/12/24/512 (2 and 3), 16/32/64/512; the other class 0/8, 4/12, 6/16
//   (2 and 3), 12/24.
//
// A number here multiplies those distances: each of the level function's fifteen table loads
// (`vmovaps xmm, [rip + disp32]`) is pointed at a copy of ours with the distances scaled, so the
// title's own constants stay as they are (levels 2 and 3 share theirs with another structure's
// set-up, title+0x5b28af0). The 512 m ends of the vehicles' tables and the two unread lanes of
// the other class's are copied as they are. Clamped to 0.25 to 4: at 4 every scaled table is
// still in order under its 512 m end (vehicles' third distance 256 m) and people's last distance
// (192 m at level 4) is inside the structure's radius (600 m, 400 m at levels 0 and 1); past
// that the title's own counts decide (people above the stand-in at once: the settings' +0x70,
// 16 at level 4). Unset, nothing is read or written. Not changed: the +2 that levels 0 to 3 add
// to a person's level (settings +0xd0; level 4's part does not write it), the counts, and the
// arena (`ULTRA_PLUS_POOL`).
const LOD_RANGE_MIN: f32 = 0.25;
const LOD_RANGE_MAX: f32 = 4.0;

/// One table load of the level function: its RVA, its 8 bytes as shipped (the displacement the
/// last 4), the table it loads as shipped, and how many of the table's first lanes are scaled.
struct LodRangeSite {
    rva: usize,
    code: [u8; 8],
    stock: [f32; 4],
    lanes: usize,
}

const fn lod_site(rva: usize, code: [u8; 8], stock: [f32; 4], lanes: usize) -> LodRangeSite {
    LodRangeSite { rva, code, stock, lanes }
}

// Per level 4 to 0: vehicles' (+0x90), the other class's (+0xb0), people's (+0xc0).
static LOD_RANGE_SITES: [LodRangeSite; 15] = [
    lod_site(0x05C1_3C42, [0xc5, 0xf8, 0x28, 0x15, 0x96, 0xa9, 0x55, 0x00], [16.0, 32.0, 64.0, 512.0], 3),
    lod_site(0x05C1_3C4A, [0xc5, 0xf8, 0x28, 0x0d, 0x9e, 0xa9, 0x55, 0x00], [12.0, 24.0, 512.0, 12.0], 2),
    lod_site(0x05C1_3C70, [0xc5, 0xf8, 0x28, 0x15, 0x88, 0xa9, 0x55, 0x00], [12.0, 24.0, 36.0, 48.0], 4),
    lod_site(0x05C1_3D2E, [0xc5, 0xf8, 0x28, 0x15, 0xca, 0xa3, 0x55, 0x00], [6.0, 12.0, 24.0, 512.0], 3),
    lod_site(0x05C1_3D36, [0xc5, 0xf8, 0x28, 0x0d, 0xd2, 0xa3, 0x55, 0x00], [6.0, 16.0, 512.0, 6.0], 2),
    lod_site(0x05C1_3D5C, [0xc5, 0xf8, 0x28, 0x15, 0xbc, 0xa3, 0x55, 0x00], [4.0, 8.0, 12.0, 16.0], 4),
    lod_site(0x05C1_3850, [0xc5, 0xf8, 0x28, 0x0d, 0xa8, 0xa8, 0x55, 0x00], [6.0, 12.0, 24.0, 512.0], 3),
    lod_site(0x05C1_3862, [0xc5, 0xf8, 0x28, 0x15, 0xa6, 0xa8, 0x55, 0x00], [6.0, 16.0, 512.0, 6.0], 2),
    lod_site(0x05C1_387B, [0xc5, 0xf8, 0x28, 0x0d, 0x9d, 0xa8, 0x55, 0x00], [4.0, 8.0, 12.0, 16.0], 4),
    lod_site(0x05C1_3B29, [0xc5, 0xf8, 0x28, 0x0d, 0x4f, 0xab, 0x55, 0x00], [4.0, 8.0, 24.0, 512.0], 3),
    lod_site(0x05C1_3B3B, [0xc5, 0xf8, 0x28, 0x15, 0x4d, 0xab, 0x55, 0x00], [4.0, 12.0, 512.0, 4.0], 2),
    lod_site(0x05C1_3B54, [0xc5, 0xf8, 0x28, 0x0d, 0x44, 0xab, 0x55, 0x00], [0.0, 4.0, 8.0, 12.0], 4),
    lod_site(0x05C1_3A0F, [0xc5, 0xf8, 0x28, 0x0d, 0xf9, 0xac, 0x55, 0x00], [0.0, 8.0, 24.0, 512.0], 3),
    lod_site(0x05C1_3A3F, [0xc5, 0xf8, 0x28, 0x0d, 0xd9, 0xac, 0x55, 0x00], [0.0, 8.0, 512.0, 0.0], 2),
    lod_site(0x05C1_3A2A, [0xc5, 0xf8, 0x28, 0x15, 0x6e, 0xac, 0x55, 0x00], [0.0, 4.0, 8.0, 12.0], 4),
];

/// `LARP_RT_LOD_RANGE` as a scale: none unset or empty, none (said) for what is not a number above
/// 0, else the number within [`LOD_RANGE_MIN`] and [`LOD_RANGE_MAX`].
fn parse_lod_range(raw: Option<&str>) -> Option<f32> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    match raw.parse::<f32>() {
        Ok(v) if v.is_finite() && v > 0.0 => Some(v.clamp(LOD_RANGE_MIN, LOD_RANGE_MAX)),
        _ => {
            tracing::warn!("LARP_RT_LOD_RANGE={raw}: expected a number, {LOD_RANGE_MIN} to {LOD_RANGE_MAX}; the title's distances stay");
            None
        }
    }
}

/// Points the level function's table loads at copies with their distances times `scale`
/// ([`LOD_RANGE_SITES`]), if every load and every table is as the build ships it; else nothing is
/// changed.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
unsafe fn lod_range(base: usize, scale: f32) {
    for s in &LOD_RANGE_SITES {
        let disp = i32::from_le_bytes([s.code[4], s.code[5], s.code[6], s.code[7]]);
        let table = (s.rva as i64 + 8 + i64::from(disp)) as usize;
        // SAFETY: the image's code and constants, by contract; read only.
        let (code, was) = unsafe { (std::slice::from_raw_parts((base + s.rva) as *const u8, 8), read::<[f32; 4]>(base, table)) };
        if code != &s.code[..] || was.map(f32::to_bits) != s.stock.map(f32::to_bits) {
            tracing::warn!(
                "RT Ultra: LARP_RT_LOD_RANGE not applied: title+{:#x} is {code:02x?} loading {was:?}, expected {:02x?} loading {:?}",
                s.rva,
                s.code,
                s.stock
            );
            return;
        }
    }
    let page = match larp_loader::callhook::near_data(base) {
        Ok(page) => page as usize,
        Err(e) => {
            tracing::warn!("RT Ultra: LARP_RT_LOD_RANGE not applied: no page of ours near the title: {e}");
            return;
        }
    };
    let mut loads = Vec::with_capacity(LOD_RANGE_SITES.len());
    for (i, s) in LOD_RANGE_SITES.iter().enumerate() {
        // 16 bytes each on a fresh page: aligned, as `vmovaps` needs.
        let at = page + i * 16;
        let Ok(disp) = i32::try_from(at as i64 - (base + s.rva + 8) as i64) else {
            tracing::warn!("RT Ultra: LARP_RT_LOD_RANGE not applied: our page is out of the title's reach");
            return;
        };
        let mut table = s.stock;
        for lane in &mut table[..s.lanes] {
            *lane *= scale;
        }
        // SAFETY: our fresh page, 4,096 bytes; fifteen tables of 16.
        unsafe { (at as *mut [f32; 4]).write(table) };
        let mut new = s.code;
        new[4..].copy_from_slice(&disp.to_le_bytes());
        loads.push(new);
    }
    for (s, new) in LOD_RANGE_SITES.iter().zip(&loads) {
        // SAFETY: as this function's caller promises; a whole instruction of the same length, compared
        // before it is written, that loads a table of ours of the same shape.
        if let Err(e) = unsafe { larp_loader::callhook::patch_bytes(base + s.rva, &s.code, new) } {
            tracing::warn!("RT Ultra: LARP_RT_LOD_RANGE stopped at title+{:#x} (the loads before it are changed): {e}", s.rva);
            return;
        }
    }
    tracing::info!(
        scale,
        "RT Ultra: LARP_RT_LOD_RANGE: the structures' detail distances of people, vehicles and moving objects are the \
         title's times {scale} at every structure quality (level 4: people's 12/24/36/48 m are {}/{}/{}/{} m)",
        12.0 * scale,
        24.0 * scale,
        36.0 * scale,
        48.0 * scale
    );
}

pub fn install(base: usize) {
    BASE.store(base, Relaxed);
    // SAFETY: as `install`'s caller promises; the bytes are compared before anything is written.
    match unsafe { larp_loader::callhook::patch_bytes(base + ULTRA_PLUS_POOL, &ULTRA_PLUS_POOL_BYTES, &ULTRA_PLUS_POOL_FIXED) } {
        Ok(()) => {
            tracing::info!("RT Ultra: structure quality 4 (ultra_plus) gets level 3's structure pool (1,024 entries and 700 MiB for 384 and 500)");
            // (Fidelity 1.7.1) And twice that at level 4 itself: 2,048 entries and 1,400 MiB.
            if std::env::var("LARP_RT_ULTRA_PLUS_POOL").map_or(true, |v| v.trim() != "0") {
                // SAFETY: as `install`'s caller promises; every byte is compared before anything is written.
                match unsafe { ultra_plus::install(base) } {
                    Ok(()) => tracing::info!("RT Ultra: structure quality 4 picks its pool by level: 2,048 entries and 1,400 MiB (LARP_RT_ULTRA_PLUS_POOL=0 for level 3's)"),
                    Err(e) => tracing::warn!("RT Ultra: structure quality 4 keeps level 3's structure pool: {e}"),
                }
            }
        }
        Err(e) => tracing::warn!("RT Ultra: structure quality 4 keeps its own structure pool: {e}"),
    }
    // (local) see `LOD_RANGE_SITES`.
    if let Some(scale) = parse_lod_range(std::env::var("LARP_RT_LOD_RANGE").ok().as_deref()) {
        // SAFETY: as `install`'s caller promises; every byte is compared before anything is written.
        unsafe { lod_range(base, scale) };
    }
    if larp_gpu::dlss::rr_asked() && std::env::var("LARP_RR_FULL_GRID").map_or(true, |v| v.trim() != "0") {
        // SAFETY: as `install`'s caller promises.
        unsafe { full_grid(base) };
    }
    let guarded = unsafe { guard_q3(base) };
    let upscale = unsafe { read::<u8>(base, SR_UPSCALE) };
    UPSCALE_OK.store(upscale == 1, Relaxed);
    if upscale != 1 {
        tracing::warn!(upscale, "RT Ultra: SR_UPSCALE is not retail 1; leaving upscale switch alone");
    }
    let reset = unsafe { larp_loader::callhook::hook_entry(base + SR_RESET, &SR_RESET_ENTRY, on_sr_reset) };
    let destroy = unsafe { larp_loader::callhook::hook_entry(base + SR_DESTROY, &SR_DESTROY_ENTRY, on_sr_destroy) };
    if let Err(e) = &reset {
        tracing::warn!("RT Ultra: SR_RESET hook not placed ({e}); guards apply per-frame only");
    }
    if let Err(e) = &destroy {
        tracing::warn!("RT Ultra: SR_DESTROY hook not placed ({e}); GI Ultra stays held at High");
    }
    let m = mode();
    let explicit_set = explicit_mode_configured();
    let q2plus = experimental_asked();
    if m == 0 && (explicit_set || rr_denoiser() == RrDenoiser::Stock) && !q2plus {
        tracing::info!(guarded, "RT Ultra: always-on Q3 guards active; experimental RT and live denoiser preset off");
        return;
    }
    let bad = unsafe { stock_mismatches(base) };
    if !bad.is_empty() {
        tracing::warn!("RT Ultra: stock globals mismatch ({}); leaving tuning off", bad.join(", "));
        return;
    }
    let _ = STOCK_GLOBALS.set(unsafe { read_stock_globals(base) });
    STOCK_OK.store(true, Relaxed);
    if m == 0 && !q2plus {
        tracing::info!(
            guarded,
            rr_denoiser = ?rr_denoiser(),
            "RT Ultra: always-on Q3 guards active; LARP_RR_DENOISER override armed for DLSS Ray Reconstruction"
        );
        return;
    }
    if q2plus {
        let atlas_32 = probe_atlas_32_enabled();
        unsafe {
            write(base, Q2 + 0x40, 32i32);
            if atlas_32 {
                write(base, Q2 + 0xF0, 32i32);
            }
        }
        EXPERIMENTAL.store(true, Relaxed);
        let q3_bad = unsafe { q3_mismatches(base) };
        if !q3_bad.is_empty() {
            tracing::warn!("RT Ultra: full-res Q3 mismatch ({}); Q2+ active only", q3_bad.join(", "));
        } else if reset.is_ok() && destroy.is_ok() && UPSCALE_OK.load(Relaxed) {
            unsafe { write_q3_row(base, true) };
            Q3_READY.store(true, Relaxed);
        }
        let (spacing, ..) = q3_probes();
        tracing::info!(
            guarded,
            full_res_q3 = q3_ready(),
            q3_probes = spacing,
            probe_atlas = if atlas_32 { 32 } else { 16 },
            "RT Ultra: experimental RT enabled (Q2+ 32 SSR steps, probe atlas at {} + full-res Q3)",
            if atlas_32 { "32 (opt-in)" } else { "stock 16" }
        );
    }
    if m != 0 {
        TUNING.store(true, Relaxed);
        tracing::info!(preset = NAMES[m as usize], "RT Ultra: live denoiser preset enabled (LARP_RT_ULTRA)");
    }
}

fn tune_for_mode(m: u32) -> (u32, Tune) {
    match m {
        2 => (2, MAX),
        3 => (3, RAW),
        _ => (1, CRISP),
    }
}

/// Resolves the active per-frame denoiser preset:
/// - Explicit `LARP_RT_ULTRA` (`crisp`/`max`/`raw`/`rr`/`auto`, or explicit `stock`/`keep`) always wins.
fn effective_tune(
    explicit_mode: u32,
    explicit_set: bool,
    rr: RrDenoiser,
    rr_active: bool,
) -> Option<(u32, Tune)> {
    if explicit_mode != 0 {
        return Some(tune_for_mode(explicit_mode));
    }
    if explicit_set || !rr_active {
        return None;
    }
    match rr {
        RrDenoiser::Stock => None,
        RrDenoiser::Light => Some((4, RR_LIGHT)),
        RrDenoiser::Raw => Some((3, RAW)),
    }
}

fn denoise_active_now() -> bool {
    effective_tune(mode(), explicit_mode_configured(), rr_denoiser(), larp_gpu::dlss::rr_denoising())
        .is_none_or(|(_, t)| t.denoise)
}

unsafe fn read_stock_globals(base: usize) -> StockGlobals {
    unsafe {
        StockGlobals {
            denoise: read(base, SR_DENOISE),
            spatial: read(base, SR_SPATIAL),
            cap1: read(base, SR_CAP1),
            cap2: read(base, SR_CAP2),
            ramp: read(base, SR_RAMP),
            min_blend: read(base, SR_MIN_BLEND),
            min_alpha2: read(base, SR_MIN_ALPHA2),
            trace4: read(base, SR_TRACE4),
            screen_hyst: read(base, GI_SCREEN_HYST),
            screen_weight: read(base, GI_SCREEN_WEIGHT),
            hyst: [read(base, GI_HYST1), read(base, GI_HYST2), read(base, GI_HYST3)],
            iters: read(base, GI_ITERS),
            batch: read(base, GI_BATCH),
            ls: [read(base, LS_BLEND), read(base, LS_BASE1), read(base, LS_BASE2)],
        }
    }
}

unsafe fn apply_tune(base: usize, t: Tune) {
    unsafe {
        write(base, SR_DENOISE, u8::from(t.denoise));
        write(base, SR_SPATIAL, if t.denoise { t.spatial } else { 0 });
        write(base, SR_CAP1, t.cap);
        write(base, SR_CAP2, t.cap);
        write(base, SR_RAMP, t.ramp);
        write(base, SR_MIN_BLEND, t.min_blend);
        let alpha = STOCK_MIN_ALPHA2.map(|a| (a * t.min_alpha_scale).clamp(0.005, 0.5));
        write(base, SR_MIN_ALPHA2, alpha);
        write(base, SR_TRACE4, STOCK_TRACE4.map(|d| (d * t.trace_scale).clamp(50.0, 600.0)));
        write(base, GI_SCREEN_HYST, t.screen_hyst);
        write(base, GI_SCREEN_WEIGHT, t.screen_weight);
        write(base, GI_HYST1, t.hyst[0]);
        write(base, GI_HYST2, t.hyst[1]);
        write(base, GI_HYST3, t.hyst[2]);
        write(base, GI_ITERS, t.iters);
        write(base, GI_BATCH, t.batch);
        write(base, LS_BLEND, t.ls[0]);
        write(base, LS_BASE1, t.ls[1]);
        write(base, LS_BASE2, t.ls[2]);
    }
}

unsafe fn restore_stock_globals(base: usize, s: &StockGlobals) {
    unsafe {
        write(base, SR_DENOISE, s.denoise);
        write(base, SR_SPATIAL, s.spatial);
        write(base, SR_CAP1, s.cap1);
        write(base, SR_CAP2, s.cap2);
        write(base, SR_RAMP, s.ramp);
        write(base, SR_MIN_BLEND, s.min_blend);
        write(base, SR_MIN_ALPHA2, s.min_alpha2);
        write(base, SR_TRACE4, s.trace4);
        write(base, GI_SCREEN_HYST, s.screen_hyst);
        write(base, GI_SCREEN_WEIGHT, s.screen_weight);
        write(base, GI_HYST1, s.hyst[0]);
        write(base, GI_HYST2, s.hyst[1]);
        write(base, GI_HYST3, s.hyst[2]);
        write(base, GI_ITERS, s.iters);
        write(base, GI_BATCH, s.batch);
        write(base, LS_BLEND, s.ls[0]);
        write(base, LS_BASE1, s.ls[1]);
        write(base, LS_BASE2, s.ls[2]);
    }
}

/// Per-frame RT guard and live denoiser update (invoked from `settings::asking` or fallback thread).
pub fn frame() {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return;
    }
    unsafe {
        let n = guard_q3(base);
        if n > 0 && LIVE_FIXES.fetch_add(1, Relaxed) < 4 {
            tracing::info!(n, "RT Ultra: patched degenerate ultra reflection vector to finite range");
        }
        sync_upscale(base);
    }
    if !TUNING.load(Relaxed) && !STOCK_OK.load(Relaxed) {
        return;
    }
    match effective_tune(mode(), explicit_mode_configured(), rr_denoiser(), larp_gpu::dlss::rr_denoising()) {
        Some((which, t)) => {
            unsafe { apply_tune(base, t) };
            if WROTE.swap(which, Relaxed) != which {
                if Q3_READY.load(Relaxed) {
                    unsafe { write_q3_row(base, false) };
                }
                tracing::info!(
                    preset = [
                        "",
                        "crisp",
                        "max",
                        "raw (reflection denoisers off)",
                        "rr light (stock GI, short reflection history)",
                    ][which as usize],
                    auto_rr = (mode() == 0),
                    "RT Ultra: live denoiser preset applied"
                );
            }
        }
        None => {
            if WROTE.swap(0, Relaxed) != 0 {
                if let Some(stock) = STOCK_GLOBALS.get() {
                    unsafe { restore_stock_globals(base, stock) };
                }
                if Q3_READY.load(Relaxed) {
                    unsafe { write_q3_row(base, false) };
                }
                tracing::info!("RT Ultra: restored stock reflection denoiser while DLSS Ray Reconstruction is not denoising");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_keep_the_values_in_range() {
        for t in [CRISP, MAX, RAW] {
            assert!(t.ramp >= 1.0 && t.min_blend <= 0.5 && t.trace_scale <= 3.0);
            assert!(t.hyst.iter().all(|h| (0.5..1.0).contains(h)));
        }
        assert!(!RAW.denoise && RAW.spatial == 0);
        assert_eq!(CRISP.spatial, 2);
        assert_eq!(CRISP.trace_scale, 1.5);
        assert_eq!(CRISP.screen_hyst, 0.94);
    }

    #[test]
    fn the_safe_vectors_are_finite_and_the_stock_one_is_not() {
        assert!(degenerate([1.0; 4]));
        for v in [SAFE_ROUGH, SAFE_REMAP] {
            assert!(!degenerate(v));
            assert!((1.0 / (v[1] - v[0])).is_finite());
        }
    }

    #[test]
    fn writes_only_what_differs_and_reads_back() {
        let mut mem = vec![0u128; 4];
        let base = mem.as_mut_ptr() as usize;
        unsafe {
            write(base, 16, [1.0f32; 4]);
            assert_eq!(read::<[f32; 4]>(base, 16), [1.0; 4]);
            write(base, 16, SAFE_ROUGH);
            assert_eq!(read::<[f32; 4]>(base, 16), SAFE_ROUGH);
        }
    }

    #[test]
    fn mode_selection_defaults_off_and_supports_all_modes() {
        assert_eq!(parse_mode(None), 0);
        assert_eq!(parse_mode(Some("")), 0);
        assert_eq!(parse_mode(Some("off")), 0);
        assert_eq!(parse_mode(Some("0")), 0);
        assert_eq!(parse_mode(Some("unknown")), 0);
        assert_eq!(parse_mode(Some("auto")), 4);
        assert_eq!(tune_for_mode(4), (1, CRISP));
        assert_eq!(parse_mode(Some("crisp")), 1);
        assert_eq!(parse_mode(Some("max")), 2);
        assert_eq!(tune_for_mode(2), (2, MAX));
        assert_eq!(parse_mode(Some("raw")), 3);
        assert_eq!(parse_mode(Some("rr")), 3);
        assert_eq!(tune_for_mode(3), (3, RAW));
    }

    #[test]
    fn experimental_rt_defaults_off_unless_explicitly_opted_in() {
        let gb = 1024u64 * 1024 * 1024;
        for off in [None, Some(""), Some("default"), Some("auto"), Some("off"), Some("0"), Some("false"), Some("typo")] {
            assert!(!experimental_for(off, Some((NVIDIA_VENDOR_ID, 32 * gb))));
            assert!(!experimental_for(off, Some((NVIDIA_VENDOR_ID, 16 * gb))));
            assert!(!experimental_for(off, Some((NVIDIA_VENDOR_ID, 12 * gb))));
            assert!(!experimental_for(off, Some((NVIDIA_VENDOR_ID, 8 * gb))));
            assert!(!experimental_for(off, Some((0x1002, 24 * gb))));
            assert!(!experimental_for(off, None));
        }
        assert!(experimental_for(Some("on"), Some((NVIDIA_VENDOR_ID, 32 * gb))));
        assert!(experimental_for(Some("on"), Some((NVIDIA_VENDOR_ID, 8 * gb))));
        assert!(experimental_for(Some("1"), Some((0x1002, 8 * gb))));
        assert!(experimental_for(Some("true"), None));
        assert!(experimental_for(Some(" ON "), Some((NVIDIA_VENDOR_ID, 16 * gb))));
    }

    #[test]
    fn probe_atlas_32_defaults_off_to_protect_interior_mirrors() {
        for off in [None, Some(""), Some("0"), Some("off"), Some("false"), Some("16")] {
            assert!(!parse_probe_atlas_32(off), "{off:?}");
        }
        for on in [Some("1"), Some("on"), Some("ON"), Some("true"), Some(" 1 ")] {
            assert!(parse_probe_atlas_32(on), "{on:?}");
        }
    }

    #[test]
    fn rr_keeps_the_stock_reflection_denoiser_unless_an_rr_denoiser_or_preset_is_asked() {
        for unset_or_off in [None, Some(""), Some("   "), Some("off"), Some("OFF"), Some("0"), Some("false")] {
            let (m, set) = (parse_mode(unset_or_off), explicit_env_set(unset_or_off));
            assert!(!set, "{unset_or_off:?}");
            assert_eq!(effective_tune(m, set, RrDenoiser::Stock, false), None);
            assert_eq!(effective_tune(m, set, RrDenoiser::Stock, true), None);
            assert_eq!(effective_tune(m, set, RrDenoiser::Light, false), None);
            assert_eq!(effective_tune(m, set, RrDenoiser::Light, true), Some((4, RR_LIGHT)));
            assert_eq!(effective_tune(m, set, RrDenoiser::Raw, false), None);
            assert_eq!(effective_tune(m, set, RrDenoiser::Raw, true), Some((3, RAW)));
        }

        for keep_stock in [Some("stock"), Some("STOCK"), Some("keep")] {
            let (m, set) = (parse_mode(keep_stock), explicit_env_set(keep_stock));
            assert!(set, "{keep_stock:?}");
            assert_eq!(m, 0);
            for rr in [RrDenoiser::Stock, RrDenoiser::Light, RrDenoiser::Raw] {
                assert_eq!(effective_tune(m, set, rr, true), None, "{keep_stock:?} {rr:?}");
            }
        }

        let explicit = |v: &str| (parse_mode(Some(v)), explicit_env_set(Some(v)));
        let (crisp, crisp_set) = explicit("crisp");
        let (max, max_set) = explicit("max");
        let (raw, raw_set) = explicit("raw");
        assert_eq!(effective_tune(crisp, crisp_set, RrDenoiser::Raw, true), Some((1, CRISP)));
        assert_eq!(effective_tune(max, max_set, RrDenoiser::Stock, false), Some((2, MAX)));
        assert_eq!(effective_tune(raw, raw_set, RrDenoiser::Stock, false), Some((3, RAW)));
    }

    #[test]
    fn rr_denoiser_defaults_to_stock_and_parses_light_and_raw() {
        for stock in [None, Some(""), Some("stock"), Some("off"), Some("1"), Some("bogus")] {
            assert_eq!(parse_rr_denoiser(stock), RrDenoiser::Stock, "{stock:?}");
        }
        assert_eq!(parse_rr_denoiser(Some(" Light ")), RrDenoiser::Light);
        assert_eq!(parse_rr_denoiser(Some("RAW")), RrDenoiser::Raw);
    }

    #[test]
    fn rr_light_keeps_the_reflection_resolve_running_over_stock_gi_and_local_shadows() {
        assert!(RR_LIGHT.denoise);
        assert!(RR_LIGHT.spatial > 0);
        assert_eq!((RR_LIGHT.screen_hyst, RR_LIGHT.screen_weight), (0.995, 8.0));
        assert_eq!(RR_LIGHT.hyst, [0.995, 0.95, 0.95]);
        assert_eq!((RR_LIGHT.iters, RR_LIGHT.batch, RR_LIGHT.trace_scale), (1, 8, 1.0));
        assert_eq!(RR_LIGHT.ls, STOCK_LS);
    }
}
