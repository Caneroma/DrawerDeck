//! What the windows of "Your Decks" do to a button: opening them, taking a
//! choice, a program, a file or a picture, and closing. Nothing is made before
//! a choice is taken.

use std::path::{Path, PathBuf};

use deck_host::macros::MacroStore;
use deck_host::programs::Program;
use eframe::egui::{Context, Rect};

use super::choices::{self, Choice, Filled};
use super::edit::Touch;
use super::edit_fields::Command;
use super::files::{self, Purpose};
use super::model::Item;
use super::overlay::Search;
use super::program_window;
use super::show_once::Looks;
use super::switch_form::{self, ProgramFor};
use super::{ButtonsView, Snapshot};
use crate::host::MacroHandles;
use tokio::runtime::Handle;

/// The window that is open over the section.
pub(crate) enum Window {
    /// "Choose a program" for `target`.
    Programs {
        target: Item,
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
            target,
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
            Purpose::Way(kind) => self.way_file_chosen(ctx, store, snap, kind, path),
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
        if self.window.is_none() {
            return;
        }
        self.run_window(ctx, store, snap);
        if self.window.is_none() {
            self.keyboard.window_closing = true;
        }
    }

    fn run_window(&mut self, ctx: &Context, store: &MacroStore, snap: &Snapshot) {
        let Some(window) = self.window.take() else {
            return;
        };
        match window {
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
                let answer = if self.chosen.as_ref() == Some(&target) {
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
                    program_window::Answer::Chose(program) => {
                        self.apply_program(store, snap, &target, slot, &program);
                        ctx.request_repaint();
                    }
                    program_window::Answer::FindFile => {
                        let purpose = Purpose::Program(target.clone(), slot);
                        self.files.start(ctx, purpose, false, "Choose a program");
                        self.window = Some(back(target, search, path, None));
                    }
                    program_window::Answer::StopWaiting => {
                        self.files.stop();
                        self.window = Some(back(target, search, path, note));
                    }
                    program_window::Answer::UseFile(file) => {
                        self.window = Some(back(target.clone(), search, path, note));
                        self.program_file(ctx, store, snap, &target, &file, slot);
                    }
                }
            }
        }
    }
}
