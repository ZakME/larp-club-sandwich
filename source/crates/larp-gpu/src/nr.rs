//! DLSS 5 neural rendering on the finished picture at its present, off unless `LARP_DLSS_NR` opts in.
//! A missing `nvngx_dlssnr.dll`, an unsupported GPU or an old driver turns it off for the run with a warning.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

use crate::barriers::ACCESS_COPY_SOURCE;
use crate::dlss::{Map, Ngx, Params, result_text, succeeded};
use crate::host::Host;
use crate::resource::HostTexture;

const DLL_NAME: &str = "nvngx_dlssnr.dll";
const LATEWARP_FEATURE_ID: u32 = 15;

#[derive(Clone, Debug, PartialEq)]
struct Settings {
    intensity: f32,
    structure: f32,
    tone: f32,
    skin: f32,
    model: i32,
    preset: u32,
    auto_mask: bool,
    build: String,
    build_named: bool,
    feature: Option<u32>,
    /// Working resolution of the network as a share of the output (`DLSSNR.ScalingRatio`).
    scale: f32,
}

fn parse_enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

fn parse_preset(value: Option<&str>) -> u32 {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "a" | "1" => 1,
        "" | "b" | "2" | "default" => 2,
        _ => 2,
    }
}

/// `LARP_DLSS_NR_SCALE`: 0.25 – 1.0, or a percentage; 0.85 (the DLL's quality step) when unset.
/// The DLL sizes its network as output × `DLSSNR.ScalingRatio`; left at 0 every evaluation
/// fails with InvalidParameter ("Invalid network dimensions").
fn parse_scale(value: Option<&str>) -> f32 {
    let v = value.unwrap_or_default().trim().trim_end_matches('%').trim();
    let n: f32 = match v.parse() {
        Ok(n) if n > 1.0 => n / 100.0,
        Ok(n) => n,
        Err(_) => 0.85,
    };
    if n.is_finite() && n > 0.0 { n.clamp(0.25, 1.0) } else { 0.85 }
}

fn parse_model(value: Option<&str>) -> i32 {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "0" | "a" => 0,
        "1" | "b" => 1,
        "2" | "c" => 2,
        other => other.parse::<i32>().unwrap_or(2).clamp(0, 2),
    }
}

fn parse_auto_mask(value: Option<&str>) -> bool {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => false,
        "1" | "on" | "true" | "yes" | "" => true,
        other => !matches!(other.parse::<i32>(), Ok(0)),
    }
}

#[doc(hidden)]
pub fn resolve_build(value: Option<&str>, arch: crate::mfg::Arch) -> String {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("fp16") => "fp16".to_owned(),
        Some("fp8") => "fp8".to_owned(),
        Some("standard" | "std") => "standard".to_owned(),
        None | Some("" | "auto" | "default") => match arch {
            crate::mfg::Arch::Ada | crate::mfg::Arch::AmpereTuring => "fp16".to_owned(),
            crate::mfg::Arch::Blackwell | crate::mfg::Arch::Other => "standard".to_owned(),
        },
        Some(_) => "standard".to_owned(),
    }
}

fn parse_build(value: Option<&str>) -> String {
    resolve_build(value, crate::mfg::arch())
}

fn build_named(value: Option<&str>) -> bool {
    value
        .map(str::trim)
        .is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("auto") && !v.eq_ignore_ascii_case("default"))
}

fn build_folders(build: &str, named: bool, blackwell: bool) -> Vec<&str> {
    if build == "fp8" {
        vec!["fp8", "standard"]
    } else if named || blackwell {
        vec![build]
    } else if build == "fp16" {
        vec!["fp16", "standard"]
    } else {
        vec![build, "fp16"]
    }
}

fn number<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

static LIVE_ENABLED: AtomicU8 = AtomicU8::new(0);

fn env_enabled() -> bool {
    static ENV: OnceLock<bool> = OnceLock::new();
    *ENV.get_or_init(|| parse_enabled(std::env::var("LARP_DLSS_NR").ok().as_deref()))
}

