//! The settings this build starts with. The launcher offers the resolution and nothing else: what is
//! here goes into the game's `settings.ini` on a first start, and what the player changes in the game
//! (F10) stays changed.

use crate::pc::Pc;

/// `settings.ini`, every key that is not at the game's own value (`default`).
const SETTINGS: &[(&str, &str)] = &[
    // The picture: DLSS at the full resolution with Ray Reconstruction, two pictures made between two.
    ("frame_rate", "unlimited"),
    ("upscaler", "dlss-rr"),
    ("upscaler_mode", "native"),
    ("rr_mode", "native"),
    ("upscaler_sharpening", "off"),
    ("texture_bias", "auto"),
    ("manual_mip_bias", "-0.5"),
    ("scaling_mode", "1/1"),
    ("frame_generation", "3x"),
    ("frame_generator", "dlss"),
    ("reflex", "boost"),
    ("neural_rendering", "off"),
    ("vram_limit", "off"),
    ("overlay_style", "classic"),
    ("desired_fps", "60"),
    ("graphics_quality_preset", "3"),
    ("async_compute_enabled", "on"),
    // Ray tracing: the detail the game keeps hidden, which is what reflections show.
    ("bvh_quality", "ultra+"),
    ("reflection_quality", "high"),
    ("global_illumination_quality", "high"),
    ("rt_directional_shadows", "medium"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Light and shadow.
    ("lighting_quality", "high"),
    ("directional_shadow_quality", "low"),
    ("directional_screen_space_shadow_quality", "2"),
    ("local_shadow_quality", "low"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("shadow_soft_shadows", "high"),
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("timecycle_quality", "medium"),
    // Surfaces.
    ("texture_quality", "high"),
    ("texture_streaming_quality", "medium"),
    ("ped_max_texture_quality", "high"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("weapon_max_texture_quality", "medium"),
    ("pom_quality", "high"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("subsurface_scatter_quality", "high"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("tessellation", "high"),
    ("tree_tessellation_enabled", "off"),
    ("mirror_quality", "high"),
    ("particle_quality", "high"),
    ("damage_models_enabled", "on"),
    // Water.
    ("water_quality", "high"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    // The camera.
    ("motion_blur", "on"),
    ("first_person", "off"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
];

/// A key of the menu's own file (`menu_style.ini`) that says something about the picture or how the
/// game runs. The rest of that file (panels, controls) is the player's taste.
#[derive(Clone, Copy, Debug)]
pub struct MenuKey {
    pub key: &'static str,
    /// This build's value.
    pub ours: &'static str,
    /// Other words for the same.
    pub also: &'static [&'static str],
    /// What the game does without the key, where that is not `ours`. F10 takes the key out of the file
    /// when that is picked, so ours is written into it once, and from then on the file decides.
    pub without: Option<&'static str>,
}

const fn menu_key(key: &'static str, ours: &'static str, also: &'static [&'static str], without: Option<&'static str>) -> MenuKey {
    MenuKey { key, ours, also, without }
}

const MENU: [MenuKey; 15] = [
    menu_key("display_mode", "borderless", &[], Some("windowed")),
    menu_key("dlss_preset", "l", &[], Some("default")),
    menu_key("depth_of_field", "off", &["0", "false", "no"], Some("on")),
    menu_key("fg_backend", "streamline", &[], Some("ngx")),
    menu_key("card_budget", "default", &[], Some("default")),
    menu_key("stream_budget", "default", &[], Some("default")),
    menu_key("vsync", "off", &["0", "false"], None),
    menu_key("hdr", "off", &["0", "false"], None),
    menu_key("vignette", "off", &["0", "false"], None),
    menu_key("heatwave", "on", &["1", "true"], None),
    menu_key("dlss_nr", "off", &["0"], None),
    menu_key("frame_warp", "off", &["0"], None),
    menu_key("rt_ultra", "off", &["0"], None),
    menu_key("rt_gi_ultra", "off", &["0"], None),
    menu_key("stretch", "off", &["0"], None),
];

/// This build's values of the menu's own file, on this PC.
pub fn menu(pc: &Pc) -> Vec<MenuKey> {
    let mut ours = MENU.to_vec();
    let mut set = |key: &str, to: &'static str| {
        if let Some(m) = ours.iter_mut().find(|m| m.key == key) {
            m.ours = to;
        }
    };
    if !(pc.rtx() && pc.dlss_frame_generation()) {
        // Streamline is for DLSS frame generation only.
        set("fg_backend", "ngx");
    }
    set("card_budget", pc.card_budget_mb());
    set("stream_budget", pc.stream_budget_mb().unwrap_or("default"));
    ours
}

/// This build's value of every key of `settings.ini` that is not `default`, on this PC: the same
/// everywhere, but for what a card cannot do or hold.
pub fn settings(pc: &Pc) -> Vec<(&'static str, &'static str)> {
    let mut ours = SETTINGS.to_vec();
    let mut set = |key: &str, to: &'static str| {
        if let Some(s) = ours.iter_mut().find(|s| s.0 == key) {
            s.1 = to;
        }
    };
    if !pc.rtx() {
        // No DLSS: FSR, which makes one picture between two at most.
        set("upscaler", "fsr");
        set("frame_generator", "fsr");
        set("frame_generation", "2x");
    } else if !pc.dlss_frame_generation() {
        // XeSS makes them (`launch::environment`), outside the game's own setting; `off` picked in F10
        // is the player's word against that.
        set("frame_generation", "default");
    }
    if pc.vram_mb > 0 && pc.vram_mb < 11_264 {
        // The hidden detail's pool alone is 1,400 MB.
        set("bvh_quality", "high");
    }
    if pc.vram_mb > 0 && pc.vram_mb <= 8_704 {
        set("manual_mip_bias", "default");
    }
    ours
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(gpu: &str, vram_mb: u64) -> Pc {
        Pc { gpu: gpu.to_owned(), vram_mb }
    }

    fn value(pc: &Pc, key: &str) -> &'static str {
        settings(pc).into_iter().find(|s| s.0 == key).unwrap().1
    }

    #[test]
    fn a_key_is_there_once() {
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[i + 1..].iter().all(|b| a.0 != b.0), "{}", a.0);
        }
    }

    #[test]
    fn a_big_new_card_gets_the_table_as_it_is() {
        let new = pc("NVIDIA GeForce RTX 5070 Ti", 15_907);
        assert_eq!(settings(&new), SETTINGS);
        let of = |pc: &Pc, key: &str| menu(pc).into_iter().find(|m| m.key == key).unwrap().ours;
        assert_eq!((of(&new, "fg_backend"), of(&new, "card_budget"), of(&new, "stream_budget")), ("streamline", "12800", "default"));
        let old = pc("NVIDIA GeForce RTX 2070", 7_956);
        assert_eq!((of(&old, "fg_backend"), of(&old, "card_budget"), of(&old, "stream_budget")), ("ngx", "6800", "3584"));
    }

    #[test]
    fn a_card_without_dlss_or_its_frame_generation_gets_another() {
        let amd = pc("AMD Radeon RX 9070 XT", 16_304);
        assert_eq!((value(&amd, "upscaler"), value(&amd, "frame_generator"), value(&amd, "frame_generation")), ("fsr", "fsr", "2x"));
        let old = pc("NVIDIA GeForce RTX 3080", 10_053);
        assert_eq!((value(&old, "upscaler"), value(&old, "frame_generation"), value(&old, "bvh_quality")), ("dlss-rr", "default", "high"));
        assert_eq!(value(&old, "manual_mip_bias"), "-0.5");
        assert_eq!(value(&pc("NVIDIA GeForce RTX 4060", 7_956), "manual_mip_bias"), "default");
    }
}
