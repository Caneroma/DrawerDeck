//! What the windows of "Your Decks" do to a button: opening them, taking a
//! choice, a program, a file or a picture, and closing. Nothing is made before
//! a choice is taken.

use std::path::{Path, PathBuf};

use deck_host::macros::MacroStore;
use deck_host::programs::Program;
use eframe::egui::{self, Context, Id, Rect, vec2};

use super::choices::{self, Choice, Filled};
use super::edit::Touch;
use super::edit_fields::Command;
use super::edit_parts;
use super::files::{self, Purpose};
use super::model::Item;
use super::overlay::{self, Search};
use super::program_window;
use super::show_once::Looks;
use super::switch_form::{self, ProgramFor};
use super::{ButtonsView, Snapshot};
use crate::host::MacroHandles;
use crate::look::colors::SHEET;
use crate::look::field;
use crate::look::key::{self, Button};
use tokio::runtime::Handle;

/// What "Choose a program" is for: a part of a button, or a deck that shows itself when
/// a program is in front.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ProgramTarget {
    Item(Item),
    Deck(String),
    /// A row of "Add this deck?" whose program is not on this PC.
    Row(usize),
}

/// The window that is open over the section.
pub(crate) enum Window {
    /// "From a file" where this PC has no file window: the path of the deck file is typed.
    /// `focus`: the path field takes the focus when the window opens.
    DeckPath { path: String, focus: bool },
    /// "Choose a program" for `target`.
    Programs {
        target: ProgramTarget,
        /// The part of the button the program is chosen for.
        slot: ProgramFor,
        search: Search,
        path: String,
        /// The path field is to take the keyboard.
        focus_path: bool,
        note: Option<&'static str>,
    },
}

/// Why the programs that use the mic cannot be shown.
const MIC_UNKNOWN: &str = "This PC cannot tell which programs use the mic.";

impl ButtonsView {
    /// The looks the dialog reads: the ones a test feeds, else the PC's own, read
    /// on a thread of their own.
    pub(crate) fn looks_for_show_once(&mut self) -> Looks {
        self.test_looks
            .take()
            .unwrap_or_else(|| Looks::start(self.programs.list().to_vec()))
    }

    /// The list of programs, read anew, with the words typed before it is opened.
    pub(crate) fn open_programs(
        &mut self,
        ctx: &Context,
        target: Item,
        typed: &str,
        slot: ProgramFor,
    ) {
        self.edit.recording = false;
        self.files.stop();
        self.programs.refresh(ctx);
        if slot == ProgramFor::Way {
            self.programs.refresh_mic(ctx);
        }
        self.window = Some(Window::Programs {
            target: ProgramTarget::Item(target),
            slot,
            search: Search {
                query: typed.to_string(),
                ..Search::open(ctx)
            },
            path: String::new(),
            focus_path: false,
            note: None,
        });
    }

    /// The list of programs for the deck `page`: the program in front brings it to the phone.
    pub(crate) fn open_deck_programs(&mut self, ctx: &Context, page: &str) {
        self.edit.recording = false;
        self.files.stop();
        self.programs.refresh(ctx);
        self.window = Some(Window::Programs {
            target: ProgramTarget::Deck(page.to_string()),
            slot: ProgramFor::Deck,
            search: Search::open(ctx),
            path: String::new(),
            focus_path: false,
            note: None,
        });
    }

    /// The list of programs for a row of "Add this deck?" that names a program not on this PC.
    pub(crate) fn open_row_programs(&mut self, ctx: &Context, index: usize) {
        self.files.stop();
        self.programs.refresh(ctx);
        self.window = Some(Window::Programs {
            target: ProgramTarget::Row(index),
            slot: ProgramFor::Deck,
            search: Search::open(ctx),
            path: String::new(),
            focus_path: false,
            note: None,
        });
    }