fn base_settings() -> &'static Settings {
    static S: OnceLock<Settings> = OnceLock::new();
    S.get_or_init(|| {
        let preset_raw = std::env::var("LARP_DLSS_NR_PRESET")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| std::env::var("LARP_DLSS_NR_NETWORK").ok());
        let s = Settings {
            intensity: number("LARP_DLSS_NR_INTENSITY", 0.09f32).clamp(0.0, 1.0),
            structure: number("LARP_DLSS_NR_STRUCTURE", 0.26f32).clamp(0.0, 1.0),
            tone: number("LARP_DLSS_NR_TONE", 0.16f32).clamp(0.0, 1.0),
            skin: number("LARP_DLSS_NR_SKIN", 0.18f32).clamp(0.0, 1.0),
            model: parse_model(std::env::var("LARP_DLSS_NR_MODEL").ok().as_deref()),
            preset: parse_preset(preset_raw.as_deref()),
            auto_mask: parse_auto_mask(std::env::var("LARP_DLSS_NR_AUTOMASK").ok().as_deref()),
            build: parse_build(std::env::var("LARP_DLSS_NR_BUILD").ok().as_deref()),
            build_named: build_named(std::env::var("LARP_DLSS_NR_BUILD").ok().as_deref()),
            feature: std::env::var("LARP_DLSS_NR_FEATURE").ok().and_then(|v| v.trim().parse().ok()),
            scale: parse_scale(std::env::var("LARP_DLSS_NR_SCALE").ok().as_deref()),
        };
        if env_enabled() {
            tracing::info!(
                intensity = s.intensity,
                structure = s.structure,
                tone = s.tone,
                skin = s.skin,
                model = s.model,
                preset = if s.preset == 1 { "A" } else { "B" },
                auto_mask = s.auto_mask,
                scale = s.scale,
                build = %s.build,
                "DLSS 5 neural rendering (experimental): enabled (LARP_DLSS_NR); initialized on first DLSS frame"
            );
        }
        s
    })
}

fn settings() -> Option<&'static Settings> {
    wanted().then(base_settings)
}

/// Live override from F10 / `settings.ini` (`None` follows `LARP_DLSS_NR`).
pub fn ask_enabled(on: Option<bool>) {
    LIVE_ENABLED.store(match on { None => 0, Some(false) => 1, Some(true) => 2 }, Relaxed);
}

/// Whether DLSS 5 neural rendering is wanted now.
#[inline]
pub fn wanted() -> bool {
    match LIVE_ENABLED.load(Relaxed) {
        1 => false,
        2 => true,
        _ => env_enabled(),
    }
}

fn find_dll_dir(
    explicit: Option<&Path>,
    dlss_path: Option<&Path>,
    exe_dir: Option<&Path>,
    builds: &[&str],
) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit.filter(|p| !p.as_os_str().is_empty()) {
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DLL_NAME)) {
            if let Some(parent) = p.parent() {
                dirs.push(parent.to_path_buf());
            }
        } else {
            dirs.push(p.to_path_buf());
        }
    }
    if let Some(dir) = exe_dir {
        for build in builds {
            dirs.push(dir.join("dlssnr").join(build));
        }
        dirs.push(dir.join("dlssnr"));
    }
    if let Some(p) = dlss_path.filter(|p| !p.as_os_str().is_empty()) {
        dirs.push(p.to_path_buf());
    }
    if let Some(dir) = exe_dir {
        dirs.push(dir.join("dlss"));
        dirs.push(dir.to_path_buf());
    }
    dirs.into_iter().find(|dir| dir.join(DLL_NAME).is_file())
}

fn probed_builds(s: &Settings) -> Vec<&str> {
    let blackwell = crate::host::host().is_some_and(crate::host::Host::is_nvidia_blackwell)
        || matches!(crate::mfg::arch(), crate::mfg::Arch::Blackwell);
    build_folders(&s.build, s.build_named, blackwell)
}

fn explicit_dir(path: Option<std::ffi::OsString>, dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    [path, dir].into_iter().flatten().find(|v| !v.is_empty()).map(PathBuf::from)
}

pub(crate) fn ngx_dir() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let s = base_settings();
    DIR.get_or_init(|| {
        let explicit = explicit_dir(std::env::var_os("LARP_DLSS_NR_PATH"), std::env::var_os("LARP_DLSS_NR_DIR"));
        let dlss_path = std::env::var("LARP_DLSS_PATH").ok().map(PathBuf::from);
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let found = find_dll_dir(explicit.as_deref(), dlss_path.as_deref(), exe_dir.as_deref(), &probed_builds(s));
        if let Some(dir) = &found {
            tracing::info!(dir = %dir.display(), "DLSS 5 neural rendering: model folder");
        }
        found
    })
    .as_ref()
}

fn feature_candidates(found: u32, explicit: Option<u32>, latewarp_available: bool) -> Vec<u32> {
    if found != 0 {
        return vec![found];
    }
    if let Some(f) = explicit {
        return vec![f];
    }
    // 18 (`NVSDK_NGX_Feature_Reserved18`) is neural rendering, as VODKA's openNR creates it
    // (GPL-3.0-or-later). 14 also creates on 310.9 but every evaluation fails as InvalidParameter.
    if latewarp_available {
        vec![18, 14, 16, 17]
    } else {
        vec![18, 14, 16, 17, LATEWARP_FEATURE_ID]
    }
}

static LIVE: [AtomicU32; 6] = [const { AtomicU32::new(UNSET) }; 6];
const UNSET: u32 = u32::MAX;

