Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms
try {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class LarpTaskbarIcon {
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    public static extern int SetCurrentProcessExplicitAppUserModelID(string AppID);
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr LoadImage(IntPtr hInst, string lpszName, uint uType, int cxDesired, int cyDesired, uint fuLoad);
    [DllImport("user32.dll")]
    public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
}
"@ -ErrorAction SilentlyContinue
    [void][LarpTaskbarIcon]::SetCurrentProcessExplicitAppUserModelID("LarpSandwich.Launcher")
} catch {}

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = if ($env:LARPSANDWICH_ROOT -and (Test-Path $env:LARPSANDWICH_ROOT)) { $env:LARPSANDWICH_ROOT } elseif ((Split-Path -Leaf $ScriptDir) -ieq "launcher") { Split-Path -Parent $ScriptDir } else { $ScriptDir }
$Bin = Join-Path $Root "bin"
$SettingsPath = Join-Path $Root "launcher-settings.json"
$GameDirFile = Join-Path $Root "game-dir.txt"
$HdrPeakOptions  = @("Auto", "400", "600", "800", "1000", "1500", "2000", "4000")
$HdrPaperOptions = @("Auto", "80", "100", "150", "203", "250", "300", "400")
$ResolutionOptions = @("1920x1080", "2560x1440", "3440x1440", "3840x2160")

function Get-NativeResolution {
    try {
        $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $res = "$($b.Width)x$($b.Height)"
        if ($res -in @("1920x1080", "2560x1440", "3440x1440", "3840x2160")) { return $res }
        if ($b.Width -ge 3840 -or $b.Height -ge 2160) { return "3840x2160" }
        if ($b.Width -ge 3440) { return "3440x1440" }
        if ($b.Width -ge 2560 -or $b.Height -ge 1440) { return "2560x1440" }
        return "1920x1080"
    } catch {
        return "1920x1080"
    }
}

function Get-DetectedVramMb {
    try {
        $qw = (Get-ItemProperty "HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*" -Name "HardwareInformation.qwMemorySize" -ErrorAction SilentlyContinue |
            Where-Object { $_."HardwareInformation.qwMemorySize" -gt 0 } |
            Sort-Object "HardwareInformation.qwMemorySize" -Descending |
            Select-Object -First 1)."HardwareInformation.qwMemorySize"
        if ($qw -gt 0) { return [int]($qw / 1MB) }
    } catch {}
    return 0
}

function Get-RecommendedCardBudget {
    try {
        $qw = (Get-ItemProperty "HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*" -Name "HardwareInformation.qwMemorySize" -ErrorAction SilentlyContinue |
            Where-Object { $_."HardwareInformation.qwMemorySize" -gt 0 } |
            Sort-Object "HardwareInformation.qwMemorySize" -Descending |
            Select-Object -First 1)."HardwareInformation.qwMemorySize"
        if ($qw -gt 0) {
            $gb = [math]::Round($qw / 1GB)
            if ($gb -le 6)  { return 5200 }
            if ($gb -le 8)  { return 6800 }
            if ($gb -le 10) { return 8200 }
            if ($gb -le 12) { return 9600 }
            if ($gb -le 16) { return 12800 }
            if ($gb -le 20) { return 16000 }
            return 20000
        }
    } catch {}
    return 8000
}

function Get-RecommendedWorkers {
    try {
        return [Math]::Max(4, [Math]::Min(12, [int]([Environment]::ProcessorCount / 2)))
    } catch {
        return 6
    }
}

# VRAM Target slider range: up to the detected card's memory minus ~1 GB for Windows and other apps
# (at least 10700 so the old range still fits; at most 32000).
$script:VramMb = Get-DetectedVramMb
$CardBudgetMax = if ($script:VramMb -gt 0) { [int]([Math]::Min(32000, [Math]::Max(10700, [Math]::Floor(($script:VramMb - 1000) / 100) * 100))) } else { 24000 }

# The preset a new install starts on, by the card's memory: Optimized's ultra texture streaming
# overflows 8 GB cards indoors (a 3070 went from ~24 to ~7 fps entering an interior).
function Get-DefaultPreset {
    if ($script:VramMb -gt 0 -and $script:VramMb -le 6656) { return "Low" }
    if ($script:VramMb -gt 0 -and $script:VramMb -le 8704) { return "Medium" }
    # (local) Cards of 12 GB and up start on the PS5 Pro preset (Ultra+ reflections), what this fork is tuned on.
    if ($script:VramMb -ge 11264) { return "PS5 Pro" }
    return "Optimized"
}

# The graphics presets, lowest to highest (PS5 Pro last, outside the ladder): every value each one sets.
# Launcher rows by key; Ini: the game's settings.ini keys the launcher has no row for (unset = the game's own);
# Env: runtime options; StreamBudget: --stream-budget in MB (0: none); VramGb: card memory it is sized for at 1440p.
# Each step up never lowers a value of the step below. Descriptions are built from these values (Get-PresetDescription).
$GfxPresets = [ordered]@{
    "Potato" = @{
        Title = "POTATO — LOWEST SETTINGS, MOST FPS"
        Intro = "For older and entry-level RTX cards: the most frames and the least memory, with lighting kept free of flicker."
        VramGb = 6; StreamBudget = 0
        Console = "series-s"; Dlss5Mode = "Off"; DlssPreset = "K"; GfxBvh = "low"; GfxDecals = "low"; GfxDirShadows = "low"
        GfxGi = "medium"; GfxGrassLod = "0.25"; GfxGrassShadows = "low"; GfxImposters = "low"; GfxLighting = "medium"
        GfxLocalShadows = "low"; GfxLodScale = "0.25"; GfxMirrors = "low"; GfxParticles = "low"; GfxPartShadows = "off"
        GfxPom = "low"; GfxReflections = "low"; GfxRtDirShadows = "low"; GfxRtLocalShadows = "low"; GfxSoftShadows = "low"; GfxSss = "low"
        GfxTessellation = "low"; GfxTexStreaming = "low"; GfxTrees = "low"; GfxTreeTess = "off"; GfxVolumetrics = "low"
        GfxWaterQuality = "low"; GfxWaterTess = "low"; GfxWaterWaves = "low"; RayReconstruction = "Off"; UpscalerScale = "performance"
        Ini = @{ texture_detail = "2 levels down"; tex_lod_scale_global = "0.25"; ped_max_texture_quality = "low"; ped_prop_max_texture_quality = "low"; vehicle_max_texture_quality = "low"; vehicle_hd_count = "0"; weapon_max_texture_quality = "low"; volumetrics_lighting_quality = "low"; volumetrics_raymarch_resolution_unclamped = "off"; water_lighting_quality = "low"; water_simulation_quality = "low"; water_reflection_ssr = "off"; shadow_alpha_shadow_quality = "low"; shadow_alpha_tinted_shadows = "off"; ssro_sample_count = "1"; water_reflection_res_x = "256"; water_reflection_res_y = "128"; shadow_long_shadows = "off"; directional_screen_space_shadow_quality = "0"; world_height_shadow_quality = "0"; fur_display_quality = "low"; hair_gpu_memory_budget = "low"; hair_simulation_quality = "low"; deepsurface_quality = "low"; alpha_transmission = "low"; map_msaa = "off"; timecycle_quality = "low"; rt_lod_light_shadows = "off"; texture_quality = "low"; async_compute_enabled = "on"; damage_models_enabled = "off"; decoration_resolution_shift = "3"; lens_flares_screen_res_div_exponent = "4"; small_cull_threshold = "4"; max_tex_upgrades_per_frame = "2"; graphics_quality_preset = "0"; desired_fps = "60" }
        Env = @{ LARP_DSP_CONVOLVE = "dry"; LARP_CROWD_DENSITY = "0.25"; LARP_TRAFFIC_DENSITY = "0.25" }
    }
    "Low" = @{
        Title = "LOW — BUILT FOR 6 GB CARDS"
        Intro = "Stays under a 6 GB card's memory without blurry textures, reflection speckles or flickering light. Picked automatically on 6 GB cards."
        VramGb = 6; StreamBudget = 2560
        CardBudget = 5200; Console = "series-s"; Dlss5Mode = "Off"; DlssPreset = "K"; GfxBvh = "low"
        GfxDecals = "low"; GfxDirShadows = "low"; GfxGi = "medium"; GfxGrassLod = "0.25"; GfxGrassShadows = "low"
        GfxImposters = "low"; GfxLighting = "medium"; GfxLocalShadows = "low"; GfxLodScale = "0.25"; GfxMirrors = "low"
        GfxParticles = "low"; GfxPartShadows = "off"; GfxPom = "low"; GfxReflections = "low"; GfxRtDirShadows = "low"; GfxRtLocalShadows = "low"
        GfxSoftShadows = "low"; GfxSss = "low"; GfxTessellation = "low"; GfxTexStreaming = "medium"; GfxTrees = "low"
        GfxTreeTess = "off"; GfxVolumetrics = "low"; GfxWaterQuality = "low"; GfxWaterTess = "low"; GfxWaterWaves = "low"
        RayReconstruction = "Off"; UpscalerScale = "performance"
        Ini = @{ texture_detail = "1 level down"; tex_lod_scale_global = "0.5"; ped_max_texture_quality = "low"; ped_prop_max_texture_quality = "low"; vehicle_max_texture_quality = "medium"; vehicle_hd_count = "0"; weapon_max_texture_quality = "low"; volumetrics_lighting_quality = "low"; volumetrics_raymarch_resolution_unclamped = "off"; water_lighting_quality = "low"; water_simulation_quality = "low"; water_reflection_ssr = "off"; shadow_alpha_shadow_quality = "low"; shadow_alpha_tinted_shadows = "off"; ssro_sample_count = "1"; water_reflection_res_x = "256"; water_reflection_res_y = "128"; shadow_long_shadows = "off"; directional_screen_space_shadow_quality = "0"; world_height_shadow_quality = "0"; fur_display_quality = "low"; hair_gpu_memory_budget = "low"; hair_simulation_quality = "low"; deepsurface_quality = "low"; alpha_transmission = "low"; map_msaa = "off"; timecycle_quality = "low"; rt_lod_light_shadows = "off"; texture_quality = "low"; async_compute_enabled = "on"; damage_models_enabled = "off"; decoration_resolution_shift = "3"; lens_flares_screen_res_div_exponent = "4"; small_cull_threshold = "4"; max_tex_upgrades_per_frame = "10"; graphics_quality_preset = "0"; desired_fps = "60" }
        Env = @{ LARP_DSP_CONVOLVE = "dry"; LARP_CROWD_DENSITY = "0.25"; LARP_TRAFFIC_DENSITY = "0.25" }
    }
    "Medium" = @{
        Title = "MEDIUM — BUILT FOR 8 GB CARDS"
        Intro = "The most detail an 8 GB card can hold while leaving room for Windows, Discord and a browser. Picked automatically on 8 GB cards."
        VramGb = 8; StreamBudget = 3584
        CardBudget = 6800; Console = "series-s"; Dlss5Mode = "Off"; DlssPreset = "K"; GfxBvh = "high"
        GfxDecals = "high"; GfxDirShadows = "medium"; GfxGi = "high"; GfxGrassLod = "default"; GfxGrassShadows = "high"
        GfxImposters = "default"; GfxLighting = "high"; GfxLocalShadows = "low"; GfxLodScale = "default"; GfxMirrors = "medium"
        GfxParticles = "medium"; GfxPartShadows = "off"; GfxPom = "high"; GfxReflections = "high"; GfxRtDirShadows = "low"; GfxRtLocalShadows = "default"
        GfxSoftShadows = "low"; GfxSss = "high"; GfxTessellation = "medium"; GfxTexStreaming = "medium"; GfxTrees = "default"
        GfxTreeTess = "off"; GfxVolumetrics = "medium"; GfxWaterQuality = "medium"; GfxWaterTess = "default"; GfxWaterWaves = "high"
        RayReconstruction = "On"; UpscalerScale = "balanced"
        Ini = @{ ped_max_texture_quality = "high"; ped_prop_max_texture_quality = "medium"; vehicle_max_texture_quality = "high"; vehicle_hd_count = "2"; weapon_max_texture_quality = "medium"; volumetrics_lighting_quality = "medium"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_shadow_quality = "high"; shadow_alpha_tinted_shadows = "on"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; fur_display_quality = "high"; hair_gpu_memory_budget = "medium"; hair_simulation_quality = "medium"; deepsurface_quality = "high"; texture_quality = "high" }
        Env = @{ LARP_CROWD_DENSITY = "0.75"; LARP_TRAFFIC_DENSITY = "0.75" }
    }
    "Optimized" = @{
        Title = "OPTIMIZED — RECOMMENDED"
        Intro = "The best balance of looks and frame rate: the console's own lighting with sharper sun shadows, textures and distant detail. The default on cards above 8 GB."
        VramGb = 10; StreamBudget = 0
        Console = "series-x"; Dlss5Mode = "Off"; DlssPreset = "default"; GfxBvh = "high"; GfxDecals = "high"; GfxDirShadows = "medium"
        GfxGi = "default"; GfxGrassLod = "default"; GfxGrassShadows = "high"; GfxImposters = "high"; GfxLighting = "default"
        GfxLocalShadows = "low"; GfxLodScale = "default"; GfxMirrors = "default"; GfxParticles = "default"; GfxPartShadows = "default"
        GfxPom = "high"; GfxReflections = "high"; GfxRtDirShadows = "medium"; GfxRtLocalShadows = "default"; GfxSoftShadows = "low"; GfxSss = "high"
        GfxTessellation = "default"; GfxTexStreaming = "ultra"; GfxTrees = "default"; GfxTreeTess = "off"; GfxVolumetrics = "medium"
        GfxWaterQuality = "default"; GfxWaterTess = "default"; GfxWaterWaves = "high"; RayReconstruction = "On"; UpscalerScale = "quality"
        Ini = @{ volumetrics_lighting_quality = "medium"; shadow_alpha_shadow_quality = "high"; water_reflection_res_x = "1024"; water_reflection_res_y = "512"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; fur_display_quality = "high"; ped_max_texture_quality = "high"; vehicle_max_texture_quality = "high"; vehicle_hd_count = "2"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_tinted_shadows = "on"; deepsurface_quality = "high"; texture_quality = "high" }
        Env = @{  }
    }
    "High" = @{
        Title = "HIGH — SHARPER RAY-TRACED SHADOWS"
        Intro = "Optimized with ray-traced sun shadows at High (leaves and hair included, from Fidelity's shadow shaders), ray-traced local light shadows, and higher shadow maps."
        VramGb = 12; StreamBudget = 0
        CardBudget = 10500; Console = "series-x"; Dlss5Mode = "Off"; DlssPreset = "default"; GfxBvh = "high"; GfxDecals = "high"
        GfxDirShadows = "high"; GfxGi = "default"; GfxGrassLod = "default"; GfxGrassShadows = "high"; GfxImposters = "high"
        GfxLighting = "default"; GfxLocalShadows = "high"; GfxLodScale = "default"; GfxMirrors = "default"; GfxParticles = "default"
        GfxPartShadows = "default"; GfxPom = "high"; GfxReflections = "high"; GfxRtDirShadows = "high"; GfxRtLocalShadows = "medium"; GfxSoftShadows = "high"
        GfxSss = "high"; GfxTessellation = "default"; GfxTexStreaming = "ultra"; GfxTrees = "default"; GfxTreeTess = "off"
        GfxVolumetrics = "medium"; GfxWaterQuality = "default"; GfxWaterTess = "default"; GfxWaterWaves = "high"; RayReconstruction = "On"; UpscalerScale = "quality"
        Ini = @{ volumetrics_lighting_quality = "medium"; shadow_alpha_shadow_quality = "high"; water_reflection_res_x = "1024"; water_reflection_res_y = "512"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; fur_display_quality = "high"; ped_max_texture_quality = "high"; vehicle_max_texture_quality = "high"; vehicle_hd_count = "2"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_tinted_shadows = "on"; deepsurface_quality = "high"; texture_quality = "high" }
        Env = @{  }
    }
    "Ultra" = @{
        Title = "ULTRA — FOR HIGH-END CARDS"
        Intro = "Higher GI, lighting, shadows, mirrors and draw distance, with sharper character and vehicle textures."
        VramGb = 12; StreamBudget = 0
        Console = "series-x"; Dlss5Mode = "Off"; DlssPreset = "default"; GfxBvh = "high"; GfxDecals = "high"; GfxDirShadows = "high"
        GfxGi = "high"; GfxGrassLod = "default"; GfxGrassShadows = "high"; GfxImposters = "ultra"; GfxLighting = "high"; GfxLocalShadows = "high"
        GfxLodScale = "1.5"; GfxMirrors = "high"; GfxParticles = "high"; GfxPartShadows = "on"; GfxPom = "high"; GfxReflections = "high"
        GfxRtDirShadows = "high"; GfxRtLocalShadows = "medium"; GfxSoftShadows = "high"; GfxSss = "high"; GfxTessellation = "high"; GfxTexStreaming = "ultra"
        GfxTrees = "default"; GfxTreeTess = "off"; GfxVolumetrics = "default"; GfxWaterQuality = "default"; GfxWaterTess = "default"; GfxWaterWaves = "high"
        RayReconstruction = "On"; UpscalerScale = "ultra_quality"
        Ini = @{ ped_max_texture_quality = "high"; ped_prop_max_texture_quality = "high"; vehicle_max_texture_quality = "high"; shadow_alpha_shadow_quality = "high"; water_reflection_res_x = "1024"; water_reflection_res_y = "512"; fur_display_quality = "high"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; vehicle_hd_count = "2"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_tinted_shadows = "on"; deepsurface_quality = "high"; texture_quality = "high" }
        Env = @{  }
    }
    "Cinematic" = @{
        Title = "CINEMATIC — EVERYTHING MAXED"
        Intro = "Every setting at its highest, including Ultra ray-traced GI and the longest draw distance. For screenshots and the fastest cards."
        VramGb = 16; StreamBudget = 0
        Console = "series-x"; Dlss5Mode = "Off"; DlssPreset = "default"; GfxBvh = "ultra"; GfxDecals = "ultra"; GfxDirShadows = "ultra"
        GfxGi = "ultra"; GfxGrassLod = "1.5"; GfxGrassShadows = "ultra"; GfxImposters = "ultra"; GfxLighting = "high"; GfxLocalShadows = "high"
        GfxLodScale = "1.5"; GfxMirrors = "high"; GfxParticles = "ultra"; GfxPartShadows = "on"; GfxPom = "ultra"; GfxReflections = "high"
        GfxRtDirShadows = "ultra"; GfxRtLocalShadows = "high"; GfxSoftShadows = "ultra"; GfxSss = "ultra"; GfxTessellation = "ultra"; GfxTexStreaming = "ultra"
        GfxTrees = "default"; GfxTreeTess = "off"; GfxVolumetrics = "default"; GfxWaterQuality = "default"; GfxWaterTess = "default"; GfxWaterWaves = "high"
        RayReconstruction = "On"; UpscalerScale = "ultra_quality"
        Ini = @{ texture_detail = "full"; tex_lod_scale_global = "2"; ped_max_texture_quality = "ultra"; ped_prop_max_texture_quality = "ultra"; vehicle_max_texture_quality = "ultra"; vehicle_hd_count = "4"; weapon_max_texture_quality = "ultra"; volumetrics_raymarch_resolution_unclamped = "on"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_shadow_quality = "ultra"; shadow_alpha_tinted_shadows = "on"; ssro_sample_count = "8"; water_reflection_res_x = "2048"; water_reflection_res_y = "1024"; fur_display_quality = "high"; hair_gpu_memory_budget = "high"; hair_simulation_quality = "high"; deepsurface_quality = "high"; rt_lod_light_shadows = "on"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; texture_quality = "high" }
        Env = @{  }
    }
    "PS5 Pro" = @{
        Title = "PS5 PRO — CONSOLE REFERENCE"
        Intro = "A community recreation of the PS5 Pro's settings, kept for comparison. It sits outside the Potato → Cinematic ladder."
        VramGb = 10; StreamBudget = 0
        Console = "series-x"; Dlss5Mode = "Off"; DlssPreset = "L"; GfxBvh = "ultra+"; GfxDecals = "high"; GfxDirShadows = "low"
        GfxGi = "high"; GfxGrassLod = "default"; GfxGrassShadows = "high"; GfxImposters = "default"; GfxLighting = "high"
        GfxLocalShadows = "low"; GfxLodScale = "default"; GfxMirrors = "high"; GfxParticles = "high"; GfxPartShadows = "on"
        GfxPom = "high"; GfxReflections = "high"; GfxRtDirShadows = "medium"; GfxRtLocalShadows = "default"; GfxSoftShadows = "high"; GfxSss = "high"
        GfxTessellation = "high"; GfxTexStreaming = "medium"; GfxTrees = "default"; GfxTreeTess = "off"; GfxVolumetrics = "high"
        GfxWaterQuality = "high"; GfxWaterTess = "default"; GfxWaterWaves = "high"; RayReconstruction = "On"; UpscalerScale = "quality"
        Ini = @{ ped_max_texture_quality = "high"; ped_prop_max_texture_quality = "high"; vehicle_max_texture_quality = "ultra"; vehicle_hd_count = "2"; weapon_max_texture_quality = "medium"; volumetrics_lighting_quality = "medium"; volumetrics_raymarch_resolution_unclamped = "on"; water_lighting_quality = "high"; water_simulation_quality = "high"; shadow_alpha_shadow_quality = "high"; shadow_alpha_tinted_shadows = "on"; shadow_long_shadows = "on"; directional_screen_space_shadow_quality = "2"; fur_display_quality = "high"; hair_gpu_memory_budget = "high"; hair_simulation_quality = "high"; deepsurface_quality = "high"; map_msaa = "on"; timecycle_quality = "medium"; rt_lod_light_shadows = "on"; rt_dynamic_shadows = "on"; texture_quality = "high"; async_compute_enabled = "on"; damage_models_enabled = "on"; decoration_resolution_shift = "0"; graphics_quality_preset = "3"; desired_fps = "60" }
        Env = @{  }
    }
}
# The settings.ini keys presets may set beyond the launcher rows (written as "default" when a preset leaves them).
$GfxPresetIniKeys = @("texture_detail", "tex_lod_scale_global", "ped_max_texture_quality", "ped_prop_max_texture_quality", "vehicle_max_texture_quality", "vehicle_hd_count", "weapon_max_texture_quality", "volumetrics_lighting_quality", "volumetrics_raymarch_resolution_unclamped", "water_lighting_quality", "water_simulation_quality", "water_reflection_ssr", "shadow_alpha_shadow_quality", "shadow_alpha_tinted_shadows", "ssro_sample_count", "water_reflection_res_x", "water_reflection_res_y", "shadow_long_shadows", "directional_screen_space_shadow_quality", "world_height_shadow_quality", "fur_display_quality", "hair_gpu_memory_budget", "hair_simulation_quality", "deepsurface_quality", "alpha_transmission", "vrs_enabled", "map_msaa", "timecycle_quality", "rt_lod_light_shadows", "rt_dynamic_shadows", "texture_quality", "async_compute_enabled", "damage_models_enabled", "decoration_resolution_shift", "lens_flares_screen_res_div_exponent", "small_cull_threshold", "max_tex_upgrades_per_frame", "graphics_quality_preset", "desired_fps")