    /// Row `index` of "Add this deck?" runs `program` from this PC.
    fn row_program(&mut self, ctx: &Context, index: usize, program: &Program) {
        if let Some(adding) = self.adding.as_mut() {
            adding.choose(index, program, self.programs.list());
        }
        ctx.request_repaint();
    }

    /// Makes `page` follow `program` in the layout file. The deck the program left is named
    /// in a line of the window.
    pub(crate) fn follow_program(&mut self, ctx: &Context, page: &str, program: &Program) {
        let Some(layout) = self.layout.clone() else {
            return;
        };
        let words = match layout.set_follow(page, &program.name) {
            Ok(Some(left)) => format!("{} moved here from {left}.", program.name),
            Ok(None) => return ctx.request_repaint(),
            Err(_) => "This program cannot be set to this deck.".to_string(),
        };
        self.notice(words, ctx.input(|i| i.time));
        ctx.request_repaint();
    }

    /// A path field has taken the file window's place: it gets the keyboard.
    pub(crate) fn path_field_wanted(&mut self) {
        match &mut self.window {
            Some(Window::Programs { focus_path, .. }) => *focus_path = true,
            _ => self.keyboard.focus_name = true,
        }
    }

    /// Closes the window that is open, without a change.
    fn close_window(&mut self, ctx: &Context, search: &Search) {
        self.window = None;
        self.keyboard.give_back = search.return_to;
        ctx.request_repaint();
    }

    /// What the app fills in for the button as it is now. A website's name that
    /// the person typed is not the app's: none of it is taken as the app's, so
    /// that it stays when the choice changes.
    pub(crate) fn filled_now(&self) -> Filled {
        let command = Command::of(&self.edit.form.program, &self.programs);
        let mut now = choices::filled(self.edit.choice, &self.edit.form, command.program);
        if self.edit.choice == Choice::Website && self.edit.name_typed {
            now.name.clear();
        }
        now
    }

    /// The column's form has become a button of `choice`: stored if it can be.
    pub(crate) fn changed(&mut self, store: &MacroStore, snap: &Snapshot, choice: Choice) {
        // The states of the steps of the last try are shown until the next change.
        if self.edit.form.kind == deck_host::macros::MacroKind::Steps {
            self.edit.run_id = None;
        }
        self.edit.choice = choice;
        self.edit.extra_text = None;
        self.edit.path_text = None;
        self.edit.name_before = self.edit.form.label.clone();
        let now = Touch {
            now: true,
            ..Touch::default()
        };
        self.apply_touch(store, snap, now);
        // Where something is still missing, the keyboard goes there.
        if self.edit.note.is_some() {
            self.keyboard.focus_name = true;
        }
    }

    /// Makes the part of the button that `slot` names take `program`: what a
    /// press starts, the program of a way, or what a press for off starts.
    fn apply_program(
        &mut self,
        store: &MacroStore,
        snap: &Snapshot,
        target: &Item,
        slot: ProgramFor,
        program: &Program,
    ) {
        match slot {
            ProgramFor::Deck => {}
            ProgramFor::Way | ProgramFor::Off => {
                if self.edit.item.as_ref() != Some(target) {
                    return;
                }
                match slot {
                    ProgramFor::Way => switch_form::set_way_program(&mut self.edit.form, program),
                    _ => switch_form::set_off_program(&mut self.edit.form, program),
                }
                let choice = choices::of_form(&self.edit.form);
                self.changed(store, snap, choice);
            }
        }
    }

    /// Takes what the file window or the path field named.
    pub(crate) fn file_chosen(
        &mut self,
        ctx: &Context,
        store: &MacroStore,
        snap: &Snapshot,
        purpose: Purpose,
        path: PathBuf,
    ) {
        match purpose {
            Purpose::Program(item, slot) => {
                self.program_file(ctx, store, snap, &item, &path, slot);
            }
            Purpose::Follow(page) => self.follow_file(ctx, &page, &path),
            Purpose::NewDeck => self.deck_file_chosen(ctx, &path),
            Purpose::Another(index) => self.another_file(ctx, index, &path),
            Purpose::Way(kind) => self.way_file_chosen(ctx, store, snap, kind, path),
            Purpose::ButtonFile(item) => {
                if let Err(words) = self.button_file_chosen(ctx, store, snap, &item, &path) {
                    self.notice(words.to_string(), ctx.input(|i| i.time));
                }
            }
        }
    }

