//! What the launcher shows: the resolution, PLAY, and what is in the way of it.

use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

use imgui::{Condition, Key, StyleColor, StyleVar, Ui, WindowFlags};
use larp_look::Look;

use crate::files::{self, Files, SIZES};
use crate::launch::{Plan, log_end};
use crate::pc::{self, Pc};
use crate::scene;

/// The fonts of the window: its own and the big one of the name and PLAY.
pub struct Fonts {
    pub text: imgui::FontId,
    pub big: imgui::FontId,
}

enum State {
    /// The game's folder is not known; with what was wrong with the last pick.
    NoGame(Option<String>),
    Ready,
    Starting { game: Child, since: Instant, asked: Instant, shown: Option<Instant> },
    /// It closed before it showed anything, or did not start.
    Failed(Vec<String>),
}

pub struct App {
    pub plan: Plan,
    pc: Pc,
    files: Result<Files, String>,
    state: State,
    monitor: (u32, u32),
    /// Whether a game is open, asked now and then.
    open: (bool, Option<Instant>),
    /// Whether the list of resolutions was open in the last frame.
    list: bool,
    born: Instant,
}

/// What the window does after a frame.
#[derive(PartialEq, Eq)]
pub enum After {
    Stay,
    /// Ask for the game's folder.
    Browse,
    Close,
}

impl App {
    pub fn new(plan: Plan, pc: Pc, game: Option<PathBuf>) -> App {
        // An open game writes its files from memory: nothing goes into them under it.
        let open = pc::runs(&plan.exe);
        let files = Files::open(&plan.data, &pc, !open).map_err(|e| e.to_string());
        let state = if game.is_some() { State::Ready } else { State::NoGame(None) };
        let plan = Plan { game: game.unwrap_or_default(), ..plan };
        App { plan, pc, files, state, monitor: pc::monitor(), open: (open, Some(Instant::now())), list: false, born: Instant::now() }
    }

    /// The menu's look, which this window takes.
    pub fn look(&self) -> Look {
        larp_look::Kept::load(self.files.as_ref().ok().map(Files::look_file).as_deref()).look
    }

    /// The player picked a folder.
    pub fn picked(&mut self, folder: PathBuf) {
        self.state = match files::pick_game_dir(&self.plan.root, &folder) {
            Some(game) => {
                self.plan.game = game;
                State::Ready
            }
            None => State::NoGame(Some(format!("No {} in {}", files::GAME_EXE, folder.display()))),
        };
    }

    /// The files as they are now: a game may have run since this window opened, and F10 changed them.
    fn read_again(&mut self) {
        self.files = Files::open(&self.plan.data, &self.pc, true).map_err(|e| e.to_string());
    }

    /// Changes the files as they are now.
    fn change(&mut self, change: impl FnOnce(&mut Files) -> std::io::Result<()>) {
        self.read_again();
        let done = match &mut self.files {
            Ok(files) => change(files).map_err(|e| e.to_string()),
            Err(e) => Err(e.clone()),
        };
        if let Err(e) = done {
            self.state = State::Failed(vec![e]);
        }
    }

    fn play(&mut self) {
        self.read_again();
        let started = match &self.files {
            Ok(files) => self.plan.start(files, &self.pc).map_err(|e| e.to_string()),
            Err(e) => Err(e.clone()),
        };
        let now = Instant::now();
        self.state = match started {
            Ok(game) => State::Starting { game, since: now, asked: now, shown: None },
            Err(e) => State::Failed(vec![e]),
        };
    }

    /// Follows the game that is starting. True when its window is up and this one can go.
    pub fn follow(&mut self) -> bool {
        let State::Starting { game, asked, shown, .. } = &mut self.state else { return false };
        if let Ok(Some(status)) = game.try_wait() {
            let mut lines = log_end(&self.plan.log, 16);
            lines.insert(0, format!("The game closed while starting ({status}). The end of {}:", self.plan.log.display()));
            self.state = State::Failed(lines);
            return false;
        }
        if shown.is_none() && asked.elapsed() > Duration::from_millis(400) {
            *asked = Instant::now();
            *shown = pc::shows_a_window(game.id()).then(Instant::now);
        }
        shown.is_some_and(|s| s.elapsed() > Duration::from_millis(1500))
    }

