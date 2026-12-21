//! (local) A plain Dear ImGui interface in place of the styled panels: the settings menu (F10), the
//! performance read-out (F9) and the pipeline progress, in Dear ImGui's own look, with a Style tab
//! where the player sets every colour (`style`). `LARP_UI = imgui` (the default here) or `legacy`
//! (the painted menu and panels, as before).
//!
//! The menu's rows come from the settings' side as plain data ([`Model`], [`publish`]); what the
//! player does to them goes back as [`Action`]s ([`take_actions`]), applied where the painted menu
//! applies its own (the title's input poll). The input comes from that poll too ([`feed`]). Drawn at
//! the present, with the painted panels ([`record`]).

mod render;
mod style;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use imgui::{Condition, Key, MouseButton, WindowFlags};
use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

/// Whether this interface is the one in use: `LARP_UI` unset or `imgui`; `legacy` (or `0`, `off`)
/// gives the painted menu and panels.
pub fn selected() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var("LARP_UI").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "legacy" | "painted" | "0" | "off"));
        if on {
            tracing::info!("imgui: the plain Dear ImGui interface is in use (LARP_UI=imgui|legacy): F10 the settings, F9 the performance read-out");
        }
        on
    })
}

/// How a row's value is changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// One of [`Row::values`].
    Choice,
    /// Off or on (`values` of two).
    Switch,
    /// Something done at a press.
    Button,
}

/// A row of the menu.
#[derive(Clone, Debug)]
pub struct Row {
    /// The settings' own name for the row, given back in an [`Action`].
    pub id: u32,
    pub label: String,
    /// The value as text, shown where the row cannot be changed.
    pub value: String,
    pub values: Vec<String>,
    /// The index of the value among `values`.
    pub at: usize,
    pub kind: Kind,
    /// Shown, not changeable (decided elsewhere).
    pub locked: bool,
    /// Asked for and waiting for the next start.
    pub pending: bool,
    /// Without effect as things are (shown fainter).
    pub dimmed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default)]
pub struct Tab {
    pub name: String,
    pub sections: Vec<Section>,
}

/// The menu's contents.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub title: String,
    pub tabs: Vec<Tab>,
    /// A line under the tabs (what the last change did).
    pub note: Option<String>,
    /// What a row is for, for the row the pointer was last said to be on ([`Action::Hover`]).
    pub help: Option<(u32, String)>,
}

/// What the player did in the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Set { id: u32, to: usize },
    Press { id: u32 },
    /// The pointer is on this row now, whose help the model does not carry yet.
    Hover { id: u32 },
    /// The window's close box.
    Close,
}

/// The pointer in the game window's client area.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub client: (f32, f32),
    pub left: bool,
    pub right: bool,
}

/// A pad's share of the input: the directions, the two face buttons and the shoulders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    pub previous: bool,
    pub next: bool,
}

static OPEN: AtomicBool = AtomicBool::new(false);
static MODEL: Mutex<Option<Arc<Model>>> = Mutex::new(None);
static ACTIONS: Mutex<Vec<Action>> = Mutex::new(Vec::new());
static PROGRESS: Mutex<Option<(u64, u64, bool)>> = Mutex::new(None);
static STYLE_FILE: OnceLock<PathBuf> = OnceLock::new();
/// The back buffer's size at the last frame drawn, as `width << 32 | height`.
static SIZE: AtomicU64 = AtomicU64::new(0);
/// Whether Dear ImGui wants the text keys (a text field has the focus).
static TYPING: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU32 = AtomicU32::new(0);

/// What the input poll has seen since the last frame drawn.
struct Fed {
    keys: [bool; 256],
    /// Keys pressed since the last frame, also those let go again already.
    pressed: Vec<u8>,
    pointer: Option<Pointer>,
    clicked: [bool; 2],
    wheel: f32,
    pad: Pad,
}

impl Default for Fed {
    fn default() -> Self {
        Fed { keys: [false; 256], pressed: Vec::new(), pointer: None, clicked: [false; 2], wheel: 0.0, pad: Pad::default() }
    }
}

static FED: Mutex<Option<Fed>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the menu shows.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

/// Shows or hides the menu.
pub fn set_open(open: bool) {
    if OPEN.swap(open, Ordering::AcqRel) != open && !open {
        TYPING.store(false, Ordering::Release);
        *lock(&FED) = None;
    }
}

/// Whether a text field of the menu has the keyboard: the keys are the text's then, not shortcuts.
pub fn typing() -> bool {
    is_open() && TYPING.load(Ordering::Acquire)
}

