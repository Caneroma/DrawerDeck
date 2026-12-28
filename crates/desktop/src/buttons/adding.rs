//! "Add this deck?": a deck file read, its buttons in a list with one sentence each and a
//! switch that is off at first. "Allow all" waits until the list was scrolled to its end. A
//! deck is added with the rows that are on; the host refuses every other button until it is
//! allowed.

use deck_host::macros::MacroStore;
use deck_host::macros::deck_file::{self, DeckFile};
use deck_host::macros::{MacroDefinition, MacroKind};
use deck_host::programs::Program;
use eframe::egui::{self, Align, Context, Id, Layout, Rect, ScrollArea, Sense, Ui, pos2, vec2};

use super::choices;
use super::deck::tint_of;
use super::edit_parts;
use super::edit_save;
use super::model;
use super::overlay;
use super::way::sentence;
use super::{ButtonsView, Undo};
use crate::look::colors::{LINE, SHEET, SOFT, TEXT, TRAY};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::switch;
use crate::macros::picture::picture_for;

const WIDTH: f32 = 640.0;
const MARGIN: f32 = 20.0;
const ROW_HEIGHT: f32 = 44.0;
const ROW_GAP: f32 = 6.0;
const KEY: f32 = 30.0;
const KEY_GAP: f32 = 5.0;
const KEYS_PER_ROW: usize = 4;
/// The keys of the small deck picture: at most this many, four in a row.
const KEYS_SHOWN: usize = 12;
/// A dark block of the whole command or script: at most this many lines high, then it scrolls.
const SEE_LINES: usize = 8;
const SEE_LINE: f32 = 17.0;
/// The room the sheet keeps under its list: the warning and the buttons.
const FOOT_ROOM: f32 = 80.0;
/// The room the list keeps at its right for its scroll bar.
const SCROLL_ROOM: f32 = 14.0;
/// The shortest the list may be, so that a few rows can be read.
const LIST_MIN: f32 = 96.0;
const WARNING: &str =
    "Only add decks from people you trust. A script can do anything you can do on this PC.";
const SCROLL_FIRST: &str = "Scroll to the end first.";
const NOT_HERE: &str = "Not on this PC";

/// One row of the list: its sentence, its picture and colour, and what is needed for it.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub sentence: String,
    pub picture: &'static str,
    pub color: String,
    /// A program the button starts is not on this PC.
    pub missing: bool,
    /// The whole command or script is more than the sentence says: "See it" is offered.
    pub more: bool,
    pub whole: Vec<String>,
}

/// A deck file waiting for "Add this deck?".
#[derive(Clone, Debug)]
pub(crate) struct Adding {
    pub file: DeckFile,
    pub lines: Vec<Line>,
    pub allowed: Vec<bool>,
    pub seen: Vec<bool>,
    /// The list was scrolled to its end (or fits without a scroll).
    pub ended: bool,
    /// "Allow all" was pressed before the end: the hint stands until the end is seen.
    pub hint: bool,
}

impl Adding {
    /// The sheet for `file`, named so that no deck of `taken` has its name.
    pub fn new(mut file: DeckFile, programs: &[Program], taken: &[String]) -> Self {
        file.name = free_name(&file.name, taken);
        let count = file.buttons.len();
        let mut adding = Self {
            file,
            lines: Vec::new(),
            allowed: vec![false; count],
            seen: vec![false; count],
            ended: count == 0,
            hint: false,
        };
        adding.refresh(programs);
        adding
    }

    fn refresh(&mut self, programs: &[Program]) {
        let rows = deck_file::rows(&self.file, programs);
        self.lines = self
            .file
            .buttons
            .iter()
            .zip(&rows)
            .map(|(def, row)| Line {
                sentence: sentence_of(def, programs),
                picture: picture_for(&def.icon, def.site_icon.is_some()),
                color: def.color.clone(),
                missing: !row.on_this_pc,
                more: more_than_sentence(def, &row.whole),
                whole: row.whole.clone(),
            })
            .collect();
    }

    /// Row `index` runs `program` instead of the program it names, which is not on this PC.
    pub fn choose(&mut self, index: usize, program: &Program, programs: &[Program]) {
        if let Some(button) = self.file.buttons.get_mut(index) {
            button.command = program.command.clone();
            button.args = Vec::new();
        }
        self.refresh(programs);
    }

