use std::path::{Path, PathBuf};

use larp_game::settings::SETTINGS;
use larp_ingame_ui::settings::value;
use larp_ingame_ui::{HostError, SettingId, When as Takes};

use super::super::{Opt, State, file, menu, overlay_style_classic, saved_classic};
use super::{Link, apply, boot_from, fixed, kept_text, link, persist, upscaler_index};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("larp-overlay-host-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn fresh(path: PathBuf) -> State {
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let file = file::File::parse(&text);
    let opts = SETTINGS
        .iter()
        .map(|def| {
            let wanted = file
                .entries()
                .find(|e| e.key == def.key)
                .and_then(|e| def.choices.iter().position(|c| c.text == e.value));
            Opt { def, wanted, running: wanted, launch_value: None, queued: None, title: None, env: None }
        })
        .collect();
    State { path, file, opts, menu: menu::Menu::default(), manager: None, live: true, applied: false }
}

fn change(s: &mut State, id: SettingId, v: u8) -> Result<Takes, HostError> {
    let takes = apply(s, id, v)?;
    persist(s, id, v)?;
    Ok(takes)
}

fn kept(path: &Path, name: &str) -> String {
    std::fs::read_to_string(path.with_file_name(name)).unwrap_or_default()
}

fn wanted(s: &State, key: &str) -> Option<&'static str> {
    let o = s.opts.iter().find(|o| o.def.key == key).expect("option");
    o.wanted.map(|i| o.def.choices[i].text)
}

#[test]
fn a_change_is_applied_kept_in_the_files_and_read_back_at_the_next_start() {
    let path = scratch("round-trip").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::Refresh, value::FPS_60), Ok(Takes::Now));
    assert_eq!(wanted(&s, "frame_rate"), Some("60"));
    let frame_rate = s.opts.iter().find(|o| o.def.key == "frame_rate").expect("frame_rate");
    assert!(frame_rate.queued.is_some(), "a live block option waits for the manager's update");
    assert_eq!(change(&mut s, SettingId::Hdr, value::ON), Ok(Takes::Start));
    assert_eq!(change(&mut s, SettingId::RtQuality, 1), Ok(Takes::Start));
    assert_eq!(change(&mut s, SettingId::BootHint, value::OFF), Ok(Takes::Now));
    assert_eq!(change(&mut s, SettingId::PerfHud, value::HUD_EXPANDED), Ok(Takes::Now));

    let ini = kept(&path, "settings.ini");
    assert!(ini.lines().any(|l| l.trim() == "frame_rate = 60"), "{ini}");
    let menu_file = kept(&path, "menu_style.ini");
    for line in ["hdr = 1", "rt_ultra = crisp", "overlay_hint = 0", "overlay_hud = expanded"] {
        assert!(menu_file.lines().any(|l| l.trim() == line), "{line} missing from {menu_file}");
    }

    let next = boot_from(&fresh(path));
    assert_eq!(next.get(SettingId::Refresh), value::FPS_60);
    assert_eq!(next.get(SettingId::Hdr), value::ON);
    assert_eq!(next.get(SettingId::RtQuality), 1);
    assert_eq!(next.get(SettingId::BootHint), value::OFF);
    assert_eq!(next.get(SettingId::PerfHud), value::HUD_EXPANDED);
    change(&mut s, SettingId::PerfHud, value::HUD_OFF).unwrap();
    assert!(kept(&s.path, "menu_style.ini").contains("overlay_hud = off"));
    assert_eq!(boot_from(&fresh(s.path.clone())).known(SettingId::PerfHud), Some(value::HUD_OFF));
}

#[test]
fn going_back_to_a_default_takes_the_key_out_of_the_menu_file() {
    let path = scratch("default").join("settings.ini");
    let mut s = fresh(path.clone());
    change(&mut s, SettingId::Hdr, value::ON).expect("hdr on");
    change(&mut s, SettingId::Hdr, value::OFF).expect("hdr off");
    assert!(!kept(&path, "menu_style.ini").contains("hdr"), "{}", kept(&path, "menu_style.ini"));
    assert_eq!(boot_from(&fresh(path)).get(SettingId::Hdr), value::OFF);
}

#[test]
fn ray_reconstruction_rides_on_dlss_and_is_refused_without_it() {
    let path = scratch("rr").join("settings.ini");
    let mut s = fresh(path.clone());
    change(&mut s, SettingId::Upscaler, 0).expect("dlss");
    change(&mut s, SettingId::RayReconstruction, value::ON).expect("rr on");
    assert_eq!(wanted(&s, "upscaler"), Some("dlss-rr"));
    change(&mut s, SettingId::Upscaler, value::UPSCALER_DLSS_RR).expect("dlss-rr directly");
    assert_eq!(wanted(&s, "upscaler"), Some("dlss-rr"));
    let shown = boot_from(&fresh(path.clone()));
    assert_eq!(shown.get(SettingId::RayReconstruction), value::ON);

    change(&mut s, SettingId::Upscaler, 1).expect("fsr");
    assert_eq!(wanted(&s, "upscaler"), Some("fsr"));
    assert_eq!(apply(&mut s, SettingId::RayReconstruction, value::ON), Err(HostError::Rejected));
    assert_eq!(wanted(&s, "upscaler"), Some("fsr"), "a refused change leaves the option as it was");
    let shown = boot_from(&fresh(path));
    assert_eq!(shown.get(SettingId::RayReconstruction), value::OFF);
}

#[test]
fn an_option_the_environment_fixes_is_refused_and_left_alone() {
    let path = scratch("env").join("settings.ini");
    let mut s = fresh(path.clone());
    s.menu.lock_policy.benchmark = true;
    let o = s.opts.iter().position(|o| o.def.key == "frame_rate").expect("frame_rate");
    s.opts[o].env = Some(("120".to_owned(), 120.0));
    assert_eq!(apply(&mut s, SettingId::Refresh, 1), Err(HostError::Rejected));
    assert_eq!(s.opts[o].wanted, None);
    assert!(!path.exists(), "nothing is written for a refused change");
    assert_eq!(boot_from(&s).get(SettingId::Refresh), value::FPS_120, "the overlay shows what the environment set");
}

#[test]
fn an_out_of_range_value_is_refused_and_a_failed_write_is_reported() {
    let path = scratch("errors").join("settings.ini");
    let mut s = fresh(path);
    assert_eq!(apply(&mut s, SettingId::DlssPreset, 5), Err(HostError::Rejected));
    assert_eq!(apply(&mut s, SettingId::FrameGen, 9), Err(HostError::Rejected));
    assert_eq!(apply(&mut s, SettingId::Hdr, 7), Err(HostError::Rejected));

    let mut lost = fresh(scratch("errors-lost").join("gone").join("settings.ini"));
    assert_eq!(apply(&mut lost, SettingId::Refresh, 1), Ok(Takes::Now));
    assert_eq!(persist(&mut lost, SettingId::Refresh, 1), Err(HostError::Io));
    assert_eq!(persist(&mut lost, SettingId::Hdr, value::ON), Err(HostError::Io));
}


#[test]
fn the_streamline_row_keeps_fg_backend_and_leaves_the_frame_generator_alone() {
    let path = scratch("streamline").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::StreamlineFg, value::ON), Ok(Takes::Start));
    assert!(kept(&path, "menu_style.ini").lines().any(|l| l.trim() == "fg_backend = streamline"));
    assert_eq!(wanted(&s, "frame_generator"), None, "the frame generator is never written");
    assert_eq!(boot_from(&fresh(path.clone())).known(SettingId::StreamlineFg), Some(value::ON));

    assert_eq!(change(&mut s, SettingId::StreamlineFg, value::OFF), Ok(Takes::Start));
    assert!(!kept(&path, "menu_style.ini").contains("fg_backend"));
    assert_eq!(wanted(&s, "frame_generator"), None);
    assert_eq!(boot_from(&fresh(path.clone())).known(SettingId::StreamlineFg), Some(value::OFF));

    menu::write_value(&mut s, "fg_backend", Some("ngx")).expect("ngx");
    assert_eq!(
        boot_from(&fresh(path)).known(SettingId::StreamlineFg),
        Some(value::OFF),
        "explicit NGX does not request Streamline"
    );
}

#[test]
fn values_the_sheet_cannot_show_stay_custom_and_layer_defaults_show_at_boot() {
    let path = scratch("boot").join("settings.ini");
    std::fs::write(&path, "frame_rate = 40\nupscaler_mode = ultra performance\n").expect("settings.ini");
    let boot = boot_from(&fresh(path));
    assert_eq!(boot.known(SettingId::Refresh), None, "40 FPS has no row and is kept as is");
    assert_eq!(boot.known(SettingId::UpscaleQuality), None, "ultra performance has no row and is kept as is");
    assert_eq!(boot.label(SettingId::Refresh), larp_ingame_ui::settings::CUSTOM);

    let empty = boot_from(&fresh(scratch("boot-empty").join("settings.ini")));
    assert_eq!(empty.known(SettingId::FrameGen), Some(0), "frame generation starts off");
    assert_eq!(empty.known(SettingId::UpscaleQuality), Some(0), "the upscaler starts at performance");
    assert_eq!(empty.known(SettingId::RayReconstruction), Some(value::OFF));
}

#[test]
fn unset_hud_starts_compact_unless_a_counter_size_was_selected() {
    use super::inherited_hud;
    assert_eq!(inherited_hud(None), value::HUD_COMPACT);
    for (s, mode) in [("0", value::HUD_OFF), ("off", value::HUD_OFF), ("mini", value::HUD_COMPACT), ("1", value::HUD_EXPANDED)] {
        assert_eq!(inherited_hud(Some(s)), mode);
    }
}