# Game settings every preset turns off unless it says otherwise: the console's own value is on, and
# both break visuals here (ray-traced dynamic shadows drop character body shadows; variable rate
# shading breaks up thin wires and leaves, worst with frame generation).
$PresetIniOff = @("rt_dynamic_shadows", "vrs_enabled")

# Keys in a preset that describe it rather than set a launcher row.
$PresetMetaKeys = @("Title", "Intro", "VramGb", "StreamBudget", "Ini", "Env")

# Launcher rows no preset sets: personal taste, kept when a preset is applied.
$PresetFreeKeys = @("GfxMotionBlur", "GfxSharpening", "GfxMipBias", "GfxDof", "GfxVignette")

# The preset whose values apply: the chosen one, or under Custom the last one applied (its hidden values stay).
function Get-PresetBase($c) {
    $name = if ($c.GfxPreset -eq "Custom") { $c.GfxBase } else { $c.GfxPreset }
    if ($name -and $GfxPresets.Contains($name)) { return $GfxPresets[$name] }
    return $null
}

function Get-PresetEnv($c, $key) {
    $base = Get-PresetBase $c
    if ($base -and $base.Env.ContainsKey($key)) { return $base.Env[$key] }
    return ""
}

# 8 GB VRAM Guard: on cards of 8 GB or less, whatever the preset, keep texture streaming at medium
# or below and the mip bias at the game's own, the two settings that push such cards past their budget.
function Test-VramGuard {
    return ($script:Cfg.VramGuard -eq "On" -and $script:VramMb -gt 0 -and $script:VramMb -le 8704)
}

$Defaults = [ordered]@{
    Console           = "series-x"
    Resolution        = (Get-NativeResolution)
    DisplayMode       = "borderless"
    FrameRate         = "unlimited"
    Upscaler          = "dlss"
    UpscalerScale     = "quality"
    DlssPreset        = "L"
    RayReconstruction = "On"
    RrPreset          = "default"
    FgMode            = "off"
    FgGenerator       = "dlss"
    FgBackend         = "streamline"
    SlBuffers         = "3"
    Reflex            = "boost"
    Dlss5Mode         = "Off"
    Dlss5Preset       = "Default"
    Dlss5Scale        = "85%"
    Dlss5Intensity    = 9
    Dlss5Structure    = 26
    Dlss5LocalTone    = 16
    Dlss5Skin         = 18
    CardBudget        = (Get-RecommendedCardBudget)
    CacheDir          = ""
    AliasShare        = "Auto"
    Workers           = "Auto"
    PreloadMode       = "full"
    SendAsPrepared    = "Off"
    BackgroundFps     = "Off"
    CaptureKey        = "F6"
    TlasFastTrace     = "Off"
    TreeFix           = "On"
    RrJitter32        = "On"
    SkipIntro         = "On"
    PadFirstPerson    = "off"
    MouseSmooth       = "auto"
    DsHaptics         = "On"
    DsSpeaker         = "Off"
    DsPoliceRadio     = "Off"
    WeatherFix        = "Off"
    ModLoader         = "On"
    VSync             = "Off"
    NoTearing         = "Off"
    WiredFix          = "pending"
    VramGuard         = "On"
    TreeTessFix       = "pending"
    HeatHaze          = "On"
    Hdr               = "Off"
    HdrAutoSwitch     = "On"
    HdrPeakNits       = "Auto"
    HdrPaperWhite     = "Auto"
    EnableLog         = "On"
    # Graphics tab (synced bidirectionally with data\7952987A\settings.ini)
    GfxPreset         = (Get-DefaultPreset)
    GfxBase           = ""
    PresetsV2         = "pending"
    GfxGi             = "default"
    GfxReflections    = "high"
    GfxLighting       = "default"
    GfxDirShadows     = "medium"
    GfxLocalShadows   = "low"
    GfxRtDirShadows   = "low"
    GfxRtLocalShadows = "default"
    GfxVolumetrics    = "medium"
    GfxTexStreaming   = "ultra"
    GfxPom            = "high"
    GfxSss            = "high"
    GfxDecals         = "high"
    GfxBvh            = "high"
    GfxWaterWaves     = "high"
    GfxTrees          = "default"
    GfxImposters      = "ultra"
    GfxDof            = "off"
    GfxVignette       = "off"
    GfxMotionBlur     = "on"
    GfxSharpening     = "off"
    GfxMipBias        = "-0.5"
    # Extra LOD/tessellation/shadow knobs (controlled by presets & synced to settings.ini)
    GfxLodScale       = "default"
    GfxGrassLod       = "default"
    GfxTessellation   = "default"
    GfxTreeTess       = "off"
    GfxWaterTess      = "default"
    GfxWaterQuality   = "default"
    GfxParticles      = "default"
    GfxMirrors        = "default"
    GfxGrassShadows   = "high"
    GfxPartShadows    = "default"
    GfxSoftShadows    = "low"
}
# (local) A first start has the default preset's own values, not only its name.
if ($GfxPresets.Contains($Defaults.GfxPreset)) {
    $startPreset = $GfxPresets[$Defaults.GfxPreset]
    foreach ($k in @($startPreset.Keys)) {
        if ($k -notin @("Title", "Intro", "VramGb", "StreamBudget", "Ini", "Env", "CardBudget") -and $Defaults.Contains($k)) { $Defaults[$k] = $startPreset[$k] }
    }
    $Defaults.GfxBase = $Defaults.GfxPreset
}

function Get-TitleSettingsIniPaths {
    $dataDir = Join-Path $Root "data"
    $paths = @()
    if (Test-Path $dataDir) {
        $paths = @(Get-ChildItem -Path $dataDir -Directory -ErrorAction SilentlyContinue |
            ForEach-Object { Join-Path $_.FullName "settings.ini" } |
            Where-Object { Test-Path $_ })
    }
    if ($paths.Count -eq 0) {
        $paths = @(Join-Path $dataDir "7952987A\settings.ini")
    }
    return $paths
}

# The F10 menu keeps its own choices (VSync among them) in menu_style.ini beside settings.ini:
# read at load and written back on save, so the launcher and F10 always agree.
function Get-MenuStyleIniPaths {
    return @(Get-TitleSettingsIniPaths | ForEach-Object { Join-Path (Split-Path $_ -Parent) "menu_style.ini" })
}

# F10's own choices the launcher also sets at launch (where the launcher's environment variable would win).
# $only: when given, only these keys (the ones F10 changed since the launcher last read or wrote the file).
function Read-MenuStyleIniIntoCfg($cfg, $only = $null) {
    $path = Get-MenuStyleIniPaths | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $path) { return }
    foreach ($l in (Get-Content -LiteralPath $path -Encoding UTF8)) {
        if ($l -notmatch '^\s*([a-z_]+)\s*=\s*(.*?)\s*$') { continue }
        $k = $Matches[1].ToLowerInvariant(); $v = $Matches[2].ToLowerInvariant()
        if ($null -ne $only -and -not $only.ContainsKey($k)) { continue }
        $on = $v -in @("on", "1", "true", "yes")
        switch ($k) {
            "vsync"            { $cfg.VSync = if ($on) { "On" } else { "Off" } }
            "hdr"              { $cfg.Hdr = if ($on) { "On" } else { "Off" } }
            "display_mode"     { if ($v -in @("borderless", "fullscreen", "windowed")) { $cfg.DisplayMode = $v } }
            "dlss_preset"      {
                if ($v -eq "") { $cfg.DlssPreset = "default" }
                elseif ($v -in @("j", "k", "l", "m", "e")) { $cfg.DlssPreset = $v.ToUpperInvariant() }
            }
            "depth_of_field"   { if ($v -in @("on", "off")) { $cfg.GfxDof = $v } }
            "vignette"         { if ($v -ne "") { $cfg.GfxVignette = if ($on) { "on" } else { "off" } } }
            "heatwave"         { if ($v -ne "") { $cfg.HeatHaze = if ($on) { "On" } else { "Off" } } }
            "ds_haptics"       { if ($v -ne "") { $cfg.DsHaptics = if ($on) { "On" } else { "Off" } } }
            "pad_first_person" { if ($v -in @("off", "stick_clicks", "steam_grip")) { $cfg.PadFirstPerson = $v } }
            # The launcher sets these at launch, so F10's choice is taken over, but only when F10
            # changed it (a full read would let an old value override the launcher every start).
            "dlss_nr"          { if ($null -ne $only) { $cfg.Dlss5Mode = if ($on) { "Native" } else { "Off" } } }
            "fg_backend"       { if ($null -ne $only) { $cfg.FgBackend = if ($v -eq "streamline") { "streamline" } else { "larp" } } }
        }
    }
}

# What settings.ini and menu_style.ini held when the launcher last read or wrote them, key by key.
function Get-SyncSnapshot {
    $snap = @{}
    $files = @(
        @{ Tag = "ini";  Path = (Get-TitleSettingsIniPaths | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1) },
        @{ Tag = "menu"; Path = (Get-MenuStyleIniPaths | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1) }
    )
    foreach ($f in $files) {
        if (-not $f.Path) { continue }
        try {
            foreach ($l in (Get-Content -LiteralPath $f.Path -Encoding UTF8 -ErrorAction Stop)) {
                $t = $l.Trim()
                if (-not $t -or $t.StartsWith(";") -or $t.StartsWith("#") -or $t.StartsWith("[")) { continue }
                $i = $t.IndexOf("=")
                if ($i -lt 1) { continue }
                $snap["$($f.Tag)|$($t.Substring(0, $i).Trim().ToLowerInvariant())"] = ($t.Substring($i + 1) -split '[;#]', 2)[0].Trim()
            }
        } catch {}
    }
    return $snap
}

# Takes on what F10 changed in the game since the launcher last read or wrote its files, key by key,
# so a launch never puts the launcher's older values back over them. Launcher edits to other keys stay.
function Merge-F10Changes {
    if ($null -eq $script:SyncSnapshot) { $script:SyncSnapshot = Get-SyncSnapshot; return $false }
    $now = Get-SyncSnapshot
    $ini = @{}; $menu = @{}
    foreach ($key in $now.Keys) {
        if ($script:SyncSnapshot[$key] -ceq $now[$key]) { continue }
        $tag, $name = $key -split '\|', 2
        if ($tag -eq "ini") { $ini[$name] = $true } else { $menu[$name] = $true }
    }
    $script:SyncSnapshot = $now
    if ($ini.Count -eq 0 -and $menu.Count -eq 0) { return $false }
    $gfxKeys = @($script:Cfg.Keys | Where-Object { $_ -like "Gfx*" -and $_ -notin $PresetFreeKeys -and $_ -notin @("GfxPreset", "GfxBase") })
    $before = @{}; foreach ($k in $gfxKeys) { $before[$k] = $script:Cfg[$k] }
    if ($ini.Count -gt 0) { Read-TitleSettingsIniIntoCfg $script:Cfg $ini }
    if ($menu.Count -gt 0) { Read-MenuStyleIniIntoCfg $script:Cfg $menu }
    if ($script:Cfg.GfxPreset -ne "Custom") {
        foreach ($k in $gfxKeys) { if ($script:Cfg[$k] -ne $before[$k]) { $script:Cfg.GfxPreset = "Custom"; break } }
    }
    return $true
}

function Sync-MenuStyleIni {
    $value = if ($script:Cfg.VSync -eq "On") { "on" } else { "off" }
    foreach ($path in (Get-MenuStyleIniPaths)) {
        $dir = Split-Path $path -Parent
        if (-not (Test-Path -LiteralPath $dir)) { continue }
        $lines = New-Object System.Collections.Generic.List[string]
        if (Test-Path -LiteralPath $path) { foreach ($l in (Get-Content -LiteralPath $path -Encoding UTF8)) { $lines.Add($l) } }
        $found = $false
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match '^\s*vsync\s*=') { $lines[$i] = "vsync = $value"; $found = $true }
        }
        if (-not $found) { $lines.Add("vsync = $value") }
        [System.IO.File]::WriteAllLines($path, $lines, (New-Object System.Text.UTF8Encoding($false)))
    }
}


function Convert-IniScaleToLauncher($val) {
    switch ($val.Trim().ToLowerInvariant()) {
        "native"            { return "dlaa" }
        "ultra quality"     { return "ultra_quality" }
        "quality"           { return "quality" }
        "balanced"          { return "balanced" }
        "performance"       { return "performance" }
        "ultra performance" { return "ultra_performance" }
        default             { return $null }
    }
}

function Convert-LauncherScaleToIni($val) {
    switch ($val.Trim().ToLowerInvariant()) {
        "dlaa"              { return "native" }
        "native"            { return "native" }
        "ultra_quality"     { return "ultra quality" }
        "ultra quality"     { return "ultra quality" }
        "quality"           { return "quality" }
        "balanced"          { return "balanced" }
        "performance"       { return "performance" }
        "ultra_performance" { return "ultra performance" }
        "ultra performance" { return "ultra performance" }
        default             { return "balanced" }
    }
}

function Read-TitleSettingsIniIntoCfg($cfg, $only = $null) {
    $ini = Get-TitleSettingsIniPaths | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $ini) { return }
    try {
        foreach ($line in (Get-Content -Path $ini -ErrorAction SilentlyContinue)) {
            $t = $line.Trim()
            if (-not $t -or $t.StartsWith(";") -or $t.StartsWith("#") -or $t.StartsWith("[")) { continue }
            $idx = $t.IndexOf("=")
            if ($idx -lt 1) { continue }
            $k = $t.Substring(0, $idx).Trim().ToLowerInvariant()
            if ($null -ne $only -and -not $only.ContainsKey($k)) { continue }
            $v = ($t.Substring($idx + 1) -split '[;#]', 2)[0].Trim()
            if ($null -ne $only -and $k -in @("resolution", "hdr_peak_nits", "hdr_game_nits", "hdr_paper_white")) {
                $vl = $v.ToLowerInvariant()
                switch ($k) {
                    "resolution"    { if ($vl -in $ResolutionOptions) { $cfg.Resolution = $vl } }
                    "hdr_peak_nits" { if ($vl -in @("", "0", "display", "default")) { $cfg.HdrPeakNits = "Auto" } elseif ($vl -in $HdrPeakOptions) { $cfg.HdrPeakNits = $vl } }
                    default         { if ($vl -in @("", "default")) { $cfg.HdrPaperWhite = "Auto" } elseif ($vl -in $HdrPaperOptions) { $cfg.HdrPaperWhite = $vl } }
                }
                continue
            }
            if (-not $v -or $v.Equals("default", [System.StringComparison]::OrdinalIgnoreCase)) { continue }
            switch ($k) {
                "upscaler" {
                    $vl = $v.ToLowerInvariant()
                    if ($vl -eq "dlss-rr") { $cfg.Upscaler = "dlss"; $cfg.RayReconstruction = "On" }
                    elseif ($vl -in @("dlss", "fsr", "xess", "off")) { $cfg.Upscaler = $vl }
                }
                "upscaler_mode" {
                    $mapped = Convert-IniScaleToLauncher $v
                    if ($mapped) { $cfg.UpscalerScale = $mapped }
                }
                "frame_generation" {
                    if ($cfg.FgGenerator -ne "xess") {
                        $vl = $v.ToLowerInvariant()
                        if ($vl -in @("off", "2x", "3x", "4x", "5x", "6x")) { $cfg.FgMode = $vl }
                    }
                }
                "frame_generator" {
                    if ($cfg.FgGenerator -ne "xess") {
                        $vl = $v.ToLowerInvariant()
                        if ($vl -in @("dlss", "fsr", "mvfg", "skodar")) { $cfg.FgGenerator = $vl }
                    }
                }
                "frame_rate" {
                    # The launcher writes "unlimited" (the runtime paces fixed caps itself); a number
                    # here was picked in F10 and is taken over as the launcher's cap.
                    $vl = $v.ToLowerInvariant()
                    if ($vl -in @("30", "40", "60", "120", "240")) { $cfg.FrameRate = $vl }
                }
                "reflex" {
                    $vl = $v.ToLowerInvariant()
                    if ($vl -in @("on", "boost", "off")) { $cfg.Reflex = $vl }
                }
                "neural_rendering" {
                    $vl = $v.ToLowerInvariant()
                    if ($vl -eq "on") { $cfg.Dlss5Mode = "Native" }
                    elseif ($vl -eq "off") { $cfg.Dlss5Mode = "Off" }
                }
                "neural_rendering_scale" {
                    # (neural_rendering_scale: not a game setting; ignored)
                }
                "global_illumination_quality"    { $cfg.GfxGi = $v.ToLowerInvariant() }
                "reflection_quality"             { $cfg.GfxReflections = $v.ToLowerInvariant() }
                "lighting_quality"               { $cfg.GfxLighting = $v.ToLowerInvariant() }
                "directional_shadow_quality"     { $cfg.GfxDirShadows = $v.ToLowerInvariant() }
                "local_shadow_quality"           { $cfg.GfxLocalShadows = $v.ToLowerInvariant() }
                "rt_directional_shadows"         { $cfg.GfxRtDirShadows = $v.ToLowerInvariant() }
                "rt_local_shadows"               { $cfg.GfxRtLocalShadows = $v.ToLowerInvariant() }
                "volumetrics_quality"            { $cfg.GfxVolumetrics = $v.ToLowerInvariant() }
                "texture_streaming_quality"      { $cfg.GfxTexStreaming = $v.ToLowerInvariant() }
                "pom_quality"                    { $cfg.GfxPom = $v.ToLowerInvariant() }
                "subsurface_scatter_quality"     { $cfg.GfxSss = $v.ToLowerInvariant() }
                "decal_quality"                  { $cfg.GfxDecals = $v.ToLowerInvariant() }
                "bvh_quality"                    { $cfg.GfxBvh = $v.ToLowerInvariant() }
                "water_surface_wave_sim_quality" { $cfg.GfxWaterWaves = $v.ToLowerInvariant() }
                "tree_quality"                   { $cfg.GfxTrees = $v.ToLowerInvariant() }
                "imposter_quality"               { $cfg.GfxImposters = $v.ToLowerInvariant() }
                "depth_of_field"                 { $cfg.GfxDof = $v.ToLowerInvariant() }
                "vignette"                       { $cfg.GfxVignette = $v.ToLowerInvariant() }
                "motion_blur"                    { $cfg.GfxMotionBlur = $v.ToLowerInvariant() }
                "upscaler_sharpening"            { $cfg.GfxSharpening = $v.ToLowerInvariant() }
                "manual_mip_bias"                { $cfg.GfxMipBias = $v.ToLowerInvariant() }
                "lod_scale"                      { $cfg.GfxLodScale = $v.ToLowerInvariant() }
                "grass_lod"                      { $cfg.GfxGrassLod = $v.ToLowerInvariant() }
                "tessellation"                   { $cfg.GfxTessellation = $v.ToLowerInvariant() }
                "tree_tessellation_enabled"      { $cfg.GfxTreeTess = $v.ToLowerInvariant() }
                "water_tessellation_quality"     { $cfg.GfxWaterTess = $v.ToLowerInvariant() }
                "water_quality"                  { $cfg.GfxWaterQuality = $v.ToLowerInvariant() }
                "particle_quality"               { $cfg.GfxParticles = $v.ToLowerInvariant() }
                "mirror_quality"                 { $cfg.GfxMirrors = $v.ToLowerInvariant() }
                "shadow_grass_shadows"           { $cfg.GfxGrassShadows = $v.ToLowerInvariant() }
                "shadow_particle_shadows"        { $cfg.GfxPartShadows = $v.ToLowerInvariant() }
                "shadow_soft_shadows"            { $cfg.GfxSoftShadows = $v.ToLowerInvariant() }
            }
        }
    } catch {}
}