/// The menu's contents from now on.
pub fn publish(model: Model) {
    *lock(&MODEL) = Some(Arc::new(model));
}

/// What the player did since the last call.
pub fn take_actions() -> Vec<Action> {
    std::mem::take(&mut *lock(&ACTIONS))
}

/// The file the look is kept in (beside the settings); told once, before the first frame.
pub fn set_style_file(file: PathBuf) {
    let _ = STYLE_FILE.set(file);
}

/// The input of one poll while the menu is open: the virtual keys held, the pointer, wheel notches
/// turned (away from the player positive) and the pads' buttons.
pub fn feed(held: &[u8], pointer: Option<Pointer>, wheel: f32, pad: Pad) {
    let mut fed = lock(&FED);
    let fed = fed.get_or_insert_with(Fed::default);
    let mut now = [false; 256];
    for &vk in held {
        now[usize::from(vk)] = true;
    }
    for vk in 0..256 {
        if now[vk] && !fed.keys[vk] {
            fed.pressed.push(vk as u8);
        }
    }
    fed.keys = now;
    if let Some(p) = pointer {
        let was = fed.pointer.unwrap_or_default();
        fed.clicked[0] |= p.left && !was.left;
        fed.clicked[1] |= p.right && !was.right;
    }
    fed.pointer = pointer;
    fed.wheel += wheel;
    fed.pad = pad;
}

/// The pipeline progress shown at the top, or none.
pub(crate) fn set_progress(progress: Option<(u64, u64, bool)>) {
    *lock(&PROGRESS) = progress;
}

/// The title's frame times for the read-out, newest last (ms).
static TIMES: Mutex<Option<(Instant, VecDeque<f32>)>> = Mutex::new(None);
const TIMES_KEPT: usize = 600;

/// One of the title's frames reached the present while the read-out is asked for.
pub(crate) fn title_frame() {
    let now = Instant::now();
    let mut times = lock(&TIMES);
    match times.as_mut() {
        Some((last, kept)) => {
            let ms = now.duration_since(*last).as_secs_f32() * 1000.0;
            *last = now;
            // A pause (a loading screen, the window out of focus) is not a frame time.
            if ms < 1000.0 {
                kept.push_back(ms);
                while kept.len() > TIMES_KEPT {
                    kept.pop_front();
                }
            }
        }
        None => *times = Some((now, VecDeque::with_capacity(TIMES_KEPT + 1))),
    }
}

fn hud_size() -> super::perf::Size {
    super::perf::size()
}

/// Whether there is anything of this interface to draw at the next present.
pub(crate) fn wants_frame() -> bool {
    selected() && (is_open() || hud_size() != super::perf::Size::Off || lock(&PROGRESS).is_some())
}

/// The context with what it draws from; one a process, used under [`DEAR`]'s lock only.
struct Dear {
    ctx: imgui::Context,
    atlas: Option<render::Atlas>,
    font: Option<(usize, u32)>,
    last: Instant,
    seen: Seen,
}

/// What the windows keep between frames.
struct Seen {
    look: style::Kept,
    applied: Option<style::Look>,
    filter: String,
    keys: [bool; 256],
    buttons: [bool; 2],
    pad: Pad,
    was_open: bool,
}

struct Held(Dear);
// SAFETY: Dear ImGui's context is used by one thread at a time, under `DEAR`'s lock.
unsafe impl Send for Held {}

static DEAR: Mutex<Option<Held>> = Mutex::new(None);

impl Dear {
    fn new() -> Dear {
        let mut ctx = imgui::Context::create();
        let file = STYLE_FILE.get();
        // Dear ImGui's own file of window places, beside the look's.
        ctx.set_ini_filename(file.map(|f| f.with_file_name("imgui_windows.ini")));
        ctx.set_log_filename(None);
        let io = ctx.io_mut();
        io.config_flags.insert(imgui::ConfigFlags::NAV_ENABLE_KEYBOARD | imgui::ConfigFlags::NAV_ENABLE_GAMEPAD);
        io.backend_flags.insert(imgui::BackendFlags::HAS_GAMEPAD | imgui::BackendFlags::RENDERER_HAS_VTX_OFFSET);
        io.mouse_draw_cursor = false;
        Dear {
            ctx,
            atlas: None,
            font: None,
            last: Instant::now(),
            seen: Seen {
                look: style::Kept::load(file.map(PathBuf::as_path)),
                applied: None,
                filter: String::new(),
                keys: [false; 256],
                buttons: [false; 2],
                pad: Pad::default(),
                was_open: false,
            },
        }
    }