#[test]
fn the_menu_style_is_kept_in_settings_ini_and_read_back_both_ways() {
    let path = scratch("style").join("settings.ini");
    let mut s = fresh(path.clone());
    assert!(!overlay_style_classic(&s), "quick is the default");
    assert_eq!(boot_from(&s).known(SettingId::MenuStyle), Some(value::STYLE_QUICK));

    assert_eq!(change(&mut s, SettingId::MenuStyle, value::STYLE_CLASSIC), Ok(Takes::Now));
    assert!(kept(&path, "settings.ini").lines().any(|l| l.trim() == "overlay_style = classic"));
    assert!(larp_gpu::overlay::ingame::classic(), "F10 goes to the full menu at once");
    let next = fresh(path.clone());
    assert!(overlay_style_classic(&next));
    assert_eq!(boot_from(&next).known(SettingId::MenuStyle), Some(value::STYLE_CLASSIC));

    assert_eq!(change(&mut s, SettingId::MenuStyle, value::STYLE_QUICK), Ok(Takes::Now));
    let ini = kept(&path, "settings.ini");
    assert!(ini.lines().any(|l| l.trim() == "overlay_style = quick"), "{ini}");
    assert!(!ini.contains("classic"), "{ini}");
    assert!(!larp_gpu::overlay::ingame::classic());
    assert!(!overlay_style_classic(&fresh(path)));
    assert_eq!(apply(&mut s, SettingId::MenuStyle, 2), Err(HostError::Rejected));

    for style in ["classic", "new"] {
        let mut full = fresh(s.path.clone());
        menu::set_value(&mut full, "style", Some(style));
        change(&mut full, SettingId::MenuStyle, value::STYLE_CLASSIC).unwrap();
        full.menu.open = true;
        menu::step(&mut full, menu::CONFIRM, true, &[]);
        assert!(full.menu.open_quick, "{style} must request an immediate handoff");
        assert!(!overlay_style_classic(&full));
        full.menu.open_quick = false;
        menu::step(&mut full, menu::RESET, true, &[]);
        assert!(!full.menu.open_quick, "reset must leave the full menu open");
        menu::step(&mut full, menu::CONFIRM, true, &[]);
        assert!(full.menu.open_quick, "confirm on Quick must hand off");
        menu::close(&mut full);
    }

    for (text, classic) in [("overlay_style = classic", true), ("overlay_style = default", false), ("overlay_style = sideways", false)] {
        assert_eq!(saved_classic(&file::File::parse(text)), classic, "{text}");
    }
}

#[test]
fn the_legacy_switch_beats_a_saved_quick_style() {
    use larp_gpu::overlay::ingame::classic_style;
    assert!(classic_style(true, false), "LARP_OVERLAY_LEGACY=1 over a saved quick");
    assert!(classic_style(true, true));
    assert!(classic_style(false, true), "a saved classic");
    assert!(!classic_style(false, false), "quick by default");
}

#[test]
fn the_full_menu_opens_with_what_is_held_spent() {
    let mut s = fresh(scratch("full").join("settings.ini"));
    s.menu.open = true;
    menu::open_full(&mut s);
    assert_eq!(s.menu.held, !0, "keys and buttons held into the handoff fire nothing in the full menu");
    assert!(s.menu.open, "asking again keeps one menu open");
}

#[test]
fn every_frame_generation_multiplier_has_a_quick_row_and_is_kept() {
    for (row, text) in ["off", "2x", "3x", "4x", "5x", "6x"].into_iter().enumerate() {
        let shown = u8::try_from(row).expect("row");
        let path = scratch(&format!("fg-boot-{text}")).join("settings.ini");
        std::fs::write(&path, format!("frame_generation = {text}\n")).expect("settings.ini");
        assert_eq!(boot_from(&fresh(path)).known(SettingId::FrameGen), Some(shown), "{text}");

        let path = scratch(&format!("fg-pick-{text}")).join("settings.ini");
        let mut s = fresh(path.clone());
        change(&mut s, SettingId::FrameGen, shown).expect("frame generation row");
        assert_eq!(wanted(&s, "frame_generation"), Some(text), "{text}");
        assert_eq!(boot_from(&fresh(path)).known(SettingId::FrameGen), Some(shown), "{text}");
    }
}

#[test]
fn thirty_and_240_fps_have_rows_and_unlisted_caps_stay_custom() {
    for (text, shown) in [("frame_rate = 30", Some(value::FPS_30)), ("frame_rate = 40", None), ("frame_rate = 240", Some(value::FPS_240))] {
        let path = scratch("caps").join("settings.ini");
        std::fs::write(&path, text).expect("settings.ini");
        assert_eq!(boot_from(&fresh(path)).known(SettingId::Refresh), shown, "{text}");
    }
    let path = scratch("caps-30").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::Refresh, value::FPS_30), Ok(Takes::Now));
    assert!(kept(&path, "settings.ini").lines().any(|l| l.trim() == "frame_rate = 30"));
}

#[test]
fn sl_in_the_environment_reads_as_streamline_and_a_saved_sl_stays_custom() {
    for env in [" sl ", "SL", "streamline"] {
        let kept = kept_text("fg_backend", Some(Some(env.to_owned())), Some("ngx".to_owned()));
        assert_eq!(kept.as_deref(), Some("streamline"), "LARP_FG_BACKEND={env:?} starts Streamline");
    }
    assert_eq!(kept_text("fg_backend", None, Some("sl".to_owned())).as_deref(), Some("sl"));
    assert_eq!(kept_text("controls", Some(Some("sl".to_owned())), None).as_deref(), Some("sl"));

    let path = scratch("sl").join("settings.ini");
    let mut s = fresh(path.clone());
    for (saved, shown) in [("sl", None), ("SL", None), ("streamline", Some(value::ON)), ("ngx", Some(value::OFF))] {
        menu::write_value(&mut s, "fg_backend", Some(saved)).expect("fg_backend");
        let boot = boot_from(&fresh(path.clone()));
        assert_eq!(boot.known(SettingId::StreamlineFg), shown, "a saved {saved:?} shows what the launcher starts");
    }
}

fn pad_chord_with_env(value: &str) -> (larp_ingame_ui::Settings, bool, Result<Takes, HostError>) {
    const VAR: &str = "LARP_OVERLAY_PAD_CHORD";
    let mut s = fresh(scratch("pad-chord-env").join("settings.ini"));
    unsafe { std::env::set_var(VAR, value) };
    s.menu.lock_policy.launch = true;
    let seen = (boot_from(&s), fixed(&s, SettingId::PadChord), apply(&mut s, SettingId::PadChord, value::ON));
    unsafe { std::env::remove_var(VAR) };
    seen
}

#[test]
fn the_pad_chord_starts_on_round_trips_live_and_the_environment_overrides_it() {
    let path = scratch("pad-chord").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(boot_from(&s).known(SettingId::PadChord), Some(value::ON), "Start and Select open the quick panel by default");
    assert!(!fixed(&s, SettingId::PadChord));

    assert_eq!(change(&mut s, SettingId::PadChord, value::ON), Ok(Takes::Now), "the chord turns on without a restart");
    let menu_file = kept(&path, "menu_style.ini");
    assert!(menu_file.lines().any(|l| l.trim() == "overlay_pad_chord = 1"), "{menu_file}");
    assert_eq!(boot_from(&fresh(path.clone())).known(SettingId::PadChord), Some(value::ON));

    assert_eq!(change(&mut s, SettingId::PadChord, value::OFF), Ok(Takes::Now));
    assert!(kept(&path, "menu_style.ini").contains("overlay_pad_chord = 0"));
    assert_eq!(boot_from(&fresh(path)).known(SettingId::PadChord), Some(value::OFF));

    for (env, shown) in [("1", Some(value::ON)), (" 1 ", Some(value::ON)), ("0", Some(value::OFF)), (" 0 ", Some(value::OFF))] {
        let (boot, fixed, applied) = pad_chord_with_env(env);
        assert_eq!(boot.known(SettingId::PadChord), shown, "LARP_OVERLAY_PAD_CHORD={env:?}");
        assert!(fixed, "LARP_OVERLAY_PAD_CHORD={env:?} fixes the row");
        assert_eq!(applied, Err(HostError::Rejected), "the sheet cannot override LARP_OVERLAY_PAD_CHORD={env:?}");
    }
    let (boot, _, _) = pad_chord_with_env("yes");
    assert_eq!(boot.known(SettingId::PadChord), None, "an unknown value reads Custom");
    assert!(!boot.is_on(SettingId::PadChord), "and leaves the chord off");
}

#[test]
fn rows_the_environment_fixes_are_reported_fixed() {
    let mut s = fresh(scratch("fixed").join("settings.ini"));
    s.menu.lock_policy.benchmark = true;
    for id in [SettingId::Refresh, SettingId::Upscaler, SettingId::RayReconstruction] {
        assert!(!fixed(&s, id), "{id:?}");
    }
    for key in ["frame_rate", "upscaler"] {
        let o = s.opts.iter().position(|o| o.def.key == key).expect("option");
        s.opts[o].env = Some(("1".to_owned(), 1.0));
    }
    for id in [SettingId::Refresh, SettingId::Upscaler, SettingId::RayReconstruction] {
        assert!(fixed(&s, id), "{id:?}");
    }
}

#[test]
fn dlss_auto_and_all_four_presets_round_trip_through_menu_style() {
    let path = scratch("dlss-preset").join("settings.ini");
    let mut s = fresh(path.clone());
    let id = SettingId::DlssPreset;
    assert_eq!(boot_from(&s).label(id), "Auto");

    for (i, preset) in ["j", "k", "l", "m"].into_iter().enumerate() {
        let v = i as u8 + 1;
        assert_eq!(change(&mut s, id, v), Ok(Takes::Reset));
        let menu_file = kept(&path, "menu_style.ini");
        assert!(menu_file.lines().any(|l| l.trim() == format!("dlss_preset = {preset}")), "{menu_file}");
        assert_eq!(boot_from(&fresh(path.clone())).known(id), Some(v));
    }

    assert_eq!(change(&mut s, id, 0), Ok(Takes::Reset));
    assert!(!kept(&path, "menu_style.ini").contains("dlss_preset"));
    assert_eq!(boot_from(&fresh(path.clone())).label(id), "Auto");

    for (raw, shown) in [
        ("default", "Auto"), ("", "Auto"), (" K ", "Preset K"), ("11", "Preset K"),
        ("12", "Preset L"), ("10", "Preset J"), ("M", "Preset M"), ("13", "Preset M"),
    ] {
        std::fs::write(path.with_file_name("menu_style.ini"), format!("dlss_preset = {raw}\n")).unwrap();
        assert_eq!(boot_from(&fresh(path.clone())).label(id), shown, "{raw:?}");
    }
}