function Sync-TitleSettingsIni {
    $c = $script:Cfg
    $fr = $c.FrameRate
    if ($fr -notin @("unlimited", "30", "40", "60", "120", "240")) { $fr = "120" }
    $updates = [ordered]@{
        # Always uncapped in the title: a fixed cap is held by the runtime alone (LARP_FRAME_CAP with
        # phase-locked pacing). Two limiters at once (the title's timer and ours) made 30 fps judder.
        "frame_rate"                     = "unlimited"
        "upscaler"                       = $(if ($c.Upscaler -eq "dlss" -and $c.RayReconstruction -eq "On") { "dlss-rr" } else { $c.Upscaler })
        "upscaler_mode"                  = (Convert-LauncherScaleToIni $c.UpscalerScale)
        "frame_generation"               = $(if ($c.FgMode -eq "off" -or $c.FgGenerator -eq "xess") { "off" } elseif ($c.FgGenerator -eq "fsr") { "2x" } else { $c.FgMode })
        "frame_generator"                = $(if ($c.FgGenerator -in @("dlss", "fsr", "mvfg", "skodar")) { $c.FgGenerator } else { "dlss" })
        "overlay_style"                  = "classic"
        "upscaler_sharpening"            = $c.GfxSharpening
        "reflex"                         = $c.Reflex
        "neural_rendering"               = $(if ($c.Dlss5Mode -eq "Native") { "on" } else { "off" })
        "global_illumination_quality"    = $c.GfxGi
        "reflection_quality"             = $c.GfxReflections
        "lighting_quality"               = $c.GfxLighting
        "directional_shadow_quality"     = $c.GfxDirShadows
        "local_shadow_quality"           = $c.GfxLocalShadows
        "rt_directional_shadows"         = $c.GfxRtDirShadows
        "rt_local_shadows"               = $c.GfxRtLocalShadows
        "volumetrics_quality"            = $c.GfxVolumetrics
        "texture_streaming_quality"      = $c.GfxTexStreaming
        "pom_quality"                    = $c.GfxPom
        "subsurface_scatter_quality"     = $c.GfxSss
        "decal_quality"                  = $c.GfxDecals
        "bvh_quality"                    = $c.GfxBvh
        "water_surface_wave_sim_quality" = $c.GfxWaterWaves
        "tree_quality"                   = $c.GfxTrees
        "imposter_quality"               = $c.GfxImposters
        "depth_of_field"                 = $c.GfxDof
        "motion_blur"                    = $c.GfxMotionBlur
        "manual_mip_bias"                = $c.GfxMipBias
        "lod_scale"                      = $c.GfxLodScale
        "grass_lod"                      = $c.GfxGrassLod
        "tessellation"                   = $c.GfxTessellation
        "tree_tessellation_enabled"      = $c.GfxTreeTess
        "water_tessellation_quality"     = $c.GfxWaterTess
        "water_quality"                  = $c.GfxWaterQuality
        "particle_quality"               = $c.GfxParticles
        "mirror_quality"                 = $c.GfxMirrors
        "shadow_grass_shadows"           = $c.GfxGrassShadows
        "shadow_particle_shadows"        = $c.GfxPartShadows
        "shadow_soft_shadows"            = $c.GfxSoftShadows
    }
    $base = Get-PresetBase $c
    foreach ($k in $GfxPresetIniKeys) {
        $updates[$k] = if ($base -and $base.Ini.ContainsKey($k)) { $base.Ini[$k] } elseif ($k -in $PresetIniOff) { "off" } else { "default" }
    }
    if (Test-VramGuard) {
        if ($updates["texture_streaming_quality"] -in @("high", "ultra")) { $updates["texture_streaming_quality"] = "medium" }
        if ($updates["manual_mip_bias"] -in @("-0.5", "-0.25")) { $updates["manual_mip_bias"] = "default" }
    }
    foreach ($iniPath in (Get-TitleSettingsIniPaths)) {
        $dir = Split-Path $iniPath -Parent
        if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
        $lines = New-Object System.Collections.Generic.List[string]
        if (Test-Path $iniPath) {
            foreach ($l in (Get-Content -Path $iniPath -Encoding UTF8)) { $lines.Add($l) }
        } else {
            $lines.Add("[picture]")
        }
        # Keys earlier launchers wrote that the game does not know (it warns about each at start).
        for ($i = $lines.Count - 1; $i -ge 0; $i--) {
            if ($lines[$i] -match '^\s*(vignette|neural_rendering_scale)\s*=') { $lines.RemoveAt($i) }
        }
        foreach ($key in $updates.Keys) {
            $val = $updates[$key]
            $foundIdx = -1
            for ($i = $lines.Count - 1; $i -ge 0; $i--) {
                $t = $lines[$i].Trim()
                if (-not $t -or $t.StartsWith(";") -or $t.StartsWith("#") -or $t.StartsWith("[")) { continue }
                $eq = $t.IndexOf("=")
                if ($eq -gt 0 -and $t.Substring(0, $eq).Trim().Equals($key, [System.StringComparison]::OrdinalIgnoreCase)) {
                    $foundIdx = $i
                    break
                }
            }
            if ($foundIdx -ge 0) {
                $orig = $lines[$foundIdx]
                $eq = $orig.IndexOf("=")
                $rhs = $orig.Substring($eq + 1)
                $commentMatch = [regex]::Match($rhs, '([;#].*)$')
                if ($commentMatch.Success) {
                    $lines[$foundIdx] = "$key = $val $($commentMatch.Groups[1].Value.TrimEnd())"
                } else {
                    $lines[$foundIdx] = "$key = $val"
                }
            } else {
                $picIdx = -1
                for ($i = 0; $i -lt $lines.Count; $i++) {
                    if ($lines[$i].Trim().Equals("[picture]", [System.StringComparison]::OrdinalIgnoreCase)) {
                        $picIdx = $i
                        break
                    }
                }
                if ($picIdx -lt 0) {
                    if ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -ne "") { $lines.Add("") }
                    $lines.Add("[picture]")
                    $lines.Add("$key = $val")
                } else {
                    $insertAt = $picIdx + 1
                    for ($j = $picIdx + 1; $j -lt $lines.Count; $j++) {
                        if ($lines[$j].Trim().StartsWith("[")) { break }
                        $insertAt = $j + 1
                    }
                    $lines.Insert($insertAt, "$key = $val")
                }
            }
        }
        [System.IO.File]::WriteAllLines($iniPath, $lines, (New-Object System.Text.UTF8Encoding($false)))
    }
}

function Load-Settings {
    $cfg = [ordered]@{}
    foreach ($k in $Defaults.Keys) { $cfg[$k] = $Defaults[$k] }
    if (Test-Path $SettingsPath) {
        try {
            $json = Get-Content $SettingsPath -Raw | ConvertFrom-Json
            foreach ($k in $Defaults.Keys) {
                $v = $json.$k
                if ($null -ne $v) {
                    if ($v -is [bool]) { $cfg[$k] = $(if ($v) { "On" } else { "Off" }) }
                    elseif ($Defaults[$k] -is [int]) { $cfg[$k] = [int]$v }
                    else { $cfg[$k] = [string]$v }
                }
            }
            if ($null -eq $json.Dlss5Mode -and $null -ne $json.Dlss5Enabled) {
                $cfg.Dlss5Mode = if ($json.Dlss5Enabled -eq "Off" -or $json.Dlss5Enabled -eq $false) { "Off" } else { "Native" }
                if ($cfg.Dlss5Mode -eq "Native" -and $cfg.Dlss5LocalTone -eq 100) {
                    $cfg.Dlss5LocalTone = 0
                }
            }
            if ($cfg.Dlss5Mode -notin @("RenoDX", "Native", "Off")) { $cfg.Dlss5Mode = "Off" }
            if ($cfg.FgBackend -notin @("streamline", "larp")) { $cfg.FgBackend = "streamline" }
            if ($cfg.PadFirstPerson -notin @("off", "stick_clicks", "steam_grip")) { $cfg.PadFirstPerson = "off" }
            if ($cfg.MouseSmooth -notin @("auto", "off")) { $cfg.MouseSmooth = "auto" }
            foreach ($k in @("TreeFix", "RrJitter32", "DsHaptics", "DsSpeaker", "DsPoliceRadio", "WeatherFix", "ModLoader", "HeatHaze", "Hdr", "HdrAutoSwitch", "VramGuard", "VSync", "NoTearing")) {
                if ($cfg[$k] -notin @("On", "Off")) { $cfg[$k] = $Defaults[$k] }
            }
            if ($cfg.HdrPeakNits -notin $HdrPeakOptions) { $cfg.HdrPeakNits = "Auto" }
            if ($cfg.HdrPaperWhite -notin $HdrPaperOptions) { $cfg.HdrPaperWhite = "Auto" }
        } catch {}
    }
    Read-TitleSettingsIniIntoCfg $cfg
    Read-MenuStyleIniIntoCfg $cfg
    # One-time (v0.1.7): these rows were never passed to the game before, so what was saved was never
    # anyone's real setup. Start them at what the runtime does on its own, now that they work.
    if ($cfg.WiredFix -ne "done") {
        foreach ($k in @("SlBuffers", "AliasShare", "Workers", "PreloadMode", "SendAsPrepared", "TlasFastTrace", "Dlss5Intensity", "Dlss5Structure", "Dlss5LocalTone", "Dlss5Skin", "Dlss5Preset", "GfxRtDirShadows")) { $cfg[$k] = $Defaults[$k] }
        $cfg.WiredFix = "done"
    }
    if ($cfg.SlBuffers -notin @("2", "3")) { $cfg.SlBuffers = "3" }
    if ($cfg.AliasShare -notin @("Auto", "On", "Off")) { $cfg.AliasShare = "Auto" }
    if ($cfg.Workers -notin @("Auto", "4", "6", "8", "10", "12", "16")) { $cfg.Workers = "Auto" }
    if ($cfg.PreloadMode -notin @("full", "essential", "off")) { $cfg.PreloadMode = "full" }
    if ($cfg.Dlss5Preset -notin @("Default", "A")) { $cfg.Dlss5Preset = "Default" }
    if ($cfg.CaptureKey -notin @("F6", "F7", "F11", "Insert", "Off")) { $cfg.CaptureKey = "F6" }
    foreach ($k in @("GfxRtDirShadows", "GfxRtLocalShadows")) { if ($cfg[$k] -notin @("default", "low", "medium", "high", "ultra")) { $cfg[$k] = "default" } }
    if ($cfg.Dlss5Scale -notin @("85%", "100%", "50%")) { $cfg.Dlss5Scale = "85%" }
    foreach ($k in @("Dlss5Intensity", "Dlss5Structure", "Dlss5LocalTone", "Dlss5Skin")) { $cfg[$k] = [Math]::Max(0, [Math]::Min(100, [int]$cfg[$k])) }
    # One-time migration (launcher v0.1.5): older PS5 Pro presets saved tree tessellation ON,
    # which makes palm trees flicker. Reset it once; users can re-enable it on the GRAPHICS tab.
    if ($cfg.TreeTessFix -ne "done") {
        $cfg.GfxTreeTess = "off"
        $cfg.TreeTessFix = "done"
    }
    return $cfg
}

function Get-EffectiveCacheDir {
    $d = if ($script:Cfg -and $script:Cfg.CacheDir) { $script:Cfg.CacheDir.Trim() } else { "" }
    if ($d) { return $d }
    if ($env:LOCALAPPDATA -match '[^\x00-\x7F]') { return (Join-Path $Root "cache-v06") }
    return (Join-Path $env:LOCALAPPDATA "larp\cache-v06")
}

function Load-GameDir {
    if (Test-Path $GameDirFile) {
        $d = (Get-Content $GameDirFile -Raw -Encoding UTF8).Trim()
        if ($d) { return $d }
    }
    foreach ($cand in @((Join-Path $Root "game"), (Join-Path (Split-Path $Root -Parent) "game"))) {
        if (Test-Path (Join-Path $cand "game_scarlett_master.exe")) { return $cand }
    }
    return ""
}

$script:Cfg = Load-Settings
$script:SyncSnapshot = Get-SyncSnapshot
$script:GameDir = Load-GameDir
$script:CurrentTab = "DISPLAY"
$script:SelectedIndex = 0
$script:RowControls = @()

# Tab and setting definitions
$TabOrder = @("DISPLAY", "GRAPHICS", "UPSCALING & RR", "DLSS 5", "PERFORMANCE", "MAINTENANCE", "MODS", "CREDITS")

