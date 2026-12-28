//! "New deck": the choice of an empty deck or of a deck from a file, a file dropped on the
//! window, and the reading of a deck file (its sheet "Add this deck?" comes next).

use std::path::Path;

use deck_host::macros::deck_file::{self, BadFile, DeckFile};
use eframe::egui::{Context, Id, Ui};

use super::ButtonsView;
use super::actions::Window;
use super::adding::Adding;
use super::files::Purpose;
use crate::look::list::{self, Columns, Entry, Event};

/// Reads a deck file: at most `deck_file::MAX_BYTES`, UTF-8, and a version and shape the
/// reader knows. Nothing else of the file is looked at.
pub(crate) fn read_deck(path: &Path) -> Result<DeckFile, BadFile> {
    let size = std::fs::metadata(path)
        .map_err(|_| BadFile::Unreadable)?
        .len();
    if size > deck_file::MAX_BYTES as u64 {
        return Err(BadFile::TooBig);
    }
    let text = std::fs::read_to_string(path).map_err(|_| BadFile::Unreadable)?;
    deck_file::read(&text)
}

impl ButtonsView {
    /// The two ways of a new deck, under New deck.
    pub(crate) fn new_deck_choice(&mut self, ui: &mut Ui) {
        let Some(anchor) = self.new_deck_menu else {
            return;
        };
        let entries = [
            Entry {
                picture: Some("plus"),
                name: "Empty deck",
                note: None,
                chosen: false,
                enabled: true,
            },
            Entry {
                picture: Some("folder-open"),
                name: "From a file",
                note: None,
                chosen: false,
                enabled: true,
            },
        ];
        match list::list(
            ui,
            Id::NULL.with("new-deck-choice"),
            anchor,
            &entries,
            true,
            Columns::One,
        ) {
            Some(Event::Picked(0)) => {
                self.new_deck_menu = None;
                self.new_page();
            }
            Some(Event::Picked(_)) => {
                self.new_deck_menu = None;
                let ctx = ui.ctx().clone();
                if self.files.there_is_a_window() {
                    self.files
                        .start(&ctx, Purpose::NewDeck, false, "Choose a deck file");
                } else {
                    self.window = Some(Window::DeckPath {
                        path: String::new(),
                        focus: true,
                    });
                }
            }
            Some(Event::Closed) => self.new_deck_menu = None,
            None => {}
        }
    }

    /// A deck file chosen in the file window or dropped on the window.
    pub(crate) fn deck_file_chosen(&mut self, ctx: &Context, path: &Path) {
        let now = ctx.input(|i| i.time);
        match read_deck(path) {
            Ok(file) => self.adding = Some(Adding::new(file, self.programs.list(), &self.order)),
            Err(bad) => self.notice(bad.words().to_string(), now),
        }
        ctx.request_repaint();
    }

    /// A file dropped on the window does the same as a chosen one.
    pub(crate) fn take_dropped_file(&mut self, ctx: &Context) {
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .find(|path| !path.as_os_str().is_empty())
        });
        if let Some(path) = dropped {
            self.deck_file_chosen(ctx, &path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_or_newer_file_is_refused_and_nothing_is_read_from_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("Broken.deck");
        std::fs::write(&path, "version = 2\nname = \"Stream\"\n").expect("written");
        assert_eq!(read_deck(&path), Err(BadFile::Unreadable));
        assert_eq!(
            read_deck(&dir.path().join("missing.deck")),
            Err(BadFile::Unreadable)
        );
    }

    #[test]
    fn a_file_over_the_size_limit_is_refused() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("Big.deck");
        std::fs::write(&path, vec![b'a'; deck_file::MAX_BYTES + 1]).expect("written");
        assert_eq!(read_deck(&path), Err(BadFile::TooBig));
    }
}
