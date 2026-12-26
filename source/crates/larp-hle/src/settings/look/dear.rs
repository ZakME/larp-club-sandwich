//! (local) The settings' side of the plain Dear ImGui menu (`larp_gpu::overlay::dear`): the rows it
//! shows, made from what the painted look shows ([`super::view_at`], tab by tab), and what the player
//! does to them, applied as the painted look applies its own ([`super::set_to`]). Called from the
//! menu's share of the input poll (`super::super::menu`), under the settings' lock.

use std::sync::atomic::{AtomicU32, Ordering};

use larp_gpu::overlay::dear as ui;

use super::super::menu::{BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RIGHT, UP};
use super::super::{State, menu};
use super::{Control, Item, Line, rows, set_to, t, tabs, values_of, view_at};

/// A row's name between the two sides: an option by its place, the others by a number of their own.
fn id_of(item: &Item) -> u32 {
    match *item {
        Item::Opt(o) => o as u32,
        Item::Start(i) => 0x1000 + i as u32,
        Item::Style => 0x2000,
        Item::OverlayStyle => 0x2001,
        Item::Console => 0x2002,
        Item::See => 0x2003,
        Item::Text => 0x2004,
        Item::Heap => 0x2005,
        Item::Export => 0x2006,
        Item::Import => 0x2007,
        Item::Restart => 0x2008,
        Item::KeyboardDriving => 0x2009,
        Item::Vsync => 0x200a,
    }
}

/// The painted look's own rows (its style, its text size, how much shows through it): not this menu's.
fn painted_only(item: &Item) -> bool {
    match *item {
        Item::Style | Item::OverlayStyle | Item::See | Item::Text => true,
        // The painted panels' background colour: this menu's colours are the Style tab's.
        Item::Start(i) => super::super::extra::STARTS[i].key == "panel_color",
        _ => false,
    }
}

/// A value as this menu shows it: the default is "default", without the painted look's words in
/// brackets after it (what the default comes to, whose it is). Returns those words where they are a
/// plain value (a size, a number), for the row's help.
fn terse(value: &mut String) -> Option<String> {
    let words = [larp_core::i18n::text("menu.value.default"), larp_core::i18n::text("menu.value.title"), "default", "title"];
    let rest = words.iter().find_map(|w| value.strip_prefix(w).filter(|r| r.is_empty() || r.starts_with(" (")))?;
    let detail = rest.trim().strip_prefix('(').and_then(|d| d.strip_suffix(')')).map(str::to_owned);
    *value = "default".to_owned();
    detail.filter(|d| !d.is_empty() && d.len() <= 24 && !d.contains('('))
}

/// Where a row is: its tab and its place among the tab's rows.
fn place_of(s: &State, id: u32) -> Option<(usize, usize, Item)> {
    tabs(s).iter().enumerate().find_map(|(k, tab)| rows(tab).iter().position(|i| id_of(i) == id).map(|at| (k, at, rows(tab)[at])))
}

/// The row the pointer is on, whose help the next model carries (`u32::MAX`: none).
static HELP: AtomicU32 = AtomicU32::new(u32::MAX);