    /// The font atlas for a picture `height` lines high, made anew where the look's font changed.
    fn fonts(&mut self, host: &crate::host::Host, height: u32) -> bool {
        let key = self.seen.look.look.font_key(height);
        if self.font == Some(key) && self.atlas.is_some() {
            return true;
        }
        let (font, px) = key;
        let file = style::FONTS[font].2;
        let bytes = (!file.is_empty())
            .then(|| std::fs::read(PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts").join(file)).ok())
            .flatten();
        let fonts = self.ctx.fonts();
        fonts.clear();
        match &bytes {
            Some(data) => {
                fonts.add_font(&[imgui::FontSource::TtfData {
                    data,
                    size_pixels: px as f32,
                    config: Some(imgui::FontConfig { oversample_h: 2, oversample_v: 2, ..imgui::FontConfig::default() }),
                }]);
            }
            None => {
                fonts.add_font(&[imgui::FontSource::DefaultFontData {
                    config: Some(imgui::FontConfig { size_pixels: px as f32, ..imgui::FontConfig::default() }),
                }]);
            }
        }
        let texture = fonts.build_rgba32_texture();
        let (width, height, data) = (texture.width, texture.height, texture.data.to_vec());
        fonts.tex_id = imgui::TextureId::from(1);
        let made = render::Atlas::new(host, width, height, data);
        if let Some(old) = std::mem::replace(&mut self.atlas, made) {
            // A list that still reads it may be running.
            crate::host::retire(old);
        }
        self.font = Some(key);
        self.atlas.is_some()
    }

    /// The input the poll gave, as Dear ImGui's events.
    fn input(&mut self, width: u32, height: u32, open: bool) {
        let fed = lock(&FED).as_mut().map(|f| {
            let taken = Fed { keys: f.keys, pressed: std::mem::take(&mut f.pressed), pointer: f.pointer, clicked: f.clicked, wheel: f.wheel, pad: f.pad };
            f.clicked = [false; 2];
            f.wheel = 0.0;
            taken
        });
        let io = self.ctx.io_mut();
        let Some(fed) = fed.filter(|_| open) else {
            // Nothing held once the menu is closed.
            for vk in 0..256 {
                if std::mem::take(&mut self.seen.keys[vk])
                    && let Some(key) = key_of(vk as u8)
                {
                    io.add_key_event(key, false);
                }
            }
            for (i, button) in [MouseButton::Left, MouseButton::Right].into_iter().enumerate() {
                if std::mem::take(&mut self.seen.buttons[i]) {
                    io.add_mouse_button_event(button, false);
                }
            }
            io.add_mouse_pos_event([-f32::MAX, -f32::MAX]);
            return;
        };
        let shift = fed.keys[0x10] || fed.keys[0xA0] || fed.keys[0xA1];
        let ctrl = fed.keys[0x11] || fed.keys[0xA2] || fed.keys[0xA3];
        io.add_key_event(Key::ModShift, shift);
        io.add_key_event(Key::ModCtrl, ctrl);
        for vk in 0..256usize {
            let Some(key) = key_of(vk as u8) else { continue };
            let tapped = fed.pressed.contains(&(vk as u8));
            let (was, now) = (self.seen.keys[vk], fed.keys[vk]);
            if tapped && !was {
                io.add_key_event(key, true);
            }
            if (tapped || was) && !now {
                io.add_key_event(key, false);
            } else if now && !was && !tapped {
                io.add_key_event(key, true);
            }
            self.seen.keys[vk] = now;
        }
        if !ctrl {
            for &vk in &fed.pressed {
                if let Some(c) = char_of(vk, shift) {
                    io.add_input_character(c);
                }
            }
        }
        match fed.pointer {
            Some(p) => {
                io.add_mouse_pos_event([p.x * width as f32 / p.client.0.max(1.0), p.y * height as f32 / p.client.1.max(1.0)]);
                for (i, (button, down)) in [(MouseButton::Left, p.left), (MouseButton::Right, p.right)].into_iter().enumerate() {
                    if fed.clicked[i] && !self.seen.buttons[i] {
                        io.add_mouse_button_event(button, true);
                    }
                    if (fed.clicked[i] || self.seen.buttons[i]) && !down {
                        io.add_mouse_button_event(button, false);
                    }
                    self.seen.buttons[i] = down;
                }
            }
            None => io.add_mouse_pos_event([-f32::MAX, -f32::MAX]),
        }
        if fed.wheel != 0.0 {
            io.add_mouse_wheel_event([0.0, fed.wheel]);
        }
        let (was, now) = (self.seen.pad, fed.pad);
        for (key, was, now) in [
            (Key::GamepadDpadUp, was.up, now.up),
            (Key::GamepadDpadDown, was.down, now.down),
            (Key::GamepadDpadLeft, was.left, now.left),
            (Key::GamepadDpadRight, was.right, now.right),
            (Key::GamepadFaceDown, was.confirm, now.confirm),
            (Key::GamepadFaceRight, was.back, now.back),
            (Key::GamepadL1, was.previous, now.previous),
            (Key::GamepadR1, was.next, now.next),
        ] {
            if was != now {
                io.add_key_event(key, now);
            }
        }
        self.seen.pad = now;
    }
}

/// Dear ImGui's key for a virtual key, of those the menu takes.
fn key_of(vk: u8) -> Option<Key> {
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::LeftArrow,
        0x26 => Key::UpArrow,
        0x27 => Key::RightArrow,
        0x28 => Key::DownArrow,
        0x2E => Key::Delete,
        0x41 => Key::A,
        0x43 => Key::C,
        0x56 => Key::V,
        0x58 => Key::X,
        0x59 => Key::Y,
        0x5A => Key::Z,
        _ => return None,
    })
}