    /// The buttons whose row is on, by their place in the file.
    fn on_indices(&self) -> Vec<usize> {
        self.allowed
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(index, _)| index)
            .collect()
    }

    fn missing(&self) -> usize {
        self.lines.iter().filter(|line| line.missing).count()
    }
}

/// The name a deck gets: `name` when no deck has it, else the first of "name 2", "name 3"...
pub(crate) fn free_name(name: &str, taken: &[String]) -> String {
    let base = match name.trim() {
        "" => "Deck",
        text => text,
    };
    let base: String = base.chars().take(model::NAME_LIMIT).collect();
    if !taken.iter().any(|other| other == &base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base} {number}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(base)
}

/// What a button does, in a sentence: the window's own words for it, and a website by its host.
fn sentence_of(def: &MacroDefinition, programs: &[Program]) -> String {
    match def.kind {
        MacroKind::Hotkey => {
            let keys: Vec<String> = def.keys.iter().map(|key| capital(key)).collect();
            format!("Presses {}", keys.join(" + "))
        }
        MacroKind::Url => format!("Opens {}", host_of(&def.url)),
        MacroKind::Command => {
            let name = programs
                .iter()
                .find(|program| program.command == def.command)
                .map_or_else(
                    || file_name_of(&def.command),
                    |program| program.name.clone(),
                );
            format!("Opens {name}")
        }
        MacroKind::Script => "Runs a script".to_string(),
        MacroKind::Steps => match def.steps.len() {
            1 => "1 step".to_string(),
            n => format!("{n} steps"),
        },
        _ => {
            let form = edit_save::form_of_stored(def);
            let choice = choices::of_form(&form);
            let words = sentence::plain(&sentence::sentence(&form, choice, programs, None));
            // The window's sentence says it to the button ("When you press it, ..."); a row says the thing itself.
            match words.strip_prefix("When you press it, ") {
                Some(rest) => capital(rest),
                None => words,
            }
        }
    }
}