    fn game_open(&mut self) -> bool {
        if self.open.1.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            let was = std::mem::replace(&mut self.open, (pc::runs(&self.plan.exe), Some(Instant::now()))).0;
            if was && !self.open.0 {
                self.read_again();
            }
        }
        self.open.0
    }

    pub fn frame(&mut self, ui: &Ui, look: &Look, fonts: &Fonts, (width, height): (f32, f32), title: &mut f32) -> After {
        let mut after = if self.follow() { After::Close } else { After::Stay };
        let mut stays = true;
        let list = std::mem::take(&mut self.list);
        let _round = ui.push_style_var(StyleVar::WindowRounding(0.0));
        let _border = ui.push_style_var(StyleVar::WindowBorderSize(0.0));
        let _pad = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        ui.window("larp-club-sandwich###launcher")
            .position([0.0, 0.0], Condition::Always)
            .size([width, height], Condition::Always)
            .opened(&mut stays)
            .flags(WindowFlags::NO_MOVE | WindowFlags::NO_RESIZE | WindowFlags::NO_COLLAPSE | WindowFlags::NO_SCROLLBAR | WindowFlags::NO_SCROLL_WITH_MOUSE | WindowFlags::NO_SAVED_SETTINGS)
            .build(|| {
                *title = ui.frame_height();
                let em = ui.current_font_size();
                let top = ui.cursor_screen_pos();
                // The picture takes what the rows under it leave; a log takes it all.
                let failed = matches!(self.state, State::Failed(_));
                let bottom = [width, if failed { top[1] } else { (height - em * 7.6).max(height * 0.4).round() }];
                if !failed {
                    let list = ui.get_window_draw_list();
                    scene::draw(&list, &look.colors, top, bottom, self.born.elapsed().as_secs_f32());
                    name(ui, &list, look, fonts, top, bottom);
                }
                let side = (width * 0.045).round();
                let inner = width - side * 2.0;
                ui.set_cursor_screen_pos([side, bottom[1] + em]);
                let _pad = ui.push_style_var(StyleVar::FramePadding([em * 0.5, em * 0.35]));
                ui.child_window("body").size([inner, height - bottom[1] - em * 1.2]).build(|| {
                    if self.body(ui, fonts, em) {
                        after = After::Browse;
                    }
                });
            });
        // Escape closes an open list first.
        if !stays || (ui.is_key_pressed(Key::Escape) && !list && !ui.is_any_item_active()) {
            after = After::Close;
        }
        after
    }

    /// The part under the picture. True when the player wants to pick the game's folder.
    fn body(&mut self, ui: &Ui, fonts: &Fonts, em: f32) -> bool {
        let wide = ui.content_region_avail()[0];
        let wrap = ui.push_text_wrap_pos_with_pos(wide);
        match &self.state {
            State::NoGame(wrong) => {
                ui.text("Where's the game? Pick the folder with game_scarlett_master.exe in it.");
                let pick = big_button(ui, fonts, "PICK FOLDER", [wide, em * 2.6]);
                if let Some(wrong) = wrong {
                    ui.text_colored(WARN, wrong);
                }
                return pick;
            }
            State::Failed(lines) => {
                ui.child_window("log").size([wide, -(em * 2.4)]).build(|| {
                    let _wrap = ui.push_text_wrap_pos_with_pos(0.0);
                    for (i, line) in lines.iter().enumerate() {
                        if i == 0 { ui.text_colored(WARN, line) } else { ui.text_disabled(line) }
                    }
                });
                if ui.button("Back") {
                    self.state = State::Ready;
                }
                return false;
            }
            State::Ready | State::Starting { .. } => {}
        }
        let starting = if let State::Starting { since, .. } = &self.state { Some(since.elapsed()) } else { None };
        let open = starting.is_none() && self.game_open();
        let tall = em * 3.1;
        let mut play = false;
        let left = (wide * 0.46).round();
        let from = ui.cursor_pos();
        ui.disabled(starting.is_some() || open, || {
            ui.group(|| {
                ui.text("Resolution");
                ui.set_next_item_width(left);
                self.resolution(ui);
            });
            ui.set_cursor_pos([from[0] + left + em, from[1]]);
            let word = match starting {
                Some(t) => ["STARTING", "STARTING.", "STARTING..", "STARTING..."][(t.as_millis() / 350 % 4) as usize],
                None => "PLAY",
            };
            play = big_button(ui, fonts, word, [wide - left - em, tall]);
            if ui.is_window_appearing() {
                ui.set_item_default_focus();
            }
        });
        ui.set_cursor_pos([from[0], from[1] + tall + em * 0.6]);
        if starting.is_some() {
            ui.text_disabled("The first start builds shaders and takes a while.");
        } else if open {
            ui.text_colored(WARN, "The game is already open.");
        } else {
            self.changed(ui, em);
        }
        drop(wrap);
        if play {
            self.play();
        }
        false
    }

    fn resolution(&mut self, ui: &Ui) {
        let monitor = self.monitor;
        let Ok(files) = &self.files else { return ui.text_disabled("no settings") };
        let now = files.size(monitor);
        let name = |s: (u32, u32)| if s == monitor { format!("{} x {}  (your monitor)", s.0, s.1) } else { format!("{} x {}", s.0, s.1) };
        let mut to = None;
        if let Some(_list) = ui.begin_combo_with_flags("##resolution", name(now), imgui::ComboBoxFlags::HEIGHT_LARGE) {
            self.list = true;
            for size in SIZES {
                if ui.selectable_config(name(size)).selected(size == now).build() {
                    to = Some(size);
                }
            }
        }
        if let Some(size) = to.filter(|s| *s != now) {
            self.change(|files| files.set_size(size));
        }
    }

    /// What F10 changed, with the way back.
    fn changed(&mut self, ui: &Ui, em: f32) {
        let files = match &self.files {
            Ok(files) => files,
            Err(e) => return ui.text_colored(WARN, e),
        };
        let changes = files.changes();
        if changes.is_empty() {
            return ui.text_disabled("Everything else is set. F10 in game if you want to change something.");
        }
        ui.align_text_to_frame_padding();
        ui.text(format!("{} {} changed in F10.", changes.len(), if changes.len() == 1 { "setting" } else { "settings" }));
        let mut hovered = ui.is_item_hovered();
        ui.same_line_with_spacing(0.0, em);
        let back = ui.button("Back to default");
        hovered |= ui.is_item_hovered();
        if hovered {
            ui.tooltip(|| {
                for c in changes.iter().take(14) {
                    ui.text(format!("{}: {} (default {})", c.key.replace('_', " "), c.now, c.ours));
                }
                if changes.len() > 14 {
                    ui.text_disabled(format!("and {} more", changes.len() - 14));
                }
            });
        }
        if back {
            self.change(Files::reset);
        }
    }
}