#[test]
fn an_unset_upscaler_shows_the_effective_backend_and_a_configured_choice_stays_editable() {
    use larp_gpu::dlss;
    assert_eq!(upscaler_index(dlss::DLSS), Some(value::UPSCALER_DLSS));
    assert_eq!(upscaler_index(dlss::DLSS_RR), Some(value::UPSCALER_DLSS_RR));
    assert_eq!(upscaler_index(dlss::FSR), Some(1));
    assert_eq!(upscaler_index(dlss::XESS), Some(2));
    assert_eq!(upscaler_index(dlss::OWN), Some(3));
    assert_eq!(upscaler_index(dlss::DITTO), None, "DittoSR has no row and shows as Custom");

    let s = fresh(scratch("fallback").join("settings.ini"));
    let effective = upscaler_index(dlss::effective_upscaler());
    assert_eq!(boot_from(&s).known(SettingId::Upscaler), effective);
    assert_ne!(effective, Some(value::UPSCALER_DLSS), "with no DLSS runtime an unset upscaler is not shown as DLSS");
    let path = scratch("fallback-dlss").join("settings.ini");
    std::fs::write(&path, "upscaler = dlss\n").expect("settings.ini");
    assert_eq!(boot_from(&fresh(path)).known(SettingId::Upscaler), Some(value::UPSCALER_DLSS), "the editable row retains the requested value");
}

#[test]
fn a_pending_upscaler_choice_survives_reopening_until_it_is_taken_back() {
    assert!(!larp_gpu::dlss::live(), "with no frame reset hook the upscaler waits for the next start");
    let mut s = fresh(scratch("pending-upscaler").join("settings.ini"));
    let running = boot_from(&s).known(SettingId::Upscaler);
    assert_eq!(running, upscaler_index(larp_gpu::dlss::effective_upscaler()));
    let fsr = upscaler_index(larp_gpu::dlss::FSR).expect("fsr row");
    assert_ne!(running, Some(fsr));
    assert_eq!(change(&mut s, SettingId::Upscaler, fsr), Ok(Takes::Start));
    assert_eq!(boot_from(&s).known(SettingId::Upscaler), Some(fsr), "reopening shows the choice waiting for the restart");
    assert_eq!(boot_from(&s).known(SettingId::Upscaler), Some(fsr), "and again on the next reopen");
    change(&mut s, SettingId::Upscaler, running.expect("the running upscaler has a row")).expect("revert");
    assert_eq!(boot_from(&s).known(SettingId::Upscaler), running, "taking it back shows what runs");
}

#[test]
fn texture_detail_motion_blur_and_the_rr_mode_round_trip_through_settings_ini() {
    let path = scratch("quick-new").join("settings.ini");
    let mut s = fresh(path.clone());
    let fresh_boot = boot_from(&s);
    assert_eq!(fresh_boot.get(SettingId::RrMode), 0, "an unset rr_mode reads as Auto");
    assert_eq!(fresh_boot.known(SettingId::RrMode), Some(0), "an unset rr_mode is a known Auto");
    assert_eq!(fresh_boot.label(SettingId::RrMode), "Auto");
    assert_eq!(change(&mut s, SettingId::TextureDetail, 2), Ok(Takes::Now));
    assert_eq!(change(&mut s, SettingId::MotionBlur, 6), Ok(Takes::Reset));
    let rr_takes = if larp_gpu::dlss::live() { Takes::Reset } else { Takes::Start };
    assert_eq!(change(&mut s, SettingId::RrMode, 3), Ok(rr_takes), "a frame reset where DLSS is live, else the next start");
    assert_eq!(wanted(&s, "texture_detail"), Some("2 levels down"));
    assert_eq!(wanted(&s, "motion_blur"), Some("on"));
    assert_eq!(wanted(&s, "rr_mode"), Some("balanced"));

    let ini = kept(&path, "settings.ini");
    for line in ["texture_detail = 2 levels down", "motion_blur = on", "motion_blur_scale = 2", "rr_mode = balanced"] {
        assert!(ini.lines().any(|l| l.trim() == line), "{line} missing from {ini}");
    }
    let next = boot_from(&fresh(path.clone()));
    assert_eq!(next.get(SettingId::TextureDetail), 2);
    assert_eq!(next.label(SettingId::MotionBlur), "200%");
    assert_eq!(next.get(SettingId::RrMode), 3);

    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::RrMode, 0), Ok(rr_takes));
    assert_eq!(wanted(&s, "rr_mode"), None, "Auto leaves rr_mode to follow the upscaler");
    let ini = kept(&path, "settings.ini");
    assert!(ini.lines().any(|l| l.trim() == "rr_mode = default"), "{ini}");
    let reloaded = boot_from(&fresh(path));
    assert_eq!(reloaded.known(SettingId::RrMode), Some(0), "Auto stays known after a reload");
    assert_eq!(reloaded.label(SettingId::RrMode), "Auto");
    assert_eq!(apply(&mut s, SettingId::TextureDetail, 3), Err(HostError::Rejected));
    assert_eq!(apply(&mut s, SettingId::RrMode, 6), Err(HostError::Rejected));
}

#[test]
fn texture_detail_and_the_rr_mode_fixed_by_the_environment_are_refused() {
    let path = scratch("quick-env").join("settings.ini");
    let mut s = fresh(path.clone());
    s.menu.lock_policy.benchmark = true;
    for (key, id, env, v) in [
        ("texture_detail", SettingId::TextureDetail, ("1", 1.0), 2),
        ("rr_mode", SettingId::RrMode, ("0.5", 0.5), 1),
    ] {
        let o = s.opts.iter().position(|o| o.def.key == key).expect("option");
        assert_eq!(s.opts[o].def.env, Some(if key == "rr_mode" { "LARP_DLSS_RR_SCALE" } else { "LARP_TEXTURE_DETAIL" }));
        s.opts[o].env = Some((env.0.to_owned(), env.1));
        assert!(fixed(&s, id), "{id:?} shows locked");
        assert_eq!(apply(&mut s, id, v), Err(HostError::Rejected), "{id:?}");
        assert_eq!(s.opts[o].wanted, None, "{id:?} left alone");
    }
    assert!(!path.exists(), "nothing is written for a refused change");
    let shown = boot_from(&s);
    assert_eq!(shown.get(SettingId::TextureDetail), 1, "the overlay shows what LARP_TEXTURE_DETAIL set");
    assert_eq!(shown.get(SettingId::RrMode), 4, "the overlay shows what LARP_DLSS_RR_SCALE set");
}

#[test]
fn motion_blur_preserves_strength_when_off_and_replaces_a_seeded_scale() {
    let path = scratch("motion-blur-strength").join("settings.ini");
    std::fs::write(&path, "motion_blur = on\n").unwrap();
    let mut s = fresh(path.clone());
    let id = SettingId::MotionBlur;
    assert_eq!(boot_from(&s).label(id), "100%", "legacy On has the standard strength");

    assert_eq!(change(&mut s, id, 5), Ok(Takes::Reset));
    assert_eq!(change(&mut s, id, value::OFF), Ok(Takes::Reset));
    let mut s = fresh(path.clone());
    assert_eq!(boot_from(&s).label(id), "Off");
    assert_eq!(wanted(&s, "motion_blur_scale"), Some("1.5"));

    let scale = s.opts.iter_mut().find(|o| o.def.key == "motion_blur_scale").unwrap();
    scale.env = Some(("0.50".to_owned(), 0.5));
    assert!(!fixed(&s, id));
    assert_eq!(apply(&mut s, id, 1), Ok(Takes::Reset));
    assert_eq!(wanted(&s, "motion_blur"), Some("on"));
    assert_eq!(wanted(&s, "motion_blur_scale"), Some("0.25"));
}