    /// A program that is not in the list, for a row of "Add this deck?": its file.
    fn another_file(&mut self, ctx: &Context, index: usize, path: &Path) {
        match files::program_of_file(path) {
            Ok(program) => {
                self.window = None;
                self.keyboard.window_closing = true;
                self.row_program(ctx, index, &program);
            }
            Err(words) => match &mut self.window {
                Some(Window::Programs { note, .. }) => *note = Some(words),
                _ => self.notice(words.to_string(), ctx.input(|i| i.time)),
            },
        }
    }

    /// A program that is not in the list, for a deck that follows it: its file.
    fn follow_file(&mut self, ctx: &Context, page: &str, path: &Path) {
        match files::program_of_file(path) {
            Ok(program) => {
                self.window = None;
                self.keyboard.window_closing = true;
                self.follow_program(ctx, page, &program);
            }
            Err(words) => match &mut self.window {
                Some(Window::Programs { note, .. }) => *note = Some(words),
                _ => self.notice(words.to_string(), ctx.input(|i| i.time)),
            },
        }
    }

    /// A program that is not in the list: its file.
    fn program_file(
        &mut self,
        ctx: &Context,
        store: &MacroStore,
        snap: &Snapshot,
        item: &Item,
        path: &Path,
        slot: ProgramFor,
    ) {
        match files::program_of_file(path) {
            Ok(program) => {
                if matches!(self.window, Some(Window::Programs { .. })) {
                    self.window = None;
                    self.keyboard.window_closing = true;
                }
                self.apply_program(store, snap, item, slot, &program);
            }
            Err(words) => match &mut self.window {
                Some(Window::Programs { note, .. }) => *note = Some(words),
                _ => self.edit.note = Some(words.to_string()),
            },
        }
        ctx.request_repaint();
    }

    /// Draws the open window, over `area`, the section, and acts on it.
    pub(crate) fn show_window(
        &mut self,
        ctx: &Context,
        handles: &MacroHandles,
        runtime: Option<&Handle>,
        snap: &Snapshot,
        area: Rect,
    ) {
        let store = handles.store.as_ref();
        // A button that flies and a sheet that fades are drawn whether or not a way is open.
        self.show_flight(ctx, snap, area);
        if self.way.is_some() {
            return self.show_way(ctx, handles, runtime, snap, area);
        }
        self.show_adding(ctx, store);
        if self.window.is_none() {
            return;
        }
        self.run_window(ctx, store, snap);
        if self.window.is_none() {
            self.keyboard.window_closing = true;
        }
    }