$TabItems = @{
    "DISPLAY" = @(
        @{ Section = "DISPLAY & PROFILE" }
        @{ Key = "Console"; Label = "Console Profile"; Type = "Cycle"; Options = @("series-x", "series-s");
           Desc = "Selects the base graphics profile the game targets.`n`n• Series X — Full ray-traced lighting, longer draw distances, denser foliage, and higher-resolution shadows and reflections.`n• Series S — Lighter ray-tracing and memory footprint for higher frame rates and extra VRAM headroom." }
        @{ Key = "Resolution"; Label = "Output Resolution"; Type = "Cycle"; Options = $ResolutionOptions;
           Desc = "Sets the display resolution the game renders to.`n`n• 1920x1080 — Highest frame rate and lowest VRAM usage.`n• 2560x1440 — Recommended balance of crispness and smooth performance.`n• 3440x1440 / 3840x2160 — Maximum sharpness at higher GPU and VRAM cost." }
        @{ Key = "DisplayMode"; Label = "Display Mode"; Type = "Cycle"; Options = @("borderless", "fullscreen", "windowed");
           Desc = "Controls how the game window is presented on your monitor.`n`n• Borderless — Recommended for instant Alt-Tab and smooth Frame Generation.`n• Fullscreen — Exclusive full-screen output.`n• Windowed — Resizable standard window." }
        @{ Key = "VSync"; Label = "VSync"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Syncs frames to your display's refresh to stop screen tearing (recommended for TVs without VRR).`n`n• Off — Lowest latency; may tear without G-Sync / FreeSync.`n• On — No tearing, slightly more latency.`n`nAlso in the F10 menu (Display), live." }
        @{ Key = "NoTearing"; Label = "Tear-free Borderless"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Fixes a tear line some TVs and monitors show in borderless mode even with VSync on.`n`n• Off — Default.`n• On — Never use tearing presents. Takes effect at launch." }
        @{ Key = "Hdr"; Label = "HDR"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Outputs HDR10 to an HDR-capable monitor.`n`n• Off — Standard SDR output (HDR can still be turned on from the in-game F10 menu).`n• On — HDR10 output with the game's HDR tone mapping. Peak brightness is read from your monitor automatically.`n`nIf your monitor or Windows does not support HDR, the game falls back to SDR." }
        @{ Key = "HdrAutoSwitch"; Label = "Windows HDR Auto-Switch"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Only applies when HDR is On.`n`n• On — Recommended. Turns Windows HDR on for the game's monitor while playing and back off when you quit (only if it was off before).`n• Off — Leaves Windows HDR exactly as you set it in Windows Display Settings." }
        @{ Key = "HdrPeakNits"; Label = "HDR Peak Brightness"; Type = "Cycle"; Options = $HdrPeakOptions;
           Desc = "Maximum brightness of highlights in HDR (in nits).`n`n• Auto — Recommended. Uses the peak your monitor reports to Windows.`n• 400 – 4000 — Set this to your monitor's real peak if highlights look clipped or dim (e.g. 400 for HDR400, 1000 for most OLED/mini-LED)." }
        @{ Key = "HdrPaperWhite"; Label = "HDR Paper White"; Type = "Cycle"; Options = $HdrPaperOptions;
           Desc = "Overall brightness of the scene and HUD in HDR (in nits).`n`n• Auto — The game's defaults.`n• Lower (80 – 150) — Darker room / OLED.`n• Higher (250 – 400) — Bright room. Raise this if HDR looks dimmer than SDR." }
        @{ Key = "FrameRate"; Label = "Frame Rate Cap"; Type = "Cycle"; Options = @("unlimited", "30", "40", "60", "120", "240");
           Desc = "Limits the maximum in-game frame rate.`n`n• Unlimited — Recommended with NVIDIA Reflex and Frame Generation for the smoothest pacing.`n• 30 – 240 — Held by LarpSandwich's own phase-locked frame pacer (the game itself runs uncapped), so a locked 30 or 60 stays evenly spaced instead of stuttering. With Frame Generation the cap counts real game frames." }
        @{ Key = "SkipIntro"; Label = "Skip Intro Movies"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Skips startup logo videos so you load straight into the title screen." }
        @{ Section = "CONTROLS" }
        @{ Key = "PadFirstPerson"; Label = "First-Person Shortcut"; Type = "Cycle"; Options = @("off", "stick_clicks", "steam_grip");
           Desc = "Controller shortcut to toggle First-Person view (keyboard F6 always toggles First-Person).`n`n• Off — Recommended. Keeps L3 + R3 free for the in-game Focus ability.`n• stick_clicks — Pressing L3 + R3 together toggles First-Person.`n• steam_grip — Uses Steam controller grip paddles to toggle First-Person." }
        @{ Key = "MouseSmooth"; Label = "Mouse Smoothing"; Type = "Cycle"; Options = @("auto", "off");
           Desc = "Adaptive anti-judder smoothing for mouse camera movement.`n`n• Auto — Recommended. Smooths small head-turn jitter without adding noticeable lag.`n• Off — Raw mouse input." }
        @{ Key = "DsHaptics"; Label = "DualSense Haptics"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Plays the game's haptic effects on a DualSense controller's actuators (only applies when a DualSense is connected)." }
        @{ Key = "DsSpeaker"; Label = "DualSense Speaker"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Sends the game's controller-speaker sounds to the DualSense's built-in speaker.`n`n• Off — Recommended. Those sounds play through your normal speakers / headset.`n• On — Those sounds play from the controller instead (and are not heard on your PC audio)." }
        @{ Key = "DsPoliceRadio"; Label = "Police Radio on Controller"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Plays police scanner chatter from the DualSense speaker (requires DualSense Speaker = On).`n`n• Off — Recommended. Police radio plays in-game through your normal audio.`n• On — Police radio plays only from the controller." }
        @{ Section = "WORLD" }
        @{ Key = "WeatherFix"; Label = "Dynamic Weather / Rain Fix"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Community fixes for weather and rain.`n`n• Off — The game's original weather behavior.`n• On — Weather transitions and seasonal schedules progress and clear properly, and free-roam rain is restored: seasonal wet weather that never actually rained now rains, with the falling rain kept in step with the weather. Scripted mission and cutscene weather is left alone (Rain Fix from VODKA, based on KetcappDev's Larp Universal Rain Fix)." }
    )
    "GRAPHICS" = @(
        @{ Section = "PRESET" }
        @{ Key = "GfxPreset"; Label = "Graphics Preset"; Type = "Cycle"; Options = @("Custom", "Potato", "Low", "Medium", "Optimized", "High", "Ultra", "Cinematic", "PS5 Pro");
           Desc = "" }
        @{ Section = "LIGHTING, RAY TRACING & SHADOWS" }
        @{ Key = "GfxGi"; Label = "Global Illumination"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls ray-traced indirect lighting and bounce light across the world. Higher tiers produce richer ambient light and deeper interior shading at additional GPU cost." }
        @{ Key = "GfxReflections"; Label = "Reflection Quality"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls the sharpness and detail of ray-traced and glossy reflections on windows, vehicles, and wet streets." }
        @{ Key = "GfxLighting"; Label = "Lighting Quality"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Adjusts direct sunlight, artificial lights, and deferred lighting precision across the scene." }
        @{ Key = "GfxBvh"; Label = "Ray-Tracing Detail"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra", "ultra+");
           Desc = "Controls how much distant geometry is included in ray-traced reflections and lighting. Higher settings keep far buildings and props sharp in glass and car paint." }
        @{ Key = "GfxDirShadows"; Label = "Sun Shadows"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Sets the resolution and sharpness of shadows cast by the sun and moon." }
        @{ Key = "GfxLocalShadows"; Label = "Local Shadows"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls shadow quality for streetlights, headlights, neon signs, and interior light sources." }
        @{ Key = "GfxRtDirShadows"; Label = "Ray-Traced Sun Shadows"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Ray-traced sun shadow quality.`n`n• Low — Lightest. One ray per pixel.`n• Medium / High / Ultra — The game's higher-precision sun shadow programs, with alpha-tested leaves and hair (Fidelity's shadow shaders). Costs performance.`n• Default — The console profile's own level." }
        @{ Key = "GfxRtLocalShadows"; Label = "Ray-Traced Local Shadows"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Ray-traced shadows from nearby lights (street lamps, headlights, interiors).`n`n• Default — The console profile's own level.`n• Low – Ultra — As picked. Higher costs performance." }
        @{ Key = "GfxVolumetrics"; Label = "Volumetrics & Fog"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Adjusts the density and smoothness of volumetric clouds, atmospheric haze, fog, and sunbeams." }
        @{ Section = "TEXTURES, WORLD & POST-PROCESSING" }
        @{ Key = "GfxTexStreaming"; Label = "Texture Quality"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Sets the streaming budget for world, vehicle, and character textures. Ultra keeps surfaces razor-sharp up close with minimal FPS impact." }
        @{ Key = "GfxPom"; Label = "Surface Relief"; Type = "Cycle"; Options = @("default", "off", "low", "medium", "high", "ultra");
           Desc = "Adds 3D parallax depth to brick walls, asphalt cracks, cobblestones, and sidewalks for negligible GPU cost." }
        @{ Key = "GfxSss"; Label = "Subsurface Scattering"; Type = "Cycle"; Options = @("default", "off", "low", "medium", "high", "ultra");
           Desc = "Simulates soft light passing through character skin and palm foliage for a more natural, lifelike look." }
        @{ Key = "GfxDecals"; Label = "Decal Quality"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls the detail and visibility distance of road markings, graffiti, tire tracks, and surface damage." }
        @{ Key = "GfxWaterWaves"; Label = "Water Waves"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls ocean, canal, and pool wave simulation detail." }
        @{ Key = "GfxTrees"; Label = "Tree Quality"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls tree mesh detail and transition distance. Default is recommended to keep palm tree transitions seamless." }
        @{ Key = "TreeFix"; Label = "Full Distant Tree Detail"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Lets Tree Quality and Distant Foliage at High or Ultra show their full detail far away.`n`n• On — Default. Distant trees keep their full detail at High and Ultra. Costs some performance at those settings.`n• Off — Distant trees are held at the lower detail older versions used. Faster at High and Ultra.`n`nTakes effect the next time the game starts." }
        @{ Key = "GfxTreeTess"; Label = "Tree Tessellation"; Type = "Cycle"; Options = @("off", "on");
           Desc = "Adds tessellated geometry detail to tree trunks and branches.`n`n• Off — Recommended. Avoids palm tree and foliage flickering.`n• On — Known to make palm trees and ferns flicker, and adds GPU load. Restart required." }
        @{ Key = "GfxImposters"; Label = "Distant Foliage"; Type = "Cycle"; Options = @("default", "low", "medium", "high", "ultra");
           Desc = "Controls the quality of distant tree and skyline stand-ins. Default is recommended for smooth distance transitions." }
        @{ Key = "GfxDof"; Label = "Depth of Field"; Type = "Cycle"; Options = @("on", "off", "default");
           Desc = "Toggles cinematic background blur.`n`n• On — Keeps the game's standard lens blur at long distances.`n• Off — Removes distance blur so the entire skyline stays crisp and in focus." }
        @{ Key = "GfxVignette"; Label = "Vignette"; Type = "Cycle"; Options = @("on", "off");
           Desc = "Toggles the darkened lens border around the edges of the screen.`n`n• On — Keeps the game's default edge darkening.`n• Off — Strips the vignette for a cleaner, evenly lit frame." }
        @{ Key = "HeatHaze"; Label = "Heat Haze"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Toggles the shimmering heat distortion above roads and hot surfaces.`n`n• On — The game's default heat shimmer.`n• Off — Removes the distortion for a steadier, clearer distant view.`n`nNote: Some players see more visible dithering on distant trees and hair with Heat Haze off. If that happens, turn it back On." }
        @{ Key = "GfxMotionBlur"; Label = "Motion Blur"; Type = "Cycle"; Options = @("off", "on", "default");
           Desc = "Controls camera and high-speed movement blur." }
        @{ Key = "GfxSharpening"; Label = "Image Sharpening"; Type = "Cycle"; Options = @("off", "0.1", "0.2", "0.3", "0.5", "0.7", "1");
           Desc = "Adds an extra post-upscale sharpening pass.`n`n• Off — Recommended with DLSS Ray Reconstruction to keep road lines and thin edges clean.`n• 0.1 – 0.2 — Subtle extra crispness if preferred." }
        @{ Key = "GfxMipBias"; Label = "Texture Sharpness Bias"; Type = "Cycle"; Options = @("default", "-0.5", "-0.25", "0.25", "0.5");
           Desc = "Shifts how aggressively high-resolution textures load at a distance.`n`n• Default — Uses automatic upscaler bias.`n• Negative values — Sharper distant roads and signs, with slightly more shimmer." }
    )
    "UPSCALING & RR" = @(
        @{ Section = "SUPER RESOLUTION & DENOISING" }
        @{ Key = "Upscaler"; Label = "Upscaler"; Type = "Cycle"; Options = @("dlss", "fsr", "xess", "off");
           Desc = "Selects the super-resolution upscaling engine.`n`n• DLSS — Best image clarity on NVIDIA RTX GPUs and required for Ray Reconstruction.`n• FSR / XeSS — Cross-vendor upscalers.`n• Off — Uses the game's built-in console upscaler." }
        @{ Key = "UpscalerScale"; Label = "Quality Mode"; Type = "Cycle"; Options = @("dlaa", "ultra_quality", "quality", "balanced", "performance", "ultra_performance");
           Desc = "Controls internal render resolution before upscaling.`n`n• DLAA — Native resolution anti-aliasing (sharpest, heaviest).`n• Ultra Quality — Near-native clarity (77% scale).`n• Quality — Best balance of sharpness and smooth frame rates (67% scale).`n• Balanced / Performance — Higher FPS and lower VRAM usage with slightly softer detail." }
        @{ Key = "DlssPreset"; Label = "DLSS Model Preset"; Type = "Cycle"; Options = @("L", "M", "K", "J", "E", "default");
           Desc = "Selects the neural upscaling model used by DLSS Super Resolution. Only applies with Ray Reconstruction Off: with it On, DLSS uses the Ray Reconstruction Model below instead.`n`n• L — DLSS 4.5 Transformer model tuned for Ultra Performance, with the sharpest fine detail.`n• M — DLSS 4.5 Transformer model tuned for Performance mode.`n• K — DLSS 4 Transformer model with very clean motion stability.`n• J / E — Softer profiles with less shimmer on thin lines.`n• Default — K up to Balanced, M at Performance, L at Ultra Performance." }
        @{ Key = "RayReconstruction"; Label = "DLSS Ray Reconstruction"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Replaces the standard ray-tracing denoiser with NVIDIA's AI Ray Reconstruction.`n`n• On — Significantly cleaner reflections, indirect lighting, and fog.`n• Off — Uses standard DLSS Super Resolution and saves ~300–500 MB of VRAM." }
        @{ Key = "RrJitter32"; Label = "Ray Reconstruction Sample Pattern"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "How many sub-pixel camera positions Ray Reconstruction cycles through.`n`n• On — Default. At least 32 positions, as NVIDIA recommends: cleaner reflections and lighting, slightly softer in motion.`n• Off — The game's own pattern: a little sharper in motion, noisier reflections.`n`nOnly applies while Ray Reconstruction is on." }
        @{ Key = "RrPreset"; Label = "Ray Reconstruction Model"; Type = "Cycle"; Options = @("default", "D", "E", "F");
           Desc = "Chooses the Ray Reconstruction model. With Ray Reconstruction On this replaces the DLSS Model Preset above (Ray Reconstruction denoises and upscales in one model).`n`n• Default — Automatically selects the recommended driver model.`n• D — Sharper reflections and surface detail.`n• E / F — Stronger temporal stability on noisy shadows and fog." }
        @{ Section = "FRAME GENERATION & LATENCY" }
        @{ Key = "FgMode"; Label = "Frame Generation"; Type = "Cycle"; Options = @("off", "2x", "3x", "4x", "5x", "6x");
           Desc = "Generates intermediate frames between game frames.`n`n• Off — Native frames only, lowest latency and VRAM usage.`n• 2x – 6x — Supported by DLSS FG and MVFG.`n• Note — XeSS FG supports 2x – 4x (5x/6x clamp to 4x); FSR FG runs at 2x." }
        @{ Key = "FgGenerator"; Label = "Frame Generator"; Type = "Cycle"; Options = @("dlss", "skodar", "xess", "fsr", "mvfg");
           Desc = "Selects the frame generation backend (compatible with DLSS, FSR, and XeSS upscaling).`n`n• DLSS — NVIDIA RTX AI frame generation (2x–6x).`n• Skodar — NVIDIA Streamline swap-chain frame generation (takes effect on restart).`n• XeSS — Intel XeSS Frame Generation (2x–4x across Intel, AMD, and NVIDIA GPUs).`n• FSR — AMD FidelityFX 2x frame generation.`n• MVFG — Built-in motion-vector frame generator (works on any GPU up to 6x)." }
        @{ Key = "FgBackend"; Label = "DLSS FG Pacing"; Type = "Cycle"; Options = @("streamline", "larp");
           Desc = "Chooses the frame pacing engine when Frame Generator is set to DLSS.`n`n• Streamline — NVIDIA Streamline pacer for steadier frame times.`n• Larp — Built-in engine frame pacer." }
        @{ Key = "SlBuffers"; Label = "Frame Gen Buffering"; Type = "Cycle"; Options = @("3", "2");
           Desc = "How many swap-chain buffers Streamline frame generation uses (only with Streamline pacing).`n`n• 3 — Default. Smoothest pacing.`n• 2 — Slightly lower latency and VRAM, at the risk of less even pacing." }
        @{ Key = "Reflex"; Label = "NVIDIA Reflex"; Type = "Cycle"; Options = @("on", "boost", "off");
           Desc = "Reduces system latency and paces Frame Generation cleanly.`n`n• On — Recommended default.`n• Boost — Keeps GPU clocks elevated during CPU-heavy scenes.`n• Off — Disables low-latency pacing." }
    )
    "DLSS 5" = @(
        @{ Section = "NEURAL RENDERING" }
        @{ Key = "Dlss5Mode"; Label = "DLSS 5 Mode"; Type = "Cycle"; Options = @("Native", "RenoDX", "Off");
           Desc = "Enables AI neural relighting and surface detail synthesis over the rendered image.`n`n• Native — Recommended. Runs inside the game with its real depth and motion data, no ReShade needed (also toggleable live in the F10 menu).`n• RenoDX — Runs through the RenoDX DLSS 5 ReShade add-on instead. Needs ReShade (dxgi.dll) and renodx-dlss5.addon64 in the bin folder; F8 toggles it in game.`n• Off — Disables DLSS 5 completely." }
        @{ Key = "Dlss5Scale"; Label = "Working Resolution"; Type = "Cycle"; Options = @("85%", "100%", "50%");
           Desc = "The resolution the DLSS 5 network runs at, as a share of the output.`n`n• 85% — NVIDIA's quality step. Recommended.`n• 100% — Full resolution. Sharpest, heaviest.`n• 50% — NVIDIA's performance step. Much lighter, softer." }
        @{ Key = "Dlss5Preset"; Label = "Neural Model Preset"; Type = "Cycle"; Options = @("Default", "A");
           Desc = "Which DLSS 5 neural rendering preset runs.`n`n• Default — Preset B, the runtime's default.`n• A — The alternate preset, to compare stability and fine detail." }
        @{ Section = "FINE TUNING" }
        @{ Key = "Dlss5Intensity"; Label = "Overall Intensity"; Type = "Slider"; Min = 0; Max = 100; Step = 1;
           Desc = "Master strength of the DLSS 5 neural rendering pass (0 – 100%). Default 9% is the runtime's tuned value; high values can look overprocessed or produce artifacts." }
        @{ Key = "Dlss5Structure"; Label = "Surface Detail"; Type = "Slider"; Min = 0; Max = 100; Step = 1;
           Desc = "Controls fine material micro-detail synthesis. Lower this if surfaces look overly sharp or grainy." }
        @{ Key = "Dlss5LocalTone"; Label = "Local Contrast"; Type = "Slider"; Min = 0; Max = 100; Step = 1;
           Desc = "Shapes local shadow and highlight contrast across objects and interiors." }
        @{ Key = "Dlss5Skin"; Label = "Skin Detail"; Type = "Slider"; Min = 0; Max = 100; Step = 1;
           Desc = "Controls neural detail specifically on character faces and skin. Lower to 50–80% for a softer, more natural look." }
    )
    "PERFORMANCE" = @(
        @{ Section = "MEMORY & CPU OPTIMIZATION" }
        @{ Key = "CardBudget"; Label = "VRAM Target"; Type = "Slider"; Min = 4000; Max = $CardBudgetMax; Step = 100;
           Desc = "Sets the target VRAM ceiling the engine aims to stay under. The range goes up to your card's memory minus about 1 GB.`n`nRecommended: 5200 MB (6 GB cards), 6800 (8 GB), 8200 (10 GB), 9600 (12 GB), 12800 (16 GB), 16000 (20 GB), 20000 (24 GB+).`n`n• Lower — Extra headroom when combining heavy presets with DLSS 5.`n• Higher — Keeps more textures resident at the risk of hitting Windows memory limits." }
        @{ Key = "VramGuard"; Label = "8 GB VRAM Guard"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Only applies to cards with 8 GB of VRAM or less.`n`n• On — Recommended. Keeps texture streaming at Medium or below and texture sharpness at the game's default, whatever preset you pick, so dense areas and interiors don't overflow video memory (which drops FPS to single digits).`n• Off — Uses the preset's values as-is." }
        @{ Key = "AliasShare"; Label = "Shared Render Pools"; Type = "Cycle"; Options = @("Auto", "On", "Off");
           Desc = "Lets render targets that are never used at the same time share video memory.`n`n• Auto — Default. On for cards whose VRAM budget is under 10 GB, off for bigger cards.`n• On — Always share (saves VRAM).`n• Off — Never share." }
        @{ Key = "Workers"; Label = "Render Worker Threads"; Type = "Cycle"; Options = @("Auto", "4", "6", "8", "10", "12", "16");
           Desc = "How many CPU threads record graphics commands in parallel.`n`n• Auto — Default. Picked from your CPU's cores.`n• 4 – 16 — A fixed count; fewer leaves more cores for the game itself." }
        @{ Key = "PreloadMode"; Label = "Shader Preload"; Type = "Cycle"; Options = @("full", "essential", "off");
           Desc = "How many shaders and pipelines are warmed up while the game loads.`n`n• Full — Default. Fewest stutters in play.`n• Essential — Faster loading, a few more first-time stutters.`n• Off — Fastest loading; everything compiles as it's first seen." }
        @{ Key = "SendAsPrepared"; Label = "Pipelined Submission"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "Experimental command submission mode.`n`n• Off — Recommended for clean, artifact-free rendering.`n• On — Splits GPU submissions early; may cause tile striping on some frames." }
        @{ Key = "BackgroundFps"; Label = "Background FPS Cap"; Type = "Cycle"; Options = @("Off", "15 FPS", "30 FPS", "60 FPS");
           Desc = "Limits frame rate and reduces GPU/CPU power draw while the game is minimized or Alt-Tabbed." }
        @{ Key = "CaptureKey"; Label = "Mouse Release Key"; Type = "Cycle"; Options = @("F6", "F7", "F11", "Insert", "Off");
           Desc = "The key that frees and recaptures the mouse in game. Move it if F6 clashes with another tool, or turn it off (F10 still frees the mouse)." }
        @{ Key = "TlasFastTrace"; Label = "Fast Ray Traversal"; Type = "Cycle"; Options = @("Off", "On");
           Desc = "How the top-level ray-tracing structure is built each frame.`n`n• Off — Default. Built fast (less CPU/GPU build time each frame).`n• On — Built for faster ray traversal (can help GPU-bound ray tracing, costs more build time)." }
        @{ Key = "EnableLog"; Label = "Performance Logging"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Records periodic frame-rate, CPU timing, and VRAM diagnostics during gameplay for troubleshooting." }
    )
    "MAINTENANCE" = @(
        @{ Section = "SHADER CACHE" }
        @{ Key = "_PrecompileOffline"; Label = "Precompile Shader Cache"; Type = "Action"; ActionText = "PRECOMPILE";
           Desc = "Precompiles cached pipeline recipes ahead of time with a live progress bar (pipelines done, speed, and time left), so the game doesn't stutter compiling them while you play.`n`nYou can cancel anytime; everything compiled so far is kept. Output is saved to logs\precompile.log." }
        @{ Key = "_BrowseCache"; Label = "Shader Cache Folder"; Type = "Action"; ActionText = "BROWSE";
           Desc = "Select a custom folder for compiled shaders (useful if your Windows username contains non-English/Cyrillic characters or you want the cache on another drive)." }
        @{ Section = "GAME FILES & SAVES" }
        @{ Key = "_BrowseGame"; Label = "Game Installation Folder"; Type = "Action"; ActionText = "BROWSE";
           Desc = "Select the folder where your game files are installed." }
        @{ Key = "_ImportSaves"; Label = "Import Saves From Another Build"; Type = "Action"; ActionText = "IMPORT";
           Desc = "Copies your saves from another larp build (LMB, LarpCeption, Frontier...) into LarpSandwich.`n`nPick that build's folder (or its data folder). The launcher finds its saves inside, backs up your current LarpSandwich saves to data\7952987A\saves.backup-<date>, then copies them in.`n`nCancel the folder picker to import from the stock larp location (%LOCALAPPDATA%\larp\data)." }
    )
    "CREDITS" = @(
        @{ Section = "BUILD CREDITS" }
        @{ Key = "_CredLmb"; Label = "Larp More Better (LMB 0.7.0-experimental)"; Type = "Info"; Tag = "CORE BASE";
           Desc = "The core runtime base powering the game (`e6c0b959`).`n`n• Native SSE4a insertq SSE2 thunks reducing CPU exception overhead`n• Proactive background VRAM trimmer, emergency OOM reclaim/retry, and placed slabs/RTs`n• DLSS reactive/transparency mask combiner, pause-menu Settings & Exit, and achievements`n• Native ray-traced global illumination, reflections, shadows, and shader tuning table" }
        @{ Key = "_CredLarpception"; Label = "LarpCeption"; Type = "Info"; Tag = "DLSS 5 & HUD";
           Desc = "Visual features and interface carried forward onto the LMB base.`n`n• Native DLSS 5 Neural Rendering integration with live in-game controls`n• Custom Vice City performance HUD and settings menu`n• TrueKeys keyboard support and launcher foundation" }
        @{ Key = "_CredVodka"; Label = "VODKA (v0.7.6 – v0.8.0)"; Type = "Info"; Tag = "VRAM, PACING & FIXES";
           Desc = "Memory, pacing and many fixes.`n`n• Recycled GPU query pools to cut down mid-frame micro-stutters`n• Live VRAM cleanup, and frees unused fallback upscaler memory while Ray Reconstruction is active`n• DLSS 5 on the finished picture (openNR design)`n• Streetlamp and point-light shadow fix (by PandaChanMan)`n• Sunlight black-square fix (adapted from frizzynero's Whiskey)`n• Crash guard for busy scenes, and faster texture decoding (Sergey Aksenov's fast-bcpack)`n• Rain fix integration (based on KetcappDev's rain fix)" }
        @{ Key = "_CredKelvaroq"; Label = "Kelvaroq (0.3.1)"; Type = "Info"; Tag = "SHADERS & SPEED";
           Desc = "Graphics shader and CPU submission speedups.`n`n• 14 hand-optimized shaders for volumetrics, clouds, lighting, and final composite`n• Faster mesh geometry output handling to reduce GPU overhead`n• Background GPU memory cleanup so releasing memory doesn't stall frames" }
        @{ Key = "_CredDarner"; Label = "Darner"; Type = "Info"; Tag = "CUTSCENES & RAM";
           Desc = "Presentation and memory-transfer quality-of-life improvements.`n`n• Keeps large GPU shader writes on the graphics card instead of copying them back to RAM`n• Automatically pauses Frame Generation during full-screen video cutscenes to prevent artifacts" }
        @{ Key = "_CredDelusion"; Label = "Delusion (2.0.0-rc.1)"; Type = "Info"; Tag = "RT CACHE & HEAPS";
           Desc = "Multi-threaded ray-tracing and VRAM packing optimizations.`n`n• 32-shard ray-tracing prebuild cache to cut CPU lock contention across threads`n• Best-fit VRAM heap gap placement to reduce memory fragmentation while driving" }
        @{ Key = "_CredBandaid"; Label = "bandaid (0.0.1)"; Type = "Info"; Tag = "AUDIO & CPU";
           Desc = "Audio decoding and CPU scheduling optimizations.`n`n• Native C libopus 1.5.2 compiled from source with SIMD fast paths for faster game audio decoding`n• High Windows process QoS and physical-core-first thread spreading to reduce background CPU contention" }
        @{ Key = "_CredVictorySuspect"; Label = "VIctory Suspect (v1.0)"; Type = "Info"; Tag = "HEAPS & STREAMING";
           Desc = "Multi-threaded memory, VRAM, and driving streaming improvements (with VODKA v0.7.7 fixes).`n`n• Separate memory pool locks by type so uploads, VRAM, and readbacks don't block each other`n• Automatic 128 MB asset-streaming headroom on 20 GB+ RAM PCs for smoother fast driving`n• Shared GPU constant buffer pool so idle command lists release VRAM instead of holding it" }
        @{ Key = "_CredDarlingLucia"; Label = "DarlingLucia (v2.4.20)"; Type = "Info"; Tag = "CAMERA & AUDIO";
           Desc = "Gameplay camera, live population, and audio optimizations.`n`n• Dry audio reverb option for Potato and Low presets to save CPU time without muting sounds`n• Custom Camera FOV sliders for third-person and first-person on foot and in vehicles`n• Live crowd and traffic density scaling in the F10 menu`n• Mouse-wheel sniper scope zoom without accidentally opening the phone" }
        @{ Key = "_CredFidelity"; Label = "Fidelity (808squigg)"; Type = "Info"; Tag = "RT SHADOWS, RR & CLARITY";
           Desc = "Ray-traced shadow, reflection, tree and Ray Reconstruction upgrades.`n`n• Sharper DLSS Ray Reconstruction reflections by bypassing redundant pre-denoising spatial blur`n• Ray Reconstruction guides from the main camera only, and 32+ jitter positions`n• Mip detail fix around pixel-shader branches so road normals and specular highlights stay clean`n• Upgraded RT sun and local-light shadows (25 shaders), plus the local-light black-square fix`n• Tree Quality v10: sharper distant trees and foliage`n• Multi-threaded command list recording (with VODKA / ReVictory)`n• Brought Foxhound's Ray Reconstruction work over (see Beer)" }
        @{ Key = "_CredBeer"; Label = "Beer (Foxhound, 0.13)"; Type = "Info"; Tag = "RAY RECONSTRUCTION & WATER";
           Desc = "Ray Reconstruction improvements, ported by way of Fidelity.`n`n• Water and glass guides, and the water reflection noise fix`n• Less smearing on reflections of moving cars`n• Skin lighting guide for cleaner faces and hands (with Beer's VRAM fix)`n• Ray-traced sun shadows cleaned up by Ray Reconstruction`n• Full-grid reflections under Ray Reconstruction`n• Updated water volumetric lighting shaders" }
        @{ Key = "_CredAmelo"; Label = "Amelo32 (larp fork)"; Type = "Info"; Tag = "FIXES";
           Desc = "Fixes brought over from Amelo32's fork.`n`n• Black squares in ray-traced local shadows (from Fidelity)`n• Flickering blocks and noise in volumetric fog (from LarpCity)`n• Ray Reconstruction reflection distances with some camera depth setups" }
        @{ Key = "_CredKetcapp"; Label = "KetcappDev"; Type = "Info"; Tag = "RAIN FIX";
           Desc = "Larp Universal Rain Fix, built in as Dynamic Weather / Rain Fix." }
        @{ Key = "_CredLarpCity"; Label = "LarpCity community"; Type = "Info"; Tag = "AUDIO & SHADERS";
           Desc = "Fixes from the LarpCity project.`n`n• Audio falls back to stereo if spatial audio fails to start`n• Volumetric fog flicker fix" }
        @{ Key = "_CredCustom"; Label = "LarpSandwich"; Type = "Info"; Tag = "CUSTOM TUNING";
           Desc = "Curated tuning, presets, and camera/HUD quality-of-life upgrades.`n`n• Potato to Cinematic presets with VRAM guidance and automatic picks for 6 GB / 8 GB cards`n• Full-resolution Ray Reconstruction reflections at every GI level`n• F10 menu that stays in sync with the launcher`n• Vice City F9 performance HUD (rolling AVG FPS, 1% Low, MAX FPS) & matching F10 settings menu`n• First-Person toggle remapped to F6 so F7 stays free for Menyoo`n• Portable x86-64-v3 build tuned for desktop gaming PCs" }
    )
}

$CustomPresetText = "CUSTOM CONFIGURATION`n`nYou have manually adjusted one or more graphics settings.`n`nCycle this option left or right at any time to apply a curated preset, or keep tuning individual sliders below."

function Format-PresetValue($v) {
    if ($null -eq $v -or "$v" -eq "" -or "$v" -eq "default") { return "console" }
    $t = "$v"
    return $t.Substring(0, 1).ToUpperInvariant() + $t.Substring(1)
}

# A preset's description, built from its values so it always says what the preset does,
# with its VRAM recommendation and a warning when the detected card has less.
function Get-PresetDescription($preset) {
    if (-not $GfxPresets.Contains($preset)) { return $CustomPresetText }
    $p = $GfxPresets[$preset]
    $f = { param($k) Format-PresetValue $p[$k] }
    $scale = @{ ultra_performance = "Ultra Performance"; performance = "Performance"; balanced = "Balanced"; quality = "Quality"; ultra_quality = "Ultra Quality"; dlaa = "DLAA" }[$p.UpscalerScale]
    $model = if ($p.DlssPreset -eq "default") { "Auto" } else { $p.DlssPreset }
    $console = if ($p.Console -eq "series-s") { "Series S" } else { "Series X" }
    $need = $p.VramGb
    $vram = "RECOMMENDED VRAM — $need GB or more at 1440p (about $($need + 2) GB at 4K)."
    if ($script:VramMb -gt 0) {
        $have = [Math]::Round($script:VramMb / 1024)
        if ($have -lt $need) {
            $pick = if ($have -le 6) { "Low or Potato" } elseif ($have -le 8) { "Medium or Low" } elseif ($have -le 10) { "Optimized" } else { "High or Ultra" }
            $vram += "`nWARNING — your card has $have GB. Expect stutter, hitches or blurry textures (worst indoors and when driving fast). Try $pick instead."
        }
    }
    $draw = if ($p.GfxLodScale -eq "default") { "console" } else { "$($p.GfxLodScale)×" }
    $detail = "Texture streaming $(& $f 'GfxTexStreaming') · Distant foliage $(& $f 'GfxImposters') · Trees $(& $f 'GfxTrees') · Draw distance $draw · Tessellation $(& $f 'GfxTessellation')"
    if ($p.Ini.ContainsKey("texture_detail")) { $detail += " · Textures $($p.Ini.texture_detail)" }
    $water = "Quality $(& $f 'GfxWaterQuality') · Waves $(& $f 'GfxWaterWaves')"
    if ($p.Ini.ContainsKey("water_reflection_res_x")) { $water += " · Reflections $($p.Ini.water_reflection_res_x)×$($p.Ini.water_reflection_res_y)" }
    $lines = @(
        $p.Title, "", $vram, "", $p.Intro, "",
        "• Upscaling — $console profile · DLSS $scale · Model $model · Ray Reconstruction $($p.RayReconstruction)",
        "• Lighting — GI $(& $f 'GfxGi') · Lighting $(& $f 'GfxLighting') · Reflections $(& $f 'GfxReflections') · Volumetrics $(& $f 'GfxVolumetrics') · Ray tracing $(& $f 'GfxBvh')",
        "• Shadows — Sun $(& $f 'GfxDirShadows') · Local $(& $f 'GfxLocalShadows') · Soft $(& $f 'GfxSoftShadows') · Ray-traced sun $(& $f 'GfxRtDirShadows') · Ray-traced local $(& $f 'GfxRtLocalShadows')",
        "• Detail — $detail",
        "• Water — $water"
    )
    if ($p.Env.ContainsKey("LARP_CROWD_DENSITY")) {
        $lines += "• World — Crowds $([int]([double]$p.Env.LARP_CROWD_DENSITY * 100))% · Traffic $([int]([double]$p.Env.LARP_TRAFFIC_DENSITY * 100))%"
    }
    $limits = @()
    if ($p.ContainsKey("CardBudget")) { $limits += "$($p.CardBudget) MB card budget" }
    if ($p.StreamBudget -gt 0) { $limits += "$($p.StreamBudget) MB texture streaming" }
    if ($limits.Count -gt 0) { $lines += "• Memory limits — " + ($limits -join " · ") }
    $lines += "• Always off — tree tessellation (palm flicker)"
    $lines += "• Left as you set them — frame generation, sharpening, depth of field, motion blur, vignette"
    $lines += "`n'console' means the game's own value for the profile above."
    return ($lines -join "`n")
}

[xml]$Xaml = @"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="LarpSandwich"
        Width="1120" Height="660" MinWidth="940" MinHeight="580"
        WindowStartupLocation="CenterScreen"
        Background="#0A0A0D" Foreground="#FFFFFF" FontFamily="Bahnschrift, Segoe UI">
    <Window.Resources>
        <LinearGradientBrush x:Key="ViceBg" StartPoint="0,1" EndPoint="1,0">
            <GradientStop Color="#2B143B" Offset="0.0"/>
            <GradientStop Color="#562666" Offset="0.48"/>
            <GradientStop Color="#92448C" Offset="0.85"/>
            <GradientStop Color="#B3589D" Offset="1.0"/>
        </LinearGradientBrush>
        <LinearGradientBrush x:Key="EditorialWash" StartPoint="0,1" EndPoint="1,0">
            <GradientStop Color="#DF241033" Offset="0.0"/>
            <GradientStop Color="#CC461E56" Offset="0.48"/>
            <GradientStop Color="#C4783576" Offset="0.85"/>
            <GradientStop Color="#CC964586" Offset="1.0"/>
        </LinearGradientBrush>
        <SolidColorBrush x:Key="ActiveRowBrush" Color="#F4FFFFFF"/>
        <Style x:Key="TabBtn" TargetType="Button">
            <Setter Property="Focusable" Value="False"/>
            <Setter Property="BorderThickness" Value="0"/>
            <Setter Property="FontSize" Value="12"/>
            <Setter Property="FontWeight" Value="Bold"/>
            <Setter Property="Padding" Value="13,5"/>
            <Setter Property="Margin" Value="0,0,4,0"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="bd" Background="{TemplateBinding Background}" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="bd" Property="Opacity" Value="0.88"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>
        <Style x:Key="BottomBtn" TargetType="Button">
            <Setter Property="Background" Value="Transparent"/>
            <Setter Property="Foreground" Value="#D8FFFFFF"/>
            <Setter Property="BorderThickness" Value="0"/>
            <Setter Property="Padding" Value="10,6"/>
            <Setter Property="FontWeight" Value="SemiBold"/>
            <Setter Property="FontSize" Value="12"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="bd" Background="{TemplateBinding Background}" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="bd" Property="Background" Value="#24FFFFFF"/>
                                <Setter Property="Foreground" Value="#FFFFFF"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>
        <Style x:Key="LaunchBtn" TargetType="Button">
            <Setter Property="Background" Value="#FFFFFF"/>
            <Setter Property="Foreground" Value="#2A1438"/>
            <Setter Property="BorderThickness" Value="0"/>
            <Setter Property="Padding" Value="28,10"/>
            <Setter Property="FontWeight" Value="Bold"/>
            <Setter Property="FontSize" Value="13"/>
            <Setter Property="Cursor" Value="Hand"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Button">
                        <Border x:Name="bd" Background="{TemplateBinding Background}" Padding="{TemplateBinding Padding}">
                            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
                        </Border>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="bd" Property="Background" Value="#F7B3DB"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>
        <Style x:Key="FlatScrollThumb" TargetType="Thumb">
            <Setter Property="OverridesDefaultStyle" Value="True"/>
            <Setter Property="IsTabStop" Value="False"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="Thumb">
                        <Border x:Name="thumb" Background="#78F7B3DB" Margin="2,0"/>
                        <ControlTemplate.Triggers>
                            <Trigger Property="IsMouseOver" Value="True">
                                <Setter TargetName="thumb" Property="Background" Value="#CCF7B3DB"/>
                            </Trigger>
                            <Trigger Property="IsDragging" Value="True">
                                <Setter TargetName="thumb" Property="Background" Value="#FFFFFFFF"/>
                            </Trigger>
                        </ControlTemplate.Triggers>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>
        <Style TargetType="ScrollBar">
            <Setter Property="OverridesDefaultStyle" Value="True"/>
            <Setter Property="Width" Value="8"/>
            <Setter Property="MinWidth" Value="8"/>
            <Setter Property="Background" Value="Transparent"/>
            <Setter Property="Template">
                <Setter.Value>
                    <ControlTemplate TargetType="ScrollBar">
                        <Grid Background="Transparent" Margin="2,0,0,0">
                            <Border Background="#18FFFFFF" Width="4" HorizontalAlignment="Center"/>
                            <Track x:Name="PART_Track" IsDirectionReversed="True" Width="8">
                                <Track.DecreaseRepeatButton>
                                    <RepeatButton Command="ScrollBar.PageUpCommand" Opacity="0" Focusable="False"/>
                                </Track.DecreaseRepeatButton>
                                <Track.Thumb>
                                    <Thumb Style="{StaticResource FlatScrollThumb}"/>
                                </Track.Thumb>
                                <Track.IncreaseRepeatButton>
                                    <RepeatButton Command="ScrollBar.PageDownCommand" Opacity="0" Focusable="False"/>
                                </Track.IncreaseRepeatButton>
                            </Track>
                        </Grid>
                    </ControlTemplate>
                </Setter.Value>
            </Setter>
        </Style>
    </Window.Resources>

    <Grid Background="{StaticResource ViceBg}">
        <!-- Crisp Official Artwork Backdrop with Vice City Color Wash -->
        <Image x:Name="ImgBackdrop" Stretch="UniformToFill" Opacity="0.24" IsHitTestVisible="False"/>
        <Rectangle Fill="{StaticResource EditorialWash}" IsHitTestVisible="False"/>

        <Viewbox Stretch="Uniform" StretchDirection="Both">
        <Grid Width="1140" Height="655" Margin="32,22,32,18">
            <Grid.RowDefinitions>
                <RowDefinition Height="Auto"/>
                <RowDefinition Height="Auto"/>
                <RowDefinition Height="*"/>
                <RowDefinition Height="Auto"/>
            </Grid.RowDefinitions>

            <!-- Masthead: Square Game Tile + Bold Title + Plain Hardware Spec Line -->
            <Border Grid.Row="0" BorderBrush="#2EFFFFFF" BorderThickness="0,0,0,1" Padding="0,0,0,12" Margin="0,0,0,14">
                <DockPanel LastChildFill="True">
                    <StackPanel DockPanel.Dock="Left" Orientation="Horizontal" VerticalAlignment="Center">
                        <Border BorderBrush="#55FFFFFF" BorderThickness="1" Width="38" Height="38" Margin="0,0,14,0" Background="#141418">
                            <Image x:Name="ImgBrandLogo" Stretch="UniformToFill"/>
                        </Border>
                        <TextBlock Text="LARPSANDWICH" FontSize="26" FontWeight="Bold" Foreground="#FFFFFF" VerticalAlignment="Center"/>
                    </StackPanel>
                    <TextBlock x:Name="TxtSysSpecs" Text="Detecting hardware..." FontSize="11.5" FontWeight="SemiBold" Foreground="#A8FFFFFF" VerticalAlignment="Center" HorizontalAlignment="Right"/>
                </DockPanel>
            </Border>

            <!-- Flush Rockstar-Style Tab Bar -->
            <StackPanel Grid.Row="1" Orientation="Horizontal" Margin="0,0,0,16" VerticalAlignment="Center">
                <Border Background="#22FFFFFF" BorderBrush="#44FFFFFF" BorderThickness="1" Padding="7,4" Margin="0,0,8,0" VerticalAlignment="Center">
                    <TextBlock Text="Q" Foreground="#FFFFFF" FontWeight="Bold" FontSize="11"/>
                </Border>
                <StackPanel x:Name="TabStrip" Orientation="Horizontal"/>
                <Border Background="#22FFFFFF" BorderBrush="#44FFFFFF" BorderThickness="1" Padding="7,4" Margin="8,0,0,0" VerticalAlignment="Center">
                    <TextBlock Text="E" Foreground="#FFFFFF" FontWeight="Bold" FontSize="11"/>
                </Border>
            </StackPanel>

            <!-- Main Two-Column Sharp Editorial Layout -->
            <Grid Grid.Row="2">
                <Grid.ColumnDefinitions>
                    <ColumnDefinition Width="58*"/>
                    <ColumnDefinition Width="16"/>
                    <ColumnDefinition Width="42*"/>
                </Grid.ColumnDefinitions>

                <!-- Left Settings Column -->
                <Border Grid.Column="0" Background="#9012061E" BorderBrush="#28FFFFFF" BorderThickness="1" Padding="10,10,6,10">
                    <ScrollViewer VerticalScrollBarVisibility="Auto" Padding="0,0,8,0">
                        <StackPanel x:Name="RowsPanel"/>
                    </ScrollViewer>
                </Border>

                <!-- Right Context Description Column -->
                <Border Grid.Column="2" Background="#A8140822" BorderBrush="#34F7B3DB" BorderThickness="1">
                    <Grid>
                        <Grid.RowDefinitions>
                            <RowDefinition Height="2"/>
                            <RowDefinition Height="Auto"/>
                            <RowDefinition Height="*"/>
                            <RowDefinition Height="Auto"/>
                        </Grid.RowDefinitions>
                        <Rectangle Grid.Row="0" Fill="#F7B3DB"/>
                        <TextBlock x:Name="TxtDescTitle" Grid.Row="1" Text="CONSOLE PROFILE" FontSize="17" FontWeight="Bold" Foreground="#FFFFFF" Margin="20,16,20,10"/>
                        <ScrollViewer Grid.Row="2" VerticalScrollBarVisibility="Auto" Margin="20,0,14,12">
                            <TextBlock x:Name="TxtDescBody" Text="" FontFamily="Segoe UI" FontSize="13.5" Foreground="#EEFFFFFF" TextWrapping="Wrap" LineHeight="21"/>
                        </ScrollViewer>
                        <Border x:Name="BoxExtraInfo" Grid.Row="3" Background="#4A10051A" BorderBrush="#30F7B3DB" BorderThickness="0,1,0,0" Padding="20,12">
                            <TextBlock x:Name="TxtExtraInfo" FontFamily="Segoe UI" FontSize="11.5" FontWeight="SemiBold" Foreground="#F7B3DB" TextWrapping="Wrap" LineHeight="19"/>
                        </Border>
                    </Grid>
                </Border>
            </Grid>

            <!-- Shader Precompile Progress Panel (shown over the settings while precompiling) -->
            <Border x:Name="PcOverlay" Grid.Row="2" Background="#FF100518" BorderBrush="#34F7B3DB" BorderThickness="1" Visibility="Collapsed">
                <Grid VerticalAlignment="Center" Margin="70,0">
                    <StackPanel>
                        <Rectangle Height="2" Fill="#F7B3DB" Margin="0,0,0,18"/>
                        <TextBlock Text="PRECOMPILING SHADER CACHE" FontSize="22" FontWeight="Bold" Foreground="#FFFFFF"/>
                        <TextBlock x:Name="PcStage" Text="Starting..." FontFamily="Segoe UI" FontSize="14" Foreground="#F7B3DB" Margin="0,8,0,18"/>
                        <Grid>
                            <ProgressBar x:Name="PcBar" Height="16" Minimum="0" Maximum="100" Value="0" Foreground="#F7B3DB" Background="#26FFFFFF" BorderThickness="0"/>
                        </Grid>
                        <DockPanel Margin="0,10,0,0" LastChildFill="True">
                            <TextBlock x:Name="PcPercent" DockPanel.Dock="Right" Text="" FontSize="18" FontWeight="Bold" Foreground="#FFFFFF"/>
                            <TextBlock x:Name="PcDetail" Text="" FontFamily="Segoe UI" FontSize="13" Foreground="#DDFFFFFF" VerticalAlignment="Center"/>
                        </DockPanel>
                        <TextBlock x:Name="PcLastLine" Text="" FontFamily="Segoe UI" FontSize="12" Foreground="#FFB3B3" Margin="0,16,0,0" TextWrapping="Wrap" Visibility="Collapsed"/>
                        <StackPanel Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,22,0,0">
                            <Button x:Name="PcBtnLog" Style="{StaticResource BottomBtn}" Content="OPEN PRECOMPILE LOG" Margin="0,0,8,0"/>
                            <Button x:Name="PcBtnCancel" Style="{StaticResource BottomBtn}" Content="CANCEL"/>
                        </StackPanel>
                    </StackPanel>
                </Grid>
            </Border>

            <!-- Classic Bottom Prompt Bar -->
            <Border Grid.Row="3" Background="#9E12061E" BorderBrush="#2EFFFFFF" BorderThickness="0,1,0,0" Padding="16,9,10,9" Margin="0,14,0,0">
                <Grid>
                    <Grid.ColumnDefinitions>
                        <ColumnDefinition Width="Auto"/>
                        <ColumnDefinition Width="*"/>
                        <ColumnDefinition Width="Auto"/>
                    </Grid.ColumnDefinitions>

                    <TextBlock x:Name="TxtCounter" Grid.Column="0" Text="1 / 5" FontSize="12.5" FontWeight="Bold" Foreground="#CCFFFFFF" VerticalAlignment="Center"/>
                    <TextBlock x:Name="TxtStatus" Grid.Column="1" Text="" FontFamily="Segoe UI" FontSize="12" Foreground="#F7B3DB" Margin="18,0" VerticalAlignment="Center" TextTrimming="CharacterEllipsis"/>

                    <StackPanel Grid.Column="2" Orientation="Horizontal" VerticalAlignment="Center">
                        <Button x:Name="BtnLog" Style="{StaticResource BottomBtn}" Margin="0,0,6,0">
                            <StackPanel Orientation="Horizontal">
                                <TextBlock Text="OPEN LOG" Margin="0,0,6,0" VerticalAlignment="Center"/>
                                <Border BorderBrush="#88FFFFFF" BorderThickness="1" Width="18" Height="18">
                                    <TextBlock Text="L" FontSize="10" FontWeight="Bold" HorizontalAlignment="Center" VerticalAlignment="Center"/>
                                </Border>
                            </StackPanel>
                        </Button>
                        <Button x:Name="BtnReset" Style="{StaticResource BottomBtn}" Margin="0,0,6,0">
                            <StackPanel Orientation="Horizontal">
                                <TextBlock Text="RESTORE" Margin="0,0,6,0" VerticalAlignment="Center"/>
                                <Border BorderBrush="#88FFFFFF" BorderThickness="1" Width="18" Height="18">
                                    <TextBlock Text="R" FontSize="10" FontWeight="Bold" HorizontalAlignment="Center" VerticalAlignment="Center"/>
                                </Border>
                            </StackPanel>
                        </Button>
                        <Button x:Name="BtnSave" Style="{StaticResource BottomBtn}" Margin="0,0,12,0">
                            <StackPanel Orientation="Horizontal">
                                <TextBlock Text="SAVE" Margin="0,0,6,0" VerticalAlignment="Center"/>
                                <Border BorderBrush="#88FFFFFF" BorderThickness="1" Width="18" Height="18">
                                    <TextBlock Text="S" FontSize="10" FontWeight="Bold" HorizontalAlignment="Center" VerticalAlignment="Center"/>
                                </Border>
                            </StackPanel>
                        </Button>
                        <Button x:Name="BtnLaunch" Style="{StaticResource LaunchBtn}" Content="LAUNCH GAME"/>
                    </StackPanel>
                </Grid>
            </Border>
        </Grid>
        </Viewbox>
    </Grid>
</Window>
"@

$Reader = New-Object System.Xml.XmlNodeReader $Xaml
$Window = [Windows.Markup.XamlReader]::Load($Reader)
$iconFile = Join-Path $ScriptDir "LarpSandwich.ico"
if (-not (Test-Path $iconFile)) { $iconFile = Join-Path $Root "LarpSandwich.ico" }
if (Test-Path $iconFile) {
    try {
        $Window.Icon = [System.Windows.Media.Imaging.BitmapFrame]::Create([System.Uri]::new($iconFile))
        $Window.Add_SourceInitialized({
            try {
                $hwnd = (New-Object System.Windows.Interop.WindowInteropHelper $Window).Handle
                $big = [LarpTaskbarIcon]::LoadImage([IntPtr]::Zero, $iconFile, 1, 256, 256, 0x0010)
                $small = [LarpTaskbarIcon]::LoadImage([IntPtr]::Zero, $iconFile, 1, 32, 32, 0x0010)
                if ($big -ne [IntPtr]::Zero) { [void][LarpTaskbarIcon]::SendMessage($hwnd, 0x0080, [IntPtr]1, $big) }
                if ($small -ne [IntPtr]::Zero) { [void][LarpTaskbarIcon]::SendMessage($hwnd, 0x0080, [IntPtr]0, $small) }
            } catch {}
        })
    } catch {}
}
$ImgBackdrop  = $Window.FindName("ImgBackdrop")
$ImgBrandLogo = $Window.FindName("ImgBrandLogo")
if ($script:GameDir) {
    $splashPath = Join-Path $script:GameDir "xbs_splash.png"
    if (Test-Path $splashPath) {
        try {
            $bmp = New-Object System.Windows.Media.Imaging.BitmapImage
            $bmp.BeginInit()
            $bmp.UriSource = [System.Uri]::new($splashPath)
            $bmp.CacheOption = [System.Windows.Media.Imaging.BitmapCacheOption]::OnLoad
            $bmp.EndInit()
            $ImgBackdrop.Source = $bmp
        } catch {}
    }
    $logoPath = Join-Path $script:GameDir "xbs_logo_480.png"
    if (Test-Path $logoPath) {
        try {
            $bmp2 = New-Object System.Windows.Media.Imaging.BitmapImage
            $bmp2.BeginInit()
            $bmp2.UriSource = [System.Uri]::new($logoPath)
            $bmp2.CacheOption = [System.Windows.Media.Imaging.BitmapCacheOption]::OnLoad
            $bmp2.EndInit()
            $ImgBrandLogo.Source = $bmp2
        } catch {}
    }
}

$TabStrip    = $Window.FindName("TabStrip")
$RowsPanel   = $Window.FindName("RowsPanel")
$TxtDescTitle= $Window.FindName("TxtDescTitle")
$TxtDescBody = $Window.FindName("TxtDescBody")
$TxtExtraInfo= $Window.FindName("TxtExtraInfo")
$TxtSysSpecs = $Window.FindName("TxtSysSpecs")

function Get-SystemSpecsText {
    try {
        $cpuRaw = (Get-ItemProperty "HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0" -ErrorAction SilentlyContinue).ProcessorNameString
        $cpu = if ($cpuRaw) { ($cpuRaw -replace '\(R\)|\(TM\)|CPU\s*@.*$|\s+Processor', '' -replace '\s+', ' ').Trim() } else { "Unknown CPU" }
        # Dedicated cards before integrated graphics: Ryzen 7000+ and Intel CPUs list their built-in
        # GPU too ("AMD Radeon(TM) Graphics", "Intel(R) UHD Graphics"), which must never win over an RTX.
        $gpus = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -notmatch 'Basic|Microsoft|Virtual|Parsec|Remote' })
        $script:AllGpuNames = @($gpus | ForEach-Object { [string]$_.Name })
        $gpuObj = $gpus | Sort-Object {
                $n = [string]$_.Name
                if ($n -match 'NVIDIA|GeForce|RTX|GTX|Quadro') { 0 }
                elseif ($n -match 'Radeon\s*(RX|Pro|VII)|Arc\b') { 1 }
                elseif ($n -match 'Radeon\(TM\)\s*Graphics|Radeon\s*Graphics|UHD|Iris|Intel\(R\)\s*HD') { 3 }
                else { 2 }
            } | Select-Object -First 1
        $gpu = if ($gpuObj) { $gpuObj.Name.Trim() } else { "Unknown GPU" }
        $script:GpuName = $gpu
        $vramGb = 0
        try {
            $qw = (Get-ItemProperty "HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*" -Name "HardwareInformation.qwMemorySize" -ErrorAction SilentlyContinue |
                Where-Object { $_."HardwareInformation.qwMemorySize" -gt 0 } |
                Sort-Object "HardwareInformation.qwMemorySize" -Descending |
                Select-Object -First 1)."HardwareInformation.qwMemorySize"
            if ($qw -gt 0) { $vramGb = [math]::Round($qw / 1GB) }
        } catch {}
        if ($vramGb -gt 0) { $gpu = "$gpu ($vramGb GB)" }
        $ramBytes = (Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue).TotalPhysicalMemory
        $ram = if ($ramBytes -gt 0) { "$([math]::Round($ramBytes / 1GB)) GB RAM" } else { "" }
        $parts = @($gpu, $cpu, $ram) | Where-Object { $_ }
        return ($parts -join "   •   ")
    } catch {
        return "Windows x64 PC"
    }
}
$TxtSysSpecs.Text = Get-SystemSpecsText
$TxtCounter  = $Window.FindName("TxtCounter")
$TxtStatus   = $Window.FindName("TxtStatus")
$BtnLog      = $Window.FindName("BtnLog")
$BtnReset    = $Window.FindName("BtnReset")
$BtnSave     = $Window.FindName("BtnSave")
$BtnLaunch   = $Window.FindName("BtnLaunch")
$PcOverlay   = $Window.FindName("PcOverlay")
$PcStage     = $Window.FindName("PcStage")
$PcBar       = $Window.FindName("PcBar")
$PcPercent   = $Window.FindName("PcPercent")
$PcDetail    = $Window.FindName("PcDetail")
$PcLastLine  = $Window.FindName("PcLastLine")
$PcBtnLog    = $Window.FindName("PcBtnLog")
$PcBtnCancel = $Window.FindName("PcBtnCancel")

$ActiveRowBrush = $Window.FindResource("ActiveRowBrush")
$PinkBrush      = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#F58CC8")
$TrackBrush     = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#4CFFFFFF")
$DarkTextBrush  = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#241133")
$WhiteBrush     = [System.Windows.Media.Brushes]::White
$DimWhiteBrush  = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#B8FFFFFF")
$DivBrush       = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#30FFFFFF")
$TabIdleBg      = [System.Windows.Media.BrushConverter]::new().ConvertFromString("#24FFFFFF")

# --- Save import ------------------------------------------------------------------------------
# Every larp build keeps saves at <data>\7952987A\saves\<player id>\<container>~<hash>\v<n>, but each
# under its own data folder (stock: %LOCALAPPDATA%\larp\data; LarpSandwich: <here>\data), so saves
# copied by hand often land a level off, or under another player id, and the game sees none.
function Find-SavesFolder([string]$start) {
    if (-not $start -or -not (Test-Path $start)) { return $null }
    $isSaves = { param($d) (Split-Path $d -Leaf) -ieq "saves" -and @(Get-ChildItem -LiteralPath $d -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^[0-9A-Fa-f]{16}$' }).Count -gt 0 }
    if (& $isSaves $start) { return $start }
    $queue = New-Object System.Collections.Generic.Queue[object]
    $queue.Enqueue(@($start, 0))
    while ($queue.Count -gt 0) {
        $item = $queue.Dequeue(); $dir = $item[0]; $depth = $item[1]
        foreach ($sub in @(Get-ChildItem -LiteralPath $dir -Directory -ErrorAction SilentlyContinue)) {
            if ($sub.Name -match '^(cache|shader|pipelines|logs|bin|target|\.git)') { continue }
            if (& $isSaves $sub.FullName) {
                # Only this title's saves (7952987A), when the path names a title.
                if ($sub.FullName -notmatch '\\[0-9A-Fa-f]{8}\\saves$' -or $sub.FullName -match '7952987A\\saves$') { return $sub.FullName }
            }
            if ($depth -lt 5) { $queue.Enqueue(@($sub.FullName, $depth + 1)) }
        }
    }
    return $null
}

function Import-OtherSaves {
    if (Get-Process -Name "larp" -ErrorAction SilentlyContinue) {
        [System.Windows.MessageBox]::Show("Close the game before importing saves.", "Import Saves") | Out-Null
        return
    }
    $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
    $dlg.Description = "Select the other build's folder (or its data folder). Cancel = stock larp location."
    $picked = if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { $dlg.SelectedPath } else { Join-Path $env:LOCALAPPDATA "larp\data" }
    $target = Join-Path $Root "data\7952987A\saves"
    $src = Find-SavesFolder $picked
    if ($src -and ([System.IO.Path]::GetFullPath($src).TrimEnd('\') -ieq [System.IO.Path]::GetFullPath($target).TrimEnd('\'))) { $src = $null }
    if (-not $src) {
        [System.Windows.MessageBox]::Show("No saves were found in:`n$picked`n`nPick the other build's main folder or its data folder.", "Import Saves") | Out-Null
        return
    }
    $players = @(Get-ChildItem -LiteralPath $src -Directory | Where-Object { $_.Name -match '^[0-9A-Fa-f]{16}$' })
    $ours = @(Get-ChildItem -LiteralPath $target -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^[0-9A-Fa-f]{16}$' } | Select-Object -First 1)
    $ourId = if ($ours.Count -gt 0) { $ours[0].Name } else { "0009000000000001" }
    $r = [System.Windows.MessageBox]::Show("Import saves from:`n$src`n`nYour current LarpSandwich saves are backed up first.", "Import Saves", "OKCancel")
    if ($r -ne "OK") { return }
    try {
        if (Test-Path $target) {
            $backup = "$target.backup-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
            Copy-Item -LiteralPath $target -Destination $backup -Recurse -Force
        }
        New-Item -ItemType Directory -Force -Path $target | Out-Null
        foreach ($p in $players) {
            # One player in the other build: it becomes ours, whatever its id.
            $dest = if ($players.Count -eq 1) { Join-Path $target $ourId } else { Join-Path $target $p.Name }
            New-Item -ItemType Directory -Force -Path $dest | Out-Null
            Copy-Item -Path (Join-Path $p.FullName "*") -Destination $dest -Recurse -Force
        }
        $TxtStatus.Text = "Saves imported from $src" + $(if ($backup) { " (old saves backed up)" } else { "" })
        [System.Windows.MessageBox]::Show("Saves imported.`n`nFrom: $src`nTo: $target" + $(if ($backup) { "`nBackup: $backup" } else { "" }), "Import Saves") | Out-Null
    } catch {
        [System.Windows.MessageBox]::Show("Import failed: $($_.Exception.Message)", "Import Saves") | Out-Null
    }
}

function Save-Settings {
    $script:Cfg | ConvertTo-Json -Depth 3 | Set-Content -Path $SettingsPath -Encoding UTF8
    if ($script:GameDir) { Set-Content -Path $GameDirFile -Value $script:GameDir -NoNewline -Encoding UTF8 }
    Sync-TitleSettingsIni
    Sync-MenuStyleIni
    $script:SyncSnapshot = Get-SyncSnapshot
    $TxtStatus.Text = "Settings saved."
}

function Update-ExtraInfo {
    $c = $script:Cfg
    $scaleSuffix = if ($c.Dlss5Mode -ne "Off") { " $($c.Dlss5Scale)" } else { "" }
    $dlss5Txt = if ($c.Dlss5Mode -eq "Off") { "DLSS 5 Off" } else { "DLSS 5 $($c.Dlss5Mode)$scaleSuffix" }
    $rrStatus = if ($c.RayReconstruction -eq "On") { "Ray Reconstruction On" } else { "Ray Reconstruction Off" }
    $upLabel = $c.UpscalerScale.Replace("_", " ")
    $upLabel = (Get-Culture).TextInfo.ToTitleCase($upLabel)
    $consoleLabel = if ($c.Console -eq "series-x") { "Series X" } else { "Series S" }
    $TxtExtraInfo.Text = "ACTIVE PROFILE: $($c.GfxPreset)  •  $consoleLabel  •  $($c.Resolution)`nUPSCALING: $($c.Upscaler.ToUpper()) $upLabel  •  $rrStatus`nNEURAL RENDERING: $dlss5Txt"
}

function Select-Row($idx) {
    if ($script:RowControls.Count -eq 0) { return }
    $idx = [Math]::Max(0, [Math]::Min($idx, $script:RowControls.Count - 1))
    $script:SelectedIndex = $idx
    for ($i = 0; $i -lt $script:RowControls.Count; $i++) {
        $rc = $script:RowControls[$i]
        $isSel = ($i -eq $idx)
        $rc.Border.Background = if ($isSel) { $ActiveRowBrush } else { [System.Windows.Media.Brushes]::Transparent }
        $rc.Label.Foreground = if ($isSel) { $DarkTextBrush } else { $WhiteBrush }
        $rc.Label.FontWeight = if ($isSel) { "SemiBold" } else { "Normal" }
        if ($rc.ValueText) { $rc.ValueText.Foreground = if ($isSel) { $DarkTextBrush } else { $WhiteBrush } }
        if ($rc.IndexText) { $rc.IndexText.Foreground = if ($isSel) { $DarkTextBrush } else { $DimWhiteBrush } }
        if ($rc.LeftBtn)   { $rc.LeftBtn.Foreground   = if ($isSel) { $DarkTextBrush } else { $WhiteBrush } }
        if ($rc.RightBtn)  { $rc.RightBtn.Foreground  = if ($isSel) { $DarkTextBrush } else { $WhiteBrush } }
        if ($rc.ActionBtn) {
            $rc.ActionBtn.Background = if ($isSel) { $DarkTextBrush } else { $TabIdleBg }
            $rc.ActionBtn.Foreground = $WhiteBrush
        }
    }
    $item = $script:RowControls[$idx].Item
    if ($item.Key -eq "GfxPreset") {
        $TxtDescTitle.Text = "PRESET  •  $($script:Cfg.GfxPreset.ToUpper())"
        $TxtDescBody.Text = (Get-PresetDescription $script:Cfg.GfxPreset)
    } else {
        $TxtDescTitle.Text = $item.Label.ToUpper()
        $TxtDescBody.Text = if ($item.Key -eq "_PrecompileOffline" -and -not (Test-PipelineCatalog)) { $PrecompileNotReady + $item.Desc } else { $item.Desc }
    }
    $TxtCounter.Text = "$($idx + 1)  /  $($script:RowControls.Count)"
    Update-ExtraInfo
}

function Apply-GfxPreset($name) {
    if (-not $GfxPresets.Contains($name)) { return }
    $p = $GfxPresets[$name]
    foreach ($k in $p.Keys) {
        if ($k -in $PresetMetaKeys) { continue }
        $script:Cfg[$k] = $p[$k]
    }
    if (-not $p.ContainsKey("Resolution")) { $script:Cfg.Resolution = $Defaults.Resolution }
    if (-not $p.ContainsKey("CardBudget")) { $script:Cfg.CardBudget = $Defaults.CardBudget }
    $script:Cfg.GfxPreset = $name
    $script:Cfg.GfxBase = $name
}

# Sets a slider row's value (snapped to its step, clamped to its range) and redraws its bar.
function Set-SliderValue([int]$idx, [double]$val) {
    if ($idx -lt 0 -or $idx -ge $script:RowControls.Count) { return }
    $rc = $script:RowControls[$idx]
    $item = $rc.Item
    $step = [Math]::Max(1, [int]$item.Step)
    $v = [int]($item.Min + [Math]::Round(($val - $item.Min) / $step) * $step)
    $v = [Math]::Max($item.Min, [Math]::Min($item.Max, $v))
    if ($script:Cfg[$item.Key] -eq $v -and $rc.ValueText.Text -eq "$v") { return }
    $script:Cfg[$item.Key] = $v
    $rc.ValueText.Text = "$v"
    $pct = ($v - $item.Min) / [double]([Math]::Max(1, $item.Max - $item.Min))
    $rc.FillBar.Width = [Math]::Round($pct * 150)
}

# Slider bar mouse position (0..150 px) -> that row's value.
function Set-SliderFromMouse([int]$idx, $track, $e) {
    $item = $script:RowControls[$idx].Item
    $x = [Math]::Max(0.0, [Math]::Min(150.0, $e.GetPosition($track).X))
    Set-SliderValue $idx ($item.Min + ($x / 150.0) * ($item.Max - $item.Min))
}

function Step-Selected($delta) {
    if ($script:RowControls.Count -eq 0) { return }
    $rc = $script:RowControls[$script:SelectedIndex]
    $item = $rc.Item
    if ($item.Type -eq "Cycle") {
        $opts = $item.Options
        $cur = [Array]::IndexOf($opts, [string]$script:Cfg[$item.Key])
        if ($cur -lt 0) { $cur = 0 }
        $next = ($cur + $delta + $opts.Count) % $opts.Count
        $script:Cfg[$item.Key] = $opts[$next]
        $rc.ValueText.Text = $opts[$next]
        $rc.IndexText.Text = "$($next + 1) / $($opts.Count)"
        if ($item.Key -eq "Dlss5Mode") {
            $TxtStatus.Text = switch ($opts[$next]) {
                "RenoDX" { "DLSS 5 set to RenoDX (ReShade add-on)." }
                "Native" { "DLSS 5 set to Native." }
                default { "DLSS 5 disabled." }
            }
            Update-ExtraInfo
        } elseif ($item.Key -eq "GfxPreset") {
            $presetName = $opts[$next]
            if ($presetName -ne "Custom") {
                Apply-GfxPreset $presetName
                Render-Rows
                $TxtStatus.Text = "Applied $presetName preset."
            } else {
                $TxtDescTitle.Text = "PRESET  •  CUSTOM"
                $TxtDescBody.Text = (Get-PresetDescription "Custom")
                Update-ExtraInfo
            }
        } elseif ($item.Key -like "Gfx*" -and $item.Key -notin $PresetFreeKeys) {
            if ($script:Cfg.GfxPreset -ne "Custom") {
                $script:Cfg.GfxPreset = "Custom"
                if ($script:RowControls.Count -gt 0 -and $script:RowControls[0].Item.Key -eq "GfxPreset") {
                    $script:RowControls[0].ValueText.Text = "Custom"
                    $script:RowControls[0].IndexText.Text = "1 / $($script:RowControls[0].Item.Options.Count)"
                }
                Update-ExtraInfo
            }
        }
    } elseif ($item.Type -eq "Slider") {
        Set-SliderValue $script:SelectedIndex ([int]$script:Cfg[$item.Key] + ($delta * $item.Step))
    }
}

function Run-RowAction($item) {
    if ($item.Key -eq "_BrowseGame") {
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = "Select the folder containing game_scarlett_master.exe"
        if ($script:GameDir -and (Test-Path $script:GameDir)) { $dlg.SelectedPath = $script:GameDir }
        if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
            $script:GameDir = $dlg.SelectedPath
            Save-Settings
            Update-ExtraInfo
        }
    } elseif ($item.Key -eq "_BrowseCache") {
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = "Select Shader Cache Folder (ASCII/English path recommended)"
        $dlg.ShowNewFolderButton = $true
        $curCache = Get-EffectiveCacheDir
        if (Test-Path $curCache) { $dlg.SelectedPath = $curCache }
        if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
            $script:Cfg.CacheDir = $dlg.SelectedPath
            Save-Settings
            $TxtStatus.Text = "Shader cache folder set: $($script:Cfg.CacheDir)"
        }
    } elseif ($item.Key -eq "_ImportSaves") {
        Import-OtherSaves
    } elseif ($item.Key -eq "_PrecompileOffline") {
        & $LaunchOfflinePrecompile
    } elseif ($item.Key -eq "_OpenMods") {
        $modsDir = Join-Path $Root "mods"
        New-Item -ItemType Directory -Force -Path $modsDir | Out-Null
        Start-Process explorer.exe -ArgumentList "`"$modsDir`""
        $TxtStatus.Text = "Opened mods folder: $modsDir"
    } elseif ($item.Key -eq "_RefreshMods") {
        Render-Rows
        $TxtStatus.Text = "Mod list refreshed."
    } elseif ($item.ContainsKey("ModPath")) {
        Toggle-Mod $item.ModPath
    }
}

# --- Mods tab ------------------------------------------------------------------
# larp.exe loads every .dll / .asi from these folders (deduplicated by file name).
# Disabling renames a mod to "<name>.disabled" so the loader skips it.
function Get-ModFolders {
    $dirs = [ordered]@{ "LarpSandwich\mods" = (Join-Path $Root "mods"); "bin\mods" = (Join-Path $Bin "mods") }
    if ($env:LOCALAPPDATA) { $dirs["%LOCALAPPDATA%\larp\mods"] = (Join-Path $env:LOCALAPPDATA "larp\mods") }
    return $dirs
}

function Get-InstalledMods {
    $mods = @()
    $folders = Get-ModFolders
    foreach ($label in $folders.Keys) {
        $dir = $folders[$label]
        if (-not (Test-Path -LiteralPath $dir)) { continue }
        foreach ($f in (Get-ChildItem -LiteralPath $dir -File -ErrorAction SilentlyContinue | Sort-Object Name)) {
            if ($f.Name.StartsWith("._")) { continue }
            if ($f.Name -notmatch '\.(dll|asi)(\.disabled)?$') { continue }
            $enabled = -not $f.Name.EndsWith(".disabled", [StringComparison]::OrdinalIgnoreCase)
            $mods += [pscustomobject]@{
                Name    = $(if ($enabled) { $f.Name } else { $f.Name.Substring(0, $f.Name.Length - ".disabled".Length) })
                Path    = $f.FullName
                Folder  = $label
                Enabled = $enabled
                SizeKb  = [Math]::Max(1, [Math]::Round($f.Length / 1KB))
                Date    = $f.LastWriteTime.ToString("yyyy-MM-dd")
            }
        }
    }
    return ,$mods
}

function Toggle-Mod($path) {
    if (Get-Process -Name "larp" -ErrorAction SilentlyContinue) {
        [System.Windows.MessageBox]::Show("larp.exe is running.`n`nClose the game before enabling or disabling mods.", "Game Running") | Out-Null
        return
    }
    try {
        $leaf = Split-Path -Leaf $path
        if ($leaf.EndsWith(".disabled", [StringComparison]::OrdinalIgnoreCase)) {
            $newLeaf = $leaf.Substring(0, $leaf.Length - ".disabled".Length)
            $verb = "Enabled"
        } else {
            $newLeaf = "$leaf.disabled"
            $verb = "Disabled"
        }
        $target = Join-Path (Split-Path -Parent $path) $newLeaf
        if (Test-Path -LiteralPath $target) {
            [System.Windows.MessageBox]::Show("Cannot rename: '$newLeaf' already exists in that folder.", "Mod Conflict") | Out-Null
            return
        }
        Rename-Item -LiteralPath $path -NewName $newLeaf -ErrorAction Stop
        $TxtStatus.Text = "$verb mod: $($newLeaf -replace '\.disabled$', '')"
    } catch {
        [System.Windows.MessageBox]::Show("Could not change mod:`n$($_.Exception.Message)", "Mod Error") | Out-Null
    }
    Render-Rows
}

function Get-ModsTabItems {
    $folders = Get-ModFolders
    $folderList = ($folders.Keys | ForEach-Object { "• $_ — $($folders[$_])" }) -join "`n"
    $items = @(
        @{ Section = "MOD LOADER" }
        @{ Key = "ModLoader"; Label = "Load Mods"; Type = "Cycle"; Options = @("On", "Off");
           Desc = "Loads native .dll / .asi mods when the game starts.`n`n• On — Loads every enabled mod from the mods folders.`n• Off — Starts the game with no mods (useful to check whether a mod is causing a crash).`n`nFolders scanned:`n$folderList" }
        @{ Key = "_OpenMods"; Label = "Open Mods Folder"; Type = "Action"; ActionText = "OPEN";
           Desc = "Opens the LarpSandwich\mods folder (it is created if missing).`n`nDrop .dll or .asi mod files here, then press REFRESH.`n`nAll folders scanned:`n$folderList" }
        @{ Key = "_RefreshMods"; Label = "Refresh Mod List"; Type = "Action"; ActionText = "REFRESH";
           Desc = "Rescans the mods folders after adding or removing files." }
    )
    $mods = Get-InstalledMods
    $on = @($mods | Where-Object { $_.Enabled }).Count
    $items += @{ Section = "INSTALLED MODS ($on enabled / $($mods.Count) total)" }
    if ($mods.Count -eq 0) {
        $items += @{ Key = "_NoMods"; Label = "No mods installed"; Type = "Info"; Tag = "EMPTY";
                     Desc = "No .dll or .asi files were found.`n`nUse OPEN MODS FOLDER, drop your mod files in, then press REFRESH." }
    }
    $seen = @{}
    foreach ($m in $mods) {
        $dup = $m.Enabled -and $seen.ContainsKey($m.Name.ToLowerInvariant())
        if ($m.Enabled -and -not $dup) { $seen[$m.Name.ToLowerInvariant()] = $m.Folder }
        $note = if ($dup) { "`n`nWarning: another enabled mod with this file name is in '$($seen[$m.Name.ToLowerInvariant()])'. Only that one will load." } else { "" }
        $items += @{
            Key = "_Mod:$($m.Path)"; ModPath = $m.Path; Label = $m.Name; Type = "Action"
            ActionText = $(if ($m.Enabled) { "ENABLED" } else { "DISABLED" })
            Desc = "Folder: $($m.Folder)`nSize: $($m.SizeKb) KB   •   Modified: $($m.Date)`n`nStatus: $(if ($m.Enabled) { 'Enabled — loads at game start.' } else { 'Disabled — skipped by the loader.' })`n`nClick the button to $(if ($m.Enabled) { 'disable' } else { 'enable' }) this mod (renames the file; close the game first).$note"
        }
    }
    # Mods that install into the game folder as a proxy of one of the game's own DLLs (TrueKeys
    # replaces amd_fidelityfx_loader_xbox.dll and keeps the original as *_original.dll).
    if ($script:GameDir -and (Test-Path -LiteralPath $script:GameDir)) {
        $gameMods = @()
        if (Test-Path -LiteralPath (Join-Path $script:GameDir "truekeys.ini")) {
            $gameMods += @{ Key = "_GmTrueKeys"; Label = "TrueKeys (keyboard prompts & controls)"; Type = "Info"; Tag = "GAME FOLDER";
                            Desc = "TrueKeys is installed in your game folder (it replaces amd_fidelityfx_loader_xbox.dll and keeps the original as amd_fidelityfx_loader_xbox_original.dll). LarpSandwich detects it at startup and hands keyboard input to it.`n`nSettings: truekeys.ini in the game folder. To remove it, follow TrueKeys' own uninstall steps (restore the _original DLL)." }
        }
        foreach ($orig in (Get-ChildItem -LiteralPath $script:GameDir -Filter "*_original.dll" -File -ErrorAction SilentlyContinue)) {
            $proxyName = $orig.Name -replace '_original\.dll$', '.dll'
            if ($proxyName -eq "amd_fidelityfx_loader_xbox.dll" -and (Test-Path -LiteralPath (Join-Path $script:GameDir "truekeys.ini"))) { continue }
            $gameMods += @{ Key = "_Gm$proxyName"; Label = "$proxyName (proxy mod)"; Type = "Info"; Tag = "GAME FOLDER";
                            Desc = "A mod replaces the game's $proxyName in your game folder (the original is kept as $($orig.Name)). It loads with the game; it is not managed by this list." }
        }
        if ($gameMods.Count -gt 0) {
            $items += @{ Section = "GAME FOLDER MODS" }
            $items += $gameMods
        }
    }
    $proxy = Join-Path $Bin "winmm.dll"
    if (Test-Path -LiteralPath $proxy) {
        $items += @{ Section = "PROXY DLLS" }
        $items += @{ Key = "_Winmm"; Label = "winmm.dll (bin)"; Type = "Info"; Tag = "PROXY";
                     Desc = "A winmm.dll proxy beside larp.exe is loaded first (for example MFG Unlocker).`n`nIt is not managed by this list; remove or rename it in the bin folder to stop it loading." }
    }
    return ,$items
}

function Render-Tabs {
    $TabStrip.Children.Clear()
    $tabStyle = $Window.FindResource("TabBtn")
    foreach ($t in $TabOrder) {
        $isAct = ($t -eq $script:CurrentTab)
        $btn = New-Object System.Windows.Controls.Button
        $btn.Style = $tabStyle
        $btn.Content = $t
        $btn.Tag = $t
        $btn.Background = if ($isAct) { $WhiteBrush } else { $TabIdleBg }
        $btn.Foreground = if ($isAct) { $DarkTextBrush } else { $WhiteBrush }
        $btn.Add_Click({
            param($s, $e)
            $script:CurrentTab = [string]$s.Tag
            $script:SelectedIndex = 0
            Render-Tabs
            Render-Rows
        })
        $TabStrip.Children.Add($btn) | Out-Null
    }
}

function Render-Rows {
    $RowsPanel.Children.Clear()
    $script:RowControls = @()
    $items = if ($script:CurrentTab -eq "MODS") { Get-ModsTabItems } else { $TabItems[$script:CurrentTab] }
    $rowIdx = 0

    foreach ($item in $items) {
        if ($item.ContainsKey("Section")) {
            $hdr = New-Object System.Windows.Controls.TextBlock
            $hdr.Text = $item.Section
            $hdr.FontSize = 15.5
            $hdr.FontWeight = "Bold"
            $hdr.Foreground = $WhiteBrush
            $hdr.Margin = New-Object System.Windows.Thickness(4, $(if ($rowIdx -eq 0) { 2 } else { 18 }), 0, 8)
            $RowsPanel.Children.Add($hdr) | Out-Null
            continue
        }

        $myIdx = $rowIdx
        $rowIdx++

        $border = New-Object System.Windows.Controls.Border
        $border.Padding = New-Object System.Windows.Thickness(12, 9, 12, 9)
        $border.BorderBrush = $DivBrush
        $border.BorderThickness = New-Object System.Windows.Thickness(0, 0, 0, 1)
        $border.Cursor = [System.Windows.Input.Cursors]::Hand

        $grid = New-Object System.Windows.Controls.Grid
        $c0 = New-Object System.Windows.Controls.ColumnDefinition; $c0.Width = New-Object System.Windows.GridLength(1, [System.Windows.GridUnitType]::Star)
        $c1 = New-Object System.Windows.Controls.ColumnDefinition; $c1.Width = [System.Windows.GridLength]::Auto
        $grid.ColumnDefinitions.Add($c0); $grid.ColumnDefinitions.Add($c1)

        $lbl = New-Object System.Windows.Controls.TextBlock
        $lbl.Text = $item.Label
        $lbl.FontSize = 13.5
        $lbl.VerticalAlignment = "Center"
        [System.Windows.Controls.Grid]::SetColumn($lbl, 0)
        $grid.Children.Add($lbl) | Out-Null

        $rightPanel = New-Object System.Windows.Controls.StackPanel
        $rightPanel.Orientation = "Horizontal"
        $rightPanel.VerticalAlignment = "Center"
        [System.Windows.Controls.Grid]::SetColumn($rightPanel, 1)

        $valText = $null; $idxText = $null; $leftBtn = $null; $rightBtn = $null; $fillBar = $null; $actBtn = $null

        if ($item.Type -eq "Info") {
            $valText = New-Object System.Windows.Controls.TextBlock
            $valText.Text = $item.Tag
            $valText.FontSize = 11.5
            $valText.FontWeight = "Bold"
            $valText.VerticalAlignment = "Center"
            $rightPanel.Children.Add($valText) | Out-Null
        } elseif ($item.Type -eq "Cycle") {
            $opts = $item.Options
            $cur = [Array]::IndexOf($opts, [string]$script:Cfg[$item.Key])
            if ($cur -lt 0) { $cur = 0 }

            $valText = New-Object System.Windows.Controls.TextBlock
            $valText.Text = $opts[$cur]
            $valText.FontSize = 13.5
            $valText.FontWeight = "SemiBold"
            $valText.VerticalAlignment = "Center"
            $valText.Margin = New-Object System.Windows.Thickness(0, 0, 12, 0)

            $idxText = New-Object System.Windows.Controls.TextBlock
            $idxText.Text = "$($cur + 1) / $($opts.Count)"
            $idxText.FontSize = 12
            $idxText.VerticalAlignment = "Center"
            $idxText.Margin = New-Object System.Windows.Thickness(0, 0, 10, 0)

            $leftBtn = New-Object System.Windows.Controls.Button
            $leftBtn.Content = "<"
            $leftBtn.Tag = $myIdx
            $leftBtn.Width = 24; $leftBtn.Height = 24
            $leftBtn.Background = [System.Windows.Media.Brushes]::Transparent
            $leftBtn.BorderThickness = New-Object System.Windows.Thickness(0)
            $leftBtn.FontWeight = "Bold"; $leftBtn.FontSize = 14
            $leftBtn.Cursor = [System.Windows.Input.Cursors]::Hand
            $leftBtn.Add_Click({ param($s,$e); Select-Row ([int]$s.Tag); Step-Selected -1; $e.Handled = $true })

            $rightBtn = New-Object System.Windows.Controls.Button
            $rightBtn.Content = ">"
            $rightBtn.Tag = $myIdx
            $rightBtn.Width = 24; $rightBtn.Height = 24
            $rightBtn.Background = [System.Windows.Media.Brushes]::Transparent
            $rightBtn.BorderThickness = New-Object System.Windows.Thickness(0)
            $rightBtn.FontWeight = "Bold"; $rightBtn.FontSize = 14
            $rightBtn.Cursor = [System.Windows.Input.Cursors]::Hand
            $rightBtn.Add_Click({ param($s,$e); Select-Row ([int]$s.Tag); Step-Selected 1; $e.Handled = $true })

            $rightPanel.Children.Add($valText) | Out-Null
            $rightPanel.Children.Add($idxText) | Out-Null
            $rightPanel.Children.Add($leftBtn) | Out-Null
            $rightPanel.Children.Add($rightBtn) | Out-Null
        } elseif ($item.Type -eq "Slider") {
            $val = [int]$script:Cfg[$item.Key]
            $pct = ($val - $item.Min) / [double]([Math]::Max(1, $item.Max - $item.Min))

            $leftBtn = New-Object System.Windows.Controls.Button
            $leftBtn.Content = "-"; $leftBtn.Tag = $myIdx; $leftBtn.Width = 20; $leftBtn.Height = 22
            $leftBtn.Background = [System.Windows.Media.Brushes]::Transparent
            $leftBtn.BorderThickness = New-Object System.Windows.Thickness(0)
            $leftBtn.FontWeight = "Bold"; $leftBtn.FontSize = 14
            $leftBtn.Cursor = [System.Windows.Input.Cursors]::Hand
            $leftBtn.Add_Click({ param($s,$e); Select-Row ([int]$s.Tag); Step-Selected -1; $e.Handled = $true })

            $track = New-Object System.Windows.Controls.Grid
            $track.Width = 150; $track.Height = 8; $track.Margin = New-Object System.Windows.Thickness(6, 0, 6, 0)
            $track.VerticalAlignment = "Center"
            $trackBg = New-Object System.Windows.Controls.Border
            $trackBg.Background = $TrackBrush; $trackBg.CornerRadius = New-Object System.Windows.CornerRadius(2)
            $fillBar = New-Object System.Windows.Controls.Border
            $fillBar.Background = $PinkBrush; $fillBar.CornerRadius = New-Object System.Windows.CornerRadius(2)
            $fillBar.HorizontalAlignment = "Left"
            $fillBar.Width = [Math]::Round($pct * 150)
            $track.Children.Add($trackBg) | Out-Null
            $track.Children.Add($fillBar) | Out-Null
            # Click or drag anywhere on the bar to set the value; mouse wheel steps it.
            # (A transparent background and taller hit area make the thin bar easy to grab.)
            $track.Background = [System.Windows.Media.Brushes]::Transparent
            $track.Height = 22
            $trackBg.Height = 8; $trackBg.VerticalAlignment = "Center"
            $fillBar.Height = 8; $fillBar.VerticalAlignment = "Center"
            $track.Cursor = [System.Windows.Input.Cursors]::Hand
            $track.Tag = $myIdx
            $track.Add_MouseLeftButtonDown({
                param($s, $e)
                $ix = [int]$s.Tag
                Select-Row $ix
                [void]$s.CaptureMouse()
                Set-SliderFromMouse $ix $s $e
                $e.Handled = $true
            })
            $track.Add_MouseMove({
                param($s, $e)
                if ($s.IsMouseCaptured) { Set-SliderFromMouse ([int]$s.Tag) $s $e }
            })
            $track.Add_MouseLeftButtonUp({ param($s, $e); $s.ReleaseMouseCapture(); $e.Handled = $true })
            $track.Add_MouseWheel({
                param($s, $e)
                $ix = [int]$s.Tag
                Select-Row $ix
                Step-Selected $(if ($e.Delta -gt 0) { 1 } else { -1 })
                $e.Handled = $true
            })

            $rightBtn = New-Object System.Windows.Controls.Button
            $rightBtn.Content = "+"; $rightBtn.Tag = $myIdx; $rightBtn.Width = 20; $rightBtn.Height = 22
            $rightBtn.Background = [System.Windows.Media.Brushes]::Transparent
            $rightBtn.BorderThickness = New-Object System.Windows.Thickness(0)
            $rightBtn.FontWeight = "Bold"; $rightBtn.FontSize = 14
            $rightBtn.Cursor = [System.Windows.Input.Cursors]::Hand
            $rightBtn.Add_Click({ param($s,$e); Select-Row ([int]$s.Tag); Step-Selected 1; $e.Handled = $true })

            $valText = New-Object System.Windows.Controls.TextBlock
            $valText.Text = "$val"
            $valText.Width = 44; $valText.TextAlignment = "Right"
            $valText.FontSize = 13.5; $valText.FontWeight = "SemiBold"
            $valText.VerticalAlignment = "Center"

            $rightPanel.Children.Add($leftBtn) | Out-Null
            $rightPanel.Children.Add($track) | Out-Null
            $rightPanel.Children.Add($rightBtn) | Out-Null
            $rightPanel.Children.Add($valText) | Out-Null
        } elseif ($item.Type -eq "Action") {
            $actBtn = New-Object System.Windows.Controls.Button
            $actBtn.Content = $item.ActionText
            if ($item.Key -eq "_PrecompileOffline" -and -not (Test-PipelineCatalog)) {
                $actBtn.Content = "PLAY ONCE FIRST"
                $actBtn.Opacity = 0.4
                $actBtn.Cursor = [System.Windows.Input.Cursors]::No
            }
            $actBtn.Tag = $myIdx
            $actBtn.Padding = New-Object System.Windows.Thickness(12, 4, 12, 4)
            $actBtn.FontWeight = "Bold"; $actBtn.FontSize = 11.5
            $actBtn.BorderThickness = New-Object System.Windows.Thickness(0)
            if ($actBtn.Opacity -eq 1) { $actBtn.Cursor = [System.Windows.Input.Cursors]::Hand }
            $actBtn.Add_Click({
                param($s,$e)
                $ix = [int]$s.Tag
                Select-Row $ix
                Run-RowAction $script:RowControls[$ix].Item
                $e.Handled = $true
            })
            $rightPanel.Children.Add($actBtn) | Out-Null
        }

        $grid.Children.Add($rightPanel) | Out-Null
        $border.Child = $grid
        $border.Tag = $myIdx
        $border.Add_MouseLeftButtonDown({ param($s,$e); Select-Row ([int]$s.Tag) })
        $border.Add_MouseEnter({ param($s,$e); Select-Row ([int]$s.Tag) })

        $RowsPanel.Children.Add($border) | Out-Null
        $script:RowControls += [pscustomobject]@{
            Item = $item; Border = $border; Label = $lbl;
            ValueText = $valText; IndexText = $idxText;
            LeftBtn = $leftBtn; RightBtn = $rightBtn; FillBar = $fillBar; ActionBtn = $actBtn
        }
    }
    Select-Row $script:SelectedIndex
}

$BtnSave.Add_Click({ Save-Settings })

$BtnReset.Add_Click({
    foreach ($k in $Defaults.Keys) { $script:Cfg[$k] = $Defaults[$k] }
    Render-Rows
    $TxtStatus.Text = "Restored default recommended settings."
})

$BtnLog.Add_Click({
    $logFile = Join-Path $Root "logs\play.log"
    if (Test-Path $logFile) { Start-Process notepad.exe -ArgumentList "`"$logFile`"" }
    else { $TxtStatus.Text = "No logs\play.log found yet." }
})

# DLSS / Skodar frame generation need an RTX 40- or 50-series card (NVIDIA's DLSS FG hardware).
# Returns $true when the detected GPU cannot run them.
function Test-NoDlssFg {
    $names = @($script:AllGpuNames) + @([string]$script:GpuName) | Where-Object { $_ -and $_ -ne "Unknown GPU" }
    if ($names.Count -eq 0) { return $false }
    # Any RTX 40/50 in the PC can run DLSS FG (a second, integrated GPU never stops it).
    foreach ($n in $names) {
        if ($n -match 'RTX\s*(PRO\s*)?\d*\s*(40|50)\d\d|RTX\s*[456]000\s*Ada|RTX\s*PRO\s*\d{4}\s*Blackwell') { return $false }
    }
    return $true
}

# DLSS 5 through the RenoDX ReShade add-on. Turns the add-on on or off to match DLSS 5 Mode and writes the
# launcher's DLSS 5 values into its [RenoDX.DLSS5] section of bin\ReShade.ini. Returns $false to cancel launch.
function Set-RenoDxDlss5($c) {
    $on = $c.Dlss5Mode -eq "RenoDX"
    $addon = Join-Path $Bin "renodx-dlss5.addon64"
    $addonOff = "$addon.disabled"
    $ini = Join-Path $Bin "ReShade.ini"
    try {
        if ($on) {
            if (-not (Test-Path -LiteralPath $addon) -and (Test-Path -LiteralPath $addonOff)) { Rename-Item -LiteralPath $addonOff "renodx-dlss5.addon64" }
            $missing = @()
            if (-not (Test-Path -LiteralPath (Join-Path $Bin "dxgi.dll"))) { $missing += "ReShade (bin\dxgi.dll)" }
            if (-not (Test-Path -LiteralPath $addon)) { $missing += "the RenoDX DLSS 5 add-on (bin\renodx-dlss5.addon64)" }
            if ($missing.Count -gt 0) {
                $r = [System.Windows.MessageBox]::Show("DLSS 5 Mode is RenoDX, but this is missing:`n`n- $($missing -join "`n- ")`n`nInstall ReShade with add-on support into the bin folder and put the RenoDX DLSS 5 add-on next to it.`n`nLaunch without DLSS 5?", "DLSS 5 Add-on Not Found", "YesNo")
                return ($r -eq "Yes")
            }
        } elseif (Test-Path -LiteralPath $addon) {
            if (Test-Path -LiteralPath $addonOff) { Remove-Item -LiteralPath $addonOff -Force }
            Rename-Item -LiteralPath $addon "renodx-dlss5.addon64.disabled"
        }
        if (-not $on -and -not (Test-Path -LiteralPath $ini)) { return $true }
        $inv = [System.Globalization.CultureInfo]::InvariantCulture
        $vals = [ordered]@{
            "EnableHooks"       = $(if ($on) { "1" } else { "0" })
            "NRPreset"          = $(if ($c.Dlss5Preset -eq "A") { "1" } else { "0" })
            "NRResolutionScale" = $(switch ($c.Dlss5Scale) { "100%" { "1.00" } "50%" { "0.50" } default { "0.85" } })
            "NRIntensity"       = ([double]$c.Dlss5Intensity / 100.0).ToString("0.00", $inv)
            "NRLocalStructure"  = ([double]$c.Dlss5Structure / 100.0).ToString("0.00", $inv)
            "NRLocalTone"       = ([double]$c.Dlss5LocalTone / 100.0).ToString("0.00", $inv)
            "NRSkinStructure"   = ([double]$c.Dlss5Skin / 100.0).ToString("0.00", $inv)
            "NRToggleKey"       = "119"
        }
        $lines = New-Object System.Collections.Generic.List[string]
        if (Test-Path -LiteralPath $ini) { foreach ($l in [System.IO.File]::ReadAllLines($ini)) { $lines.Add($l) } }
        $start = -1
        for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i].Trim() -eq "[RenoDX.DLSS5]") { $start = $i; break } }
        if ($start -lt 0) {
            if ($lines.Count -gt 0 -and $lines[$lines.Count - 1].Trim() -ne "") { $lines.Add("") }
            $lines.Add("[RenoDX.DLSS5]"); $start = $lines.Count - 1
        }
        $end = $lines.Count
        for ($i = $start + 1; $i -lt $lines.Count; $i++) { if ($lines[$i].TrimStart().StartsWith("[")) { $end = $i; break } }
        foreach ($k in $vals.Keys) {
            $found = $false
            for ($i = $start + 1; $i -lt $end; $i++) {
                if ($lines[$i] -match ('^\s*' + [regex]::Escape($k) + '\s*=')) { $lines[$i] = "$k=$($vals[$k])"; $found = $true; break }
            }
            if (-not $found) { $lines.Insert($end, "$k=$($vals[$k])"); $end++ }
        }
        [System.IO.File]::WriteAllLines($ini, $lines, (New-Object System.Text.UTF8Encoding($false)))
    } catch {
        [System.Windows.MessageBox]::Show("Could not set up the RenoDX DLSS 5 add-on:`n`n$($_.Exception.Message)", "DLSS 5") | Out-Null
        return (-not $on)
    }
    return $true
}

$LaunchAction = {
    if ($script:Cfg.FgMode -ne "off" -and $script:Cfg.FgGenerator -in @("dlss", "skodar") -and (Test-NoDlssFg)) {
        $r = [System.Windows.MessageBox]::Show("Frame Generation is set to '$($script:Cfg.FgGenerator)', but DLSS Frame Generation only runs on RTX 40- and 50-series cards.`n`nDetected GPU: $($script:GpuName)`n`nSwitch Frame Generator to XeSS (works on your card, 2x-4x)?`n`nYes = switch to XeSS and launch`nNo = keep my settings and launch (pick this if your card is RTX 40/50)`nCancel = don't launch", "Frame Generation Not Supported", "YesNoCancel")
        if ($r -eq "Cancel") { return }
        if ($r -eq "Yes") { $script:Cfg.FgGenerator = "xess"; if ($script:Cfg.FgMode -in @("5x", "6x")) { $script:Cfg.FgMode = "4x" } }
        Render-Rows
    }
    if (Merge-F10Changes) { Render-Rows }
    if (Test-PcRunning) {
        $PcOverlay.Visibility = "Visible"
        [System.Windows.MessageBox]::Show("The shader precompile is still running.`n`nWait for it to finish (or cancel it) before launching the game.", "Precompile Running") | Out-Null
        return
    }
    Save-Settings
    if (Get-Process -Name "larp" -ErrorAction SilentlyContinue) {
        [System.Windows.MessageBox]::Show("larp.exe is already running.`n`nClose the running game or end larp.exe in Task Manager before launching again.", "Already Running") | Out-Null
        return
    }
    if (-not (Set-RenoDxDlss5 $script:Cfg)) { return }
    $gameExe = Join-Path $script:GameDir "game_scarlett_master.exe"
    if (-not (Test-Path $gameExe)) {
        [System.Windows.MessageBox]::Show("Could not find game_scarlett_master.exe in:`n$($script:GameDir)`n`nGo to PERFORMANCE -> Game Installation Folder to select it.", "Game Not Found") | Out-Null
        return
    }
    $dataDir = Join-Path $Root "data"
    $logsDir = Join-Path $Root "logs"
    $cacheDir = Get-EffectiveCacheDir
    New-Item -ItemType Directory -Force -Path $dataDir, $logsDir, $cacheDir | Out-Null

    $c = $script:Cfg
    $logFile = Join-Path $logsDir "play.log"
    $binExe = Join-Path $Bin "larp.exe"
    $envMap = [ordered]@{
        "LARP_GAME_DIR"             = $script:GameDir
        "LARP_CACHE_DIR"            = $cacheDir
        "LARP_DATA_DIR"             = $dataDir
        "LARP_SDL_PATH"             = $Bin
        "LARP_DLSS_PATH"            = (Join-Path $Bin "dlss")
        "LARP_STREAMLINE_DIR"       = (Join-Path $Bin "streamline")
        "LARP_FSR_PATH"             = (Join-Path $Bin "fsr")
        "LARP_XESS_PATH"            = (Join-Path $Bin "xess")
        "LARP_RESOLUTION"           = $c.Resolution
        "LARP_DISPLAY_MODE"         = $c.DisplayMode
        "LARP_DLSS_PRESET"          = $c.DlssPreset
        "LARP_TEXTURE_BIAS"         = "auto"
        "LARP_UNFOCUSED_FPS"        = $(switch ($c.BackgroundFps) { "15 FPS" { "15" } "30 FPS" { "30" } "60 FPS" { "60" } default { "0" } })
        "LARP_DLSS_RR_PRESET"       = $c.RrPreset
        "LARP_DLSS_NR"              = $(if ($c.Dlss5Mode -eq "Native") { "1" } else { "" })
        "LARP_DLSS_NR_PRESET"       = $(if ($c.Dlss5Preset -eq "A") { "a" } else { "default" })
        "LARP_DLSS_NR_SCALE"        = $(switch ($c.Dlss5Scale) { "100%" { "1.0" } "50%" { "0.5" } default { "0.85" } })
        "LARP_DLSS_NR_INTENSITY"    = ([double]$c.Dlss5Intensity / 100.0).ToString("0.00", [System.Globalization.CultureInfo]::InvariantCulture)
        "LARP_DLSS_NR_STRUCTURE"    = ([double]$c.Dlss5Structure / 100.0).ToString("0.00", [System.Globalization.CultureInfo]::InvariantCulture)
        "LARP_DLSS_NR_TONE"         = ([double]$c.Dlss5LocalTone / 100.0).ToString("0.00", [System.Globalization.CultureInfo]::InvariantCulture)
        "LARP_DLSS_NR_SKIN"         = ([double]$c.Dlss5Skin / 100.0).ToString("0.00", [System.Globalization.CultureInfo]::InvariantCulture)
        "LARP_XESS_FG"              = $(if ($c.FgGenerator -eq "xess" -and $c.FgMode -ne "off") { switch ($c.FgMode) { "2x" { "2" } "3x" { "3" } default { "4" } } } else { "" })
        # Streamline only when FG is on at launch with Streamline pacing (it costs 1.6-4.3% FPS even with FG off).
        # Otherwise the native NGX path, which lets FG be turned on live from F10 with no restart.
        "LARP_FG_BACKEND"           = $(if ($c.FgGenerator -in @("dlss", "skodar") -and $c.FgMode -ne "off" -and ($c.FgGenerator -eq "skodar" -or $c.FgBackend -eq "streamline")) { "streamline" } else { "ngx" })
        "LARP_SKIP_INTRO"           = $(if ($c.SkipIntro -eq "On") { "1" } else { "0" })
        "LARP_DEPTH_OF_FIELD"       = $(if ($c.GfxDof -eq "off") { "0" } else { "1" })
        "LARP_DOF"                  = $(if ($c.GfxDof -eq "off") { "off" } else { "on" })
        "LARP_VIGNETTE"             = $(if ($c.GfxVignette -eq "off") { "0" } else { "1" })
        "LARP_NO_VIGNETTE"          = $(if ($c.GfxVignette -eq "off") { "1" } else { "0" })
        "LARP_OVERLAY_LEGACY"       = "1"
        "LARP_CARD_CLOCK"           = "1"   # GPU busy % for the F9 overlay (fence clock per queue submit)
        # Tree/distant-foliage quality stays at the title's own level: above it trees vanish and pop (runtime note).
        "LARP_TREES_ABOVE_RETAIL"   = "0"
        "LARP_CAPTURE_KEY"          = $(if ($c.CaptureKey -eq "F6") { "" } else { $c.CaptureKey.ToLowerInvariant() })
        # The picked RT shadow levels run as picked (launcher and F10 alike): the runtime's holds
        # (sun at Low, local at retail) predate the Fidelity RT shadow replacements, whose above-Low
        # sun programs add the alpha test hair and leaves need. Presets pick Low where they want it.
        "LARP_RT_SUN_ABOVE_LOW"     = "1"
        "LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL" = "1"
        "LARP_DSP_CONVOLVE"         = (Get-PresetEnv $c "LARP_DSP_CONVOLVE")
        "LARP_CROWD_DENSITY"        = (Get-PresetEnv $c "LARP_CROWD_DENSITY")
        "LARP_TRAFFIC_DENSITY"      = (Get-PresetEnv $c "LARP_TRAFFIC_DENSITY")
        "LARP_WEATHER_FIX"          = $(if ($c.WeatherFix -eq "On") { "1" } else { "0" })
        "LARP_RAIN_FIX"             = $(if ($c.WeatherFix -eq "On") { "1" } else { "0" })
        "LARP_DS_HAPTICS"           = $(if ($c.DsHaptics -eq "Off") { "0" } else { "" })
        "LARP_DS_SPEAKER"           = $(if ($c.DsSpeaker -eq "On") { "1" } else { "0" })
        "LARP_DS_POLICE_RADIO"      = $(if ($c.DsSpeaker -eq "On" -and $c.DsPoliceRadio -eq "On") { "1" } else { "0" })
        "LARP_LARGE_PAGES"          = "1"
        "LARP_MOVIE_GATE"           = "0"
        "LARP_MENU_FG_PAUSE"        = "0"
        "LARP_PAD_FIRST_PERSON"     = $c.PadFirstPerson
        "LARP_MOUSE_SMOOTH"         = $c.MouseSmooth
        "LARP_NO_MODS"              = $(if ($c.ModLoader -eq "Off") { "1" } else { "" })
        "LARP_VSYNC"                = $(if ($c.VSync -eq "On") { "1" } else { "0" })
        "LARP_NO_TEARING"           = $(if ($c.NoTearing -eq "On") { "1" } else { "" })
        "LARP_SL_BUFFERS"           = $c.SlBuffers
        "LARP_ALIAS_SHARE"          = $(switch ($c.AliasShare) { "On" { "1" } "Off" { "0" } default { "" } })
        "LARP_SUBRENDER_WORKERS"    = $(if ($c.Workers -ne "Auto") { $c.Workers } else { "" })
        "LARP_PREWARM_TIER"         = $c.PreloadMode
        "LARP_SENDPREP"             = $(if ($c.SendAsPrepared -eq "On") { "1" } else { "" })
        "LARP_RT_FAST_BUILD_TLAS"   = $(if ($c.TlasFastTrace -eq "On") { "0" } else { "" })
        "LARP_TREE_FIX"             = $(if ($c.TreeFix -eq "Off") { "0" } else { "" })
        "LARP_RR_JITTER_32"         = $(if ($c.RrJitter32 -eq "Off") { "0" } else { "" })
        # Fixed frame cap: one owner (the runtime), phase-locked so a late frame never causes a catch-up burst.
        # LARP_FRAME_CAP counts shown frames, so with frame generation it is the cap x the multiplier (base = cap).
        "LARP_FRAME_CAP"            = $(if ($c.FrameRate -match '^\d+$') { $mult = if ($c.FgMode -match '^(\d)x$') { [int]$Matches[1] } else { 1 }; [string]([int]$c.FrameRate * $mult) } else { "" })
        "LARP_FRAME_PACING"         = $(if ($c.FrameRate -match '^\d+$') { "static" } else { "" })
        "LARP_HDR"                  = $(if ($c.Hdr -eq "On") { "1" } else { "" })
        "LARP_HDR_AUTO"             = $(if ($c.Hdr -eq "On" -and $c.HdrAutoSwitch -eq "Off") { "0" } else { "" })
        "LARP_HDR_PEAK_NITS"        = $(if ($c.Hdr -eq "On" -and $c.HdrPeakNits -ne "Auto") { $c.HdrPeakNits } else { "" })
        "LARP_HDR_MAX_NITS"         = $(if ($c.Hdr -eq "On" -and $c.HdrPeakNits -ne "Auto") { $c.HdrPeakNits } else { "" })
        "LARP_HDR_PAPER_WHITE"      = $(if ($c.Hdr -eq "On" -and $c.HdrPaperWhite -ne "Auto") { $c.HdrPaperWhite } else { "" })
        "LARP_HDR_GAME_NITS"        = $(if ($c.Hdr -eq "On" -and $c.HdrPaperWhite -ne "Auto") { [string][Math]::Min(500, [int]$c.HdrPaperWhite) } else { "" })
        # Same three heatwave pipelines LMB skips for [graphics] heatwave = false (lmb_config.rs HEATWAVE_SKIP_HASHES).
        "LARP_SKIP_PIPELINES"       = $(if ($c.HeatHaze -eq "Off") { "0ae87df57872cddb,a9f81cb27f8acf70,731a39171b568298" } else { "" })
        "LARP_LOG"                  = $(if ($c.EnableLog -eq "On") { "info" } else { "warn" })
        "LARP_BIN_EXE"              = $binExe
        "LARP_GAME_EXE"             = $gameExe
        "LARP_LOG_OUT"              = $logFile
    }

    $presetBase = Get-PresetBase $c
    $streamMb = if ($presetBase) { [int]$presetBase.StreamBudget } else { 0 }
    # A card with less memory than the preset is sized for gets the matching cap, so the streamer drops
    # far textures first instead of the character's (uncapped, 8 GB cards blurred faces on Optimized).
    if ($streamMb -le 0 -and $script:VramMb -gt 0 -and $presetBase -and $script:VramMb -lt ([int]$presetBase.VramGb * 1024 - 512)) {
        $streamMb = if ($script:VramMb -le 6656) { 2560 } elseif ($script:VramMb -le 8704) { 3584 } else { 5120 }
    }
    $streamArg = if ($streamMb -gt 0) { " --stream-budget $streamMb" } else { "" }
    $TxtStatus.Text = "Launching LarpSandwich (cache: $cacheDir)..."
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "cmd.exe"
    # Paths written straight into the command line: a player's report showed cmd leaving
    # %LARP_GAME_EXE% unexpanded ("reading %LARP_GAME_EXE%: file not found"). The variable form is
    # kept only for a path with a % in it, which cmd would mangle.
    $q = { param($path, $var) if ([string]$path -match '%') { "%$var%" } else { [string]$path } }
    $binArg = & $q $envMap["LARP_BIN_EXE"] "LARP_BIN_EXE"
    $exeArg = & $q $gameExe "LARP_GAME_EXE"
    $logArg = & $q $envMap["LARP_LOG_OUT"] "LARP_LOG_OUT"
    $psi.Arguments = "/d /c `"`"$binArg`" run `"$exeArg`" --execute --console $($c.Console) --card-budget $($c.CardBudget)$streamArg -- -skipToIIS 1>`"$logArg`" 2>&1`""
    $psi.WorkingDirectory = $Bin
    $psi.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden
    $psi.CreateNoWindow = $true
    $psi.UseShellExecute = $false
    # (local) On unless env.ini says otherwise: the minimap route fix and the DualSense trigger limiter; and room
    # for the Ultra+ ray-tracing structures' geometry where they are picked (only what is used is mapped).
    $envMap["LARP_GPS_FIX"] = "1"
    $envMap["LARP_DS_SPEED_LIMITER"] = "1"
    if ($c.GfxBvh -eq "ultra+") { $envMap["LARP_RT_POSITIONS_MB"] = "2048" }
    # (local) env.ini beside the launcher: NAME = value lines set after the launcher's own (the player's
    # own switches: test spots and the like). A line with no value takes one away.
    $envIni = Join-Path $Root "env.ini"
    if (Test-Path $envIni) {
        foreach ($line in (Get-Content -Path $envIni -Encoding UTF8)) {
            $t = ($line -replace '[#;].*$', '').Trim()
            if ($t -match '^([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') { $envMap[$Matches[1]] = $Matches[2].Trim() }
        }
    }
    foreach ($k in @($envMap.Keys)) {
        $v = $envMap[$k]
        if ($v -ne "") { $psi.EnvironmentVariables[$k] = [string]$v } else { [void]$psi.EnvironmentVariables.Remove($k) }
    }
    [void][System.Diagnostics.Process]::Start($psi)
}
# --- Shader precompile with live progress -------------------------------------
# larp.exe precompile runs hidden with its output in logs\precompile.log; a timer reads the new
# lines twice a second and drives the progress panel. It prints, in order:
#   "precompile: N recipes listed, N chosen, N already compiled, N to compile, ..."
#   "precompile: translated N of N shaders (...)"              (step 1: shader translation)
#   "precompile: D/T compiled, N made, N faulty, R/s"           (step 2: every 2 s while compiling)
#   "precompile: compiled=N made=N ... wall_s=S rate_per_s=R"  (summary at the end)
$script:PcProc = $null
$script:Pc = @{}
$PcTimer = New-Object System.Windows.Threading.DispatcherTimer
$PcTimer.Interval = [TimeSpan]::FromMilliseconds(500)

function Test-PcRunning { return ($null -ne $script:PcProc -and -not $script:PcProc.HasExited) }

function Format-PcTime([double]$seconds) {
    if ($seconds -lt 0 -or [double]::IsNaN($seconds) -or [double]::IsInfinity($seconds)) { return "--:--" }
    $t = [TimeSpan]::FromSeconds([Math]::Round($seconds))
    if ($t.TotalHours -ge 1) { return "{0}h {1:00}m" -f [int][Math]::Floor($t.TotalHours), $t.Minutes }
    return "{0}:{1:00}" -f [int][Math]::Floor($t.TotalMinutes), $t.Seconds
}

function Update-PcFromLine([string]$line) {
    # Strip the log's color codes (ESC[...m) before matching.
    $line = ($line -replace "\x1b\[[0-9;]*m", "").Trim()
    if (-not $line) { return }
    $inv = [System.Globalization.CultureInfo]::InvariantCulture
    if ($line -match '^precompile: (\d+) recipes listed, (\d+) chosen, (\d+) already compiled, (\d+) to compile') {
        $script:Pc.Total = [int]$Matches[4]
        $script:Pc.Cached = [int]$Matches[3]
        if ($script:Pc.Total -eq 0) {
            $PcStage.Text = "Everything is already compiled ($($script:Pc.Cached) pipelines cached). Finishing up..."
        } else {
            $PcStage.Text = "Step 1 of 2: Translating shaders for $($script:Pc.Total) pipelines ($($script:Pc.Cached) already cached)..."
        }
    } elseif ($line -match '^precompile: translated (\d+) of (\d+) shaders') {
        $PcStage.Text = "Step 2 of 2: Compiling pipelines (translated $($Matches[1]) of $($Matches[2]) shaders)..."
    } elseif ($line -match '^precompile: (\d+) records in (\d+) shader groups across (\d+) workers x (\d+) threads') {
        $PcStage.Text = "Step 2 of 2: Starting $($Matches[3]) compile workers ($($Matches[3]) x $($Matches[4]) threads)..."
    } elseif ($line -match '^precompile: (\d+)/(\d+) compiled, (\d+) made, (\d+) faulty, ([\d.]+)/s') {
        $done = [int]$Matches[1]; $total = [int]$Matches[2]
        $rate = [double]::Parse($Matches[5], $inv)
        if ($total -gt 0) {
            $pct = [Math]::Min(100.0, 100.0 * $done / $total)
            $PcBar.IsIndeterminate = $false
            $PcBar.Value = $pct
            $PcPercent.Text = "{0:0}%" -f $pct
            $eta = if ($rate -gt 0) { ($total - $done) / $rate } else { -1 }
            $PcDetail.Text = "{0:N0} / {1:N0} pipelines   |   {2:0.0} per sec   |   {3} left   |   {4} elapsed" -f $done, $total, $rate, (Format-PcTime $eta), (Format-PcTime ((Get-Date) - $script:Pc.Started).TotalSeconds)
            if ($PcStage.Text -notlike "Step 2 of 2*") { $PcStage.Text = "Step 2 of 2: Compiling pipelines..." }
        }
    } elseif ($line -match '^precompile: compiled=(\d+) .*wall_s=([\d.]+)') {
        $script:Pc.Summary = "Compiled {0:N0} pipelines in {1}." -f [int]$Matches[1], (Format-PcTime ([double]::Parse($Matches[2], $inv)))
    } elseif ($line -match '(?i)\b(error|failed|panicked)\b') {
        $script:Pc.LastError = $line
    }
}

function Read-PcLog {
    if (-not $script:Pc.Log -or -not (Test-Path -LiteralPath $script:Pc.Log)) { return }
    try {
        $fs = New-Object System.IO.FileStream($script:Pc.Log, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
        try {
            if ($fs.Length -le $script:Pc.Offset) { return }
            [void]$fs.Seek($script:Pc.Offset, [System.IO.SeekOrigin]::Begin)
            $buf = New-Object byte[] ($fs.Length - $script:Pc.Offset)
            $n = $fs.Read($buf, 0, $buf.Length)
            $script:Pc.Offset += $n
            $text = $script:Pc.Partial + [System.Text.Encoding]::UTF8.GetString($buf, 0, $n)
            $parts = $text -split "`r?`n"
            $script:Pc.Partial = $parts[-1]
            for ($i = 0; $i -lt $parts.Count - 1; $i++) { Update-PcFromLine $parts[$i] }
        } finally { $fs.Dispose() }
    } catch {}
}

function Complete-Pc {
    $PcTimer.Stop()
    Read-PcLog
    if ($script:Pc.Partial) { Update-PcFromLine $script:Pc.Partial; $script:Pc.Partial = "" }
    $code = try { $script:PcProc.ExitCode } catch { -1 }
    $script:PcProc = $null
    $PcBar.IsIndeterminate = $false
    $PcBtnCancel.Content = "CLOSE"
    if ($script:Pc.Cancelled) {
        $PcStage.Text = "Precompile cancelled. Progress so far is kept; run it again to continue."
        $TxtStatus.Text = "Shader precompile cancelled."
    } elseif ($code -eq 0) {
        $PcBar.Value = 100; $PcPercent.Text = "100%"
        $msg = if ($script:Pc.Summary) { $script:Pc.Summary } else { "Shader cache is up to date." }
        $PcStage.Text = "Done! $msg You can launch the game now."
        $TxtStatus.Text = "Shader precompile finished. $msg"
    } else {
        $PcStage.Text = "Precompile stopped with an error (code $code). Open the precompile log for details."
        if ($script:Pc.LastError) { $PcLastLine.Text = $script:Pc.LastError; $PcLastLine.Visibility = "Visible" }
        $TxtStatus.Text = "Shader precompile failed (code $code). See logs\precompile.log."
    }
}

function Stop-Pc {
    if (Test-PcRunning) {
        $script:Pc.Cancelled = $true
        # Precompile runs worker processes of its own: end the whole tree.
        Start-Process -FilePath "taskkill.exe" -ArgumentList "/PID $($script:PcProc.Id) /T /F" -WindowStyle Hidden -Wait
    }
}

$PcTimer.Add_Tick({
    Read-PcLog
    if ($script:Pc.Started -and $PcBar.IsIndeterminate) {
        $PcPercent.Text = Format-PcTime ((Get-Date) - $script:Pc.Started).TotalSeconds
    }
    if ($null -ne $script:PcProc -and $script:PcProc.HasExited) { Complete-Pc }
})

$PcBtnCancel.Add_Click({
    if (Test-PcRunning) {
        $r = [System.Windows.MessageBox]::Show("Stop the shader precompile?`n`nPipelines compiled so far are kept.", "Cancel Precompile", "YesNo")
        if ($r -eq "Yes") { Stop-Pc }
    } else {
        $PcOverlay.Visibility = "Collapsed"
    }
})
$PcBtnLog.Add_Click({
    $f = Join-Path $Root "logs\precompile.log"
    if (Test-Path $f) { Start-Process notepad.exe -ArgumentList "`"$f`"" }
})

# The pipeline catalog precompile reads: written by the game while it plays, so it exists only after a first run.
function Test-PipelineCatalog {
    return (Test-Path -LiteralPath (Join-Path (Get-EffectiveCacheDir) "pipelines\created-pipelines.bin"))
}
$PrecompileNotReady = "NOT AVAILABLE YET — play the game once first.`n`nPrecompiling reads the list of shaders your game has used (pipelines\created-pipelines.bin in your shader cache folder). The game writes that list while you play, so it doesn't exist until you've launched the game and played for a few minutes.`n`nAfter that, come back here and this button turns on.`n`n"

$LaunchOfflinePrecompile = {
    if (-not (Test-PipelineCatalog)) {
        $TxtStatus.Text = "Precompile needs one play session first (no pipeline list in the shader cache yet)."
        return
    }
    if (Test-PcRunning) { $PcOverlay.Visibility = "Visible"; return }
    Save-Settings
    if (Get-Process -Name "larp" -ErrorAction SilentlyContinue) {
        [System.Windows.MessageBox]::Show("larp.exe is already running.`n`nClose the running game before precompiling shaders.", "Already Running") | Out-Null
        return
    }
    $binExe = Join-Path $Bin "larp.exe"
    $cacheDir = Get-EffectiveCacheDir
    $logsDir = Join-Path $Root "logs"
    New-Item -ItemType Directory -Force -Path $cacheDir, $logsDir | Out-Null
    $logFile = Join-Path $logsDir "precompile.log"
    Remove-Item -LiteralPath $logFile -Force -ErrorAction SilentlyContinue
    $script:Pc = @{ Log = $logFile; Offset = 0; Partial = ""; Total = 0; Cached = 0; Started = (Get-Date); Summary = ""; LastError = ""; Cancelled = $false }

    $PcBar.IsIndeterminate = $true
    $PcBar.Value = 0
    $PcPercent.Text = ""
    $PcDetail.Text = ""
    $PcLastLine.Text = ""
    $PcLastLine.Visibility = "Collapsed"
    $PcStage.Text = "Reading the pipeline list from your cache..."
    $PcBtnCancel.Content = "CANCEL"
    $PcOverlay.Visibility = "Visible"
    $TxtStatus.Text = "Precompiling shader cache..."

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "cmd.exe"
    # Paths go through environment variables so non-English (Unicode) folder names work.
    $psi.Arguments = "/d /c `"`"%LARP_BIN_EXE%`" precompile --cache-dir `"%LARP_CACHE_DIR%`" 1>`"%LARP_PC_LOG%`" 2>&1`""
    $psi.WorkingDirectory = $Bin
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden
    $psi.EnvironmentVariables["LARP_BIN_EXE"] = $binExe
    $psi.EnvironmentVariables["LARP_CACHE_DIR"] = $cacheDir
    $psi.EnvironmentVariables["LARP_PC_LOG"] = $logFile
    try {
        $script:PcProc = [System.Diagnostics.Process]::Start($psi)
        $PcTimer.Start()
    } catch {
        $PcStage.Text = "Could not start the precompiler: $($_.Exception.Message)"
        $PcBtnCancel.Content = "CLOSE"
    }
}

$Window.Add_Closing({
    param($s, $e)
    if (Test-PcRunning) {
        $r = [System.Windows.MessageBox]::Show("The shader precompile is still running.`n`nStop it and close the launcher? (Pipelines compiled so far are kept.)", "Precompile Running", "YesNo")
        if ($r -eq "Yes") { Stop-Pc } else { $e.Cancel = $true }
    }
    # Changes are kept on close too, not only on Save / Launch.
    if (-not $e.Cancel) { try { Save-Settings } catch {} }
})

$BtnLaunch.Add_Click($LaunchAction)

$Window.Add_PreviewKeyDown({
    param($s, $e)
    switch ($e.Key) {
        "Q" {
            $i = [Array]::IndexOf($TabOrder, $script:CurrentTab)
            $script:CurrentTab = $TabOrder[($i - 1 + $TabOrder.Count) % $TabOrder.Count]
            $script:SelectedIndex = 0; Render-Tabs; Render-Rows; $e.Handled = $true
        }
        "E" {
            $i = [Array]::IndexOf($TabOrder, $script:CurrentTab)
            $script:CurrentTab = $TabOrder[($i + 1) % $TabOrder.Count]
            $script:SelectedIndex = 0; Render-Tabs; Render-Rows; $e.Handled = $true
        }
        "Up"    { Select-Row ($script:SelectedIndex - 1); $e.Handled = $true }
        "Down"  { Select-Row ($script:SelectedIndex + 1); $e.Handled = $true }
        "Left"  { Step-Selected -1; $e.Handled = $true }
        "Right" { Step-Selected 1; $e.Handled = $true }
        "S"     { Save-Settings; $e.Handled = $true }
        "R"     { foreach ($k in $Defaults.Keys) { $script:Cfg[$k] = $Defaults[$k] }; Render-Rows; $TxtStatus.Text = "Restored recommended settings."; $e.Handled = $true }
    }
})

Render-Tabs
Render-Rows
# One-time (preset overhaul): old preset names move to their replacements, and a saved preset is applied
# again so its fixed values (DLSS model, foliage, Ray Reconstruction, native output) take effect.
if ($script:Cfg.PresetsV2 -ne "done") {
    $renamed = @{ "Fidelity" = "High"; "Smooth 30+" = "Optimized"; "6GB Survival" = "Low"; "8GB Quality" = "Medium" }
    if ($renamed.ContainsKey($script:Cfg.GfxPreset)) { $script:Cfg.GfxPreset = $renamed[$script:Cfg.GfxPreset] }
    if ($script:Cfg.GfxPreset -ne "Custom") {
        if (-not $GfxPresets.Contains($script:Cfg.GfxPreset)) { $script:Cfg.GfxPreset = Get-DefaultPreset }
        Apply-GfxPreset $script:Cfg.GfxPreset
    }
    $script:Cfg.PresetsV2 = "done"
    try { Save-Settings; Render-Rows } catch {}
}

# Coming back to the launcher after playing: show what F10 changed in the game.
$Window.Add_Activated({ try { if ((Merge-F10Changes) -or $script:CurrentTab -eq "MAINTENANCE") { Render-Rows } } catch {} })

$Window.ShowDialog() | Out-Null