#[test]
fn hdr_peak_offers_100_nit_steps_and_keeps_a_custom_peak_until_the_row_is_moved() {
    let Link::Opt { key, picks } = link(SettingId::HdrPeak) else { panic!("the HDR peak row is a settings option") };
    assert_eq!(picks.to_vec(), (4..=100).map(|hundreds| (hundreds * 100).to_string()).collect::<Vec<_>>());
    let def = SETTINGS.iter().find(|d| d.key == key).expect("hdr_peak_nits");
    let labels = SettingId::HdrPeak.spec().options;
    assert_eq!(labels.len(), picks.len());
    for (pick, label) in picks.iter().zip(labels) {
        assert!(def.choices.iter().any(|c| c.text == *pick), "{pick} is a settings choice");
        assert_eq!(*label, format!("{pick} nits"));
    }
    assert_eq!(labels[usize::from(SettingId::HdrPeak.spec().default)], "1000 nits");

    let path = scratch("hdr-peak-1300").join("settings.ini");
    std::fs::write(&path, "hdr_peak_nits = 1300\n").expect("settings.ini");
    assert_eq!(boot_from(&fresh(path)).known(SettingId::HdrPeak), Some(9));

    let path = scratch("hdr-peak-custom").join("settings.ini");
    std::fs::write(&path, "hdr_peak_nits = 1350\n").expect("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(boot_from(&s).known(SettingId::HdrPeak), Some(9), "1350 shows the nearest stop and is kept as is");
    assert_eq!(change(&mut s, SettingId::Refresh, value::FPS_60), Ok(Takes::Now));
    assert!(kept(&path, "settings.ini").lines().any(|l| l.trim() == "hdr_peak_nits = 1350"));
    assert_eq!(change(&mut s, SettingId::HdrPeak, 8), Ok(Takes::Now));
    let text = kept(&path, "settings.ini");
    assert!(text.lines().any(|l| l.trim() == "hdr_peak_nits = 1200"), "{text}");
    assert!(!text.contains("1350"));
}

#[test]
fn launcher_values_outside_the_old_native_lists_still_seed_their_rows() {
    use crate::native_settings::catalog::{NativeRowId, ROWS, cell_round_trip};
    use super::super::lmb_config::{LmbDocument, set_game_setting, set_menu_value};
    use super::shown;
    let mut doc = LmbDocument::new();
    set_menu_value(&mut doc, "preset", Some("classic"));
    set_menu_value(&mut doc, "dlss_preset", Some("j"));
    set_game_setting(&mut doc, "hdr_peak_nits", "1500");
    let path = scratch("launcher-only-values").join("settings.ini");
    let state = reloaded(&path, &doc.serialize());
    for (id, expected) in [(SettingId::ControlPreset, 2), (SettingId::DlssPreset, 1), (SettingId::HdrPeak, 11)] {
        assert_eq!(shown(&state, id), Some(expected), "{id:?}");
        let row = ROWS.iter().find(|row| row.id == NativeRowId::Setting(id)).expect("native row");
        let native = (0..row.option_count()).find(|&i| cell_round_trip(row, i) == Some(expected));
        assert!(native.is_some(), "{id:?} choice {expected} has a native option");
    }
    assert_eq!(boot_from(&state).known(SettingId::HdrPeak), Some(11));
    for (peak, stop) in [("1525", 11), ("4100", 37), ("10000", 96), ("150", 0)] {
        let path = scratch("hdr-peak-off-grid").join("settings.ini");
        std::fs::write(&path, format!("hdr_peak_nits = {peak}\n")).expect("settings.ini");
        assert_eq!(shown(&fresh(path), SettingId::HdrPeak), Some(stop), "{peak}");
    }
}

#[test]
fn experimental_frame_warp_and_dlss5_persist_in_menu_style_and_normalize_env_aliases() {
    let path = scratch("exp-warp-nr").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(boot_from(&s).get(SettingId::FrameWarp), value::OFF);
    assert_eq!(boot_from(&s).get(SettingId::DlssNr), value::OFF);

    assert_eq!(change(&mut s, SettingId::FrameWarp, value::ON), Ok(Takes::Start));
    assert_eq!(change(&mut s, SettingId::DlssNr, value::ON), Ok(Takes::Start));
    let menu_file = kept(&path, "menu_style.ini");
    assert!(menu_file.lines().any(|l| l.trim() == "frame_warp = on"), "{menu_file}");
    assert!(menu_file.lines().any(|l| l.trim() == "dlss_nr = 1"), "{menu_file}");
    let reloaded = boot_from(&fresh(path.clone()));
    assert_eq!(reloaded.get(SettingId::FrameWarp), value::ON);
    assert_eq!(reloaded.get(SettingId::DlssNr), value::ON);

    assert_eq!(change(&mut s, SettingId::FrameWarp, value::OFF), Ok(Takes::Start));
    assert_eq!(change(&mut s, SettingId::DlssNr, value::OFF), Ok(Takes::Start));
    let cleared = kept(&path, "menu_style.ini");
    assert!(!cleared.contains("frame_warp"), "{cleared}");
    assert!(!cleared.contains("dlss_nr"), "{cleared}");

    for alias in ["1", "on", "true", "native", "ngx"] {
        assert_eq!(kept_text("frame_warp", Some(Some(alias.to_owned())), None).as_deref(), Some("on"), "{alias}");
    }
    for alias in ["0", "off", "false"] {
        assert_eq!(kept_text("frame_warp", Some(Some(alias.to_owned())), None).as_deref(), Some(""), "{alias}");
    }
    for alias in ["1", "on", "true"] {
        assert_eq!(kept_text("dlss_nr", Some(Some(alias.to_owned())), None).as_deref(), Some("1"), "{alias}");
    }
    for alias in ["0", "off", "false"] {
        assert_eq!(kept_text("dlss_nr", Some(Some(alias.to_owned())), None).as_deref(), Some(""), "{alias}");
    }
}

#[test]
fn dlss5_stays_off_the_quick_panel_while_its_kept_setting_still_round_trips() {
    use larp_ingame_ui::settings::{Rows, Tab};
    for tab in Tab::ALL {
        for advanced in [false, true] {
            assert!(!Rows::for_tab(tab, advanced).as_slice().contains(&SettingId::DlssNr), "{tab:?} {advanced}");
        }
    }
    let path = scratch("dlss5-unlisted").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::DlssNr, value::ON), Ok(Takes::Start));
    assert!(kept(&path, "menu_style.ini").lines().any(|l| l.trim() == "dlss_nr = 1"));
    assert_eq!(boot_from(&fresh(path)).get(SettingId::DlssNr), value::ON);
}

#[test]
fn v070_2560x1080_preset_m_dlss_rr_paper_white_and_lmb_unlock_semantics() {
    // 1. 2560x1080 is in the supported resolution whitelist.
    let res = SETTINGS.iter().find(|s| s.key == "resolution").expect("resolution setting");
    assert!(res.choices.iter().any(|c| c.text == "2560x1080"), "2560x1080 missing from SETTINGS");

    // 2. frame_generator = skodar requires a restart via when_for_choice.
    let fg = SETTINGS.iter().find(|s| s.key == "frame_generator").expect("frame_generator");
    assert!(matches!(fg.when_for_choice("skodar"), larp_game::settings::When::Start(_)));

    // 3. DLSS Preset M stays explicit in both saved and override values.
    let path = scratch("v070-preset-m").join("settings.ini");
    let mut s = fresh(path.clone());
    assert_eq!(change(&mut s, SettingId::DlssPreset, 4), Ok(Takes::Reset));
    assert_eq!(kept_text("dlss_preset", Some(Some("m".to_owned())), None).as_deref(), Some("m"));
    assert_eq!(kept_text("dlss_preset", None, Some("m".to_owned())).as_deref(), Some("m"));
    assert_eq!(boot_from(&s).label(SettingId::DlssPreset), "Preset M");

    // 4. DLSS RR is selectable via Upscaler and reads back as UPSCALER_DLSS_RR.
    assert_eq!(change(&mut s, SettingId::Upscaler, value::UPSCALER_DLSS_RR), Ok(Takes::Start));
    assert_eq!(wanted(&s, "upscaler"), Some("dlss-rr"));
    assert_eq!(boot_from(&s).get(SettingId::Upscaler), value::UPSCALER_DLSS_RR);

    // 5. HDR Paper White (`hdr_game_nits`) persists and reads back cleanly.
    assert_eq!(change(&mut s, SettingId::HdrPaperWhite, 3), Ok(Takes::Now));
    assert_eq!(wanted(&s, "hdr_game_nits"), Some("150"));
    assert_eq!(boot_from(&s).get(SettingId::HdrPaperWhite), 3);
    assert!(
        std::fs::read_to_string(&path).unwrap_or_default().contains("hdr_game_nits = 150"),
        "hdr_game_nits persisted to settings file"
    );

    // 6. Normal lmb.toml startup env marked via set_by_menu leaves F10 UNLOCKED;
    //    only un-marked shell / [overrides] env locks F10.
    let var_name = "LARP_DLSS_PRESET";
    unsafe { std::env::set_var(var_name, "m") };
    crate::settings::set_by_menu(var_name);
    assert!(!fixed(&s, SettingId::DlssPreset), "set_by_menu var must remain unlocked in F10");
    unsafe { std::env::remove_var(var_name) };
}

fn write_lmb(doc: &mut super::super::lmb_config::LmbDocument, id: SettingId, value: usize) {
    use super::super::lmb_config::{set_control_entry, set_game_setting, set_menu_value};
    use super::{MOTION_BLUR, MOTION_BLUR_SCALE, UPSCALER, UPSCALERS, blur_choice};
    match link(id) {
        Link::Opt { key, picks } => set_game_setting(doc, key, picks[value]),
        Link::MotionBlur => {
            let (enabled, scale) = blur_choice(value).unwrap();
            set_game_setting(doc, MOTION_BLUR, enabled);
            if let Some(scale) = scale {
                set_game_setting(doc, MOTION_BLUR_SCALE, scale);
            }
        }
        Link::Upscaler => set_game_setting(doc, UPSCALER, UPSCALERS[value]),
        Link::RayReconstruction => set_game_setting(doc, UPSCALER, if value == 0 { "dlss" } else { "dlss-rr" }),
        Link::Kept { key, values, .. } => {
            let text = values[value];
            set_menu_value(doc, key, (!text.is_empty()).then_some(text));
        }
        Link::MenuStyle => set_menu_value(doc, "overlay_style", Some(if value == 0 { "quick" } else { "full" })),
        Link::KbmEnabled | Link::KeyboardDriving => {
            let key = if id == SettingId::KbmEnabled { "enabled" } else { "keyboard_driving" };
            set_control_entry(doc, key, Some(if value == 0 { "0" } else { "1" }));
        }
    }
}

fn reloaded(path: &Path, text: &str) -> State {
    use super::super::lmb_config::{LmbDocument, read_game_settings, read_menu_values};
    use super::pick_of;
    let reloaded = LmbDocument::parse(text);
    let values = read_menu_values(&reloaded);
    let ini: String = values.iter().filter(|(_, value)| !value.is_empty()).map(|(key, value)| format!("{key} = {value}\n")).collect();
    std::fs::write(path.with_file_name("menu_style.ini"), ini).unwrap();
    let mut state = fresh(path.to_path_buf());
    let style = reloaded.get_str("ui", "overlay_style").unwrap_or_default();
    if !style.is_empty() {
        state.file = file::File::parse(&format!("overlay_style = {style}"));
    }
    for (key, text) in read_game_settings(&reloaded) {
        let index = state.opts.iter().position(|opt| opt.def.key == key).unwrap();
        state.opts[index].wanted = pick_of(&state, index, Some(&text)).unwrap_or_else(|_| {
            panic!("{key} holds an invalid choice: {text}");
        });
    }
    state
}