    /// The path field of "From a file" on a PC without a file window: Open reads the file.
    fn deck_path_window(&mut self, ctx: &Context, mut path: String, focus: bool) {
        let screen = ctx.content_rect();
        let rect = Rect::from_center_size(screen.center(), vec2(520.0, 190.0));
        let mut open = false;
        let mut cancel = false;
        let field_id = Id::NULL.with("deck-path-field");
        if focus {
            ctx.memory_mut(|memory| memory.request_focus(field_id));
        }
        // Enter is Open, as the button is, while a path is typed.
        let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter));
        let closed = overlay::dialog(
            ctx,
            Id::NULL.with("deck-path"),
            rect,
            overlay::DIM,
            false,
            |ui, inside| {
                ui.painter().rect_filled(inside, 18.0, SHEET);
                let mut body = edit_parts::place(ui, inside.shrink(22.0));
                edit_parts::label(&mut body, "From a file: the path of a .deck file");
                let width = body.available_width();
                field::field(
                    &mut body,
                    field_id,
                    &mut path,
                    "/home/you/Downloads/Stream.deck",
                    "Path of the deck file",
                    width,
                );
                body.add_space(18.0);
                body.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let open_button = Button {
                        enabled: !path.trim().is_empty(),
                        tint: crate::look::colors::GREEN,
                        lit: true,
                        ..Button::new(Id::NULL.with("deck-path-open"), "Open")
                    };
                    open = key::button(ui, &open_button).acted;
                    cancel = key::button(
                        ui,
                        &Button::new(Id::NULL.with("deck-path-cancel"), "Cancel"),
                    )
                    .acted;
                });
            },
        );
        if open || (enter && !path.trim().is_empty()) {
            self.window = None;
            self.keyboard.window_closing = true;
            self.deck_file_chosen(ctx, Path::new(path.trim()));
        } else if cancel || closed {
            self.window = None;
            self.keyboard.window_closing = true;
        } else {
            self.window = Some(Window::DeckPath { path, focus: false });
        }
    }

    fn run_window(&mut self, ctx: &Context, store: &MacroStore, snap: &Snapshot) {
        let Some(window) = self.window.take() else {
            return;
        };
        match window {
            Window::DeckPath { path, focus } => self.deck_path_window(ctx, path, focus),
            Window::Programs {
                target,
                slot,
                mut search,
                mut path,
                mut focus_path,
                note,
            } => {
                let way = slot == ProgramFor::Way;
                let note = note.or((way && self.programs.mic_unknown()).then_some(MIC_UNKNOWN));
                let foot = program_window::Foot {
                    file_window: self.files.there_is_a_window(),
                    waiting: self.files.waiting(),
                    path: &mut path,
                    focus_path: &mut focus_path,
                    note,
                    way,
                };
                let shown = match &target {
                    ProgramTarget::Item(item) => self.chosen.as_ref() == Some(item),
                    ProgramTarget::Deck(_) | ProgramTarget::Row(_) => true,
                };
                let answer = if shown {
                    program_window::show(ctx, &mut search, &mut self.programs, foot)
                } else {
                    program_window::Answer::Closed
                };
                let back = |target, search, path, note| Window::Programs {
                    target,
                    slot,
                    search,
                    path,
                    focus_path,
                    note,
                };
                match answer {
                    program_window::Answer::Stays => {
                        self.window = Some(back(target, search, path, note));
                    }
                    program_window::Answer::Closed => {
                        self.files.stop();
                        self.close_window(ctx, &search);
                    }
                    program_window::Answer::Chose(program) => match &target {
                        ProgramTarget::Item(item) => {
                            self.apply_program(store, snap, item, slot, &program);
                            ctx.request_repaint();
                        }
                        ProgramTarget::Deck(page) => self.follow_program(ctx, page, &program),
                        ProgramTarget::Row(index) => self.row_program(ctx, *index, &program),
                    },
                    program_window::Answer::FindFile => {
                        let purpose = match &target {
                            ProgramTarget::Item(item) => Purpose::Program(item.clone(), slot),
                            ProgramTarget::Deck(page) => Purpose::Follow(page.clone()),
                            ProgramTarget::Row(index) => Purpose::Another(*index),
                        };
                        self.files.start(ctx, purpose, false, "Choose a program");
                        self.window = Some(back(target, search, path, None));
                    }
                    program_window::Answer::StopWaiting => {
                        self.files.stop();
                        self.window = Some(back(target, search, path, note));
                    }
                    program_window::Answer::UseFile(file) => match target.clone() {
                        ProgramTarget::Item(item) => {
                            self.window = Some(back(target, search, path, note));
                            self.program_file(ctx, store, snap, &item, &file, slot);
                        }
                        ProgramTarget::Deck(page) => {
                            self.window = Some(back(target, search, path, note));
                            self.follow_file(ctx, &page, &file);
                        }
                        ProgramTarget::Row(index) => {
                            self.window = Some(back(target, search, path, note));
                            self.another_file(ctx, index, &file);
                        }
                    },
                }
            }
        }
    }
}