/// Updates a live DLSS 5 parameter (`field`: 0 intensity, 1 structure, 2 tone, 3 characters, 4 look, 5 auto mask).
pub fn ask(field: u8, value: Option<f64>) {
    let Some(slot) = LIVE.get(usize::from(field)) else { return };
    let v = value.map(|v| v as f32).filter(|v| v.is_finite());
    slot.store(v.map_or(UNSET, f32::to_bits), Relaxed);
}

fn live(field: usize, start: f32) -> f32 {
    match LIVE[field].load(Relaxed) {
        UNSET => start,
        bits => f32::from_bits(bits),
    }
}

pub(crate) fn on() -> bool {
    settings().is_some() && GIVEN_UP.get().is_none()
}

static GIVEN_UP: OnceLock<String> = OnceLock::new();

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("DLSS 5 neural rendering: off for this run: {why}");
    }
}

static FEATURE: AtomicU32 = AtomicU32::new(0);
static RUNS: AtomicU64 = AtomicU64::new(0);

struct Feature {
    handle: usize,
    params: usize,
    output: [u32; 2],
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Some(ngx) = crate::dlss::ngx() else { return };
        let _held = crate::dlss::lock();
        // SAFETY: handle and params came from NGX and no in-flight list references them.
        unsafe {
            (ngx.release)(self.handle as *mut c_void);
            (ngx.destroy)(self.params as *mut Params);
        }
    }
}


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Capabilities {
    available: Option<i32>,
    needs_newer_driver: Option<i32>,
    init_result: Option<i32>,
    latewarp_available: bool,
}

fn query_capabilities(ngx: &Ngx) -> Capabilities {
    let mut caps = std::ptr::null_mut();
    // SAFETY: NGX capability export writes the allocated parameter map pointer.
    if !succeeded(unsafe { (ngx.capability)(&mut caps) }) || caps.is_null() {
        return Capabilities::default();
    }
    let map = Map { params: caps, layout: ngx.layout };
    let info = Capabilities {
        available: map.get_i32(c"DLSSNR.Available"),
        needs_newer_driver: map.get_i32(c"DLSSNR.NeedsUpdatedDriver"),
        init_result: map.get_i32(c"DLSSNR.FeatureInitResult"),
        latewarp_available: map.get_i32(c"Latewarp.Available").is_some_and(|v| v != 0),
    };
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(
            available = ?info.available,
            needs_newer_driver = ?info.needs_newer_driver,
            init_result = ?info.init_result,
            latewarp_available = info.latewarp_available,
            "DLSS 5 neural rendering: NGX capability report"
        );
    }
    // SAFETY: capability map owned by caller.
    unsafe { (ngx.destroy)(caps) };
    info
}

fn capability_block_reason(caps: Capabilities, explicit_feature: bool) -> Option<String> {
    if caps.needs_newer_driver.is_some_and(|v| v != 0) {
        return Some("NVIDIA driver update required for DLSS 5 neural rendering".to_owned());
    }
    if caps.available == Some(0) {
        return Some(format!(
            "NGX reports DLSS 5 neural rendering unavailable on this GPU/driver (init_result={:?})",
            caps.init_result
        ));
    }
    if caps.available.is_none() && !explicit_feature {
        return Some(
            "NGX does not report DLSS 5 neural rendering support on this GPU/driver (LARP_DLSS_NR_FEATURE names a feature to try)"
                .to_owned(),
        );
    }
    None
}

/// The model's strengths and style. NGX reads these as floats and unsigned integers; a signed
/// entry of the same name is rejected at evaluation as InvalidParameter (0xBAD00005).
fn set_tuning(map: &Map, s: &Settings, live: impl Fn(usize, f32) -> f32, auto_mask: bool) {
    map.set_f32(c"DLSSNR.Intensity", live(0, s.intensity).clamp(0.0, 1.0));
    map.set_u32(c"DLSSNR.Style", (live(4, s.model as f32).round() as i32).clamp(0, 2) as u32);
    map.set_f32(c"DLSSNR.LocalStructureStrength", live(1, s.structure).clamp(0.0, 1.0));
    map.set_f32(c"DLSSNR.LocalToneStrength", live(2, s.tone).clamp(0.0, 1.0));
    map.set_f32(
        c"DLSSNR.SkinStructureStrength",
        if auto_mask { live(3, s.skin).clamp(0.0, 1.0) } else { 0.0 },
    );
    map.set_u32(c"DLSSNR.UseAutoMask", u32::from(auto_mask));
}

