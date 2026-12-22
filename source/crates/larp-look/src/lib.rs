//! (local) The look of the Dear ImGui interface, the player's to change: every colour, the rounding,
//! the opacity and the font, kept in a text file beside the settings (`imgui_style.ini`). Shared by the
//! menu in the game (`larp-gpu`'s `overlay::dear`) and the launcher (`apps/launcher`).

use std::path::{Path, PathBuf};

use imgui::{StyleColor, Ui};

/// The looks on offer, each a start for the player's own: this interface's six and Dear ImGui's three.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Vice,
    Ember,
    Nord,
    Terminal,
    Crimson,
    Mono,
    Dark,
    Classic,
    Light,
}

/// One of this interface's own looks: a handful of colours every part's colour is mixed from, and
/// its shape.
struct Theme {
    /// The window, a field or button at rest, the text.
    bg: [f32; 3],
    frame: [f32; 3],
    text: [f32; 3],
    /// What is hovered, pressed, picked; and the marks (check, slider, graph).
    accent: [f32; 3],
    mark: [f32; 3],
    /// Window, frame, grab and tab rounding; whether windows and frames have a border.
    rounding: [f32; 4],
    borders: [bool; 2],
}

const fn theme(bg: [f32; 3], frame: [f32; 3], text: [f32; 3], accent: [f32; 3], mark: [f32; 3], rounding: [f32; 4], borders: [bool; 2]) -> Theme {
    Theme { bg, frame, text, accent, mark, rounding, borders }
}

/// Night over the bay: indigo, hot pink and cyan.
const VICE: Theme = theme([0.055, 0.043, 0.105], [0.125, 0.098, 0.215], [0.96, 0.93, 1.0], [1.0, 0.18, 0.53], [0.10, 0.89, 1.0], [6.0, 4.0, 4.0, 4.0], [true, false]);
/// Coals: near black and orange.
const EMBER: Theme = theme([0.070, 0.058, 0.052], [0.160, 0.128, 0.108], [1.0, 0.95, 0.90], [1.0, 0.45, 0.10], [1.0, 0.76, 0.26], [3.0, 3.0, 3.0, 3.0], [true, false]);
/// Polar night: slate and frost blue.
const NORD: Theme = theme([0.180, 0.204, 0.251], [0.231, 0.259, 0.322], [0.925, 0.937, 0.957], [0.533, 0.753, 0.816], [0.639, 0.745, 0.549], [4.0, 4.0, 4.0, 4.0], [false, false]);
/// A green phosphor screen, square.
const TERMINAL: Theme = theme([0.020, 0.032, 0.022], [0.050, 0.105, 0.058], [0.74, 1.0, 0.78], [0.18, 0.86, 0.34], [0.78, 1.0, 0.32], [0.0, 0.0, 0.0, 0.0], [true, true]);
/// Charcoal and red, square: the look of the old game overlays.
const CRIMSON: Theme = theme([0.078, 0.078, 0.088], [0.150, 0.150, 0.168], [0.94, 0.94, 0.95], [0.86, 0.12, 0.18], [0.96, 0.96, 0.96], [0.0, 0.0, 0.0, 0.0], [true, true]);
/// Greys only.
const MONO: Theme = theme([0.098, 0.098, 0.098], [0.180, 0.180, 0.180], [0.92, 0.92, 0.92], [0.62, 0.62, 0.62], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0, 2.0], [true, false]);

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