/// The menu's contents as the state has them.
fn model(s: &State) -> ui::Model {
    let all = tabs(s);
    let mut model = ui::Model { title: t("look.title").to_owned(), tabs: Vec::with_capacity(all.len()), note: None, help: None };
    let help = HELP.load(Ordering::Relaxed);
    // What the default of the row with the help comes to, where it is a plain value.
    let mut default_is = None;
    for (k, tab) in all.iter().enumerate() {
        let view = view_at(s, Some((k, 0)));
        let items = rows(tab);
        let mut item = items.iter();
        let mut made = ui::Tab { name: t(tab.name).to_owned(), sections: Vec::new() };
        for line in view.lines {
            match line {
                Line::Heading(title) => made.sections.push(ui::Section { title, rows: Vec::new() }),
                Line::Row { label, mut value, mut values, control, dim, pending } => {
                    let Some(item) = item.next() else { break };
                    if painted_only(item) {
                        continue;
                    }
                    terse(&mut value);
                    for (i, v) in values.iter_mut().enumerate() {
                        let detail = terse(v);
                        if i == 0 && id_of(item) == help {
                            default_is = detail;
                        }
                    }
                    let chosen = values_of(s, item);
                    let button = matches!(item, Item::Export | Item::Import | Item::Restart);
                    let kind = match control {
                        _ if button => ui::Kind::Button,
                        Control::Switch(_) if values.len() == 2 => ui::Kind::Switch,
                        _ => ui::Kind::Choice,
                    };
                    let row = ui::Row {
                        id: id_of(item),
                        label,
                        value,
                        at: chosen.map_or(0, |c| c.1),
                        locked: !button && (chosen.is_none() || values.is_empty()),
                        values,
                        kind,
                        dimmed: dim,
                        pending,
                    };
                    if made.sections.is_empty() {
                        made.sections.push(ui::Section::default());
                    }
                    if let Some(section) = made.sections.last_mut() {
                        section.rows.push(row);
                    }
                }
            }
        }
        made.sections.retain(|section| !section.rows.is_empty());
        if k == 0 {
            model.note = view.foot_note;
        }
        model.tabs.push(made);
    }
    if let Some((k, at, item)) = place_of(s, help) {
        let mut text = view_at(s, Some((k, at))).help_text;
        if let Some(detail) = default_is {
            text.push_str(&format!("\n\ndefault: {detail}"));
        }
        if let Item::Opt(o) = item {
            let now = crate::settings::ours_status(s.opts[o].def.target);
            if !now.is_empty() {
                text.push_str("\n\n");
                text.push_str(&now);
            }
        }
        model.help = Some((help, text));
    }
    model
}

/// The menu as it stands, shown from the next present.
pub(in crate::settings) fn publish(s: &State) {
    ui::publish(model(s));
    ui::set_open(s.menu.open);
}

/// The menu's share of a poll while it is open: the input to Dear ImGui, and what the player did
/// since the last one. The title gets none of the input.
pub(in crate::settings) fn poll(s: &mut State, held: u32, raw_vks: &[u8]) -> bool {
    static POLLS: AtomicU32 = AtomicU32::new(0);
    // The actions come from the keyboard's keys and the pads together: the keys go as keys, so the
    // actions count as a pad's only where no key is held.
    let on = |bit: u32| raw_vks.is_empty() && held & bit != 0;
    let pad = ui::Pad {
        up: on(UP),
        down: on(DOWN),
        left: on(LEFT),
        right: on(RIGHT),
        confirm: on(CONFIRM),
        back: on(BACK),
        previous: on(PREV_PAGE),
        next: on(NEXT_PAGE),
    };
    let (pointer, wheel) = crate::modules::gameinput::mouse::dear_pointer();
    ui::feed(raw_vks, pointer, wheel, pad);
    let mut changed = false;
    for action in ui::take_actions() {
        match action {
            ui::Action::Set { id, to } => {
                let Some((_, _, item)) = place_of(s, id) else { continue };
                if values_of(s, &item).is_some_and(|(n, now)| to < n && to != now) {
                    s.menu.note = None;
                    set_to(s, item, to);
                    changed = true;
                }
            }
            ui::Action::Press { id } => {
                let armed = s.menu.note.as_deref() == Some(t("look.restart.again"));
                match place_of(s, id).map(|p| p.2) {
                    Some(Item::Export) => s.menu.note = Some(super::super::share::export(s)),
                    Some(Item::Import) => s.menu.note = Some(super::super::share::start_import(s)),
                    // Two presses, as in the painted look.
                    Some(Item::Restart) if !armed => s.menu.note = Some(t("look.restart.again").to_owned()),
                    Some(Item::Restart) => {
                        if !super::super::extra::restart() {
                            s.menu.note = Some(t("look.restart.failed").to_owned());
                        }
                    }
                    _ => {}
                }
                changed = true;
            }
            ui::Action::Hover { id } => changed |= HELP.swap(id, Ordering::Relaxed) != id,
            ui::Action::Close => {
                menu::close(s);
                return true;
            }
        }
    }
    // Now and then all the same: a value changes without the menu too (the game's own settings screen).
    if changed || POLLS.fetch_add(1, Ordering::Relaxed) % 60 == 0 {
        publish(s);
    }
    true
}
