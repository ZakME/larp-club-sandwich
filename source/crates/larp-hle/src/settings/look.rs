//! The settings menu's new look: the whole
//! picture in a plum gradient, the tabs along the top, the rows of the tab
//! on the left and what the row picked does on the right. The rows, their
//! values and what changing them does are the menu's (`super::menu`); this
//! file says which tab and section a row is in and how it all looks.
//!
//! Painted on the processor with GDI (Bahnschrift and Verdana) into a
//! picture the size of the output only when something changes, and blended
//! over the game by each pixel's alpha (`larp_gpu::overlay`): the
//! background 20% see-through, the text and the controls solid. The layout
//! is that of a 1920 x 1080 reference, scaled and kept in a 16:9 area in
//! the middle. M switches to the classic panel; if the picture cannot be
//! painted the classic panel is shown instead.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use larp_game::settings::{Page, When};

use crate::modules::gameinput::mouse;

use super::State;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

// (local) The plain Dear ImGui menu's side of the settings.
pub(super) mod dear;

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
    /// Searching (`/` opened it): what has been typed. The list is then every row whose name
    /// holds it, under the name of its tab.
    pub(super) search: Option<String>,
    /// The keys held at the last poll, to tell new presses while typing.
    prev_vks: Vec<u8>,
}

/// A row of a tab: an option (an index into the state's) or the menu's style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Opt(usize),
    Style,
    OverlayStyle,
    Console,
    See,
    /// The size of the new look's text.
    Text,
    /// NVIDIA's shader heap.
    Heap,
    /// One of `super::extra::STARTS`.
    Start(usize),
    /// Writes every F10 setting to a shareable `.ini` (`super::share`).
    Export,
    /// Reads such a file, chosen in a dialog, and applies it.
    Import,
    /// Starts the game again (two presses).
    Restart,
    /// Keyboard driving (takes effect after a restart).
    KeyboardDriving,
    /// VSync, live (`larp_gpu::set_vsync`), kept in the menu file (`vsync`) where the launcher reads it.
    Vsync,
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// Every option's place: tab, then its sections and their keys (LarpSandwich layout: Display,
/// Upscaling, Frame gen, DLSS 5, HDR, Graphics, World, Controls, Advanced). A key that is not an
/// option is passed over; `*style` is the menu's style, `+key` a start option. Options this table
/// does not name land in Advanced (tested under "More options", untested by topic).
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "look.tab.display",
        &[
            ("look.section.output", &["*console", "+display_mode", "resolution", "frame_rate", "*vsync", "sync_interval", "+stretch"]),
            ("look.section.image", &["gamma", "exposure", "hud_placement", "hud_scale"]),
            ("look.section.panels", &["+panel_shown", "+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color", "+panel_small_detail", "+advisor"]),
            ("look.section.language", &["language"]),
            ("look.section.menu", &["*overlay_style", "*style", "*see", "*text", "*export", "*import", "*restart"]),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "upscaler_sharpening", "rr_mode", "rr_preset"]),
            ("look.section.antialias", &["taa", "texture_detail", "texture_bias", "+graphics_preset"]),
        ],
    ),
    (
        "look.tab.frames",
        &[
            ("look.section.generation", &["frame_generation", "frame_generator", "+fg_backend"]),
            ("look.section.latency", &["reflex"]),
            ("look.section.compat", &["+mfg_unlocker"]),
        ],
    ),
    (
        "look.tab.dlss5",
        &[("look.section.neural", &["neural_rendering", "nr_intensity", "nr_structure", "nr_tone", "nr_skin"])],
    ),
    (
        "look.tab.hdr",
        &[
            (
                "look.section.hdr_main",
                &["hdr_tonemap", "hdr_peak_nits", "hdr_game_nits", "hdr_exposure", "hdr_highlights", "hdr_shadows", "hdr_contrast", "hdr_saturation", "hdr_black_floor", "hdr_vignette"],
            ),
            (
                "look.section.hdr_advanced",
                &[
                    "hdr_highlight_saturation", "hdr_blowout", "hdr_hue_correction", "hdr_grade_strength", "hdr_white_clip",
                    "hdr_gamma_correction", "hdr_hue_processor", "hdr_per_channel", "hdr_blowout_restoration",
                    "hdr_saturation_correction", "hdr_grade_hue_correction", "hdr_renodx_upgrade", "hdr_dither",
                ],
            ),
        ],
    ),
    (
        "look.tab.graphics",
        &[
            (
                "look.section.lighting",
                &[
                    "graphics_quality_preset", "directional_shadow_quality", "global_illumination_quality", "lighting_quality",
                    "local_shadow_quality", "reflection_quality", "mirror_quality", "subsurface_scatter_quality",
                    "volumetrics_quality", "particle_quality",
                ],
            ),
            ("look.section.raytracing", &["bvh_quality", "rt_directional_shadows", "rt_local_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows"]),
            (
                "look.section.reflections",
                &[
                    "reflection_leaves",
                    "reflection_textures",
                    "reflection_normals",
                    "reflection_mirrors",
                    "reflection_people",
                    "reflection_vehicles",
                    "reflection_objects",
                    "reflection_trees",
                    "reflection_plants",
                    "reflection_grass",
                    "reflection_buildings",
                    "reflection_range",
                ],
            ),
            ("look.section.textures", &["texture_quality", "texture_streaming_quality", "tessellation", "pom_quality", "decal_quality"]),
            ("look.section.water", &["water_quality", "water_lighting_quality", "water_simulation_quality", "water_surface_wave_sim_quality", "water_tessellation_quality"]),
            ("look.section.effects", &["motion_blur", "motion_blur_limit", "motion_blur_scale", "+depth_of_field"]),
        ],
    ),
    (
        "look.tab.world",
        &[
            ("look.section.foliage", &["tree_quality", "tree_tessellation_enabled", "imposter_quality", "grass_lod"]),
            ("look.section.population", &["crowd_density", "traffic_density"]),
            ("look.section.distance", &["lod_scale", "vehicle_lod_bias"]),
        ],
    ),
    (
        "look.tab.controls",
        &[
            ("look.section.mouse", &["+sensitivity", "+invert_y", "+wheel_invert", "+scroll_scope_zoom"]),
            ("look.section.camera", &["first_person", "fov_third_on_foot", "fov_third_vehicle", "fov_first_on_foot", "fov_first_vehicle", "+vehicle_auto_center"]),
            ("look.section.vehicle", &["*keyboard_driving"]),
            ("look.section.pad", &["+controls", "+mixed_input", "+prompts", "+ds_triggers"]),
        ],
    ),
    (
        "look.tab.advanced",
        &[("look.section.memory", &["+stream_budget", "+card_budget", "*heap", "nvapi_cvv", "vram_limit"])],
    ),
];

/// Advanced's sections for the untested options this layout does not name, by topic.
const ADVANCED_SECTIONS: [&str; 4] = ["look.section.adv_other", "look.section.adv_shadows", "look.section.adv_textures", "look.section.adv_water"];

/// The untested options' tabs, by their keys.
const UNTESTED_TABS: [&str; 4] = ["look.tab.quality", "look.tab.shadows", "look.tab.textures", "look.tab.water"];

pub(super) fn layout_tab(key: &str) -> Option<&'static str> {
    LAYOUT.iter().find(|(_, sections)| sections.iter().any(|(_, keys)| keys.contains(&key))).map(|(name, _)| *name)
}

pub(super) fn untested_tab_name(key: &str) -> &'static str {
    UNTESTED_TABS[untested_tab(key)]
}

pub(super) const OTHER_TAB: &str = LAYOUT[0].0;

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
    {
        2
    } else {
        0
    }
}