/// A key name with its first letter in capitals: "ctrl" reads "Ctrl".
fn capital(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The file name of a command as it is written: its last part, without the folder.
fn file_name_of(command: &str) -> String {
    command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(command)
        .to_string()
}

/// The real host of a web address: without the scheme, the user part (`user@`), the path and
/// `www.`. Letters are shown as stored (a look-alike name keeps its punycode form).
pub(crate) fn host_of(url: &str) -> String {
    let text = url.trim();
    let rest = text.find("://").map_or(text, |at| &text[at + 3..]);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let bare = match host.get(..4) {
        Some(start) if start.eq_ignore_ascii_case("www.") => &host[4..],
        _ => host,
    };
    if bare.is_empty() {
        "a web address".to_string()
    } else {
        bare.to_string()
    }
}

/// Whether the whole command or script says more than the sentence: then "See it" is offered.
fn more_than_sentence(def: &MacroDefinition, whole: &[String]) -> bool {
    def.kind == MacroKind::Script
        || def.kind == MacroKind::Steps
        || !def.args.is_empty()
        || def.cwd.is_some()
        || !def.env.is_empty()
        || whole.len() > 1
}

/// What the sheet asked for this frame.
#[derive(Default)]
struct Asked {
    add: bool,
    cancel: bool,
    another: Option<usize>,
    allow_all: bool,
}

impl ButtonsView {
    /// Shows the sheet while a deck file waits for it.
    pub(crate) fn show_adding(&mut self, ctx: &Context, store: &MacroStore) {
        let Some(mut adding) = self.adding.take() else {
            return;
        };
        // The sheet stands over the whole window, as tall as the window allows.
        let screen = ctx.content_rect();
        let width = WIDTH.min(screen.width() - 40.0).max(0.0);
        let height = (screen.height() - 24.0).clamp(0.0, 650.0);
        let rect = Rect::from_center_size(screen.center(), vec2(width, height));
        let mut asked = Asked::default();
        let closed = overlay::dialog(
            ctx,
            Id::NULL.with("adding-sheet"),
            rect,
            overlay::DIM,
            false,
            |ui, inside| {
                ui.painter().rect_filled(inside, 18.0, SHEET);
                let mut body = edit_parts::place(ui, inside.shrink(MARGIN));
                asked = paint(&mut body, &mut adding);
            },
        );
        if asked.allow_all {
            if adding.ended {
                for (index, line) in adding.lines.iter().enumerate() {
                    if !line.missing {
                        adding.allowed[index] = true;
                    }
                }
            } else {
                adding.hint = true;
            }
        }
        if adding.ended {
            adding.hint = false;
        }
        if let Some(index) = asked.another {
            self.open_row_programs(ctx, index);
        }
        if asked.add {
            self.add_deck(ctx, store, &adding);
            return;
        }
        if asked.cancel || closed {
            ctx.request_repaint();
            return;
        }
        self.adding = Some(adding);
    }

    /// Stores the deck with the rows that are on, then shows it with the notice and Undo.
    fn add_deck(&mut self, ctx: &Context, store: &MacroStore, adding: &Adding) {
        let now = ctx.input(|i| i.time);
        let name = free_name(&adding.file.name, &self.order);
        let file = DeckFile {
            name: name.clone(),
            buttons: adding.file.buttons.clone(),
        };
        let added = deck_file::add(file, &adding.on_indices());
        let saved = added.map_err(|_| ()).and_then(|defs| {
            let ids: Vec<String> = defs.iter().map(|def| def.id.clone()).collect();
            store.add_deck(defs).map(|()| ids).map_err(|_| ())
        });
        match saved {
            Ok(ids) => {
                let not_allowed = adding.allowed.iter().filter(|on| !**on).count();
                let words = added_words(&name, not_allowed, adding.missing());
                self.fresh.push(name.clone());
                self.order.push(name.clone());
                self.open_page(name.clone());
                self.undo = Some((
                    Undo::Added {
                        ids,
                        page: name,
                        names: words,
                    },
                    now,
                ));
            }
            Err(()) => self.notice(
                "The deck could not be added. Nothing was changed.".into(),
                now,
            ),
        }
        ctx.request_repaint();
    }
}

/// The sentence after an add: the name, the buttons not allowed yet, the programs not here.
pub(crate) fn added_words(name: &str, not_allowed: usize, missing: usize) -> String {
    let mut words = format!("{name} is added.");
    match not_allowed {
        0 => {}
        1 => words.push_str(" 1 button is not allowed yet."),
        n => words.push_str(&format!(" {n} buttons are not allowed yet.")),
    }
    match missing {
        0 => {}
        1 => words.push_str(" One program is not on this PC."),
        n => words.push_str(&format!(" {n} programs are not on this PC.")),
    }
    words
}

/// The sheet's words and rows: its name and small picture, the list, the warning and the buttons.
fn paint(ui: &mut Ui, adding: &mut Adding) -> Asked {
    let mut asked = Asked::default();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Add this deck?")
                .font(fonts::medium(20.0))
                .color(TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = Button {
                picture: Some("x"),
                words: None,
                width: Width::Square,
                ..Button::new(Id::NULL.with("adding-close"), "Close")
            };
            asked.cancel = key::button(ui, &close).acted;
        });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        small_deck(ui, adding);
        ui.vertical(|ui| {
            let width = ui.available_width();
            let mut name = adding.file.name.clone();
            field::field(
                ui,
                Id::NULL.with("adding-name"),
                &mut name,
                "Deck name",
                "Name of the deck",
                width,
            );
            adding.file.name = name.chars().take(model::NAME_LIMIT).collect();
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("What it would do")
                .font(fonts::medium(16.0))
                .color(TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let all = Button {
                enabled: adding.ended,
                tint: crate::look::colors::GREEN,
                ..Button::new(Id::NULL.with("adding-allow-all"), "Allow all")
            };
            let hit = key::button(ui, &all);
            if !adding.ended {
                hit.response.clone().on_hover_text(SCROLL_FIRST);
            }
            asked.allow_all = hit.acted;
        });
    });
    if adding.hint && !adding.ended {
        edit_parts::note(ui, SCROLL_FIRST, SOFT);
    }
    ui.add_space(4.0);
    let list_height = (ui.available_height() - FOOT_ROOM).max(LIST_MIN);
    let output = ScrollArea::vertical()
        .id_salt(("adding-list", adding.file.name.as_str(), adding.lines.len()))
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // The floating bar of the scroll lies over the right edge: the rows keep clear of it.
            let width = ui.max_rect().width() - SCROLL_ROOM;
            ui.set_max_width(width);
            for index in 0..adding.lines.len() {
                row(ui, index, adding, &mut asked);
            }
        });
    let at_end = output.content_size.y <= output.inner_rect.height()
        || output.state.clamped_offset().y + output.inner_rect.height()
            >= output.content_size.y - 2.0;
    adding.ended |= at_end && output.content_size.y > 0.0;
    ui.add_space(10.0);
    edit_parts::note(ui, WARNING, SOFT);
    ui.add_space(8.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let add = Button {
            tint: crate::look::colors::GREEN,
            lit: true,
            ..Button::new(Id::NULL.with("adding-add"), "Add this deck")
        };
        asked.add = key::button(ui, &add).acted;
        asked.cancel =
            key::button(ui, &Button::new(Id::NULL.with("adding-cancel"), "Cancel")).acted;
    });
    asked
}