impl Theme {
    /// Every colour of Dear ImGui's, mixed from the theme's five.
    fn colors(&self) -> Vec<[f32; 4]> {
        // Dear ImGui's dark set first: a colour this table does not name keeps a sane value.
        let mut colors = Base::Dark.colors();
        let a = |c: [f32; 3], alpha: f32| [c[0], c[1], c[2], alpha];
        let (bg, frame, text, accent, mark) = (self.bg, self.frame, self.text, self.accent, self.mark);
        let dark = mix(bg, [0.0; 3], 0.35);
        let edge = mix(frame, accent, 0.45);
        use StyleColor as C;
        let table = [
            (C::Text, a(text, 1.0)),
            (C::TextDisabled, a(mix(text, bg, 0.5), 1.0)),
            (C::WindowBg, a(bg, 0.96)),
            (C::ChildBg, [0.0; 4]),
            (C::PopupBg, a(mix(bg, frame, 0.4), 0.98)),
            (C::Border, a(edge, 0.55)),
            (C::BorderShadow, [0.0; 4]),
            (C::FrameBg, a(frame, 0.92)),
            (C::FrameBgHovered, a(mix(frame, accent, 0.25), 1.0)),
            (C::FrameBgActive, a(mix(frame, accent, 0.45), 1.0)),
            (C::TitleBg, a(dark, 1.0)),
            (C::TitleBgActive, a(mix(bg, accent, 0.50), 1.0)),
            (C::TitleBgCollapsed, a(dark, 0.6)),
            (C::MenuBarBg, a(frame, 1.0)),
            (C::ScrollbarBg, a(dark, 0.5)),
            (C::ScrollbarGrab, a(mix(frame, text, 0.25), 1.0)),
            (C::ScrollbarGrabHovered, a(mix(frame, accent, 0.6), 1.0)),
            (C::ScrollbarGrabActive, a(accent, 1.0)),
            (C::CheckMark, a(mark, 1.0)),
            (C::SliderGrab, a(accent, 1.0)),
            (C::SliderGrabActive, a(mark, 1.0)),
            (C::Button, a(mix(frame, accent, 0.35), 1.0)),
            (C::ButtonHovered, a(mix(frame, accent, 0.70), 1.0)),
            (C::ButtonActive, a(accent, 1.0)),
            (C::Header, a(mix(frame, accent, 0.30), 1.0)),
            (C::HeaderHovered, a(mix(frame, accent, 0.55), 1.0)),
            (C::HeaderActive, a(mix(frame, accent, 0.80), 1.0)),
            (C::Separator, a(edge, 0.55)),
            (C::SeparatorHovered, a(accent, 0.8)),
            (C::SeparatorActive, a(accent, 1.0)),
            (C::ResizeGrip, a(accent, 0.25)),
            (C::ResizeGripHovered, a(accent, 0.65)),
            (C::ResizeGripActive, a(accent, 0.95)),
            (C::Tab, a(mix(frame, accent, 0.20), 1.0)),
            (C::TabHovered, a(mix(frame, accent, 0.70), 1.0)),
            (C::TabActive, a(mix(frame, accent, 0.55), 1.0)),
            (C::TabUnfocused, a(frame, 1.0)),
            (C::TabUnfocusedActive, a(mix(frame, accent, 0.30), 1.0)),
            (C::PlotLines, a(mark, 1.0)),
            (C::PlotLinesHovered, a(accent, 1.0)),
            (C::PlotHistogram, a(mark, 1.0)),
            (C::PlotHistogramHovered, a(accent, 1.0)),
            (C::TextSelectedBg, a(accent, 0.35)),
            (C::DragDropTarget, a(mark, 0.9)),
            (C::NavHighlight, a(mark, 1.0)),
            (C::NavWindowingHighlight, [1.0, 1.0, 1.0, 0.7]),
            (C::NavWindowingDimBg, [0.0, 0.0, 0.0, 0.4]),
            (C::ModalWindowDimBg, [0.0, 0.0, 0.0, 0.5]),
        ];
        for (color, value) in table {
            if let Some(slot) = colors.get_mut(color as usize) {
                *slot = value;
            }
        }
        colors
    }
}

impl Base {
    /// Each with its word in the file and its name in the list.
    const ALL: [(Base, &'static str, &'static str); 9] = [
        (Base::Vice, "vice", "Vice"),
        (Base::Ember, "ember", "Ember"),
        (Base::Nord, "nord", "Nord"),
        (Base::Terminal, "terminal", "Terminal"),
        (Base::Crimson, "crimson", "Crimson"),
        (Base::Mono, "mono", "Mono"),
        (Base::Dark, "dark", "ImGui Dark"),
        (Base::Classic, "classic", "ImGui Classic"),
        (Base::Light, "light", "ImGui Light"),
    ];