/// The character a virtual key types on a US layout, of those a filter or a number needs.
fn char_of(vk: u8, shift: bool) -> Option<char> {
    Some(match vk {
        0x20 => ' ',
        0x30..=0x39 if !shift => char::from(vk),
        0x33 if shift => '#',
        0x35 if shift => '%',
        0x41..=0x5A => {
            let c = char::from(vk);
            if shift { c } else { c.to_ascii_lowercase() }
        }
        0x60..=0x69 => char::from(b'0' + (vk - 0x60)),
        0x6E | 0xBE => '.',
        0x6D => '-',
        0xBD => {
            if shift {
                '_'
            } else {
                '-'
            }
        }
        0xBC => ',',
        _ => return None,
    })
}

/// A row's control at the right of its label. Returns the action it asks for.
fn row(ui: &imgui::Ui, row: &Row, label_width: f32, help: Option<&(u32, String)>) -> Option<Action> {
    let _id = ui.push_id_usize(row.id as usize);
    let mut action = None;
    ui.align_text_to_frame_padding();
    if row.locked || row.dimmed {
        ui.text_disabled(&row.label);
    } else {
        ui.text(&row.label);
    }
    let hovered_label = ui.is_item_hovered();
    ui.same_line_with_pos(label_width);
    ui.disabled(row.locked, || match row.kind {
        _ if row.locked || row.values.is_empty() => {
            ui.text_disabled(&row.value);
        }
        Kind::Switch => {
            let mut on = row.at == 1;
            if ui.checkbox("##v", &mut on) {
                action = Some(Action::Set { id: row.id, to: usize::from(on) });
            }
        }
        Kind::Choice => {
            let mut at = row.at.min(row.values.len() - 1);
            ui.set_next_item_width(-1.0);
            if ui.combo_simple_string("##v", &mut at, &row.values) && at != row.at {
                action = Some(Action::Set { id: row.id, to: at });
            }
        }
        Kind::Button => {
            if ui.button(&row.value) {
                action = Some(Action::Press { id: row.id });
            }
        }
    });
    let hovered = hovered_label || ui.is_item_hovered_with_flags(imgui::ItemHoveredFlags::ALLOW_WHEN_DISABLED);
    if row.pending {
        ui.same_line();
        ui.text_colored([1.0, 0.75, 0.3, 1.0], "*");
    }
    if hovered {
        match help.filter(|h| h.0 == row.id) {
            Some((_, text)) if !text.is_empty() => ui.tooltip(|| {
                let _wrap = ui.push_text_wrap_pos_with_pos(ui.current_font_size() * 30.0);
                ui.text(text);
            }),
            Some(_) => {}
            // Asked for; a change of value comes first where there is one.
            None => action = action.or(Some(Action::Hover { id: row.id })),
        }
    }
    action
}