/// The small picture of the deck: its buttons as small keys in their colours, four in a row.
fn small_deck(ui: &mut Ui, adding: &Adding) {
    let shown = adding.lines.len().min(KEYS_SHOWN);
    let cols = shown.clamp(1, KEYS_PER_ROW);
    let rows = shown.div_ceil(KEYS_PER_ROW).max(1);
    let size = vec2(
        cols as f32 * KEY + (cols as f32 - 1.0) * KEY_GAP,
        rows as f32 * KEY + (rows as f32 - 1.0) * KEY_GAP,
    );
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    for (index, line) in adding.lines.iter().take(shown).enumerate() {
        let col = (index % KEYS_PER_ROW) as f32;
        let row = (index / KEYS_PER_ROW) as f32;
        let at = Rect::from_min_size(
            pos2(
                area.left() + col * (KEY + KEY_GAP),
                area.top() + row * (KEY + KEY_GAP),
            ),
            vec2(KEY, KEY),
        );
        let tint = tint_of(&line.color);
        ui.painter().rect_filled(at, key::corners(7.0), tint.deep);
        key::picture(ui.painter(), at.center(), line.picture, 17.0, TEXT);
    }
}

/// One row: the picture in its colour, one sentence (and "Not on this PC" under it when a
/// program is missing), "See it" when there is more, and the switch or "Choose another".
fn row(ui: &mut Ui, index: usize, adding: &mut Adding, asked: &mut Asked) {
    let line = adding.lines[index].clone();
    let at = edit_parts::row(ui, ROW_HEIGHT);
    let tint = tint_of(&line.color);
    key::picture(
        ui.painter(),
        pos2(at.left() + 14.0, at.center().y),
        line.picture,
        22.0,
        tint.bright,
    );
    let words_left = at.left() + 40.0;
    let mut words = edit_parts::place(ui, at);
    let text_top = if line.missing {
        at.center().y - 10.0
    } else {
        at.center().y - 9.0
    };
    words.painter().text(
        pos2(words_left, text_top),
        egui::Align2::LEFT_TOP,
        &line.sentence,
        fonts::text(15.0),
        TEXT,
    );
    if line.missing {
        words.painter().text(
            pos2(words_left, text_top + 19.0),
            egui::Align2::LEFT_TOP,
            NOT_HERE,
            fonts::text(13.0),
            SOFT,
        );
    }
    words.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if line.missing {
            let another = Button::new(Id::NULL.with(("another", index)), "Choose another");
            if key::button(ui, &another).acted {
                asked.another = Some(index);
            }
        } else {
            let mut on = adding.allowed[index];
            if switch::switch(
                ui,
                Id::NULL.with(("allow", index)),
                &line.sentence,
                &mut on,
                true,
            ) {
                adding.allowed[index] = on;
            }
        }
        if line.more {
            let seen = adding.seen[index];
            let see = Button {
                picture: Some("eye"),
                width: Width::Fit,
                ..Button::new(
                    Id::NULL.with(("see", index)),
                    if seen { "Hide it" } else { "See it" },
                )
            };
            if key::button(ui, &see).acted {
                adding.seen[index] = !seen;
            }
        }
    });
    if line.more && adding.seen[index] {
        whole_block(ui, &line.whole);
    }
    ui.add_space(ROW_GAP);
}