    fn word(self) -> &'static str {
        Self::ALL.iter().find(|b| b.0 == self).map_or("dark", |b| b.1)
    }

    fn theme(self) -> Option<&'static Theme> {
        Some(match self {
            Base::Vice => &VICE,
            Base::Ember => &EMBER,
            Base::Nord => &NORD,
            Base::Terminal => &TERMINAL,
            Base::Crimson => &CRIMSON,
            Base::Mono => &MONO,
            Base::Dark | Base::Classic | Base::Light => return None,
        })
    }

    fn colors(self) -> Vec<[f32; 4]> {
        if let Some(theme) = self.theme() {
            return theme.colors();
        }
        // SAFETY: Dear ImGui's style is plain numbers; the three calls below write its colours only.
        let mut style: imgui::Style = unsafe { std::mem::zeroed() };
        match self {
            Base::Classic => style.use_classic_colors(),
            Base::Light => style.use_light_colors(),
            _ => style.use_dark_colors(),
        };
        style.colors.to_vec()
    }

    /// The look as the base gives it: its colours and shape, with Dear ImGui's own font.
    fn look(self) -> Look {
        let (rounding, borders) = self.theme().map_or(([0.0, 0.0, 0.0, 4.0], [true, false]), |t| (t.rounding, t.borders));
        Look {
            base: self,
            colors: self.colors(),
            alpha: 1.0,
            window_rounding: rounding[0],
            frame_rounding: rounding[1],
            grab_rounding: rounding[2],
            tab_rounding: rounding[3],
            scrollbar_rounding: if rounding[0] == 0.0 && self.theme().is_some() { 0.0 } else { 9.0 },
            window_border: borders[0],
            frame_border: borders[1],
            font: 0,
            font_px: 13.0,
        }
    }
}