#[test]
fn every_native_row_and_choice_round_trips_through_lmb_toml() {
    use crate::native_settings::catalog::{NativeRowId, ROWS, cell_round_trip};
    use super::super::lmb_config::{LmbDocument, read_controls_entries};
    use super::shown;

    let path = scratch("toml-parity").join("settings.ini");
    for row in ROWS {
        let NativeRowId::Setting(id) = row.id else { continue };
        let choices = (0..).map_while(|index| row.option_label(index).map(|_| {
            cell_round_trip(row, index).expect("native option can pass through its cell")
        }));
        for expected in choices {
            let mut doc = LmbDocument::new();
            let value = usize::from(expected);
            write_lmb(&mut doc, id, value);
            if matches!(link(id), Link::KbmEnabled | Link::KeyboardDriving) {
                let key = if id == SettingId::KbmEnabled { "enabled" } else { "keyboard_driving" };
                let (controls, _) = read_controls_entries(&LmbDocument::parse(&doc.serialize()));
                assert_eq!(controls[key], value.to_string(), "{id:?}");
                continue;
            }
            let state = reloaded(&path, &doc.serialize());
            assert_eq!(shown(&state, id), Some(expected), "{id:?}, choice {value}\n{}", doc.serialize());
        }
    }
}

#[test]
fn a_native_row_edit_goes_through_h3_into_lmb_toml_and_reads_back() {
    use crate::native_settings::catalog::NativeValue;
    use crate::native_settings::rows::Backend;
    use crate::native_settings::rows::tests::commit_through_h3;
    use larp_ingame_ui::Settings;
    use super::super::lmb_config::update_atomic;
    use super::shown;

    struct Toml {
        state: State,
        lmb: PathBuf,
    }

    impl Backend for Toml {
        fn commit(&mut self, id: SettingId, choice: u8) -> Result<Takes, HostError> {
            let takes = apply(&mut self.state, id, choice)?;
            update_atomic(&self.lmb, |doc| write_lmb(doc, id, usize::from(choice))).map_err(|_| HostError::Io)?;
            Ok(takes)
        }

        fn current(&self, id: SettingId) -> Option<u8> {
            shown(&self.state, id)
        }

        fn fixed(&self, id: SettingId) -> bool {
            fixed(&self.state, id)
        }

        fn snapshot(&self) -> Option<Settings> {
            Some(boot_from(&self.state))
        }

        fn timing(&self, id: SettingId) -> Takes {
            super::timing(&self.state, id)
        }

        fn preset(&self) -> Option<u8> {
            None
        }

        fn commit_preset(&mut self, _: u8) -> Result<Takes, HostError> {
            Err(HostError::Unavailable)
        }
    }

    let dir = scratch("native-h3");
    let ini = dir.join("settings.ini");
    let mut backend = Toml { state: fresh(ini.clone()), lmb: dir.join("lmb.toml") };
    for (id, edited, expected) in [
        (SettingId::PerfHud, NativeValue::Index(2), value::HUD_EXPANDED),
        (SettingId::SharpenMode, NativeValue::Index(1), value::SHARPEN_CAS),
        (SettingId::HdrBrightness, NativeValue::Float(1.5), value::HDR_BRIGHTNESS_NEUTRAL + 10),
        (SettingId::PadFirstPerson, NativeValue::Index(2), value::PAD_FIRST_PERSON_GRIP),
    ] {
        let (result, choice, info, _) = commit_through_h3(id, edited, &mut backend);
        assert_eq!((result, choice, info), (Ok(Takes::Now), Some(expected), 1), "{id:?}");
    }
    let saved = std::fs::read_to_string(dir.join("lmb.toml")).expect("H3 wrote lmb.toml");
    let state = reloaded(&ini, &saved);
    assert_eq!(shown(&state, SettingId::PerfHud), Some(value::HUD_EXPANDED), "{saved}");
    assert_eq!(shown(&state, SettingId::SharpenMode), Some(value::SHARPEN_CAS), "{saved}");
    assert_eq!(shown(&state, SettingId::HdrBrightness), Some(value::HDR_BRIGHTNESS_NEUTRAL + 10), "{saved}");
    assert_eq!(shown(&state, SettingId::PadFirstPerson), Some(value::PAD_FIRST_PERSON_GRIP), "{saved}");
    assert_eq!(larp_gpu::sharpen::mode(), larp_gpu::sharpen::Mode::Cas);
    assert!((larp_gpu::tonemap::brightness() - 1.5).abs() < 1e-6);
}

#[test]
fn steam_prompt_aliases_save_the_same_launcher_value_and_startup_flag() {
    use super::super::lmb_config::{LmbDocument, read_menu_values, set_menu_value, build_startup_plan};
    for text in ["steam", "steamdeck", "sc"] {
        let mut doc = LmbDocument::new();
        set_menu_value(&mut doc, "prompts", Some(text));
        let loaded = LmbDocument::parse(&doc.serialize());
        assert_eq!(loaded.get_str("controls", "prompts").as_deref(), Some("steam"));
        assert_eq!(read_menu_values(&loaded)["prompts"], "steam");
        assert!(build_startup_plan(&loaded, false).menu_vars.contains(&("LARP_PROMPTS", "steam".to_owned())));
    }
}

#[test]
fn launch_seeds_allow_live_edits_and_only_configured_locks_refuse_them() {
    const CHILD: &str = "LARP_TEST_R4_LOCKS";
    let vars = [
        ("LARP_RESOLUTION", "3840x2160", SettingId::Resolution, 6),
        ("LARP_DISPLAY_MODE", "borderless", SettingId::WindowMode, 2),
        ("LARP_UPSCALER", "dlss", SettingId::Upscaler, 1),
        ("LARP_FRAME_GENERATION", "2x", SettingId::FrameGen, 0),
        ("LARP_REFLEX", "on", SettingId::Reflex, 0),
        ("LARP_FRAME_RATE", "240", SettingId::Refresh, value::FPS_60),
    ];
    let Ok(mode) = std::env::var(CHILD) else {
        for mode in ["seeds", "benchmark", "launch", "overrides"] {
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            cmd.arg("--exact").arg("settings::overlay::tests::launch_seeds_allow_live_edits_and_only_configured_locks_refuse_them")
                .env(CHILD, mode).env_remove("LARP_BENCH_PROFILE").env_remove("LARP_LOCK_ENV");
            if mode == "benchmark" { cmd.env("LARP_BENCH_PROFILE", "og_4k_pin"); }
            if mode == "launch" { cmd.env("LARP_LOCK_ENV", "1"); }
            for (var, val, _, _) in vars { cmd.env(var, val); }
            assert!(cmd.status().unwrap().success(), "{mode}");
        }
        return;
    };
    let mut state = fresh(scratch("launch-seeds").join("settings.ini"));
    state.menu.lock_policy = super::extra::LockPolicy::startup();
    for opt in &mut state.opts { opt.env = super::super::env(opt.def); }
    for (var, _, id, value) in vars {
        if mode == "overrides" { super::extra::record_override(var); }
        let expected = match mode.as_str() {
            "seeds" => None,
            "benchmark" => Some("Locked by benchmark"),
            "launch" => Some("Locked by launch flag"),
            _ => Some("Locked by [overrides]"),
        };
        assert_eq!(super::lock_reason(&state, id).map(|reason| reason.label()), expected, "{id:?}");
        if mode == "seeds" {
            if id == SettingId::Refresh { assert_eq!(super::shown(&state, id), Some(value::FPS_240)); }
            let before = super::opt(&state, "resolution").unwrap();
            let running = state.opts[before].written();
            change(&mut state, id, value).unwrap();
            assert_eq!(super::shown(&state, id), Some(value), "{id:?}");
            if id == SettingId::Resolution {
                assert_eq!(state.opts[before].written(), running);
                let mut reboot = fresh(state.path.clone());
                let output = &mut reboot.opts[before];
                output.env = super::super::env(output.def);
                super::super::use_saved_output(output, false);
                assert!(output.env.is_none());
                assert_eq!(super::shown(&reboot, id), Some(value));
            }
        } else {
            assert_eq!(apply(&mut state, id, value), Err(HostError::Rejected));
        }
    }
}

#[test]
fn clean_boot_has_no_pending_restarts_or_experimental_features() {
    const CHILD: &str = "LARP_TEST_R4_CLEAN_BOOT";
    if std::env::var_os(CHILD).is_none() {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.arg("--exact").arg("settings::overlay::tests::clean_boot_has_no_pending_restarts_or_experimental_features")
            .env(CHILD, "1");
        for var in ["LARP_CONFIG", "LARP_HDR", "LARP_FRAME_WARP", "LARP_DLSS_NR", "LARP_RT_GI_ULTRA"] { cmd.env_remove(var); }
        assert!(cmd.status().unwrap().success());
        return;
    }
    let path = scratch("clean-start").join("settings.ini");
    super::super::load(path);
    let boot = super::overlay_boot();
    for id in [SettingId::Hdr, SettingId::FrameWarp, SettingId::DlssNr] {
        assert_eq!(boot.known(id), Some(value::OFF), "{id:?}");
    }
    // GI Ultra is no longer held at High unless LARP_RT_GI_ULTRA=0 (Dec 19).
    assert_eq!(boot.known(SettingId::RtGiUltra), Some(value::ON));
    for text in ["off", "0", "false"] {
        let mut state = fresh(scratch("explicit-off").join("settings.ini"));
        for (id, key) in [(SettingId::Hdr, "hdr"), (SettingId::FrameWarp, "frame_warp"), (SettingId::DlssNr, "dlss_nr"), (SettingId::RtGiUltra, "rt_gi_ultra")] {
            menu::write_value(&mut state, key, Some(text)).unwrap();
            assert_eq!(super::shown(&state, id), Some(value::OFF));
        }
    }
    let restart = larp_ingame_ui::restart::RestartTracker::new(boot);
    assert!(restart.pending(&super::overlay_boot()).is_empty());
    {
        let mut guard = super::state();
        let state = guard.as_mut().unwrap();
        // A stale next-launch menu entry cannot turn an inactive renderer feature on.
        for key in ["hdr", "frame_warp", "dlss_nr", "rt_gi_ultra"] {
            menu::write_value(state, key, Some("1")).unwrap();
        }
    }
    assert!(restart.pending(&super::overlay_boot()).is_empty());
    super::commit_native_setting(SettingId::Hdr, value::ON).unwrap();
    assert_eq!(restart.pending(&super::overlay_boot()).count(), 1);
}