/// No interface, alpha, backbuffer or mask inputs, and empty regions for them; UI correction on.
fn clear_interface_inputs(map: &Map) {
    map.set_u32(c"DLSSNR.UICorrection", 1);
    for name in [c"DLSSNR.ControlMask", c"DLSSNR.UI", c"DLSSNR.UIAlpha", c"DLSSNR.Backbuffer"] {
        map.set_resource(name, std::ptr::null_mut());
    }
    for name in [
        c"DLSSNR.UISubrectBaseX",
        c"DLSSNR.UISubrectBaseY",
        c"DLSSNR.UISubrectWidth",
        c"DLSSNR.UISubrectHeight",
        c"DLSSNR.UIAlphaSubrectBaseX",
        c"DLSSNR.UIAlphaSubrectBaseY",
        c"DLSSNR.UIAlphaSubrectWidth",
        c"DLSSNR.UIAlphaSubrectHeight",
        c"DLSSNR.BackbufferSubrectBaseX",
        c"DLSSNR.BackbufferSubrectBaseY",
        c"DLSSNR.BackbufferSubrectWidth",
        c"DLSSNR.BackbufferSubrectHeight",
    ] {
        map.set_u32(name, 0);
    }
}

fn make(ngx: &Ngx, s: &Settings, list: *mut c_void, output: [u32; 2]) -> Option<Feature> {
    let caps = query_capabilities(ngx);
    if let Some(reason) = capability_block_reason(caps, s.feature.is_some()) {
        give_up(reason);
        return None;
    }
    let tries = feature_candidates(FEATURE.load(Relaxed), s.feature, caps.latewarp_available);
    let mut last = 0;
    for feature in tries {
        let mut params = std::ptr::null_mut();
        // SAFETY: NGX parameter map allocation under NGX lock.
        let result = unsafe { (ngx.allocate)(&mut params) };
        if !succeeded(result) || params.is_null() {
            give_up(format!("NGX parameter map allocation failed ({})", result_text(result)));
            return None;
        }
        let map = Map { params, layout: ngx.layout };
        // What the model reads at creation, as VODKA's openNR sets it (GPL-3.0-or-later): unsigned
        // integers throughout, its size, its tuning, UI correction on and no interface or mask inputs.
        map.set_u32(c"DLSSNR.Enabled", 1);
        map.set_u32(c"DLSSNR.Width", output[0]);
        map.set_u32(c"DLSSNR.Height", output[1]);
        map.set_u32(c"CreationNodeMask", 1);
        map.set_u32(c"VisibilityNodeMask", 1);
        map.set_u32(c"DLSSNR.Hint.Render.Preset", s.preset as u32);
        set_tuning(&map, s, |_, v| v, s.auto_mask);
        map.set_f32(c"DLSSNR.ScalingRatio", s.scale);
        clear_interface_inputs(&map);
        let mut handle = std::ptr::null_mut();
        // SAFETY: open host list, valid parameter map, and out pointer under NGX lock.
        let result = unsafe { (ngx.create)(list, feature as i32, params, &mut handle) };
        if succeeded(result) && !handle.is_null() {
            if FEATURE.swap(feature, Relaxed) != feature {
                tracing::info!(
                    feature,
                    output = format_args!("{}x{}", output[0], output[1]),
                    "DLSS 5 neural rendering: feature created"
                );
            }
            return Some(Feature { handle: handle as usize, params: params as usize, output });
        }
        last = result;
        // SAFETY: parameter map from `allocate`.
        unsafe { (ngx.destroy)(params) };
    }
    give_up(format!(
        "NGX refused DLSS-NR feature creation (last {}); check GPU/driver support and {DLL_NAME} build ({})",
        result_text(last),
        s.build
    ));
    None
}

/// Our own lists, the textures they write and the feature, for DLSS 5 at the present.
struct Present {
    fence: ID3D12Fence,
    sent: u64,
    lists: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList, u64)>,
    /// What each sent list names, kept until it has run.
    holds: std::collections::VecDeque<(u64, Box<dyn std::any::Any + Send>)>,
    /// The picture as shown, copied for the model to read.
    color: Option<ID3D12Resource>,
    /// What the model writes: shown in place of the title's picture.
    out: Option<Arc<HostTexture>>,
    made_for: Option<(u32, u32, DXGI_FORMAT)>,
    feature: Option<Arc<Feature>>,
    last_serial: u64,
}

static PRESENT: Mutex<Option<Present>> = Mutex::new(None);