/// The fonts offered: Dear ImGui's own bitmap font and a few of Windows'.
pub const FONTS: [(&str, &str, &str); 6] = [
    ("proggy", "ProggyClean", ""),
    ("segoe", "Segoe UI", "segoeui.ttf"),
    ("consolas", "Consolas", "consola.ttf"),
    ("tahoma", "Tahoma", "tahoma.ttf"),
    ("verdana", "Verdana", "verdana.ttf"),
    ("bahnschrift", "Bahnschrift", "bahnschrift.ttf"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub base: Base,
    pub colors: Vec<[f32; 4]>,
    pub alpha: f32,
    pub window_rounding: f32,
    pub frame_rounding: f32,
    pub grab_rounding: f32,
    pub tab_rounding: f32,
    pub scrollbar_rounding: f32,
    pub window_border: bool,
    pub frame_border: bool,
    /// An index into [`FONTS`], and the size in pixels at a 1080-line picture (0: by the font).
    pub font: usize,
    pub font_px: f32,
}

impl Default for Look {
    /// Vice: the look this interface starts with.
    fn default() -> Self {
        Base::Vice.look()
    }
}

impl Look {
    /// The font's file as Windows has it, none for Dear ImGui's own bitmap font (or when it is not there).
    pub fn font_file(font: usize) -> Option<Vec<u8>> {
        let file = FONTS.get(font)?.2;
        if file.is_empty() { None } else { Self::font_named(file) }
    }

    /// A font file of Windows.
    pub fn font_named(file: &str) -> Option<Vec<u8>> {
        let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        std::fs::read(PathBuf::from(windows).join("Fonts").join(file)).ok()
    }

    /// What decides the font atlas: the font and its size in pixels for a picture `height` lines high.
    pub fn font_key(&self, height: u32) -> (usize, u32) {
        let scale = (height as f32 / 1080.0).max(0.5);
        // The bitmap font only at whole multiples of its 13 pixels' share of the picture.
        let px = if self.font == 0 { (self.font_px * scale / 13.0).round().max(1.0) * 13.0 } else { (self.font_px * scale).round().max(8.0) };
        (self.font.min(FONTS.len() - 1), px as u32)
    }

    pub fn apply(&self, style: &mut imgui::Style) {
        for (i, c) in self.colors.iter().enumerate().take(style.colors.len()) {
            style.colors[i] = *c;
        }
        style.alpha = self.alpha.clamp(0.2, 1.0);
        style.window_rounding = self.window_rounding;
        style.child_rounding = self.window_rounding;
        style.popup_rounding = self.window_rounding;
        style.frame_rounding = self.frame_rounding;
        style.grab_rounding = self.grab_rounding;
        style.tab_rounding = self.tab_rounding;
        style.scrollbar_rounding = self.scrollbar_rounding;
        style.window_border_size = f32::from(u8::from(self.window_border));
        style.frame_border_size = f32::from(u8::from(self.frame_border));
    }

    fn text(&self) -> String {
        let mut out = String::from("# The Dear ImGui interface's look (F10, the Style tab). Colours are red green blue alpha, 0 to 1.\n");
        let mut line = |key: &str, value: String| out.push_str(&format!("{key} = {value}\n"));
        line("base", self.base.word().to_owned());
        line("alpha", format!("{:.3}", self.alpha));
        line("window_rounding", format!("{:.1}", self.window_rounding));
        line("frame_rounding", format!("{:.1}", self.frame_rounding));
        line("grab_rounding", format!("{:.1}", self.grab_rounding));
        line("tab_rounding", format!("{:.1}", self.tab_rounding));
        line("scrollbar_rounding", format!("{:.1}", self.scrollbar_rounding));
        line("window_border", u8::from(self.window_border).to_string());
        line("frame_border", u8::from(self.frame_border).to_string());
        line("font", FONTS[self.font.min(FONTS.len() - 1)].0.to_owned());
        line("font_size", format!("{:.0}", self.font_px));
        for (i, color) in StyleColor::VARIANTS.iter().enumerate() {
            if let Some(c) = self.colors.get(i) {
                line(&format!("col.{}", color.name()), format!("{:.3} {:.3} {:.3} {:.3}", c[0], c[1], c[2], c[3]));
            }
        }
        out
    }

    fn parse(text: &str) -> Look {
        let mut look = Look::default();
        let mut colors: Vec<(usize, [f32; 4])> = Vec::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            let number = || value.parse::<f32>().ok().filter(|v| v.is_finite());
            match key {
                "base" => {
                    // The base's shape too, for a file that names nothing else; the keys after it say theirs.
                    if let Some(b) = Base::ALL.iter().find(|b| b.1 == value) {
                        look = Look { font: look.font, font_px: look.font_px, ..b.0.look() };
                    }
                }
                "alpha" => look.alpha = number().unwrap_or(look.alpha).clamp(0.2, 1.0),
                "window_rounding" => look.window_rounding = number().unwrap_or(0.0).clamp(0.0, 16.0),
                "frame_rounding" => look.frame_rounding = number().unwrap_or(0.0).clamp(0.0, 16.0),
                "grab_rounding" => look.grab_rounding = number().unwrap_or(0.0).clamp(0.0, 16.0),
                "tab_rounding" => look.tab_rounding = number().unwrap_or(4.0).clamp(0.0, 16.0),
                "scrollbar_rounding" => look.scrollbar_rounding = number().unwrap_or(9.0).clamp(0.0, 16.0),
                "window_border" => look.window_border = value != "0",
                "frame_border" => look.frame_border = value != "0",
                "font" => look.font = FONTS.iter().position(|f| f.0 == value).unwrap_or(0),
                "font_size" => look.font_px = number().unwrap_or(13.0).clamp(8.0, 40.0),
                _ => {
                    let Some(name) = key.strip_prefix("col.") else { continue };
                    let Some(i) = StyleColor::VARIANTS.iter().position(|c| c.name() == name) else { continue };
                    let parts: Vec<f32> = value.split_whitespace().filter_map(|p| p.parse::<f32>().ok()).filter(|v| v.is_finite()).collect();
                    if let [r, g, b, a] = parts[..] {
                        colors.push((i, [r, g, b, a].map(|v| v.clamp(0.0, 1.0))));
                    }
                }
            }
        }
        look.colors = look.base.colors();
        for (i, c) in colors {
            if let Some(slot) = look.colors.get_mut(i) {
                *slot = c;
            }
        }
        look
    }
}

/// The colours that carry Dear ImGui's accent (its blue), re-tinted together by [`tint`].
const ACCENTED: [StyleColor; 22] = [
    StyleColor::FrameBg,
    StyleColor::FrameBgHovered,
    StyleColor::FrameBgActive,
    StyleColor::TitleBgActive,
    StyleColor::CheckMark,
    StyleColor::SliderGrab,
    StyleColor::SliderGrabActive,
    StyleColor::Button,
    StyleColor::ButtonHovered,
    StyleColor::ButtonActive,
    StyleColor::Header,
    StyleColor::HeaderHovered,
    StyleColor::HeaderActive,
    StyleColor::SeparatorHovered,
    StyleColor::SeparatorActive,
    StyleColor::ResizeGrip,
    StyleColor::ResizeGripHovered,
    StyleColor::ResizeGripActive,
    StyleColor::Tab,
    StyleColor::TabHovered,
    StyleColor::TabActive,
    StyleColor::TextSelectedBg,
];