/// The tabs with the options there are, every option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    let mut placed = vec![false; s.opts.len()];
    let mut tabs: Vec<Tab> = LAYOUT
        .iter()
        .map(|(name, sections)| Tab {
            name,
            sections: sections
                .iter()
                .map(|(title, keys)| Section {
                    title,
                    items: keys
                        .iter()
                        .filter_map(|&k| {
                            if k == "*style" {
                                return Some(Item::Style);
                            }
                            if k == "*overlay_style" {
                                return Some(Item::OverlayStyle);
                            }
                            if k == "*see" {
                                return Some(Item::See);
                            }
                            if k == "*text" {
                                return Some(Item::Text);
                            }
                            if k == "*heap" {
                                return Some(Item::Heap);
                            }
                            if k == "*restart" {
                                return Some(Item::Restart);
                            }
                            if k == "*export" {
                                return Some(Item::Export);
                            }
                            if k == "*import" {
                                return Some(Item::Import);
                            }
                            if k == "*keyboard_driving" {
                                return Some(Item::KeyboardDriving);
                            }
                            if k == "*vsync" {
                                return Some(Item::Vsync);
                            }
                            if let Some(key) = k.strip_prefix('+') {
                                return super::extra::start(key).map(Item::Start);
                            }
                            if k == "*console" {
                                return Some(Item::Console);
                            }
                            let o = find(k).filter(|&o| !placed[o])?;
                            placed[o] = true;
                            Some(Item::Opt(o))
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    // Options this layout does not name: in Advanced, untested ones by topic, then tested ones.
    let advanced = tabs.iter().position(|t| t.name == "look.tab.advanced").unwrap_or(tabs.len() - 1);
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); ADVANCED_SECTIONS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if !placed[o] && opt.def.page == Page::Untested {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    for i in [1, 2, 3, 0] {
        let items = std::mem::take(&mut untested[i]);
        tabs[advanced].sections.push(Section { title: ADVANCED_SECTIONS[i], items });
    }
    let other: Vec<Item> = (0..s.opts.len())
        .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture)
        .map(Item::Opt)
        .collect();
    tabs[advanced].sections.push(Section { title: "look.section.other", items: other });
    for t in &mut tabs {
        t.sections.retain(|s| !s.items.is_empty());
    }
    tabs.retain(|t| !t.sections.is_empty());
    // Searching: one more tab, last, with every row whose name holds what was typed (kept even
    // when nothing matches, so the cursor has somewhere to be).
    if let Some(q) = s.menu.look.search.as_deref() {
        let q = q.trim().to_lowercase();
        let sections: Vec<Section> = tabs
            .iter()
            .map(|tab| Section {
                title: tab.name,
                items: rows(tab)
                    .into_iter()
                    .filter(|item| !q.is_empty() && item_label(s, item).is_some_and(|l| l.to_lowercase().contains(&q)))
                    .collect(),
            })
            .filter(|sec| !sec.items.is_empty())
            .collect();
        tabs.push(Tab { name: "look.search.title", sections });
    }
    tabs
}

/// The rows `first..=last` of a list of `len` shown in `room` rows, keeping `focus` inside (and off the
/// "..." rows that mark a cut end).
fn list_window(len: usize, room: usize, focus: usize) -> (usize, usize) {
    if len <= room || room < 3 {
        return (0, len.saturating_sub(1));
    }
    let focus = focus.min(len - 1);
    let mut first = focus.saturating_sub(room / 2);
    if first + room > len {
        first = len - room;
    }
    // A cut start's "..." row must not hide the focus: shift down one; likewise at the end.
    if first > 0 && first == focus {
        first -= 1;
    }
    let mut last = first + room - 1;
    if last + 1 < len && last == focus {
        first += 1;
        last += 1;
    }
    (first, last)
}

/// VSync as the menu file has it, else as the run started (`LARP_VSYNC`).
fn vsync_wanted(s: &State) -> bool {
    match menu::value(s, "vsync").as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("on" | "1" | "true" | "yes") => true,
        Some(_) => false,
        None => std::env::var("LARP_VSYNC").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true" | "yes")),
    }
}

fn set_vsync(s: &mut State, on: bool) {
    larp_gpu::set_vsync(on);
    menu::set_value(s, "vsync", Some(if on { "on" } else { "off" }));
}

/// Whether the search tab (the last) is the one shown.
fn searching(s: &State) -> bool {
    s.menu.look.search.is_some()
}

/// The name a row shows, for the search.
fn item_label(s: &State, item: &Item) -> Option<String> {
    Some(match *item {
        Item::Opt(o) => menu::setting_label(s.opts[o].def).to_owned(),
        Item::Start(i) => {
            let key = super::extra::STARTS[i].key;
            let label_key = format!("look.start.{key}.label");
            larp_core::i18n::lookup(&label_key)
                .map(str::to_owned)
                .unwrap_or_else(|| match key {
                    "depth_of_field" => "Depth of field".to_owned(),
                    "mixed_input" => "Mixed input".to_owned(),
                    "scroll_scope_zoom" => "Wheel zooms scopes".to_owned(),
                    _ => key.replace('_', " "),
                })
        }
        Item::KeyboardDriving => t("controls.keyboard_driving.label").to_owned(),
        Item::Vsync => "VSync".to_owned(),
        Item::Heap => t("look.heap.label").to_owned(),
        Item::See => t("look.see.label").to_owned(),
        Item::Console => t("look.console.label").to_owned(),
        Item::Text => t("look.text.label").to_owned(),
        Item::Style => t("look.menu_style.label").to_owned(),
        Item::Export => t("look.share.export.label").to_owned(),
        Item::Import => t("look.share.import.label").to_owned(),
        Item::Restart => t("look.restart.label").to_owned(),
        Item::OverlayStyle => menu::OVERLAY_STYLE_LABEL.to_owned(),
    })
}

/// Typing into the search: `/` opens it; letters, digits and space type, Backspace deletes,
/// Esc closes it. True when this poll's keys went to the search (nothing else acts on them).
pub(super) fn search_keys(s: &mut State, raw_vks: &[u8]) -> bool {
    let new: Vec<u8> = raw_vks.iter().copied().filter(|vk| !s.menu.look.prev_vks.contains(vk)).collect();
    s.menu.look.prev_vks = raw_vks.to_vec();
    if new.is_empty() || s.menu.look.ask_reset || s.menu.look.choosing.is_some() {
        return false;
    }
    let slash = |vk: &u8| matches!(*vk, 0xBF | 0x6F);
    let Some(query) = s.menu.look.search.as_mut() else {
        if new.iter().any(slash) {
            s.menu.look.search = Some(String::new());
            return true;
        }
        return false;
    };
    let mut typed = false;
    for vk in new {
        match vk {
            0x1B => {
                s.menu.look.search = None;
                return true;
            }
            0x08 => {
                query.pop();
                typed = true;
            }
            0x41..=0x5A => {
                query.push((vk as char).to_ascii_lowercase());
                typed = true;
            }
            0x30..=0x39 => {
                query.push(vk as char);
                typed = true;
            }
            0x60..=0x69 => {
                query.push((b'0' + (vk - 0x60)) as char);
                typed = true;
            }
            0x20 => {
                query.push(' ');
                typed = true;
            }
            vk if slash(&vk) => typed = true,
            _ => {}
        }
    }
    if typed {
        // A new search starts at its first match.
        if let Some(last) = s.menu.look.row.last_mut() {
            *last = 0;
        }
    }
    typed
}

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

fn t(key: &str) -> &str {
    larp_core::i18n::text(key)
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
/// How many values a row has and the index of the one it has, in the order
/// the help lists them; none for a row whose value is not chosen here.
fn values_of(s: &State, item: &Item) -> Option<(usize, usize)> {
    match *item {
        Item::Opt(o) if menu::opt_lock(s, o).is_none() => {
            // (local) What a variable gave it runs until it is changed here.
            let opt = &s.opts[o];
            let at = opt.env.as_ref().map_or(opt.wanted, |env| super::choice_pick(opt.def, env.1));
            Some((opt.def.choices.len() + 1, menu::index(at)))
        }
        Item::Style => Some((2, usize::from(menu::classic(s)))),
        Item::OverlayStyle => Some((2, usize::from(super::overlay_style_classic(s)))),
        Item::Text => Some((TEXTS.len(), TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0))),
        Item::Heap => {
            let now = super::extra::asked().or(super::extra::heap().flatten());
            Some((super::extra::HEAPS.len(), super::extra::HEAPS.iter().position(|&mb| Some(mb) == now).unwrap_or(0)))
        }
        Item::Start(i) if !super::extra::fixed(i) => Some((super::extra::STARTS[i].values.len(), super::extra::current(s, i))),
        Item::See => Some((menu::SEES.len(), menu::SEES.iter().position(|&v| v == menu::see(s)).unwrap_or(0))),
        Item::Console if !menu::console_fixed() => Some((2, usize::from(menu::series_s(s)))),
        Item::KeyboardDriving => Some((2, usize::from(mouse::keyboard_driving_wanted()))),
        Item::Vsync => Some((2, usize::from(vsync_wanted(s)))),
        _ => None,
    }
}

/// The row given its value `to`, an index as [`values_of`] counts.
fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if s.opts[o].env.is_some() || menu::index(s.opts[o].wanted) != to {
                menu::change(s, o, menu::pick(to));
            }
        }
        Item::Style => {
            if (to == 1) != menu::classic(s) {
                menu::switch_style(s);
            }
        }
        Item::OverlayStyle => super::set_overlay_style(s, to == 1, super::overlay_style_classic(s)),
        Item::Text => menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0)),
        Item::Heap => {
            let mb = super::extra::HEAPS[to];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some(t("look.heap.refused").to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::See => menu::set_see(s, menu::SEES[to]),
        Item::Console => {
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::Vsync => set_vsync(s, to != 0),
        Item::Restart | Item::Export | Item::Import => {}
    }
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    let search = searching(s);
    if search && act & (PREV_PAGE | NEXT_PAGE | BACK) != 0 {
        // Leaving the search: back to the tab it was opened over (a pad's shoulder turns it too).
        s.menu.look.search = None;
        return;
    }
    s.menu.look.tab = s.menu.look.tab.min(n.saturating_sub(if search { 2 } else { 1 }));
    let tab = if search { n - 1 } else { s.menu.look.tab };
    let list = rows(&tabs[tab]);
    if list.is_empty() {
        return;
    }
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    let armed = s.menu.note.as_deref() == Some(t("look.restart.again"));
    s.menu.note = None;
    // Reset the tab? Yes or no, nothing else.
    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            for item in &list {
                if let Item::Opt(o) = *item
                    && menu::opt_lock(s, o).is_none()
                {
                    menu::change(s, o, None);
                }
            }
            s.menu.look.ask_reset = false;
        } else if act & BACK != 0 {
            s.menu.look.ask_reset = false;
        }
        return;
    }
    // Choosing from the row's list: up and down move, Enter takes, back leaves.
    if let Some(k) = s.menu.look.choosing {
        let Some((n, _)) = list.get(at).and_then(|i| values_of(s, i)) else {
            s.menu.look.choosing = None;
            return;
        };
        if act & UP != 0 {
            s.menu.look.choosing = Some((k + n - 1) % n);
        } else if act & DOWN != 0 {
            s.menu.look.choosing = Some((k + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.look.choosing = None;
            set_to(s, list[at], k);
        } else if act & BACK != 0 {
            s.menu.look.choosing = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.look.row[tab] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.look.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
    } else if act & CONFIRM != 0
        && let Some((n, now)) = list.get(at).and_then(|i| values_of(s, i))
        && n > 2
    {
        s.menu.look.choosing = Some(now);
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let back = act & LEFT != 0;
        match list.get(at) {
            Some(Item::Export) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::export(s));
                }
            }
            Some(Item::Import) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::start_import(s));
                }
            }
            Some(Item::Restart) => {
                if act & CONFIRM != 0 {
                    if !armed {
                        s.menu.note = Some(t("look.restart.again").to_owned());
                    } else if !super::extra::restart() {
                        s.menu.note = Some(t("look.restart.failed").to_owned());
                    }
                }
            }
            Some(Item::Style) => {
                if act & RESET == 0 || menu::classic(s) {
                    menu::switch_style(s);
                }
            }
            Some(Item::OverlayStyle) => {
                let classic = act & (RESET | CONFIRM) == 0 && !super::overlay_style_classic(s);
                super::set_overlay_style(s, classic, act & RESET == 0);
            }
            Some(Item::Text) => {
                let now = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0);
                let n = TEXTS.len();
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0));
            }
            Some(Item::Heap) => {
                if act & RESET == 0 {
                    let now = super::extra::asked().or(super::extra::heap().flatten());
                    let to = match now {
                        Some(1024) if !back => 2048,
                        Some(2048) if back => 1024,
                        Some(mb @ (1024 | 2048)) => mb,
                        _ => if back { 2048 } else { 1024 },
                    };
                    if Some(to) != now && !super::extra::set_heap(to) {
                        s.menu.note = Some(t("look.heap.refused").to_owned());
                    }
                }
            }
            Some(&Item::Start(i)) if super::extra::STARTS[i].key == "graphics_preset" => {
                if act & CONFIRM != 0 {
                    super::extra::toggle_performance_preset(s);
                } else if act & RIGHT != 0 {
                    super::extra::apply_performance_preset(s);
                } else if act & (RESET | LEFT) != 0 {
                    super::extra::restore_performance_preset(s);
                }
            }
            Some(&Item::Start(i)) if super::extra::fixed(i) => {
                s.menu.note = Some(t("look.start.fixed").to_owned());
            }
            Some(&Item::Start(i)) => {
                let n = super::extra::STARTS[i].values.len();
                let now = super::extra::current(s, i);
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                super::extra::set(s, i, to);
            }
            Some(Item::See) => {
                let now = menu::SEES.iter().position(|&v| v == menu::see(s)).unwrap_or(2);
                let count = menu::SEES.len();
                let to = if act & RESET != 0 {
                    menu::SEE_DEFAULT
                } else {
                    menu::SEES[if back { (now + count - 1) % count } else { (now + 1) % count }]
                };
                menu::set_see(s, to);
            }
            Some(Item::Console) if menu::console_fixed() => {
                s.menu.note = Some(t("look.console.cli").to_owned());
            }
            Some(Item::Console) => {
                if act & RESET == 0 || menu::series_s(s) {
                    menu::switch_console(s);
                }
            }
            Some(Item::Vsync) => {
                let now = vsync_wanted(s);
                let to = if act & RESET != 0 { false } else { !now };
                if to != now {
                    set_vsync(s, to);
                }
            }
            Some(Item::KeyboardDriving) => {
                let now = usize::from(mouse::keyboard_driving_wanted());
                let to = if act & RESET != 0 { 0 } else { 1 - now };
                if to != now {
                    menu::set_keyboard_driving(s, to != 0);
                }
            }
            Some(&Item::Opt(o)) => match s.opts[o].def.env.filter(|_| super::menu::opt_lock(s, o).is_some()) {
                Some(var) => s.menu.note = Some(larp_core::i18n::format("menu.note.fixed_by_env", &[&var])),
                None if act & RESET != 0 => menu::change(s, o, None),
                None => {
                    let count = s.opts[o].def.choices.len() + 1;
                    let now = menu::index(s.opts[o].wanted);
                    let next = if back { (now + count - 1) % count } else { (now + 1) % count };
                    menu::change(s, o, menu::pick(next));
                }
            },
            None => {}
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row { label: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    chinese: bool,
    /// Searching: what has been typed.
    search: Option<String>,
    title: String,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    picked: usize,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub(super) choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    see: u8,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
    words: Words,
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    options: String,
    buttons: [(String, char); 5],
    reset_title: String,
    reset_text: String,
    yes: String,
    no: String,
}