impl Present {
    fn new(host: &Host) -> Option<Present> {
        // SAFETY: plain object creation.
        let fence = unsafe { host.device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) }.ok()?;
        Some(Present {
            fence,
            sent: 0,
            lists: Vec::new(),
            holds: std::collections::VecDeque::new(),
            color: None,
            out: None,
            made_for: None,
            feature: None,
            last_serial: 0,
        })
    }

    fn finished(&self) -> u64 {
        // SAFETY: our fence.
        unsafe { self.fence.GetCompletedValue() }
    }

    /// Lets go of what lists that have run named.
    fn reap(&mut self) -> u64 {
        let done = self.finished();
        while self.holds.front().is_some_and(|(n, _)| *n <= done) {
            self.holds.pop_front();
        }
        done
    }

    /// What lists still to run name goes to the host's retirement, which keeps it past them.
    fn retire_all(&mut self) {
        for (_, hold) in self.holds.drain(..) {
            crate::host::retire(hold);
        }
        if let Some(c) = self.color.take() {
            crate::host::retire(c);
        }
        if let Some(o) = self.out.take() {
            crate::host::retire(o);
        }
        if let Some(f) = self.feature.take() {
            crate::host::retire(f);
        }
        self.made_for = None;
    }
}

fn own_texture(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT, flags: D3D12_RESOURCE_FLAGS) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Alignment: 0,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: flags,
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain committed texture creation in COMMON state.
    let result = unsafe {
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made)
    };
    match (result, made) {
        (Ok(()), Some(t)) => {
            crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &t);
            crate::residency::set_resource(device, &t, crate::residency::Priority::Critical);
            Some(t)
        }
        (result, _) => {
            give_up(format!("texture allocation failed ({}x{} format {}: {result:?})", size[0], size[1], format.0));
            None
        }
    }
}