fn hsv(c: [f32; 3]) -> [f32; 3] {
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = max - min;
    let h = if d <= 1e-6 {
        0.0
    } else if max == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if max == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    [h / 6.0, if max <= 1e-6 { 0.0 } else { d / max }, max]
}

fn rgb(c: [f32; 3]) -> [f32; 3] {
    let h = c[0].rem_euclid(1.0) * 6.0;
    let (s, v) = (c[1], c[2]);
    let f = h - h.floor();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match h as u32 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// Every accented colour of `base` takes `accent`'s hue and saturation, scaled by its own, and keeps
/// its own brightness and opacity: one colour picked, the whole set follows.
fn tint(look: &mut Look, accent: [f32; 3]) {
    let of = look.base.colors();
    let a = hsv(accent);
    // The base's own accent at its fullest: a pressed button's.
    let full = of.get(StyleColor::ButtonActive as usize).copied().unwrap_or([0.26, 0.59, 0.98, 1.0]);
    let reference = hsv([full[0], full[1], full[2]]);
    for color in ACCENTED {
        let i = color as usize;
        let (Some(from), Some(to)) = (of.get(i), look.colors.get_mut(i)) else { continue };
        let own = hsv([from[0], from[1], from[2]]);
        let s = (own[1] / reference[1].max(1e-3) * a[1]).clamp(0.0, 1.0);
        let v = (own[2] / reference[2].max(1e-3) * a[2].max(0.2)).clamp(0.0, 1.0);
        let c = rgb([a[0], s, v]);
        *to = [c[0], c[1], c[2], from[3]];
    }
}

/// The look with its file and what the editor holds between frames.
pub struct Kept {
    pub look: Look,
    saved: Look,
    file: Option<PathBuf>,
    filter: String,
    accent: [f32; 3],
    note: Option<&'static str>,
}

impl Kept {
    pub fn load(file: Option<&Path>) -> Kept {
        let look = file.and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Look::default, |t| Look::parse(&t));
        Kept { saved: look.clone(), look, file: file.map(Path::to_owned), filter: String::new(), accent: [0.26, 0.59, 0.98], note: None }
    }

    fn save(&mut self) {
        let Some(file) = &self.file else {
            self.note = Some("no file to save to");
            return;
        };
        let tmp = file.with_extension("ini.new");
        let written = std::fs::write(&tmp, self.look.text()).and_then(|()| std::fs::rename(&tmp, file));
        match written {
            Ok(()) => {
                self.saved = self.look.clone();
                self.note = Some("saved");
            }
            Err(e) => {
                tracing::warn!(error = %e, file = %file.display(), "imgui: the style was not saved");
                self.note = Some("save failed");
            }
        }
    }

    /// The Style tab: Dear ImGui's own style editor cut to what this interface shows, with a file.
    pub fn editor(&mut self, ui: &Ui) {
        let look = &mut self.look;
        let width = ui.content_region_avail()[0];
        ui.text_disabled("Theme");
        ui.separator();
        let mut base = Base::ALL.iter().position(|b| b.0 == look.base).unwrap_or(0);
        ui.set_next_item_width(width * 0.35);
        let names: Vec<&str> = Base::ALL.iter().map(|b| b.2).collect();
        if ui.combo_simple_string("Theme", &mut base, &names) {
            // The theme whole (colours and shape); the font stays the player's.
            let (font, font_px) = (look.font, look.font_px);
            *look = Look { font, font_px, ..Base::ALL[base].0.look() };
        }
        ui.set_next_item_width(width * 0.35);
        ui.color_edit3_config("Accent", &mut self.accent).inputs(false).build();
        ui.same_line();
        if ui.button("Tint") {
            tint(look, self.accent);
        }
        ui.spacing();
        ui.text_disabled("Shape");
        ui.separator();
        ui.set_next_item_width(width * 0.35);
        ui.slider("Opacity", 0.2, 1.0, &mut look.alpha);
        for (label, value) in [
            ("Window rounding", &mut look.window_rounding),
            ("Frame rounding", &mut look.frame_rounding),
            ("Grab rounding", &mut look.grab_rounding),
            ("Tab rounding", &mut look.tab_rounding),
            ("Scrollbar rounding", &mut look.scrollbar_rounding),
        ] {
            ui.set_next_item_width(width * 0.35);
            ui.slider_config(label, 0.0, 12.0).display_format("%.0f").build(value);
        }
        ui.checkbox("Window border", &mut look.window_border);
        ui.same_line();
        ui.checkbox("Frame border", &mut look.frame_border);
        ui.spacing();
        ui.text_disabled("Font");
        ui.separator();
        let names: Vec<&str> = FONTS.iter().map(|f| f.1).collect();
        ui.set_next_item_width(width * 0.35);
        ui.combo_simple_string("Font", &mut look.font, &names);
        ui.set_next_item_width(width * 0.35);
        ui.slider_config("Size", 10.0, 32.0).display_format("%.0f px").build(&mut look.font_px);
        ui.spacing();
        ui.text_disabled("Colours");
        ui.separator();
        ui.set_next_item_width(width * 0.35);
        ui.input_text("Filter", &mut self.filter).build();
        let needle = self.filter.to_ascii_lowercase();
        ui.child_window("colours").size([0.0, -(ui.frame_height_with_spacing() + 4.0)]).border(true).build(|| {
            for (i, color) in StyleColor::VARIANTS.iter().enumerate() {
                let name = color.name();
                if !needle.is_empty() && !name.to_ascii_lowercase().contains(&needle) {
                    continue;
                }
                let Some(value) = look.colors.get_mut(i) else { continue };
                let _id = ui.push_id_usize(i);
                ui.color_edit4_config("##c", value).alpha_bar(true).inputs(false).build();
                ui.same_line();
                ui.text(name);
            }
        });
        if ui.button("Save") {
            self.save();
        }
        ui.same_line();
        if ui.button("Revert") {
            self.look = self.saved.clone();
            self.note = None;
        }
        ui.same_line();
        if ui.button("Defaults") {
            self.look = Look::default();
            self.note = None;
        }
        ui.same_line();
        if self.look != self.saved {
            ui.text_disabled("not saved");
        } else if let Some(note) = self.note {
            ui.text_disabled(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_reads_back_as_written() {
        let mut look = Base::Classic.look();
        look.colors[StyleColor::Text as usize] = [0.25, 0.5, 0.75, 1.0];
        look.window_rounding = 6.0;
        look.font = 2;
        look.font_px = 18.0;
        let back = Look::parse(&look.text());
        assert_eq!(back.base, Base::Classic);
        assert_eq!(back.colors[StyleColor::Text as usize], [0.25, 0.5, 0.75, 1.0]);
        assert_eq!((back.window_rounding, back.font, back.font_px), (6.0, 2, 18.0));
    }

    #[test]
    fn a_tint_keeps_opacity_and_changes_the_hue() {
        let mut look = Base::Dark.look();
        let before = look.colors[StyleColor::Button as usize];
        tint(&mut look, [1.0, 0.2, 0.2]);
        let after = look.colors[StyleColor::Button as usize];
        assert_eq!(before[3], after[3]);
        assert!(after[0] > after[2], "{after:?}");
        assert_eq!(look.colors[StyleColor::Text as usize], Base::Dark.colors()[StyleColor::Text as usize]);
    }

    #[test]
    fn every_theme_has_every_colour_and_reads_back() {
        for (base, word, _) in Base::ALL {
            let look = base.look();
            assert_eq!(look.colors.len(), StyleColor::COUNT, "{word}");
            let back = Look::parse(&look.text());
            assert_eq!((back.base, back.window_rounding, back.frame_border), (base, look.window_rounding, look.frame_border), "{word}");
            for (a, b) in back.colors.iter().zip(&look.colors) {
                assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.001), "{word}");
            }
        }
        assert_eq!(Look::default().base, Base::Vice);
    }

    #[test]
    fn the_bitmap_font_comes_in_multiples_of_13() {
        let look = Look::default();
        assert_eq!(look.font_key(1080), (0, 13));
        assert_eq!(look.font_key(1440), (0, 13));
        assert_eq!(look.font_key(2160), (0, 26));
    }
}