mod presets {
    use std::path::PathBuf;

    use larp_ingame_ui::settings::value;
    use larp_ingame_ui::{HostError, Settings, SettingId, When as Takes};

    use super::super::super::State;
    use super::super::super::lmb_config::{GRAPHICS_PRESETS, LmbDocument, apply_graphics_preset, graphics_preset_choice, read_game_settings, update_atomic};
    use super::super::{PRESET_SETTINGS, Preset, apply, apply_preset, boot_from, fixed, leave_preset, persist, shown, shown_preset, timing};
    use super::{fresh, reloaded, scratch, write_lmb};
    use crate::native_settings::catalog::{NativeRowId, NativeValue};
    use crate::native_settings::rows::Backend;
    use crate::native_settings::rows::tests::{DISPLAY_LEAF, NAME_LEAF, Screen, VALUE_LEAF};

    const CUSTOM_LMB: &str = "[meta]\nprofile = \"custom\"\nconsole = \"series-x\"\n\n[display]\nresolution = \"2560x1440\"\nframe_rate = 60\nhdr_peak_nits = 1500\n\n[graphics]\nupscaler = \"dlss\"\nupscaler_mode = \"quality\"\nframe_generator = \"dlss\"\nframe_generation = \"off\"\nreflex = \"on\"\nrt_ultra = \"max\"\nrt_gi_ultra = true\ndlss_preset = \"k\"\nvignette = false\n\n[graphics.game]\ntexture_quality = \"high\"\nmotion_blur = \"on\"\nhdr_vignette = \"0.50\"\n\n[controls]\npreset = \"vodka\"\n";
    const HIGH_END: u8 = 5;
    const SERIES_X: u8 = 3;
    const PRESET_ROW: NativeRowId = NativeRowId::GraphicsPreset;

    fn after(lmb: &str, presets: &[u8]) -> String {
        let mut doc = LmbDocument::parse(lmb);
        for &preset in presets {
            assert!(apply_graphics_preset(&mut doc, GRAPHICS_PRESETS[usize::from(preset)]));
        }
        doc.serialize()
    }

    struct Launched {
        state: State,
        lmb: PathBuf,
        name: String,
    }

    impl Launched {
        fn with(name: &str, lmb_text: &str) -> Self {
            let dir = scratch(name);
            let lmb = dir.join("lmb.toml");
            std::fs::write(&lmb, lmb_text).unwrap();
            let mut state = reloaded(&dir.join("settings.ini"), lmb_text);
            for opt in &mut state.opts {
                opt.running = opt.wanted;
            }
            state.menu.preset = Some(Preset::read(&LmbDocument::parse(lmb_text)));
            Self { state, lmb, name: name.to_owned() }
        }

        fn saved(&self) -> String {
            std::fs::read_to_string(&self.lmb).unwrap()
        }

        fn wanted(&self) -> Vec<(&'static str, Option<usize>)> {
            self.state.opts.iter().map(|opt| (opt.def.key, opt.wanted)).collect()
        }

        fn relaunched(&self) -> State {
            self.relaunched_ignoring(&[])
        }

        fn relaunched_ignoring(&self, unknown: &[&str]) -> State {
            let mut saved = LmbDocument::parse(&self.saved());
            let known = |key: &str| self.state.opts.iter().any(|opt| opt.def.key == key);
            let ignored: Vec<String> = read_game_settings(&saved).into_iter().map(|(key, _)| key).filter(|key| !known(key)).collect();
            assert_eq!(ignored, unknown);
            for key in &ignored {
                saved.remove("graphics.game", key);
            }
            reloaded(&scratch(&format!("{}-relaunched", self.name)).join("settings.ini"), &saved.serialize())
        }

        fn env_fixes(&mut self, key: &str, text: &str) {
            let opt = self.state.opts.iter_mut().find(|opt| opt.def.key == key).unwrap();
            let choice = opt.def.choices.iter().find(|choice| choice.text == text).unwrap();
            opt.env = Some((text.to_owned(), choice.value));
        }
    }

    impl Backend for Launched {
        fn commit(&mut self, id: SettingId, choice: u8) -> Result<Takes, HostError> {
            if fixed(&self.state, id) {
                return Err(HostError::Rejected);
            }
            let takes = apply(&mut self.state, id, choice)?;
            persist(&mut self.state, id, choice)?;
            update_atomic(&self.lmb, |doc| write_lmb(doc, id, usize::from(choice))).map_err(|_| HostError::Io)?;
            leave_preset(&mut self.state, &self.lmb, id);
            Ok(takes)
        }

        fn current(&self, id: SettingId) -> Option<u8> {
            shown(&self.state, id)
        }

        fn fixed(&self, id: SettingId) -> bool {
            fixed(&self.state, id)
        }

        fn snapshot(&self) -> Option<Settings> {
            Some(boot_from(&self.state))
        }

        fn timing(&self, id: SettingId) -> Takes {
            timing(&self.state, id)
        }

        fn preset(&self) -> Option<u8> {
            shown_preset(&self.state)
        }

        fn commit_preset(&mut self, choice: u8) -> Result<Takes, HostError> {
            apply_preset(&mut self.state, &self.lmb, choice)
        }
    }

    fn assert_screen_matches(screen: &mut Screen, backend: &Launched) {
        for id in screen.settings() {
            if let Some(held) = shown(&backend.state, id) {
                assert_eq!(screen.shows(id), Some(held), "{id:?}");
            }
        }
    }

    #[test]
    fn high_end_on_the_native_screen_saves_the_launcher_preset_and_moves_every_row_it_owns() {
        let mut backend = Launched::with("preset-high-end", CUSTOM_LMB);
        let mut screen = Screen::graphics(&backend);
        assert_eq!(screen.preset(), 0);
        assert_screen_matches(&mut screen, &backend);
        let before: Vec<_> = PRESET_SETTINGS.map(|id| shown(&backend.state, id)).into();

        let (result, notified) = screen.edit(PRESET_ROW, NativeValue::Index(u32::from(HIGH_END)), &mut backend);
        assert_eq!(result, Ok(Takes::Start));
        assert_eq!(backend.saved(), after(CUSTOM_LMB, &[HIGH_END]));
        assert_eq!((screen.preset(), backend.preset()), (u32::from(HIGH_END), Some(HIGH_END)));
        assert!(screen.asks_for_restart(PRESET_ROW));
        assert_screen_matches(&mut screen, &backend);

        let held = PRESET_SETTINGS.map(|id| shown(&backend.state, id));
        assert_eq!(
            held,
            [
                Some(value::UPSCALER_DLSS_RR),
                Some(1),
                Some(value::FG_2X),
                Some(2),
                Some(value::ON),
                Some(0),
                Some(value::RT_STOCK),
                Some(value::OFF),
                Some(value::FPS_UNLIMITED),
            ]
        );
        for (id, (was, now)) in PRESET_SETTINGS.into_iter().zip(before.into_iter().zip(held)) {
            assert_ne!(was, now, "{id:?} starts away from the preset");
            let on_screen = screen.settings().contains(&id);
            assert_eq!(notified.contains(&(NativeRowId::Setting(id), VALUE_LEAF)), on_screen, "{id:?} {notified:?}");
        }
        assert_eq!(PRESET_SETTINGS.into_iter().filter(|id| !screen.settings().contains(id)).collect::<Vec<_>>(), [SettingId::Refresh]);

        let relaunched = backend.relaunched();
        let next_start: Vec<_> = relaunched.opts.iter().map(|opt| (opt.def.key, opt.wanted)).collect();
        assert_eq!(backend.wanted(), next_start);
        for id in screen.settings() {
            assert_eq!(shown(&backend.state, id), shown(&relaunched, id), "{id:?}");
        }
    }

    #[test]
    fn every_preset_leaves_the_running_menu_holding_what_the_saved_file_starts_with() {
        for start in [CUSTOM_LMB.to_owned(), after(CUSTOM_LMB, &[HIGH_END])] {
            for choice in 1..=HIGH_END {
                let mut backend = Launched::with(&format!("preset-reload-{choice}"), &start);
                assert!(backend.commit_preset(choice).is_ok());
                assert_eq!(backend.saved(), after(&start, &[choice]));
                let low_end_only: &[&str] = if choice == 1 { &["shadow_quality"] } else { &[] };
                let relaunched = backend.relaunched_ignoring(low_end_only);
                let next_start: Vec<_> = relaunched.opts.iter().map(|opt| (opt.def.key, opt.wanted)).collect();
                assert_eq!(backend.wanted(), next_start, "{}", GRAPHICS_PRESETS[usize::from(choice)]);
                assert_eq!(backend.preset(), Some(choice));
                assert_eq!(Preset::read(&LmbDocument::parse(&backend.saved())).choice, choice);
            }
        }
    }

    #[test]
    fn custom_on_the_native_screen_only_renames_the_profile() {
        let series_x = after(CUSTOM_LMB, &[SERIES_X]);
        let mut backend = Launched::with("preset-custom", &series_x);
        let mut screen = Screen::graphics(&backend);
        assert_eq!(screen.preset(), u32::from(SERIES_X));
        let wanted = backend.wanted();

        let (result, notified) = screen.edit(PRESET_ROW, NativeValue::Index(0), &mut backend);
        assert_eq!(result, Ok(Takes::Now));
        assert_eq!(notified, [(PRESET_ROW, DISPLAY_LEAF), (PRESET_ROW, NAME_LEAF)]);
        assert_eq!(backend.saved(), series_x.replace("profile = \"series-x\"", "profile = \"custom\""));
        assert_eq!((backend.wanted(), backend.preset(), screen.preset()), (wanted, Some(0), 0));
        assert!(!screen.asks_for_restart(PRESET_ROW));
    }

    #[test]
    fn going_back_to_the_preset_the_game_started_with_needs_no_restart() {
        let series_x = after(CUSTOM_LMB, &[HIGH_END, SERIES_X]);
        let mut backend = Launched::with("preset-back", &series_x);
        assert_eq!(backend.commit_preset(HIGH_END), Ok(Takes::Start));
        assert_eq!(backend.commit_preset(SERIES_X), Ok(Takes::Now));
        assert_eq!(backend.saved(), series_x);
        assert_eq!(backend.commit_preset(2), Ok(Takes::Start), "Series S is another console");
        assert_eq!(backend.commit_preset(6), Err(HostError::Rejected));
        assert_eq!(backend.preset(), Some(2));
    }