/// The menu: a tab a group of settings, a Style tab, the settings found by the filter.
fn menu(ui: &imgui::Ui, seen: &mut Seen, model: &Model, (width, height): (f32, f32), actions: &mut Vec<Action>) {
    let mut open = true;
    let title = if model.title.is_empty() { "larp" } else { model.title.as_str() };
    ui.window(format!("{title}###larp-menu"))
        .size([(width * 0.42).max(520.0).min(width), (height * 0.72).max(360.0).min(height)], Condition::FirstUseEver)
        .position([width * 0.04, height * 0.12], Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            // Esc closes, unless it has something of Dear ImGui's to leave first (a field, an open list:
            // the focus is the list's then, not this window's).
            if ui.is_key_pressed(Key::Escape)
                && ui.is_window_focused_with_flags(imgui::WindowFocusedFlags::ROOT_AND_CHILD_WINDOWS)
                && !ui.is_any_item_active()
                && !ui.io().want_text_input
            {
                actions.push(Action::Close);
            }
            let label_width = ui.content_region_avail()[0] * 0.5;
            ui.set_next_item_width(ui.content_region_avail()[0] * 0.5);
            ui.input_text("Filter", &mut seen.filter).build();
            let needle = seen.filter.trim().to_lowercase();
            if !needle.is_empty() {
                ui.child_window("found").build(|| {
                    for tab in &model.tabs {
                        for section in &tab.sections {
                            for r in section.rows.iter().filter(|r| r.label.to_lowercase().contains(&needle)) {
                                actions.extend(row(ui, r, label_width, model.help.as_ref()));
                            }
                        }
                    }
                });
                return;
            }
            let Some(_bar) = ui.tab_bar("tabs") else { return };
            for tab in &model.tabs {
                let Some(_tab) = ui.tab_item(&tab.name) else { continue };
                ui.child_window("rows").size([0.0, -(ui.text_line_height_with_spacing() + 4.0)]).build(|| {
                    for section in &tab.sections {
                        if !section.title.is_empty() {
                            ui.spacing();
                            ui.text_disabled(&section.title);
                            ui.separator();
                        }
                        for r in &section.rows {
                            actions.extend(row(ui, r, label_width, model.help.as_ref()));
                        }
                    }
                });
                match &model.note {
                    Some(note) => ui.text_disabled(note),
                    None if tab.sections.iter().any(|s| s.rows.iter().any(|r| r.pending)) => ui.text_colored([1.0, 0.75, 0.3, 1.0], "* next start"),
                    None => {}
                }
            }
            if let Some(_tab) = ui.tab_item("Style") {
                seen.look.editor(ui);
            }
        });
    if !open {
        actions.push(Action::Close);
    }
}

/// The performance read-out: a line (Small), or with the frame times drawn (Medium). Its corner, size
/// and background are the panels' own settings (`super::panels`: the menu's Display tab).
fn hud(ui: &imgui::Ui, (width, height): (f32, f32)) {
    let size = hud_size();
    if size == super::perf::Size::Off {
        return;
    }
    let times: Vec<f32> = lock(&TIMES).as_ref().map(|t| t.1.iter().copied().collect()).unwrap_or_default();
    let recent = &times[times.len().saturating_sub(120)..];
    let mean = if recent.is_empty() { 0.0 } else { recent.iter().sum::<f32>() / recent.len() as f32 };
    let lows = super::perf::frame_lows(times.iter().copied());
    let margin = 10.0;
    let (right, bottom) = super::panels::sides();
    let at = [if right { width - margin } else { margin }, if bottom { height - margin } else { margin }];
    let pivot = [f32::from(u8::from(right)), f32::from(u8::from(bottom))];
    ui.window("##larp-hud")
        .position(at, Condition::Always)
        .position_pivot(pivot)
        .bg_alpha(super::panels::opacity())
        .flags(
            WindowFlags::NO_DECORATION
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::NO_FOCUS_ON_APPEARING
                | WindowFlags::NO_NAV
                | WindowFlags::NO_MOVE
                | WindowFlags::NO_INPUTS,
        )
        .build(|| {
            ui.set_window_font_scale(super::panels::scale());
            if mean <= 0.0 {
                ui.text("FPS  --");
                return;
            }
            let low = lows.map_or(0.0, |l| 1000.0 / l[0].max(0.001));
            if size == super::perf::Size::Medium || super::panels::shows(super::panels::Part::SmallDetail) {
                ui.text(format!("FPS {:>4.0}   {:>5.1} ms   1% low {:>4.0}", 1000.0 / mean, mean, low));
            } else {
                ui.text(format!("FPS {:>4.0}", 1000.0 / mean));
            }
            if size == super::perf::Size::Medium {
                let most = recent.iter().copied().fold(0.0f32, f32::max).max(mean * 2.0);
                ui.plot_lines("##times", recent).graph_size([ui.current_font_size() * 22.0, ui.current_font_size() * 4.0]).scale_min(0.0).scale_max(most).build();
                if let Some(l) = lows {
                    ui.text(format!("0.1% low {:>4.0}   longest {:>5.1} ms   {} x {}", 1000.0 / l[1].max(0.001), l[2], width as u32, height as u32));
                }
            }
        });
}

