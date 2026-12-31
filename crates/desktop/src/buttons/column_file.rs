//! The file of the button in the column: one that is gone is chosen again, and a script
//! button can be linked to the file it was copied from.

use std::path::Path;

use deck_host::macros::MacroStore;
use deck_host::macros::registry::MacroKind;
use eframe::egui::{Context, Id, Ui};

use super::choices::Choice;
use super::edit_parts::{self, place, row};
use super::files::Purpose;
use super::model::Item;
use super::way::Way;
use super::way::change::Change;
use super::way::search::Search as Cache;
use super::{ButtonsView, Snapshot, Undo, open_file, widgets};
use crate::look::colors::{AMBER, SOFT};
use crate::look::key::{self, Button, Width};
use crate::macros::model::MacroForm;

pub const GONE: &str = "This file is not where it was.";
pub const AGAIN: &str = "Choose it again";
pub const HAVE_FILE: &str = "Do you have it as a file?";
pub const LINK: &str = "Link to the file";
pub const NOT_A_SCRIPT: &str = "This file cannot run quietly. Choose the script's file.";
/// The room under the button: the column's own gap.
const GAP: f32 = 14.0;

/// A script that only runs can be linked: one that shows on and off has more than its text.
fn linkable(form: &MacroForm) -> bool {
    form.kind == MacroKind::Script && form.switch.is_none()
}

impl ButtonsView {
    /// The line about the file with its button, for a button that has either.
    pub(crate) fn file_rows(&mut self, ui: &mut Ui, store: &MacroStore, snap: &Snapshot) {
        let form = &self.edit.form;
        let (words, colour, button) =
            if form.kind == MacroKind::Open && open_file::seen(&form.file).gone {
                (GONE, AMBER.bright, AGAIN)
            } else if linkable(form) {
                (HAVE_FILE, SOFT, LINK)
            } else {
                return;
            };
        edit_parts::note(ui, words, colour);
        ui.add_space(8.0);
        let at = row(ui, widgets::BUTTON_HEIGHT);
        let ask = Button {
            width: Width::Fit,
            ..Button::new(Id::NULL.with("buttons-edit-file"), button)
        };
        if key::button(&mut place(ui, at), &ask).acted {
            self.choose_button_file(ui.ctx(), store, snap);
        }
        ui.add_space(GAP);
    }

    /// Asks for a file for the chosen button: in the PC's file window, or, without one, in a
    /// field on a sheet of its own.
    pub(crate) fn choose_button_file(
        &mut self,
        ctx: &Context,
        store: &MacroStore,
        snap: &Snapshot,
    ) {
        let Some(item) = self.edit.item.clone() else {
            return;
        };
        self.flush_before_leaving(store, snap);
        if self.files.there_is_a_window() {
            self.files
                .start(ctx, Purpose::ButtonFile(item), false, "Choose a file");
        } else {
            let change = Change {
                item,
                choice: self.edit.choice,
                form: self.edit.form.clone(),
            };
            let field = super::overlay::Search::open(ctx);
            self.way = Some(Way::writing_file(change, field, Cache::read()));
        }
        ctx.request_repaint();
    }

    /// The file chosen for the button `item`: a script is linked to it, another button takes
    /// it as "Change" would. Nothing happens when the column no longer shows that button.
    pub(crate) fn button_file_chosen(
        &mut self,
        ctx: &Context,
        store: &MacroStore,
        snap: &Snapshot,
        item: &Item,
        path: &Path,
    ) -> Result<(), &'static str> {
        if self.edit.item.as_ref() != Some(item) {
            return Ok(());
        }
        let (choice, taken) = open_file::made(path, self.programs.list())?;
        if linkable(&self.edit.form) {
            return self.link_to_file(store, snap, choice, &taken);
        }
        let change = Change {
            item: item.clone(),
            choice: self.edit.choice,
            form: self.edit.form.clone(),
        };
        self.apply_change(ctx, store, snap, &change, choice, &taken);
        Ok(())
    }

    /// The script button becomes one that runs `taken`'s file quietly: its name, look, place,
    /// size, time limit and question stay. The bar's Undo gives the script back.
    fn link_to_file(
        &mut self,
        store: &MacroStore,
        snap: &Snapshot,
        choice: Choice,
        taken: &MacroForm,
    ) -> Result<(), &'static str> {
        if choice != Choice::Open || !open_file::seen(&taken.file).quiet_fits {
            return Err(NOT_A_SCRIPT);
        }
        let before = self.edit.form.clone();
        self.edit.form.kind = MacroKind::Open;
        self.edit.form.file.clone_from(&taken.file);
        self.edit.form.quiet = true;
        self.edit.form.script.clear();
        self.edit.form.interpreter = None;
        self.edit.forget_result();
        self.changed(store, snap, Choice::Open);
        if self.edit.note.is_none() {
            let words = format!("Linked to {}", open_file::file_name(&taken.file));
            let form = Box::new(before);
            self.undo = Some((Undo::Linked { form, words }, snap.clock));
        }
        Ok(())
    }
}