    #[test]
    fn a_hand_edit_of_upscaling_quality_makes_the_preset_custom_and_vignette_keeps_it() {
        let series_x = after(CUSTOM_LMB, &[SERIES_X]);
        let mut backend = Launched::with("preset-flip", &series_x);
        let mut screen = Screen::graphics(&backend);
        let quality = NativeRowId::Setting(SettingId::UpscaleQuality);
        let (result, notified) = screen.edit(quality, NativeValue::Index(0), &mut backend);
        assert!(result.is_ok());
        assert_eq!(notified, [(PRESET_ROW, DISPLAY_LEAF), (PRESET_ROW, VALUE_LEAF), (PRESET_ROW, NAME_LEAF),
            (quality, DISPLAY_LEAF), (quality, NAME_LEAF)]);
        assert_eq!((backend.preset(), screen.preset()), (Some(0), 0));
        let mut expected = LmbDocument::parse(&series_x);
        write_lmb(&mut expected, SettingId::UpscaleQuality, 0);
        assert!(apply_graphics_preset(&mut expected, "custom"));
        assert_eq!(backend.saved(), expected.serialize());
        assert_screen_matches(&mut screen, &backend);
        drop(screen);

        let mut backend = Launched::with("preset-keep", &series_x);
        let mut screen = Screen::graphics(&backend);
        let vignette = NativeRowId::Setting(SettingId::Vignette);
        let on = shown(&backend.state, SettingId::Vignette).unwrap();
        let (result, notified) = screen.edit(vignette, NativeValue::Bool(on ^ 1), &mut backend);
        assert!(result.is_ok());
        assert_eq!(notified, []);
        assert_eq!((backend.preset(), screen.preset()), (Some(SERIES_X), u32::from(SERIES_X)));
        let mut expected = LmbDocument::parse(&series_x);
        write_lmb(&mut expected, SettingId::Vignette, usize::from(on ^ 1));
        assert_eq!(backend.saved(), expected.serialize());
        assert_eq!(shown(&backend.state, SettingId::Vignette), Some(on ^ 1));
    }

    #[test]
    fn preset_settings_and_manual_rr_quality_edits_make_a_named_preset_custom() {
        let series_x = after(CUSTOM_LMB, &[SERIES_X]);
        let edits = [
            (SettingId::Upscaler, 1),
            (SettingId::UpscaleQuality, 0),
            (SettingId::FrameGen, value::FG_2X),
            (SettingId::Reflex, 0),
            (SettingId::RayReconstruction, value::ON),
            (SettingId::DlssPreset, 1),
            (SettingId::RtQuality, value::RT_MAX),
            (SettingId::RtGiUltra, value::ON),
            (SettingId::Refresh, value::FPS_60),
        ];
        assert_eq!(edits.map(|(id, _)| id), PRESET_SETTINGS);
        for (id, choice) in edits.into_iter().chain([(SettingId::RrMode, 2)]) {
            let mut backend = Launched::with("preset-owned", &series_x);
            assert_ne!(shown(&backend.state, id), Some(choice), "{id:?}");
            assert!(backend.commit(id, choice).is_ok(), "{id:?}");
            assert_eq!(backend.preset(), Some(0), "{id:?}");
            assert_eq!(graphics_preset_choice(&LmbDocument::parse(&backend.saved())), 0, "{id:?}");
        }
        let mut backend = Launched::with("preset-kept", &series_x);
        for id in SettingId::ALL.into_iter().filter(|id| !PRESET_SETTINGS.contains(id) && *id != SettingId::RrMode) {
            leave_preset(&mut backend.state, &backend.lmb, id);
            assert_eq!((backend.preset(), backend.saved()), (Some(SERIES_X), series_x.clone()), "{id:?}");
        }
        for (id, choice) in [(SettingId::HeatHaze, 0), (SettingId::MotionBlur, 2), (SettingId::TextureDetail, 1)] {
            assert_ne!(shown(&backend.state, id), Some(choice), "{id:?}");
            assert!(backend.commit(id, choice).is_ok(), "{id:?}");
            assert_eq!(backend.preset(), Some(SERIES_X), "{id:?}");
            assert_eq!(graphics_preset_choice(&LmbDocument::parse(&backend.saved())), SERIES_X, "{id:?}");
        }
        let mut custom = Launched::with("preset-already-custom", CUSTOM_LMB);
        assert!(custom.commit(SettingId::Reflex, 0).is_ok());
        assert_eq!(custom.preset(), Some(0));
    }

    #[test]
    fn a_setting_the_environment_fixes_is_saved_but_left_running_as_it_is() {
        let mut backend = Launched::with("preset-env", CUSTOM_LMB);
        backend.state.menu.lock_policy.launch = true;
        backend.env_fixes("upscaler", "fsr");
        backend.env_fixes("reflex", "off");
        let fixed_rows = [SettingId::Upscaler, SettingId::RayReconstruction, SettingId::Reflex];
        let before = fixed_rows.map(|id| shown(&backend.state, id));
        assert!(fixed_rows.into_iter().all(|id| fixed(&backend.state, id)));

        assert!(backend.commit_preset(HIGH_END).is_ok());
        assert_eq!(backend.saved(), after(CUSTOM_LMB, &[HIGH_END]));
        assert_eq!(fixed_rows.map(|id| shown(&backend.state, id)), before);
        assert_eq!(shown(&backend.state, SettingId::FrameGen), Some(value::FG_2X));
        assert_eq!(shown(&backend.state, SettingId::UpscaleQuality), Some(1));
        let relaunched = backend.relaunched();
        let next_start: Vec<_> = relaunched.opts.iter().map(|opt| (opt.def.key, opt.wanted)).collect();
        assert_eq!(backend.wanted(), next_start);
    }

    #[test]
    fn a_preset_takes_over_launch_seeds_and_leaves_launch_locked_values_running() {
        const CHILD: &str = "LARP_TEST_PRESET_SEEDS";
        const TEST: &str = "settings::overlay::tests::presets::a_preset_takes_over_launch_seeds_and_leaves_launch_locked_values_running";
        let Ok(mode) = std::env::var(CHILD) else {
            for mode in ["seeds", "launch"] {
                let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
                cmd.arg("--exact").arg(TEST).env(CHILD, mode).env_remove("LARP_BENCH_PROFILE").env_remove("LARP_LOCK_ENV");
                for (var, text) in [("LARP_UPSCALER", "fsr"), ("LARP_REFLEX", "off"), ("LARP_DLSS_PRESET", "m"), ("LARP_RT_GI_ULTRA", "1")] {
                    cmd.env(var, text);
                }
                if mode == "launch" {
                    cmd.env("LARP_LOCK_ENV", "1");
                }
                assert!(cmd.status().unwrap().success(), "{mode}");
            }
            return;
        };
        let lmb = CUSTOM_LMB.replace("rt_gi_ultra = true", "rt_gi_ultra = false");
        let mut backend = Launched::with("preset-seeds", &lmb);
        backend.state.menu.lock_policy = super::super::super::extra::LockPolicy::startup();
        backend.state.menu.startup_switches =
            Some(super::super::StartupSwitches { hdr: false, frame_warp: false, neural_rendering: false, gi_ultra: true });
        for opt in &mut backend.state.opts {
            opt.env = super::super::super::env(opt.def);
        }
        let seeded = [SettingId::Upscaler, SettingId::Reflex, SettingId::DlssPreset, SettingId::RtGiUltra];
        let high_end = [Some(value::UPSCALER_DLSS_RR), Some(2), Some(0), Some(value::OFF)];
        let locked = mode == "launch";
        let before = seeded.map(|id| shown(&backend.state, id));
        assert_eq!(seeded.map(|id| fixed(&backend.state, id)), [locked; 4]);
        for (id, (was, preset)) in seeded.into_iter().zip(before.into_iter().zip(high_end)) {
            assert_ne!(was, preset, "{id:?} starts away from the preset");
        }

        assert!(backend.commit_preset(HIGH_END).is_ok());
        assert_eq!(backend.saved(), after(&lmb, &[HIGH_END]));
        assert_eq!(backend.preset(), Some(HIGH_END));
        assert_eq!(seeded.map(|id| shown(&backend.state, id)), if locked { before } else { high_end });
        assert_eq!(seeded.map(|id| fixed(&backend.state, id)), [locked; 4]);
        assert_eq!(shown(&backend.state, SettingId::UpscaleQuality), Some(1));
    }

    #[test]
    fn without_an_lmb_toml_there_is_no_preset_to_show_or_choose() {
        let dir = scratch("preset-ini-only");
        let mut state = fresh(dir.join("settings.ini"));
        let lmb = dir.join("lmb.toml");
        assert_eq!(shown_preset(&state), None);
        assert_eq!(apply_preset(&mut state, &lmb, HIGH_END), Err(HostError::Unavailable));
        leave_preset(&mut state, &lmb, SettingId::Reflex);
        assert!(!lmb.exists());
    }
}