fn upper(text: &str, chinese: bool) -> String {
    if chinese { text.to_owned() } else { text.to_uppercase() }
}

/// The sizes of the new look's text: kept value, message key, scale.
const TEXTS: [(&str, &str, f32); 4] =
    [("small", "look.text.small", 1.0), ("medium", "look.text.medium", 1.12), ("large", "look.text.large", 1.25), ("xlarge", "look.text.xlarge", 1.4)];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[0])
}

/// The text size kept in the menu's file, by its name (`small` when none).
pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

/// The names of the text sizes, the default first.
pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn heap_name(mb: Option<u32>) -> String {
    match mb {
        Some(mb) => format!("{mb} MiB"),
        None => format!("512 MiB ({})", t("look.heap.driver_default")),
    }
}

fn console_name(series_s: bool) -> &'static str {
    if series_s { "Xbox Series S" } else { "Xbox Series X" }
}

fn view(s: &State) -> View {
    view_at(s, None)
}

/// (local) [`view`] with the tab and the row picked by `focus` where it is given, not by the painted
/// look's own place (the Dear ImGui menu reads every tab's rows and one row's help: `dear`).
fn view_at(s: &State, focus: Option<(usize, usize)>) -> View {
    let chinese = larp_core::i18n::language().starts_with("zh");
    let tabs = tabs(s);
    let search = focus.is_none() && searching(s);
    let tab = match focus {
        Some((tab, _)) => tab.min(tabs.len().saturating_sub(1)),
        None if search => tabs.len() - 1,
        None => s.menu.look.tab.min(tabs.len().saturating_sub(1)),
    };
    let list = rows(&tabs[tab]);
    let at = focus.map_or_else(|| s.menu.look.row.get(tab).copied().unwrap_or(0), |f| f.1).min(list.len().saturating_sub(1));
    let style_words = [t("look.menu_style.new").to_owned(), t("look.menu_style.classic").to_owned()];
    let console_words = [console_name(false).to_owned(), console_name(true).to_owned()];
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut pending_any = false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(upper(t(section.title), chinese)));
        for item in &section.items {
            if n == at {
                picked = lines.len();
            }
            n += 1;
            lines.push(match *item {
                Item::Style => Line::Row {
                    label: t("look.menu_style.label").to_owned(),
                    value: style_words[usize::from(menu::classic(s))].clone(),
                    values: style_words.to_vec(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::OverlayStyle => Line::Row {
                    label: menu::OVERLAY_STYLE_LABEL.to_owned(),
                    value: menu::OVERLAY_STYLE_WORDS[usize::from(super::overlay_style_classic(s))].to_owned(),
                    values: menu::OVERLAY_STYLE_WORDS.iter().map(|w| (*w).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Export => Line::Row {
                    label: t("look.share.export.label").to_owned(),
                    value: t("look.share.export.value").to_owned(),
                    values: vec![t("look.share.export.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Import => Line::Row {
                    label: t("look.share.import.label").to_owned(),
                    value: t("look.share.import.value").to_owned(),
                    values: vec![t("look.share.import.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Restart => Line::Row {
                    label: t("look.restart.label").to_owned(),
                    value: t("look.restart.value").to_owned(),
                    values: vec![t("look.restart.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Vsync => {
                    let on = vsync_wanted(s);
                    Line::Row {
                        label: "VSync".to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: false,
                        pending: false,
                    }
                }
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    Line::Row {
                        label: t("controls.keyboard_driving.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: false,
                        pending: false,
                    }
                }
                Item::Text => Line::Row {
                    label: t("look.text.label").to_owned(),
                    value: t(text_size(s).1).to_owned(),
                    values: TEXTS.iter().map(|x| t(x.1).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    Line::Row {
                        label: t("look.heap.label").to_owned(),
                        value: shown.map_or_else(|| t("look.heap.unknown").to_owned(), heap_name),
                        values: super::extra::HEAPS.iter().map(|&mb| heap_name(Some(mb))).collect(),
                        control: Control::Choice,
                        dim: read.is_none(),
                        pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let at = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let off_on = o.values.len() == 2 && o.values.iter().all(|v| v.1.starts_with("menu.choice.o"));
                    let label_key = format!("look.start.{}.label", o.key);
                    let label = larp_core::i18n::lookup(&label_key)
                        .unwrap_or_else(|| match o.key {
                            "depth_of_field" => "Depth of field",
                            "mixed_input" => "Mixed input",
                            "scroll_scope_zoom" => "Wheel zooms scopes",
                            _ => t(&label_key),
                        })
                        .to_owned();
                    Line::Row {
                        label,
                        value: values[at].clone(),
                        control: if off_on { Control::Switch(matches!(o.values[at].0, "1" | "on")) } else { Control::Choice },
                        values,
                        dim: fixed,
                        pending: false,
                    }
                }
                Item::See => Line::Row {
                    label: t("look.see.label").to_owned(),
                    value: format!("{} %", menu::see(s)),
                    values: menu::SEES.iter().map(|v| format!("{v} %")).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Console => {
                    let chosen = menu::series_s(s);
                    let running = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && chosen != running;
                    pending_any |= pending;
                    Line::Row {
                        label: t("look.console.label").to_owned(),
                        value: console_words[usize::from(chosen)].clone(),
                        values: console_words.to_vec(),
                        control: Control::Choice,
                        dim: menu::console_fixed(),
                        pending,
                    }
                }
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let label = menu::setting_label(opt.def).to_owned();
                    match menu::opt_lock(s, o) {
                        Some(_) => Line::Row {
                            label,
                            value: opt.env.as_ref().map_or_else(|| opt.display_text(opt.wanted), |(v, _)| v.clone()),
                            values: Vec::new(),
                            control: Control::Choice,
                            dim: true,
                            pending: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(opt.display_text(None))
                                .chain((0..opt.def.choices.len()).map(|i| opt.display_text(Some(i))))
                                .collect();
                            let texts: Vec<&str> = opt.def.choices.iter().map(|c| c.text).collect();
                            let control = match opt.wanted {
                                Some(i) if texts == ["off", "on"] => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
                            let pending = opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_));
                            pending_any |= pending;
                            let values: Vec<String> = values.into_iter().enumerate().map(|(j, v)| with_size(s, opt, j.checked_sub(1), v)).collect();
                            let mut value = opt.env.as_ref().map_or_else(|| with_size(s, opt, opt.wanted, opt.display_text(opt.wanted)), |(v, _)| v.clone());
                            if opt.is_clamped() {
                                value.push_str(" (clamped)");
                            }
                            Line::Row { label, value, values, control, dim: unused(s, opt), pending }
                        }
                    }
                }
            });
        }
    }
    let (help_title, help_text, options, mut notes) = match list.get(at) {
        Some(Item::Style) => (
            t("look.menu_style.label").to_owned(),
            t("look.menu_style.about").to_owned(),
            vec![(style_words[0].clone(), !menu::classic(s)), (style_words[1].clone(), menu::classic(s))],
            Vec::new(),
        ),
        Some(Item::OverlayStyle) => {
            let classic = super::overlay_style_classic(s);
            (
                menu::OVERLAY_STYLE_LABEL.to_owned(),
                menu::OVERLAY_STYLE_ABOUT.to_owned(),
                vec![
                    (menu::OVERLAY_STYLE_WORDS[0].to_owned(), !classic),
                    (menu::OVERLAY_STYLE_WORDS[1].to_owned(), classic),
                ],
                Vec::new(),
            )
        }
        Some(Item::Export) => (
            t("look.share.export.label").to_owned(),
            larp_core::i18n::format("look.share.export.about", &[&super::share::FILE_NAME]),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Import) => (
            t("look.share.import.label").to_owned(),
            t("look.share.import.about").to_owned(),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Restart) => (
            t("look.restart.label").to_owned(),
            t("look.restart.about").to_owned(),
            Vec::new(),
            Vec::new(),
        ),
        Some(Item::Vsync) => (
            "VSync".to_owned(),
            "Syncs frames to the display's refresh so the picture does not tear (recommended on TVs without VRR). Adds a little latency.".to_owned(),
            vec![(t("menu.choice.off").to_owned(), !vsync_wanted(s)), (t("menu.choice.on").to_owned(), vsync_wanted(s))],
            vec![format!("{}\t", super::file::when_localized(When::Now))],
        ),
        Some(Item::KeyboardDriving) => (
            t("controls.keyboard_driving.label").to_owned(),
            t("controls.about.keyboard_driving").to_owned(),
            vec![
                (t("menu.choice.off").to_owned(), !mouse::keyboard_driving_wanted()),
                (t("menu.choice.on").to_owned(), mouse::keyboard_driving_wanted()),
            ],
            Vec::new(),
        ),
        Some(Item::Text) => (
            t("look.text.label").to_owned(),
            t("look.text.about").to_owned(),
            TEXTS.iter().map(|x| (t(x.1).to_owned(), x.0 == text_size(s).0)).collect(),
            Vec::new(),
        ),
        Some(Item::Heap) => {
            let read = super::extra::heap();
            let mut notes = vec![t("look.heap.admin").to_owned()];
            if read.is_none() {
                notes.push(t("look.heap.unknown").to_owned());
            }
            if let Some(a) = super::extra::asked() {
                notes.push(format!("\t{}", larp_core::i18n::format("look.heap.asked", &[&heap_name(Some(a))])));
            }
            (
                t("look.heap.label").to_owned(),
                t("look.heap.about").to_owned(),
                super::extra::HEAPS.iter().map(|&mb| (heap_name(Some(mb)), read == Some(Some(mb)))).collect(),
                notes,
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let at = super::extra::current(s, i);
            let mut notes = if matches!(o.key, "display_mode" | "graphics_preset" | "depth_of_field" | "mixed_input")
                || o.key.starts_with("panel_")
                || o.store == super::extra::Store::Controls
            {
                Vec::new()
            } else {
                vec![t("look.console.next").to_owned()]
            };
            if super::extra::fixed(i) {
                notes.push(larp_core::i18n::format("look.start.fixed_by", &[&o.first.unwrap_or("")]));
            }
            let label_key = format!("look.start.{}.label", o.key);
            let about_key = format!("look.start.{}.about", o.key);
            let label = larp_core::i18n::lookup(&label_key)
                .unwrap_or_else(|| match o.key {
                    "depth_of_field" => "Depth of field",
                    "mixed_input" => "Mixed input",
                    "scroll_scope_zoom" => "Wheel zooms scopes",
                    _ => t(&label_key),
                })
                .to_owned();
            let about = larp_core::i18n::lookup(&about_key)
                .unwrap_or_else(|| match o.key {
                    "depth_of_field" => "Toggles depth of field blur passes live (LARP_DOF).",
                    "mixed_input" => "Uses controller and keyboard/mouse together; off lets an active controller take over (LARP_MIXED_INPUT).",
                    "scroll_scope_zoom" => "Aiming through a sniper or marksman scope: wheel up zooms in, wheel down zooms out.",
                    _ => t(&about_key),
                })
                .to_owned();
            (
                label,
                about,
                o.values.iter().enumerate().map(|(j, v)| (super::extra::name(v.1).to_owned(), j == at)).collect(),
                notes,
            )
        }
        Some(Item::See) => (
            t("look.see.label").to_owned(),
            t("look.see.about").to_owned(),
            menu::SEES.iter().map(|&v| (format!("{v} %"), v == menu::see(s))).collect(),
            Vec::new(),
        ),
        Some(Item::Console) => {
            let chosen = menu::series_s(s);
            let running = crate::console::current() == crate::console::Console::SeriesS;
            let mut notes = vec![t("look.console.next").to_owned()];
            if menu::console_fixed() {
                notes.push(t("look.console.cli").to_owned());
            }
            notes.push(format!("\t{}", larp_core::i18n::format("menu.status.this_run", &[&console_name(running)])));
            (
                t("look.console.label").to_owned(),
                t("look.console.about").to_owned(),
                vec![(console_words[0].clone(), !chosen), (console_words[1].clone(), chosen)],
                notes,
            )
        }
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            // The default named for whose it is: the game's or the layer's.
            let layer = opt.def.target.layer_default().is_some();
            let short = larp_core::i18n::text(if layer { "menu.value.default" } else { "menu.value.title" });
            let shown = opt.display_text(None);
            let whose = t(if layer { "look.default.layer_name" } else { "look.default.title_name" });
            // "Default (Larp): DLSS ...", the value known after a colon.
            let detail = shown.strip_prefix(short).map(str::trim).and_then(|d| d.strip_prefix('(')).and_then(|d| d.strip_suffix(')'));
            let default_text = match detail {
                Some(d) if !d.is_empty() => format!("{whose}: {d}"),
                _ => whose.to_owned(),
            };
            let mut options = vec![(with_size(s, opt, None, default_text), opt.wanted.is_none())];
            options.extend((0..opt.def.choices.len()).map(|i| (with_size(s, opt, Some(i), opt.display_text(Some(i))), opt.wanted == Some(i))));
            let mut notes = Vec::new();
            if matches!(opt.def.key, "scaling_mode" | "upscaler_mode") {
                let (w, h) = output_size(s);
                notes.push(larp_core::i18n::format("look.res.output", &[&format!("{w} × {h}")]));
                if unused(s, opt) {
                    notes.push(t(if opt.def.key == "scaling_mode" { "look.res.unused_upscaler" } else { "look.res.needs_upscaler" }).to_owned());
                }
            }
            match (&opt.env, opt.def.env) {
                (Some((text, _)), Some(var)) => notes.push(larp_core::i18n::format("menu.effect.env", &[&var, text])),
                _ => {
                    let when = opt.when(s.live);
                    let soon = matches!(when, When::Now | When::Reset);
                    let running = if opt.wanted != opt.running && !soon {
                        larp_core::i18n::format("menu.status.this_run", &[&opt.display_text(opt.running)])
                    } else {
                        super::ours_status(opt.def.target)
                    };
                    // A line after a tab: plain help under the pink note, in white.
                    notes.push(format!("{}\t{running}", super::file::when_localized(when)));
                }
            }
            if opt.env.is_none() {
                // What the first value, the default, is.
                let key = if opt.def.target.layer_default().is_some() { "look.default.layer" } else { "look.default.title" };
                notes.push(format!("	{}", t(key)));
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push(t("menu.status.no_hooks").to_owned());
            }
            (menu::setting_label(opt.def).to_owned(), menu::setting_about(opt.def).to_owned(), options, notes)
        }
        None => (String::new(), String::new(), Vec::new(), Vec::new()),
    };
    if let Some(&Item::Opt(o)) = list.get(at)
        && s.opts[o].def.page == Page::Untested
    {
        notes.push(format!("\t{}", t("menu.page_about.untested")));
    }
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if pending_any => Some(t("look.pending_restart").to_owned()),
        None => None,
    };
    View {
        chinese,
        title: upper(t(if search { "look.search.title" } else { "look.title" }), chinese),
        tabs: tabs.iter().take(tabs.len() - usize::from(search)).map(|t_| upper(t(t_.name), chinese)).collect(),
        tab: if search { usize::MAX } else { tab },
        search: s.menu.look.search.clone(),
        lines,
        picked,
        help_title: upper(&help_title, chinese),
        help_text,
        options,
        choosing: s.menu.look.choosing,
        notes,
        foot_note,
        pad: s.menu.look.pad,
        ask_reset: s.menu.look.ask_reset,
        see: menu::see(s),
        text: text_size(s).2,
        words: Words {
            options: t("look.options").to_owned(),
            buttons: [
                (upper(t("look.foot.reset_all"), chinese), 'Y'),
                (upper(t("look.foot.reset_default"), chinese), 'X'),
                (upper(t("look.foot.switch_tab"), chinese), 'T'),
                (upper(t("look.foot.select"), chinese), 'A'),
                (upper(t("look.foot.back"), chinese), 'B'),
            ],
            reset_title: upper(t("look.reset.title"), chinese),
            reset_text: t("look.reset.text").to_owned(),
            yes: upper(t("look.reset.yes"), chinese),
            no: upper(t("look.reset.no"), chinese),
        },
    }
}

fn opt_of<'a>(s: &'a State, key: &str) -> Option<&'a super::Opt> {
    s.opts.iter().find(|o| o.def.key == key)
}

/// The value an option has in the file (the environment's first), if any.
fn value_of(opt: &super::Opt) -> Option<f64> {
    match &opt.env {
        Some((_, v)) => Some(*v),
        None => opt.wanted.map(|i| opt.def.choices[i].value),
    }
}

/// The output size chosen (at the next start), else the console's default.
fn output_size(s: &State) -> (u32, u32) {
    match opt_of(s, "resolution").and_then(value_of) {
        Some(v) => larp_game::settings::size_of(v),
        None if crate::console::current() == crate::console::Console::SeriesS => (1920, 1080),
        None => (3840, 2160),
    }
}

/// Whether DLSS or FSR upscales (the default is the layer's DLSS or FSR).
fn upscaler_on(s: &State) -> bool {
    opt_of(s, "upscaler").and_then(value_of).is_none_or(|v| v != 0.0)
}

/// Whether the option does nothing as the others stand.
fn unused(s: &State, opt: &super::Opt) -> bool {
    match opt.def.key {
        "scaling_mode" => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        _ => false,
    }
}

/// The render size of a value of the render scale or of the upscaler's mode,
/// after its name: "2/3 · 1280 × 720".
fn with_size(s: &State, opt: &super::Opt, pick: Option<usize>, text: String) -> String {
    let (w, h) = output_size(s);
    let size = match opt.def.key {
        "scaling_mode" => {
            let i = match pick {
                Some(i) => Some(i),
                None => opt.title.map(|v| v as usize),
            };
            i.and_then(|i| opt.def.choices.get(i)).and_then(|c| {
                let (a, b) = c.text.split_once('/')?;
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                Some(((w as f64 * a / b).round() as u32, (h as f64 * a / b).round() as u32))
            })
        }
        "upscaler_mode" => {
            let r = match &opt.env {
                Some((_, v)) => *v,
                None => pick.map_or(0.5, |i| opt.def.choices[i].value),
            };
            let side = |x: u32| (((x as f64 * r) / 16.0).round() as u32 * 16).max(16);
            Some((side(w), side(h)))
        }
        _ => None,
    };
    match size {
        Some((a, b)) => format!("{text} · {a} × {b}"),
        None => text,
    }
}

/// Shows the menu as it stands in the new look, from the next present on.
/// False if it cannot be (the caller shows the classic panel).
pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    // A first painting here, small, tells whether GDI paints at all.
    if paint(&v, 320, 180).is_none() {
        return false;
    }
    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint(&v, w, h)));
    true
}

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

const PLUM_TL: Rgb = (26, 15, 42);
const PLUM_BL: Rgb = (42, 22, 58);
const PLUM_TR: Rgb = (36, 20, 56);
const PLUM_BR: Rgb = (22, 12, 36);
const WHITE: Rgb = (246, 244, 252);
const IVORY: Rgb = (246, 244, 252);
const LILAC: Rgb = (74, 214, 255);
const INK: Rgb = (18, 10, 30);
const PINK: Rgb = (66, 224, 184);
const DIM: Rgb = (164, 150, 184);

const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Verdana";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new(), chinese })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe { CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| larp_core::i18n::char_width(c) > 1);
        let pieces: Vec<String> =
            if cjk { text.chars().map(String::from).collect() } else { text.split_whitespace().map(|w| format!("{w} ")).collect() };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), rgb: Rgb, a: f32, solid: bool, d: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape((cx - r, cy - r, cx + r, cy + r), rgb, 1.0, true, |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape((cx - r - t, cy - r - t, cx + r + t, cy + r + t), rgb, 1.0, true, |px, py| {
            (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0
        });
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r);
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px().chunks_exact(4).map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }]).collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let ink = if picked { INK } else if dim { DIM } else { WHITE };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on { PINK } else if picked { (0xB9, 0xA6, 0xBE) } else { (0x8F, 0x7B, 0x96) };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, IVORY);
            c.text_right(geo.x(855.0), mid, if on { yes_no.0 } else { yes_no.1 }, font, ink);
        }
        Control::Choice => {
            // Layout: the value, its place in the list ("1 / 4"), then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let at = values.iter().position(|v| v == value);
            let mut end = geo.x(855.0);
            if let (Some(i), true) = (at, values.len() > 1) {
                let count = format!("{}  /  {}", i + 1, values.len());
                c.text_right(end, mid, &count, font, ink);
                end -= c.width(&count, font) + geo.s(26.0);
            }
            let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(end, mid, &shown, font, ink);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, px: u32) -> f32 {
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(right - key_w, mid - r, right, mid + r, geo.s(2.0).max(1.0), WHITE, 1.0);
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "SPACE",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

/// LarpSandwich look: the launcher's palette and type, square and editorial.
const L_PANEL: Rgb = (30, 10, 40);
const L_SIDE: Rgb = (22, 8, 32);
const L_PINK: Rgb = (247, 179, 219);
const L_WHITE: Rgb = (250, 248, 252);
const L_INK: Rgb = (20, 8, 28);
const L_DIM: Rgb = (156, 140, 166);
const L_FAINT: Rgb = (118, 104, 128);
const L_BODY: &str = "Bahnschrift";
const L_HEAD: &str = "Bahnschrift SemiBold";

/// Text drawn letter by letter with `track` extra (reference) pixels between letters; its width.
fn tracked(c: &mut Canvas, x: f32, mid: f32, text: &str, font: Font, rgb: Rgb, track: f32) -> f32 {
    let mut at = x;
    for ch in text.chars() {
        let s = ch.to_string();
        c.text(at, mid, &s, font, rgb);
        at += c.width(&s, font) + track;
    }
    (at - x - track).max(0.0)
}

fn tracked_width(c: &mut Canvas, text: &str, font: Font, track: f32) -> f32 {
    let n = text.chars().count();
    text.chars().map(|ch| c.width(&ch.to_string(), font)).sum::<f32>() + track * n.saturating_sub(1) as f32
}

/// A key in a box, its middle at `mid`, starting at `x`. Its width.
fn key_box(c: &mut Canvas, geo: Geo, x: f32, mid: f32, key: &str) -> f32 {
    let font = (L_HEAD, geo.px(17.0), 400);
    let kw = c.width(key, font);
    let (bw, bh) = ((kw + geo.s(16.0)).max(geo.s(30.0)), geo.s(26.0));
    let line = geo.s(1.5).max(1.0);
    c.outline(x, mid - bh / 2.0, x + bw, mid + bh / 2.0, line, L_WHITE, 0.55);
    c.text(x + (bw - kw) / 2.0, mid, key, font, L_WHITE);
    bw
}

/// The picture of `v` for an output `w` x `h`: a panel in the middle of a 1920 x 1080 reference
/// (the rest left see-through), tabs on one line, the list on the left and the help on the right.
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text: v.text };
    // The panel and its columns (reference pixels).
    let (px0, px1, py0, py1): (f32, f32, f32, f32) = (230.0, 1690.0, 100.0, 980.0);
    let alpha = (255.0 * (1.0 - f32::from(v.see) / 100.0)).round().clamp(1.0, 255.0) as u8;
    {
        // Everything see-through (alpha 1: 0 reads as solid where GDI wrote letters), then the panel.
        let px = c.px();
        for p in px.chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 0, 0, 1]);
        }
        let (x0, x1) = (geo.x(px0).max(0.0) as usize, (geo.x(px1).ceil() as usize).min(w as usize));
        let (y0, y1) = (geo.y(py0).max(0.0) as usize, (geo.y(py1).ceil() as usize).min(h as usize));
        let side = geo.x(px0 + 1000.0) as usize;
        let (tb1, foot0) = (geo.y(py0 + 194.0) as usize, geo.y(py1 - 62.0) as usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let col = if x >= side && y > tb1 && y < foot0 { L_SIDE } else { L_PANEL };
                let i = (y * w as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
            }
        }
    }
    let line = geo.s(1.0).max(1.0);
    // The pink stripe down the left edge.
    c.rect(geo.x(px0), geo.y(py0), geo.x(px0 + 4.0), geo.y(py1), L_PINK, 1.0, true);

    // Header: the brand, the tab's name large, the search field at the right.
    let (cx0, cx1) = (px0 + 46.0, px1 - 46.0);
    let brand = (L_HEAD, geo.px(17.0), 400);
    tracked(&mut c, geo.x(cx0), geo.y(py0 + 42.0), "LARPSANDWICH", brand, L_PINK, geo.s(4.5));
    let title = v.tabs.get(v.tab).cloned().unwrap_or_else(|| v.title.clone());
    let title_font = (L_HEAD, geo.px(50.0), 400);
    tracked(&mut c, geo.x(cx0), geo.y(py0 + 86.0), &title, title_font, L_WHITE, geo.s(1.5));
    {
        let sf = (L_BODY, geo.px(19.0), 400);
        let sx0 = geo.x(cx1 - 330.0);
        match &v.search {
            Some(q) => {
                let shown = if q.is_empty() { upper(t("look.search.typing"), v.chinese) } else { q.to_uppercase() };
                let ink = if q.is_empty() { L_FAINT } else { L_WHITE };
                let fit = c.fitted(&shown, sf, geo.s(310.0));
                let wd = tracked(&mut c, sx0, geo.y(py0 + 92.0), &fit, sf, ink, geo.s(2.0));
                // The caret after what was typed.
                let caret_x = if q.is_empty() { sx0 } else { sx0 + wd + geo.s(4.0) };
                c.rect(caret_x, geo.y(py0 + 80.0), caret_x + geo.s(2.0).max(1.0), geo.y(py0 + 104.0), L_PINK, 1.0, true);
                c.rect(sx0, geo.y(py0 + 108.0), geo.x(cx1), geo.y(py0 + 108.0) + geo.s(2.0).max(1.0), L_PINK, 1.0, true);
            }
            None => {
                tracked(&mut c, sx0, geo.y(py0 + 92.0), &upper(t("look.search.placeholder"), v.chinese), sf, L_FAINT, geo.s(2.0));
                c.rect(sx0, geo.y(py0 + 108.0), geo.x(cx1), geo.y(py0 + 108.0) + line, L_WHITE, 0.32, true);
            }
        }
    }

    // The tab bar: Q and E boxes at the ends, every tab on one line, spread evenly between them.
    let (tb0, tb1) = (py0 + 140.0, py0 + 194.0);
    let tmid = geo.y((tb0 + tb1) / 2.0);
    c.rect(geo.x(px0 + 4.0), geo.y(tb0), geo.x(px1), geo.y(tb0) + line, L_WHITE, 0.14, true);
    c.rect(geo.x(px0 + 4.0), geo.y(tb1) - line, geo.x(px1), geo.y(tb1), L_WHITE, 0.14, true);
    let (key_l, key_r) = if v.pad { ("LB", "RB") } else { ("Q", "E") };
    let lw = key_box(&mut c, geo, geo.x(cx0), tmid, key_l);
    let rw = {
        let font = (L_HEAD, geo.px(17.0), 400);
        (c.width(key_r, font) + geo.s(16.0)).max(geo.s(30.0))
    };
    key_box(&mut c, geo, geo.x(cx1) - rw, tmid, key_r);
    let (room0, room1) = (geo.x(cx0) + lw + geo.s(18.0), geo.x(cx1) - rw - geo.s(18.0));
    let room = room1 - room0;
    // Fit: shrink the padding, then the letters, until the names fit with some space between.
    let mut size = 19.0;
    let mut pad = 16.0;
    let mut widths: Vec<f32>;
    loop {
        let f = (L_HEAD, geo.px(size), 400);
        widths = v.tabs.iter().map(|n| tracked_width(&mut c, n, f, geo.s(1.5)) + geo.s(2.0 * pad)).collect();
        let total: f32 = widths.iter().sum();
        if total <= room || size <= 12.0 {
            break;
        }
        if pad > 8.0 {
            pad -= 2.0;
        } else {
            size -= 1.0;
        }
    }
    let tab_font = (L_HEAD, geo.px(size), 400);
    let total: f32 = widths.iter().sum();
    let gap = if v.tabs.len() > 1 { ((room - total) / (v.tabs.len() - 1) as f32).max(0.0) } else { 0.0 };
    let mut x = room0;
    for (i, name) in v.tabs.iter().enumerate() {
        let active = i == v.tab;
        if active {
            c.rect(x, geo.y(tb0) + line, x + widths[i], geo.y(tb1) - line, L_WHITE, 1.0, true);
        }
        let tw = tracked_width(&mut c, name, tab_font, geo.s(1.5));
        tracked(&mut c, x + (widths[i] - tw) / 2.0, tmid, name, tab_font, if active { L_INK } else { L_DIM }, geo.s(1.5));
        x += widths[i] + gap;
    }

    // The list: numbered section headings and rows; it scrolls to keep the row picked in sight.
    let (lx0, lx1) = (cx0, px0 + 978.0);
    let (top, bottom) = (tb1 + 22.0, py1 - 84.0);
    let (row_h, head_h, head_gap) = (52.0, 44.0, 16.0);
    let mut ys: Vec<(f32, f32)> = Vec::with_capacity(v.lines.len());
    let mut y = top;
    for (i, l) in v.lines.iter().enumerate() {
        let hgt = if matches!(l, Line::Heading(_)) {
            if i > 0 {
                y += head_gap;
            }
            head_h
        } else {
            row_h
        };
        ys.push((y, y + hgt));
        y += hgt;
    }
    let content_end = y;
    let mut scroll: f32 = 0.0;
    if let Some(&(_, end)) = ys.get(v.picked) {
        let at = v.picked;
        let first = if at > 0 && matches!(v.lines[at - 1], Line::Heading(_)) { at - 1 } else { at };
        if end > bottom {
            scroll = end - bottom;
        }
        if ys[first].0 - scroll < top {
            scroll = ys[first].0 - top;
        }
    }
    scroll = scroll.clamp(0.0, (content_end - bottom).max(0.0));
    let label_font = (L_BODY, geo.px(23.0), 400);
    let value_font = (L_HEAD, geo.px(21.0), 400);
    let count_font = (L_BODY, geo.px(19.0), 400);
    let head_font = (L_HEAD, geo.px(16.0), 400);
    let (on_word, off_word) = (upper(t("menu.choice.on"), v.chinese), upper(t("menu.choice.off"), v.chinese));
    let mut counter = (0, 0);
    let mut section = 0;
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        if matches!(l, Line::Heading(_)) {
            section += 1;
        } else {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        if matches!(l, Line::Heading(_)) && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5) {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => {
                let text = format!("{section:02}  {title}");
                tracked(&mut c, geo.x(lx0 + 14.0), geo.y(y1 - 14.0), &text, head_font, L_FAINT, geo.s(2.5));
            }
            Line::Row { label, value, values, control, dim, pending } => {
                let picked = i == v.picked;
                let ink = if picked { L_INK } else if *dim { L_DIM } else { L_WHITE };
                if picked {
                    c.rect(geo.x(lx0), geo.y(y0 + 1.0), geo.x(lx1), geo.y(y1 - 1.0), L_WHITE, 1.0, true);
                } else {
                    c.rect(geo.x(lx0), geo.y(y1) - line, geo.x(lx1), geo.y(y1), L_WHITE, 0.07, true);
                }
                if *pending {
                    c.rect(geo.x(lx0 + 3.0), mid - geo.s(3.0), geo.x(lx0 + 9.0), mid + geo.s(3.0), L_PINK, 1.0, true);
                }
                // The place in the list at the far right, the value before it, the label at the left.
                let count_end = geo.x(lx1 - 14.0);
                let (shown, count) = match control {
                    Control::Switch(on) => (if *on { on_word.clone() } else { off_word.clone() }, None),
                    Control::Choice => {
                        let at = values.iter().position(|x| x == value);
                        // The game's own value reads "title (x)": shown as "DEFAULT (X)".
                        let up = upper(value, v.chinese);
                        let up = match up.strip_prefix("TITLE") {
                            Some(rest) if rest.is_empty() || rest.starts_with(' ') => format!("DEFAULT{rest}"),
                            _ => up,
                        };
                        // A default with a long explanation in brackets reads just "DEFAULT".
                        let up = if up.starts_with("DEFAULT (") && up.chars().count() > 24 { "DEFAULT".to_owned() } else { up };
                        (up, at.filter(|_| values.len() > 1).map(|a| format!("{}/{}", a + 1, values.len())))
                    }
                };
                if let Some(cnt) = &count {
                    c.text_right(count_end, mid, cnt, count_font, if picked { L_INK } else { L_FAINT });
                }
                let value_end = count_end - geo.s(74.0);
                let label = c.fitted(label, label_font, geo.s(470.0));
                c.text(geo.x(lx0 + 16.0), mid, &label, label_font, ink);
                let label_end = geo.x(lx0 + 16.0) + c.width(&label, label_font);
                let shown = c.fitted(&shown, value_font, (value_end - label_end - geo.s(30.0)).clamp(geo.s(120.0), geo.s(380.0)));
                c.text_right(value_end, mid, &shown, value_font, ink);
            }
        }
    }
    if v.lines.is_empty() {
        let msg = if v.search.as_deref().is_some_and(|q| !q.trim().is_empty()) { "look.search.none" } else { "look.search.typing" };
        c.text(geo.x(lx0 + 16.0), geo.y(top + 30.0), t(msg), label_font, L_DIM);
    }
    // More above or below: a thin bar beside the list, as long as the part shown.
    let total_h = content_end - top;
    if total_h > bottom - top + 0.5 {
        let shown = (bottom - top) / total_h;
        let t0 = top + (bottom - top) * (scroll / total_h);
        let t1 = (t0 + (bottom - top) * shown).min(bottom);
        c.rect(geo.x(lx1 + 8.0), geo.y(t0), geo.x(lx1 + 11.0), geo.y(t1), L_WHITE, 0.3, true);
    }

    // The help on the right: title, a pink rule, the text, the values to choose from, notes.
    let (hx0, hx1) = (px0 + 1028.0, cx1);
    let side_line = geo.x(px0 + 1000.0);
    c.rect(side_line, geo.y(tb1), side_line + line, geo.y(py1 - 62.0), L_WHITE, 0.12, true);
    let help_title_font = (L_HEAD, geo.px(26.0), 400);
    let help_font = (L_BODY, geo.px(20.0), 400);
    let help_strong = (L_HEAD, geo.px(20.0), 400);
    let mut hy = top + 22.0;
    for l in c.wrap(&v.help_title, help_title_font, geo.s(hx1 - hx0)) {
        tracked(&mut c, geo.x(hx0), geo.y(hy), &l, help_title_font, L_WHITE, geo.s(1.0));
        hy += 34.0;
    }
    c.rect(geo.x(hx0), geo.y(hy - 8.0), geo.x(hx1), geo.y(hy - 8.0) + geo.s(2.5).max(1.0), L_PINK, 1.0, true);
    hy += 28.0;
    let step = 31.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)) {
        if hy > bottom - 10.0 {
            break;
        }
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, (226, 220, 232));
        hy += step;
    }
    if v.options.len() > 1 {
        hy += 14.0;
        tracked(&mut c, geo.x(hx0), geo.y(hy), &upper(&v.words.options, v.chinese), head_font, L_FAINT, geo.s(2.5));
        hy += 34.0;
        // A long list (DLSS 5's 0 - 100 %) shows a window around the choice in focus (the cursor's
        // while choosing, else the current one), with "..." where it is cut, so it never runs off.
        let room = (((bottom - 10.0 - hy) / 34.0).floor().max(3.0) as usize).min(11);
        let (first, last) = list_window(v.options.len(), room, v.choosing.or_else(|| v.options.iter().position(|o| o.1)).unwrap_or(0));
        for (n, (o, current)) in v.options.iter().enumerate() {
            if n < first || n > last {
                continue;
            }
            if (n == first && first > 0) || (n == last && last + 1 < v.options.len()) {
                c.text(geo.x(hx0 + 12.0), geo.y(hy), "...", help_font, L_FAINT);
                hy += 34.0;
                continue;
            }
            if v.choosing == Some(n) {
                c.rect(geo.x(hx0), geo.y(hy - 16.0), geo.x(hx1), geo.y(hy + 16.0), L_WHITE, 1.0, true);
            }
            let ink = if v.choosing == Some(n) { L_INK } else if *current { L_PINK } else { L_WHITE };
            let mut shown = o.clone();
            if let Some(first) = shown.chars().next().filter(char::is_ascii_lowercase) {
                shown.replace_range(..first.len_utf8(), &first.to_ascii_uppercase().to_string());
            }
            let f = if *current { help_strong } else { help_font };
            let shown = c.fitted(&shown, f, geo.s(hx1 - hx0 - 24.0));
            c.text(geo.x(hx0 + 12.0), geo.y(hy), &shown, f, ink);
            hy += 34.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 14.0;
        for note in &v.notes {
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink) in [(warn, L_PINK), (plain, L_WHITE)] {
                for l in c.wrap(part, help_font, geo.s(hx1 - hx0)) {
                    if hy > bottom - 10.0 {
                        break;
                    }
                    c.text(geo.x(hx0), geo.y(hy), &l, help_font, ink);
                    hy += step;
                }
            }
        }
    }

    // The foot: a rule, the keys at the left with their words, the place in the list at the right.
    let foot_rule = py1 - 62.0;
    c.rect(geo.x(px0 + 4.0), geo.y(foot_rule), geo.x(px1), geo.y(foot_rule) + line, L_WHITE, 0.14, true);
    let foot_mid = geo.y(py1 - 31.0);
    let foot_font = (L_HEAD, geo.px(16.0), 400);
    let key_name = |key: char, pad: bool| -> String {
        if pad {
            match key {
                'T' => "LB / RB".into(),
                k => k.to_string(),
            }
        } else {
            match key {
                'T' => "Q / E".into(),
                'A' => "ENTER".into(),
                'X' => "SPACE".into(),
                'Y' => "F".into(),
                _ => "ESC".into(),
            }
        }
    };
    let mut fx = geo.x(cx0);
    let order = [('T', 2usize), ('A', 3), ('X', 1), ('Y', 0), ('B', 4)];
    for (_, idx) in order {
        let (word, key) = &v.words.buttons[idx];
        fx += key_box(&mut c, geo, fx, foot_mid, &key_name(*key, v.pad)) + geo.s(9.0);
        fx += tracked(&mut c, fx, foot_mid, &upper(word, v.chinese), foot_font, (214, 206, 222), geo.s(1.5)) + geo.s(26.0);
    }
    if !v.pad {
        fx += key_box(&mut c, geo, fx, foot_mid, "/") + geo.s(9.0);
        tracked(&mut c, fx, foot_mid, &upper(t("look.search.title"), v.chinese), foot_font, (214, 206, 222), geo.s(1.5));
    }
    if counter.0 > 0 {
        let txt = format!("{} / {}", counter.0, counter.1);
        c.text_right(geo.x(cx1), foot_mid, &txt, count_font, L_FAINT);
    }
    if let Some(note) = &v.foot_note {
        let f = (L_BODY, geo.px(19.0), 400);
        let note = c.fitted(note, f, geo.s(lx1 - lx0));
        c.text(geo.x(lx0), geo.y(foot_rule - 14.0), &note, f, L_PINK);
    }

    // Reset the tab? Over the whole panel.
    if v.ask_reset {
        c.rect(geo.x(px0 + 4.0), geo.y(py0), geo.x(px1), geo.y(py1), L_SIDE, 1.0, true);
        let big = (L_HEAD, geo.px(54.0), 400);
        let mut yy = 400.0;
        for l in c.wrap(&upper(&v.words.reset_title, v.chinese), big, geo.s(900.0)) {
            c.text(geo.x(cx0 + 60.0), geo.y(yy), &l, big, L_WHITE);
            yy += 62.0;
        }
        c.rect(geo.x(cx0 + 60.0), geo.y(yy - 20.0), geo.x(cx0 + 520.0), geo.y(yy - 20.0) + geo.s(2.5).max(1.0), L_PINK, 1.0, true);
        let mut ty = yy + 20.0;
        for l in c.wrap(&v.words.reset_text, help_font, geo.s(720.0)) {
            c.text(geo.x(cx0 + 60.0), geo.y(ty), &l, help_font, L_WHITE);
            ty += step;
        }
        let mut fx = geo.x(cx0);
        for (word, key) in [(&v.words.yes, 'A'), (&v.words.no, 'B')] {
            fx += key_box(&mut c, geo, fx, foot_mid, &key_name(key, v.pad)) + geo.s(9.0);
            fx += tracked(&mut c, fx, foot_mid, &upper(word, v.chinese), foot_font, L_WHITE, geo.s(1.5)) + geo.s(26.0);
        }
    }
    Some((w, h, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_choice_lists_keep_the_focus_visible() {
        for len in [5usize, 12, 102] {
            for focus in 0..len {
                let (f, l) = super::list_window(len, 9, focus);
                assert!(l < len && l - f + 1 <= 9.max(len.min(9)));
                assert!(focus >= f && focus <= l, "focus {focus} in {f}..={l} of {len}");
                if len > 9 {
                    assert!(!(f > 0 && focus == f) && !(l + 1 < len && focus == l), "focus {focus} on a ... row");
                }
            }
        }
    }

    #[test]
    fn untested_tabs() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("tex_lod_scale_hd"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn f10_selects_ultrawide_output_size_for_next_start() {
        let mut state = super::super::MenuProbe::new().0;
        let resolution = state.opts.iter().position(|opt| opt.def.key == "resolution").unwrap();
        let (tab, row) = tabs(&state)
            .iter()
            .enumerate()
            .find_map(|(tab, section)| {
                rows(section).iter().position(|item| *item == Item::Opt(resolution)).map(|row| (tab, row))
            })
            .expect("resolution row in F10");
        state.menu.look.tab = tab;
        state.menu.look.row.resize(tab + 1, 0);
        state.menu.look.row[tab] = row;

        let choice = state.opts[resolution].def.choices.iter().position(|c| c.text == "5120x2160")
            .expect("5120x2160 choice in F10");
        struct TempDir(std::path::PathBuf);

        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let dir = std::env::temp_dir().join(format!("larp-f10-resolution-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let dir = TempDir(dir);
        state.path = dir.0.join("settings.ini");

        act_on(&mut state, CONFIRM);
        assert_eq!(state.menu.look.choosing, Some(0));
        for _ in 0..=choice {
            act_on(&mut state, DOWN);
        }
        act_on(&mut state, CONFIRM);
        let saved = std::fs::read_to_string(&state.path).unwrap();

        let opt = &state.opts[resolution];
        assert_eq!(opt.display_text(opt.wanted), "5120x2160");
        assert_eq!(opt.running, None);
        assert!(matches!(opt.when(state.live), When::Start(_)));
        assert!(saved.lines().any(|line| line == "resolution = 5120x2160"));
    }

    #[test]
    fn controls_tab_includes_keyboard_driving_toggle() {
        let controls = LAYOUT
            .iter()
            .find(|(tab, _)| *tab == "look.tab.controls")
            .expect("controls tab");
        assert!(
            controls
                .1
                .iter()
                .any(|(_, items)| items.contains(&"*keyboard_driving"))
        );
    }

    fn sample(ask_reset: bool) -> View {
        let row = |label: &str, control| Line::Row {
            label: label.into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        };
        View {
            chinese: false,
            search: None,
            title: "LARP SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines: vec![Line::Heading("H".into()), row("one", Control::Choice), row("two", Control::Switch(true))],
            picked: 1,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ask_reset,
            see: 20,
            text: 1.0,
            words: Words {
                options: "Options".into(),
                buttons: [('Y', "RESET ALL"), ('X', "RESET"), ('T', "TAB"), ('A', "SELECT"), ('B', "BACK")].map(|(k, w)| (w.to_owned(), k)),
                reset_title: "RESET?".into(),
                reset_text: "text".into(),
                yes: "YES".into(),
                no: "NO".into(),
            },
        }
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // The background is see-through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().any(|p| p[3] == 204));
    }

    /// The real menu (every option, the real tabs) as pictures `LARP_MENU_SHOT_DIR/tab<N>.ppm`,
    /// one a tab, for visual inspection.
    #[test]
    #[ignore = "writes pictures; run with LARP_MENU_SHOT_DIR"]
    fn look_pictures_real() {
        let Some(dir) = std::env::var_os("LARP_MENU_SHOT_DIR") else { return };
        let mut state = super::super::MenuProbe::new().0;
        let n = tabs(&state).len();
        for tab in 0..n {
            state.menu.look.tab = tab;
            state.menu.look.row.resize(n, 0);
            state.menu.look.row[tab] = 1;
            let (w, h, px) = paint(&view(&state), 1920, 1080).unwrap();
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for p in px {
                // Over a mid-grey game picture, by the pixel's alpha.
                let a = f32::from(p[3]) / 255.0;
                for ch in &p[..3] {
                    ppm.push((f32::from(*ch) * a + 70.0 * (1.0 - a)).round() as u8);
                }
            }
            std::fs::write(std::path::Path::new(&dir).join(format!("tab{tab}.ppm")), ppm).unwrap();
        }
        // The search, typed "shadow".
        state.menu.look.search = Some("shadow".into());
        state.menu.look.row.resize(n + 1, 0);
        let (w, h, px) = paint(&view(&state), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            let a = f32::from(p[3]) / 255.0;
            for ch in &p[..3] {
                ppm.push((f32::from(*ch) * a + 70.0 * (1.0 - a)).round() as u8);
            }
        }
        std::fs::write(std::path::Path::new(&dir).join("search.ppm"), ppm).unwrap();
    }

    #[test]
    fn search_opens_types_filters_and_closes() {
        let mut state = super::super::MenuProbe::new().0;
        assert!(search_keys(&mut state, &[0xBF]), "/ opens the search");
        assert_eq!(state.menu.look.search.as_deref(), Some(""));
        let mut held = Vec::new();
        for ch in "shadow".bytes() {
            held.clear();
            search_keys(&mut state, &held);
            held.push(ch.to_ascii_uppercase());
            assert!(search_keys(&mut state, &held));
        }
        assert_eq!(state.menu.look.search.as_deref(), Some("shadow"));
        let all = tabs(&state);
        let found = rows(all.last().unwrap());
        assert!(!found.is_empty(), "shadow settings found");
        assert!(found.iter().all(|i| item_label(&state, i).unwrap().to_lowercase().contains("shadow")));
        search_keys(&mut state, &[]);
        assert!(search_keys(&mut state, &[0x1B]), "Esc closes the search");
        assert!(state.menu.look.search.is_none());
    }

    /// A picture of the look in `LARP_MENU_SHOT` (a .ppm file) for visual inspection.
    #[test]
    #[ignore = "writes a picture; run with LARP_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("LARP_MENU_SHOT") else { return };
        let (w, h, px) = paint(&sample(false), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            ppm.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, ppm).unwrap();
    }
}