const WARN: [f32; 4] = [1.0, 0.75, 0.3, 1.0];

fn big_button(ui: &Ui, fonts: &Fonts, word: &str, size: [f32; 2]) -> bool {
    let _font = ui.push_font(fonts.big);
    ui.button_with_size(format!("{word}###big"), size)
}

/// The name over the picture, with the two colours of a bad print behind it.
fn name(ui: &Ui, list: &imgui::DrawListMut<'_>, look: &Look, fonts: &Fonts, min: [f32; 2], max: [f32; 2]) {
    let _font = ui.push_font(fonts.big);
    let color = |c: StyleColor| look.colors.get(c as usize).copied().unwrap_or([1.0; 4]);
    let (accent, mark) = (color(StyleColor::ButtonActive), color(StyleColor::CheckMark));
    let words = "LARP CLUB SANDWICH";
    let size = ui.calc_text_size(words);
    let at = [((min[0] + max[0] - size[0]) * 0.5).round(), (min[1] + (max[1] - min[1]) * 0.07).round()];
    let off = (ui.current_font_size() / 13.0).round().max(1.0);
    list.add_text([at[0], at[1] + off * 2.0], [0.0, 0.0, 0.0, 0.55], words);
    list.add_text([at[0] - off, at[1]], [accent[0], accent[1], accent[2], 0.9], words);
    list.add_text([at[0] + off, at[1]], [mark[0], mark[1], mark[2], 0.9], words);
    list.add_text(at, [1.0; 4], words);
}