/// The pipeline progress at the top of the picture.
fn progress(ui: &imgui::Ui, (width, _): (f32, f32)) {
    let Some((made, of, loading_cache)) = *lock(&PROGRESS) else { return };
    ui.window("##larp-progress")
        .position([width * 0.5, 14.0], Condition::Always)
        .position_pivot([0.5, 0.0])
        .flags(
            WindowFlags::NO_DECORATION
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::NO_FOCUS_ON_APPEARING
                | WindowFlags::NO_NAV
                | WindowFlags::NO_MOVE
                | WindowFlags::NO_INPUTS,
        )
        .build(|| {
            ui.text(if loading_cache { "Loading pipelines" } else { "Compiling pipelines" });
            let share = if of == 0 { 0.0 } else { (made as f32 / of as f32).clamp(0.0, 1.0) };
            imgui::ProgressBar::new(share).size([ui.current_font_size() * 24.0, 0.0]).overlay_text(format!("{made} / {of}")).build(ui);
        });
}

/// Records this interface's frame over `back` (a copy destination, left so). Returns what the list
/// reads, kept by the caller until the list has run.
pub(crate) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    width: u32,
    height: u32,
) -> Vec<ID3D12Resource> {
    if !wants_frame() || !render::takes(format) || width == 0 || height == 0 {
        return Vec::new();
    }
    SIZE.store(u64::from(width) << 32 | u64::from(height), Ordering::Relaxed);
    let mut held = lock(&DEAR);
    let dear = &mut held.get_or_insert_with(|| Held(Dear::new())).0;
    if !dear.fonts(host, height) {
        return Vec::new();
    }
    if dear.seen.applied.as_ref() != Some(&dear.seen.look.look) {
        dear.seen.look.look.apply(dear.ctx.style_mut());
        dear.seen.applied = Some(dear.seen.look.look.clone());
    }
    let open = is_open();
    dear.input(width, height, open);
    let now = Instant::now();
    let io = dear.ctx.io_mut();
    io.display_size = [width as f32, height as f32];
    io.delta_time = now.duration_since(dear.last).as_secs_f32().clamp(1.0e-4, 0.25);
    dear.last = now;
    let size = (width as f32, height as f32);
    let model = lock(&MODEL).clone();
    let mut actions = Vec::new();
    let Dear { ctx, atlas, seen, .. } = dear;
    let ui = ctx.new_frame();
    if open {
        match &model {
            Some(model) => menu(ui, seen, model, size, &mut actions),
            None => {
                ui.window("larp###larp-menu").size([320.0, 80.0], Condition::FirstUseEver).build(|| ui.text("The settings are not read yet."));
            }
        }
    }
    seen.was_open = open;
    hud(ui, size);
    progress(ui, size);
    TYPING.store(open && ui.io().want_text_input, Ordering::Release);
    if !actions.is_empty() {
        lock(&ACTIONS).extend(actions);
    }
    FRAMES.fetch_add(1, Ordering::Relaxed);
    let data = ctx.render();
    match atlas.as_mut() {
        Some(atlas) => render::draw(host, list, back, format, (width, height), atlas, data),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_characters_of_the_menu() {
        assert_eq!(key_of(0x1B), Some(Key::Escape));
        assert_eq!(key_of(0x79), None);
        assert_eq!(char_of(0x41, false), Some('a'));
        assert_eq!(char_of(0x41, true), Some('A'));
        assert_eq!(char_of(0x35, false), Some('5'));
        assert_eq!(char_of(0x35, true), Some('%'));
        assert_eq!(char_of(0x70, false), None);
    }

    #[test]
    fn a_press_let_go_between_two_frames_is_kept() {
        *lock(&FED) = None;
        feed(&[0x0D], None, 0.0, Pad::default());
        feed(&[], None, 1.0, Pad::default());
        let fed = lock(&FED);
        let fed = fed.as_ref().unwrap();
        assert_eq!(fed.pressed, [0x0D]);
        assert!(!fed.keys[0x0D]);
        assert_eq!(fed.wheel, 1.0);
    }
}