/// The whole command or script: a dark monospace block, at most `SEE_LINES` high, then it scrolls.
fn whole_block(ui: &mut Ui, whole: &[String]) {
    egui::Frame::new()
        .fill(TRAY)
        .corner_radius(key::corners(10.0))
        .inner_margin(10.0)
        .stroke(egui::Stroke::new(1.0, LINE))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .max_height(SEE_LINES as f32 * SEE_LINE)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in whole {
                        ui.label(
                            egui::RichText::new(line)
                                .font(fonts::fixed(13.0))
                                .color(TEXT),
                        );
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::super::screen_tests::*;
    use super::*;

    const FILE: &str = r#"
version = 1
name = "Stream"

[[macros]]
id = "obs"
label = "OBS"
command = "obs"

[[macros]]
id = "clip"
label = "Clip"
kind = "script"
interpreter = "sh"
script = "echo clip"
"#;

    fn adding_of(file: &str, programs: &[Program], taken: &[String]) -> Adding {
        Adding::new(
            deck_file::read(file).expect("a readable deck"),
            programs,
            taken,
        )
    }

    #[test]
    fn every_switch_is_off_and_the_deck_is_added_with_the_rows_that_are_on() {
        let mut screen = Screen::with(&[("xx", "One")]);
        screen.view.adding = Some(adding_of(FILE, &[], &[]));
        screen.settle();
        assert!(screen.find("Add this deck?").is_some());
        assert!(
            screen
                .view
                .adding
                .as_ref()
                .is_some_and(|a| a.allowed.iter().all(|on| !on))
        );
        screen.click_on("Add this deck");
        assert!(screen.view.adding.is_none());
        assert_eq!(screen.view.open.as_deref(), Some("Stream"));
        let added: Vec<_> = screen
            .handles
            .store
            .list()
            .into_iter()
            .filter(|def| def.group == "Stream")
            .collect();
        assert_eq!(added.len(), 2);
        assert!(added.iter().all(|def| !def.allowed));
    }

    #[test]
    fn allow_all_waits_for_the_end_of_the_list() {
        let adding = adding_of(FILE, &[], &[]);
        assert!(
            !adding.ended,
            "a list with rows is not seen to its end at once"
        );
        assert_eq!(adding.on_indices(), Vec::<usize>::new());
    }

    #[test]
    fn a_name_that_exists_gets_the_next_number() {
        let taken = ["Stream".to_string(), "Stream 2".to_string()];
        assert_eq!(free_name("Stream", &[]), "Stream");
        assert_eq!(free_name("Stream", &taken), "Stream 3");
        assert_eq!(free_name("  ", &[]), "Deck");
    }

    #[test]
    fn an_address_shows_its_real_host_without_the_user_part() {
        assert_eq!(host_of("https://www.twitch.tv/name"), "twitch.tv");
        assert_eq!(host_of("https://twitch.tv@evil.example/x"), "evil.example");
        assert_eq!(
            host_of("https://xn--twitch-tv-9ya.example/"),
            "xn--twitch-tv-9ya.example"
        );
    }

    #[test]
    fn the_sentence_names_the_thing_and_the_sentence_of_a_script_says_so() {
        let adding = adding_of(FILE, &[], &[]);
        assert_eq!(adding.lines[0].sentence, "Opens obs");
        assert_eq!(adding.lines[1].sentence, "Runs a script");
        assert!(adding.lines[1].more);
        assert!(!adding.lines[0].more);
    }

    #[test]
    fn the_words_after_an_add_count_what_is_not_allowed_and_not_here() {
        assert_eq!(
            added_words("Stream 2", 2, 1),
            "Stream 2 is added. 2 buttons are not allowed yet. One program is not on this PC."
        );
        assert_eq!(added_words("Stream", 0, 0), "Stream is added.");
    }
}