#[test]
fn a_generator_edit_across_the_streamline_proxy_waits_for_the_restart_with_its_multiplier() {
    use super::super::lmb_config::{self, LmbDocument, StartupEnv};
    use larp_ingame_ui::OverlayHost;

    const CHILD: &str = "LARP_TEST_PROXIED_GENERATOR";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "settings::overlay::tests::a_generator_edit_across_the_streamline_proxy_waits_for_the_restart_with_its_multiplier"])
            .env(CHILD, "1").env_remove("LARP_LOCK_ENV").env_remove("LARP_BENCH_PROFILE").env_remove("LARP_FG_BACKEND")
            .status().unwrap();
        assert!(status.success());
        return;
    }
    let dir = scratch("proxied-generator");
    let cfg = dir.join("lmb.toml");
    let doc = LmbDocument::parse("[graphics]\nframe_generation = \"2x\"\nframe_generator = \"dlss\"\nupscaler = \"dlss\"\nstreamline = \"auto\"\n");
    std::fs::write(&cfg, doc.serialize()).unwrap();
    lmb_config::set_active_path(Some(cfg.clone()));
    for change in lmb_config::build_startup_plan(&doc, false).resolve(|_| false) {
        if let StartupEnv::Menu(key, value) = change {
            unsafe { std::env::set_var(key, value) };
            super::extra::set_by_menu(key);
        }
    }
    assert_eq!(std::env::var("LARP_FRAME_GENERATOR").as_deref(), Ok("dlss"));
    assert_eq!(std::env::var("LARP_FG_BACKEND").as_deref(), Ok("streamline"));
    super::super::prime_frame_generation();
    super::super::load(dir.join("settings.ini"));
    super::super::STREAMLINE_ARMED.set(Some(true));
    let mut host = super::OverlaySettings;

    let select_generator = |text: &str| {
        let mut guard = super::super::state();
        let s = guard.as_mut().unwrap();
        let o = super::opt(s, "frame_generator").unwrap();
        let pick = s.opts[o].def.choices.iter().position(|c| c.text == text);
        assert!(pick.is_some(), "{text}");
        let takes = super::takes(menu::apply_pick(s, o, pick));
        menu::persist_pick(s, o).unwrap();
        let opt = &s.opts[o];
        assert_eq!(opt.wanted, pick, "{text}");
        (takes, opt.running.map(|i| opt.def.choices[i].text))
    };
    let multiplier_running = || {
        let guard = super::super::state();
        let s = guard.as_ref().unwrap();
        let opt = &s.opts[super::opt(s, "frame_generation").unwrap()];
        opt.running.map(|i| opt.def.choices[i].text)
    };
    let saved = |key: &str| LmbDocument::load_file(&cfg).unwrap().get_str("graphics", key);

    assert_eq!(host.timing(SettingId::FrameGen), Takes::Now);
    assert_eq!(larp_gpu::dlssfg::asked_count(), 1);
    assert_eq!(host.apply_live_setting(SettingId::FrameGen, 0, Takes::Now), Ok(Takes::Now));
    assert_eq!(multiplier_running(), Some("off"));
    assert_eq!(larp_gpu::dlssfg::asked_count(), 0);

    assert_eq!(select_generator("fsr"), (Takes::Start, Some("dlss")));
    assert!(larp_gpu::dlssfg::dlss_generator_selected(), "the running generator is kept until the restart");
    assert_eq!(saved("frame_generator").as_deref(), Some("fsr"));

    assert_eq!(host.timing(SettingId::FrameGen), Takes::Start);
    assert_eq!(host.apply_live_setting(SettingId::FrameGen, value::FG_2X, Takes::Now), Ok(Takes::Start));
    host.persist_setting(SettingId::FrameGen, value::FG_2X).unwrap();
    assert_eq!(saved("frame_generation").as_deref(), Some("2x"));
    assert_eq!(multiplier_running(), Some("off"));
    assert_eq!(larp_gpu::dlssfg::asked_count(), 0, "DLSS-G is not started for the FSR selection");
    assert!(larp_gpu::dlssfg::dlss_generator_selected());

    assert_eq!(host.apply_live_setting(SettingId::FrameGen, 0, Takes::Now), Ok(Takes::Now));
    assert_eq!(select_generator("mvfg"), (Takes::Start, Some("dlss")));
    assert_eq!(host.timing(SettingId::FrameGen), Takes::Start);

    assert_eq!(select_generator("dlss"), (Takes::Now, Some("dlss")));
    assert_eq!(host.timing(SettingId::FrameGen), Takes::Now);
    assert_eq!(host.apply_live_setting(SettingId::FrameGen, value::FG_2X, Takes::Now), Ok(Takes::Now));
    assert_eq!(multiplier_running(), Some("2x"));
    assert_eq!(larp_gpu::dlssfg::asked_count(), 1);

    let imported = {
        use super::super::share;
        let mut guard = super::super::state();
        let s = guard.as_mut().unwrap();
        let lines = share::parse("[larp-settings]\nversion = 1\n[settings]\nframe_generator = fsr\n").unwrap();
        let outcome = share::apply(s, share::plan(&lines));
        let opt = &s.opts[super::opt(s, "frame_generator").unwrap()];
        (outcome.applied, outcome.restart, opt.running.map(|i| opt.def.choices[i].text))
    };
    assert_eq!(imported, (1, true, Some("dlss")));
    assert!(larp_gpu::dlssfg::dlss_generator_selected(), "an imported generator waits for the restart too");
    assert_eq!(saved("frame_generator").as_deref(), Some("fsr"));
    assert_eq!(host.timing(SettingId::FrameGen), Takes::Start);
}

#[test]
fn unified_boot_and_sheet_use_the_same_choices_despite_legacy_files() {
    use super::super::lmb_config::{self, LmbDocument, StartupEnv};
    use larp_ingame_ui::OverlayHost;
    use larp_gpu::overlay::perf::{self, Size};

    const CHILD: &str = "LARP_TEST_UNIFIED_BOOT";
    if std::env::var_os(CHILD).is_none() {
        for backend in ["auto", "cold", "cold-streamline-on", "armed", "ngx"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "settings::overlay::tests::unified_boot_and_sheet_use_the_same_choices_despite_legacy_files"])
                .env(CHILD, backend).env_remove("LARP_LOCK_ENV").env_remove("LARP_BENCH_PROFILE")
                .status().unwrap();
            assert!(status.success(), "{backend}");
        }
        return;
    }
    let dir = scratch("unified-boot");
    let cfg = dir.join("lmb.toml");
    let ini = dir.join("settings.ini");
    std::fs::write(&ini, "frame_generation = off\nupscaler = fsr\nreflex = off\n").unwrap();
    std::fs::write(dir.join("menu_style.ini"), "perf_overlay = 0\noverlay_hud = off\n").unwrap();
    let scenario = std::env::var(CHILD).unwrap();
    let ngx = scenario == "ngx";
    let armed = scenario == "armed";
    let forced = scenario == "cold-streamline-on";
    let cold = scenario == "cold" || forced;
    let live = ngx || armed;
    let mut doc = LmbDocument::parse(r#"[graphics]
frame_generation = "2x"
frame_generator = "dlss"
upscaler = "dlss"
reflex = "boost"
streamline = "auto"
[ui]
perf_overlay = "mini"
pad_chord = false
"#);
    if cold { doc.set("graphics", "frame_generation", lmb_config::LmbValue::Str("off".into())); }
    if forced { doc.set("graphics", "streamline", lmb_config::LmbValue::Str("on".into())); }
    if ngx { doc.set("graphics", "streamline", lmb_config::LmbValue::Str("off".into())); }
    std::fs::write(&cfg, doc.serialize()).unwrap();
    lmb_config::set_active_path(Some(cfg.clone()));
    let plan = lmb_config::build_startup_plan(&doc, false);
    for change in plan.resolve(|_| false) {
        if let StartupEnv::Menu(key, value) = change {
            unsafe { std::env::set_var(key, value) };
            super::extra::set_by_menu(key);
        }
    }
    for (key, expected) in [("LARP_FRAME_GENERATION", if cold { "off" } else { "2x" }), ("LARP_FRAME_GENERATOR", "dlss"),
        ("LARP_UPSCALER", "dlss"), ("LARP_REFLEX", "boost"), ("LARP_PERF_OVERLAY", "mini")] {
        assert_eq!(std::env::var(key).as_deref(), Ok(expected));
    }
    if !cold || forced {
        assert_eq!(std::env::var("LARP_FG_BACKEND").unwrap(), if ngx { "ngx" } else { "streamline" });
    }
    super::super::prime_frame_generation();
    assert_eq!(larp_gpu::dlssfg::asked_count(), u32::from(!cold));
    assert_eq!(larp_gpu::slfg::backend_streamline(), !cold && !ngx, "{scenario}");
    super::super::load(ini.clone());
    assert_eq!(perf::size(), Size::Small);
    let mut host = super::OverlaySettings;
    let snapshot = host.snapshot().unwrap();
    for (id, v) in [(SettingId::FrameGen, if cold { 0 } else { value::FG_2X }), (SettingId::PerfHud, value::HUD_COMPACT),
        (SettingId::Upscaler, value::UPSCALER_DLSS), (SettingId::Reflex, 2), (SettingId::PadChord, value::OFF)] {
        assert_eq!(snapshot.known(id), Some(v), "{id:?}");
        assert!(!host.fixed(id), "{id:?}");
    }
    if armed {
        super::super::STREAMLINE_ARMED.set(Some(true));
        assert_eq!(host.timing(SettingId::FrameGen), Takes::Now);
    } else if !ngx {
        assert_eq!(host.timing(SettingId::FrameGen), Takes::Start);
    }
    for (v, expected) in [(0, Takes::Now), (1, if live { Takes::Now } else { Takes::Start })] {
        assert_eq!(host.apply_live_setting(SettingId::FrameGen, v, Takes::Now), Ok(expected));
        host.persist_setting(SettingId::FrameGen, v).unwrap();
        let saved = LmbDocument::load_file(&cfg).unwrap();
        assert_eq!(saved.get_str("graphics", "frame_generation").as_deref(), Some(if v == 0 { "off" } else { "2x" }));
        let guard = super::super::state();
        let s = guard.as_ref().unwrap();
        let o = &s.opts[super::opt(s, "frame_generation").unwrap()];
        assert_eq!(o.running.unwrap(), if live { v as usize } else { 0 });
        assert_eq!(larp_gpu::dlssfg::asked_count(), if live { u32::from(v) } else { 0 });
    }
    if armed {
        for (v, generated) in [(value::FG_3X, 2), (value::FG_4X, 3), (value::FG_2X, 1)] {
            assert_eq!(host.apply_live_setting(SettingId::FrameGen, v, Takes::Now), Ok(Takes::Now));
            assert_eq!(larp_gpu::dlssfg::asked_count(), generated);
        }
    }
    assert!(std::fs::read_to_string(ini).unwrap().contains("frame_generation = off"));
}