/// DLSS 5 neural rendering on the title's finished picture, at its present (as VODKA's openNR
/// runs it, GPL-3.0-or-later): the model is shown the display-encoded 8-bit picture it was
/// trained on, with the frame's depth and motion vectors (`crate::dlssfg::peek_for_nr`), and
/// what it gives is shown in place of the picture. The title keeps its own picture and history.
/// `None` shows the picture as it is.
pub(crate) fn present(host: &Host, shown: &HostTexture) -> Option<Arc<HostTexture>> {
    if !on() || GIVEN_UP.get().is_some() {
        return None;
    }
    let s = settings()?;
    let ngx = crate::dlss::ngx()?;
    if ngx_dir().is_none() {
        give_up(format!(
            "{DLL_NAME} not found (expected in LARP_DLSS_NR_PATH, LARP_DLSS_NR_DIR, bin\\dlssnr\\{}, bin\\dlssnr, LARP_DLSS_PATH or bin\\dlss)",
            probed_builds(s).join(", bin\\dlssnr\\")
        ));
        return None;
    }
    // SAFETY: a live resource.
    let desc = unsafe { shown.texture.GetDesc() };
    let plain = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.DepthOrArraySize == 1
        && desc.SampleDesc.Count == 1
        && matches!(
            desc.Format,
            windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM
                | windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM
        );
    if !plain || crate::hdr::hdr_active() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                format = desc.Format.0,
                hdr = crate::hdr::hdr_active(),
                "DLSS 5 neural rendering: not applied to this picture (it needs a plain 8-bit SDR picture; HDR is not \
                 supported yet); frames are shown as they are (said once)"
            );
        }
        return None;
    }
    let inputs = crate::dlssfg::peek_for_nr()?;
    let size = [desc.Width as u32, desc.Height];
    let mut slot = PRESENT.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        *slot = Present::new(host);
    }
    let p = slot.as_mut()?;
    let finished = p.reap();
    // The same frame presented again (no new dispatch): shown as the model last gave it.
    if inputs.serial == p.last_serial && p.made_for == Some((size[0], size[1], desc.Format)) {
        return p.out.clone();
    }
    if p.made_for != Some((size[0], size[1], desc.Format)) {
        p.retire_all();
        let color = own_texture(&host.device, size, desc.Format, D3D12_RESOURCE_FLAG_NONE)?;
        let out = own_texture(&host.device, size, desc.Format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)?;
        p.color = Some(color);
        p.out = Some(Arc::new(HostTexture::own(out, D3D12_RESOURCE_STATE_COMMON.0 as u32)));
        p.made_for = Some((size[0], size[1], desc.Format));
    }
    let (Some(color), Some(out)) = (p.color.clone(), p.out.clone()) else { return None };
    let index = match p.lists.iter().position(|l| l.2 <= finished) {
        Some(i) => i,
        None => {
            // SAFETY: plain object creation.
            let made = unsafe {
                (|| -> windows::core::Result<_> {
                    let allocator: ID3D12CommandAllocator =
                        host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                    let list: ID3D12GraphicsCommandList =
                        host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                    list.Close()?;
                    Ok((allocator, list, 0u64))
                })()
            };
            match made {
                Ok(l) => {
                    p.lists.push(l);
                    p.lists.len() - 1
                }
                Err(e) => {
                    give_up(format!("no command list ({e})"));
                    return None;
                }
            }
        }
    };
    let (allocator, list) = (p.lists[index].0.clone(), p.lists[index].1.clone());
    // SAFETY: the list's last run has finished.
    if unsafe { allocator.Reset().and_then(|()| list.Reset(&allocator, None)) }.is_err() {
        return None;
    }
    let raw = list.as_raw();
    let mut fresh = None;
    if p.feature.is_none() {
        let made = {
            let _held = crate::dlss::lock();
            make(ngx, s, raw, size)
        };
        let Some(made) = made else {
            // SAFETY: an open list.
            let _ = unsafe { list.Close() };
            return None;
        };
        let made = Arc::new(made);
        p.feature = Some(made.clone());
        fresh = Some(made);
    }
    let feature = p.feature.clone()?;
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed pointer not released by D3D12_TEXTURE_COPY_LOCATION.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let (shown_there, shown_back) = crate::barriers::bracket(shown, ACCESS_COPY_SOURCE);
    let result = {
        let _held = crate::dlss::lock();
        // SAFETY: an open list; every resource it names is kept until it has run.
        unsafe {
            crate::barriers::record_textures(&list, &shown_there);
            list.ResourceBarrier(&[crate::host::transition(&color, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]);
            list.CopyTextureRegion(&location(&color), 0, 0, 0, &location(&shown.texture), None);
            crate::barriers::record_textures(&list, &shown_back);
            list.ResourceBarrier(&[
                crate::host::transition(&color, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
                crate::host::transition(&out.texture, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
            ]);
        }
        let map = Map { params: feature.params as *mut Params, layout: ngx.layout };
        map.set_resource(c"DLSSNR.Color", color.as_raw());
        map.set_resource(c"DLSSNR.Output", out.texture.as_raw());
        map.set_resource(c"DLSSNR.MVec", inputs.vectors.as_raw());
        map.set_resource(c"DLSSNR.Depth", inputs.depth.as_raw());
        let extent = |t: &ID3D12Resource| {
            // SAFETY: a live resource.
            let d = unsafe { t.GetDesc() };
            [d.Width as u32, d.Height]
        };
        let fit = |want: [u32; 2], have: [u32; 2]| {
            if want[0] == 0 || want[1] == 0 { have } else { [want[0].min(have[0]), want[1].min(have[1])] }
        };
        let depth = fit(inputs.render, extent(&inputs.depth));
        let vectors = fit(inputs.vectors_size, extent(&inputs.vectors));
        for (name, [w, h]) in [("Color", size), ("Output", size), ("MVec", vectors), ("Depth", depth)] {
            let key = |part: &str| std::ffi::CString::new(format!("DLSSNR.{name}Subrect{part}")).unwrap_or_default();
            map.set_u32(&key("BaseX"), 0);
            map.set_u32(&key("BaseY"), 0);
            map.set_u32(&key("Width"), w);
            map.set_u32(&key("Height"), h);
        }
        let scale = |v: f32| if v == 0.0 { 1.0 } else { v };
        map.set_f32(c"DLSSNR.MVecScaleX", scale(inputs.vectors_scale[0]));
        map.set_f32(c"DLSSNR.MVecScaleY", scale(inputs.vectors_scale[1]));
        map.set_u32(c"DLSSNR.Enabled", 1);
        map.set_u32(c"DLSSNR.Width", size[0]);
        map.set_u32(c"DLSSNR.Height", size[1]);
        map.set_u32(c"DLSSNR.DepthInverted", u32::from(inputs.depth_inverted));
        map.set_u32(c"DLSSNR.Reset", u32::from(inputs.reset || fresh.is_some()));
        let auto_mask = live(5, if s.auto_mask { 1.0 } else { 0.0 }) >= 0.5;
        set_tuning(&map, s, live, auto_mask);
        map.set_f32(c"DLSSNR.ScalingRatio", s.scale);
        // SAFETY: an open list, a live feature and its parameter map, under the NGX lock.
        unsafe { (ngx.evaluate)(raw, feature.handle as *const c_void, map.params, std::ptr::null()) }
    };
    // SAFETY: an open list.
    let closed = unsafe {
        list.ResourceBarrier(&[
            crate::host::transition(&out.texture, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON),
            crate::host::transition(&color, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COMMON),
        ]);
        list.Close()
    };
    if closed.is_err() {
        return None;
    }
    let next = p.sent + 1;
    match host.with_graphics_queue(|| host.run_own(&list, &p.fence, next)) {
        crate::host::OwnRun::Submitted => {}
        _ => {
            give_up("its list did not run".to_owned());
            return None;
        }
    }
    p.sent = next;
    p.lists[index].2 = next;
    p.last_serial = inputs.serial;
    p.holds.push_back((next, Box::new((inputs.hold, feature, color, out.clone()))));
    if !succeeded(result) {
        give_up(format!("evaluation failed ({})", result_text(result)));
        return None;
    }
    let n = RUNS.fetch_add(1, Relaxed);
    if n == 0 {
        tracing::info!(
            picture = format_args!("{}x{} format {}", size[0], size[1], desc.Format.0),
            render = format_args!("{}x{}", inputs.render[0], inputs.render[1]),
            "DLSS 5 neural rendering: first frame evaluated (on the finished picture, at present)"
        );
    }
    Some(out)
}

/// Retires the DLSS 5 feature and textures once in-flight lists finish
/// (called when the last upscaler context is destroyed).
pub(crate) fn clear() {
    if let Some(mut p) = PRESENT.lock().unwrap_or_else(|e| e.into_inner()).take() {
        p.retire_all();
        crate::host::retire(p);
    }
}

/// Status string for diagnostics and settings UI.
pub fn status() -> String {
    if !wanted() {
        return "Off (experimental): enable DLSS 5 Neural Rendering to use.".to_owned();
    }
    match GIVEN_UP.get() {
        Some(why) => format!("DLSS 5 neural rendering is off: {why}."),
        None if RUNS.load(Relaxed) > 0 => "DLSS 5 neural rendering active.".to_owned(),
        None => "DLSS 5 neural rendering armed; waiting for first DLSS frame.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_opt_in_and_option_parsing() {
        assert!(!parse_enabled(None));
        assert!(!parse_enabled(Some("")));
        assert!(!parse_enabled(Some("0")));
        assert!(!parse_enabled(Some("off")));
        assert!(!parse_enabled(Some("false")));
        for v in ["1", "on", "ON", "true", "True", "yes"] {
            assert!(parse_enabled(Some(v)), "{v}");
        }
        assert_eq!(parse_preset(None), 2);
        assert_eq!(parse_preset(Some("b")), 2);
        assert_eq!(parse_preset(Some("A")), 1);
        assert_eq!(parse_preset(Some("1")), 1);
        assert_eq!(parse_model(None), 2);
        assert_eq!(parse_model(Some("a")), 0);
        assert_eq!(parse_model(Some("B")), 1);
        assert_eq!(parse_model(Some("c")), 2);
        assert_eq!(parse_model(Some("0")), 0);
        assert_eq!(parse_model(Some("9")), 2);
        assert!(parse_auto_mask(None));
        assert!(parse_auto_mask(Some("on")));
        assert!(parse_auto_mask(Some("1")));
        assert!(!parse_auto_mask(Some("off")));
        assert!(!parse_auto_mask(Some("0")));
        assert_eq!(resolve_build(None, crate::mfg::Arch::Ada), "fp16");
        assert_eq!(resolve_build(None, crate::mfg::Arch::AmpereTuring), "fp16");
        assert_eq!(resolve_build(Some(""), crate::mfg::Arch::Ada), "fp16");
        assert_eq!(resolve_build(None, crate::mfg::Arch::Blackwell), "standard");
        assert_eq!(resolve_build(None, crate::mfg::Arch::Other), "standard");
        assert_eq!(resolve_build(Some("standard"), crate::mfg::Arch::Ada), "standard");
        assert_eq!(resolve_build(Some("FP16"), crate::mfg::Arch::Blackwell), "fp16");
        assert_eq!(resolve_build(Some(" fp8 "), crate::mfg::Arch::Ada), "fp8");
        assert_eq!(resolve_build(Some("int4"), crate::mfg::Arch::Ada), "standard");
    }

    #[test]
    fn an_unset_build_also_looks_in_the_fp16_folder_on_cards_before_blackwell() {
        assert!(!build_named(None));
        assert!(!build_named(Some("")));
        assert!(!build_named(Some("  ")));
        assert!(!build_named(Some("auto")));
        assert!(!build_named(Some("default")));
        assert_eq!(build_folders("standard", false, false), ["standard", "fp16"]);
        assert_eq!(build_folders("fp16", false, false), ["fp16", "standard"]);
    }

    #[test]
    fn a_blackwell_card_or_a_named_build_looks_in_its_own_folder_only() {
        assert_eq!(build_folders("standard", false, true), ["standard"]);
        assert!(build_named(Some("standard")));
        assert!(build_named(Some("FP16")));
        assert_eq!(build_folders("standard", true, false), ["standard"]);
        assert_eq!(build_folders("standard", true, true), ["standard"]);
        assert_eq!(build_folders("fp16", true, false), ["fp16"]);
        assert_eq!(build_folders("fp16", true, true), ["fp16"]);
    }

    #[test]
    fn the_fp16_only_install_is_found_when_no_build_is_named_and_not_when_standard_is() {
        let root = std::env::temp_dir().join(format!("larp-nr-fp16-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fp16 = root.join("dlssnr").join("fp16");
        std::fs::create_dir_all(&fp16).unwrap();
        std::fs::write(fp16.join(DLL_NAME), b"stub").unwrap();
        let unset_before_blackwell = build_folders("standard", false, false);
        assert_eq!(find_dll_dir(None, None, Some(&root), &unset_before_blackwell), Some(fp16.clone()));
        assert_eq!(find_dll_dir(None, None, Some(&root), &build_folders("standard", true, false)), None);
        assert_eq!(find_dll_dir(None, None, Some(&root), &build_folders("standard", false, true)), None);

        let standard = root.join("dlssnr").join("standard");
        std::fs::create_dir_all(&standard).unwrap();
        std::fs::write(standard.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &unset_before_blackwell), Some(standard));
        let _ = std::fs::remove_dir_all(&root);
    }


    #[test]
    fn the_launcher_nr_folder_and_fp8_build_are_found() {
        let os = |v: &str| Some(std::ffi::OsString::from(v));
        assert_eq!(explicit_dir(os("a"), os("b")), Some(PathBuf::from("a")));
        assert_eq!(explicit_dir(os(""), os("b")), Some(PathBuf::from("b")));
        assert_eq!(explicit_dir(None, os("b")), Some(PathBuf::from("b")));
        assert_eq!(explicit_dir(None, os("")), None);

        let root = std::env::temp_dir().join(format!("larp-nr-fp8-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fp8 = root.join("dlssnr").join("fp8");
        std::fs::create_dir_all(&fp8).unwrap();
        std::fs::write(fp8.join(DLL_NAME), b"stub").unwrap();
        let build = resolve_build(Some("fp8"), crate::mfg::Arch::Blackwell);
        let folders = build_folders(&build, build_named(Some("fp8")), true);
        assert_eq!(folders, ["fp8", "standard"]);
        assert_eq!(find_dll_dir(None, None, Some(&root), &folders), Some(fp8.clone()));
        let launcher = explicit_dir(None, Some(fp8.clone().into_os_string()));
        assert_eq!(find_dll_dir(launcher.as_deref(), None, None, &folders), Some(fp8));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn feature_probing_avoids_latewarp_collision() {
        assert_eq!(feature_candidates(0, None, true), vec![18, 14, 16, 17]);
        assert_eq!(feature_candidates(0, None, false), vec![18, 14, 16, 17, 15]);
        assert_eq!(feature_candidates(0, Some(16), true), vec![16]);
        assert_eq!(feature_candidates(17, None, true), vec![17]);
    }

    #[test]
    fn capabilities_block_missing_driver_or_unavailable_feature() {
        let ok = Capabilities {
            available: Some(1),
            needs_newer_driver: Some(0),
            init_result: Some(1),
            latewarp_available: false,
        };
        assert_eq!(capability_block_reason(ok, false), None);

        let old_drv = Capabilities {
            available: Some(1),
            needs_newer_driver: Some(1),
            init_result: None,
            latewarp_available: false,
        };
        assert!(capability_block_reason(old_drv, false).unwrap().contains("driver"));

        let unavail = Capabilities {
            available: Some(0),
            needs_newer_driver: Some(0),
            init_result: Some(-1160773621),
            latewarp_available: false,
        };
        assert!(capability_block_reason(unavail, false).unwrap().contains("unavailable"));

        let unreported = Capabilities::default();
        assert!(capability_block_reason(unreported, false).unwrap().contains("does not report"));
        assert_eq!(capability_block_reason(unreported, true), None);
    }

    #[test]
    fn dll_discovery_prefers_build_folder_and_handles_missing_cleanly() {
        let root = std::env::temp_dir().join(format!(
            "larp-nr-test-{}-{}",
            std::process::id(),
            RUNS.load(Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), None);

        let dlss = root.join("dlss");
        std::fs::create_dir_all(&dlss).unwrap();
        std::fs::write(dlss.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), Some(dlss.clone()));

        let fp16 = root.join("dlssnr").join("fp16");
        std::fs::create_dir_all(&fp16).unwrap();
        std::fs::write(fp16.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["fp16"]), Some(fp16.clone()));
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), Some(dlss));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn live_override_roundtrip_and_reset() {
        ask(0, Some(0.42));
        assert!((live(0, 0.09) - 0.42).abs() < 1e-6);
        ask(0, Some(f64::NAN));
        assert!((live(0, 0.09) - 0.09).abs() < 1e-6);
        ask(0, None);
        assert!((live(0, 0.09) - 0.09).abs() < 1e-6);
    }

    #[test]
    fn clear_is_idempotent_with_nothing_made() {
        assert!(PRESENT.lock().unwrap_or_else(|e| e.into_inner()).is_none());
        clear();
        clear();
        assert!(PRESENT.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    }
}
