//! What is done to a whole deck: opening it, renaming it, moving it along the
//! row, deleting it with Undo, taking a button to it, and the list of all decks.
//! A deck is the buttons that share a group in the file; an empty one lives in
//! the window only.

use deck_host::macros::MacroStore;
use eframe::egui::{Id, Ui};

use super::edit_model::group_of_page;
use super::model::{self, Item};
use super::{ButtonsView, Snapshot, Undo, ops, tabs};
use crate::look::list::{self, Columns, Entry, Event};

/// Whether stored buttons stand on `page`.
fn stored_on(snap: &Snapshot, page: &str) -> bool {
    snap.defs
        .iter()
        .any(|d| model::page_of_group(&d.group) == page)
}

impl ButtonsView {
    /// Opens `page` and chooses it.
    pub(crate) fn open_page(&mut self, page: String) {
        self.chosen = None;
        self.open = Some(page);
    }

    /// Gives the stored buttons of `page` the name `name`, and the window's own
    /// copies of it. A failed write keeps the old name and says why.
    pub(crate) fn rename(&mut self, store: &MacroStore, snap: &Snapshot, page: &str, name: &str) {
        match ops::rename_page(store, &snap.defs, page, name) {
            Ok(()) => {
                for entry in self.order.iter_mut().chain(self.fresh.iter_mut()) {
                    if entry == page {
                        *entry = name.to_string();
                    }
                }
                if self.open.as_deref() == Some(page) {
                    self.open = Some(name.to_string());
                }
                self.tabs.renamed(page, name);
                // What Undo would put back goes to the deck under its new name.
                match &mut self.undo {
                    Some((
                        Undo::Button {
                            removed, page: of, ..
                        },
                        _,
                    )) if of == page => {
                        of.clone_from(&name.to_string());
                        removed.1.group = group_of_page(name);
                    }
                    _ => {}
                }
            }
            Err(error) => self.notice(format!("Could not save that. {error}"), snap.clock),
        }
    }

    /// Writes the buttons of `page` where the row has the deck, if the file has
    /// the decks in another order: it knows a deck by its buttons only, so one
    /// that had none lands wherever its first is written.
    pub(crate) fn settle_place(
        &self,
        store: &MacroStore,
        snap: &Snapshot,
        page: &str,
    ) -> Result<(), String> {
        let now = Snapshot::after(snap, store);
        let stored = model::stored_pages(&now.groups());
        let wanted: Vec<&String> = self.order.iter().filter(|p| stored.contains(p)).collect();
        if stored.iter().eq(wanted) {
            return Ok(());
        }
        let before = self.stored_after(&now, page);
        ops::move_page(store, &now.defs, page, before.as_deref())
    }

    /// The first deck after `page` in the row that has stored buttons.
    pub(crate) fn stored_after(&self, snap: &Snapshot, page: &str) -> Option<String> {
        let at = self.order.iter().position(|name| name == page)?;
        self.order[at + 1..]
            .iter()
            .find(|name| stored_on(snap, name))
            .cloned()
    }

    /// Moves the deck at `from` to `to` in the row and stores it, before the next stored deck.
    pub(crate) fn move_page(
        &mut self,
        store: &MacroStore,
        snap: &Snapshot,
        from: usize,
        to: usize,
    ) {
        // A place taken from an earlier frame may be past the end by now.
        if to >= self.order.len() {
            return;
        }
        let Some(page) = self.order.get(from).cloned() else {
            return;
        };
        let order = model::moved(&self.order, from, to);
        let before = order[to + 1..]
            .iter()
            .find(|name| stored_on(snap, name))
            .cloned();
        match ops::move_page(store, &snap.defs, &page, before.as_deref()) {
            Ok(()) => self.order = order,
            Err(error) => self.notice(format!("Could not save that. {error}"), snap.clock),
        }
    }

    /// Whether the open deck may be deleted: the last one only when it is empty.
    pub(crate) fn can_delete_deck(&self, snap: &Snapshot) -> bool {
        self.open.is_some() && (self.order.len() > 1 || self.page_items(snap).is_empty())
    }

    /// Deletes the open deck and every button on it, with Undo.
    pub(crate) fn delete_page(&mut self, store: &MacroStore, snap: &Snapshot) {
        let Some(page) = self.open.clone() else {
            return;
        };
        let index = self.order.iter().position(|p| *p == page).unwrap_or(0);
        match ops::delete_page(store, &snap.defs, &page) {
            Ok(removed) => {
                let fresh = self.fresh.contains(&page);
                self.order.retain(|p| *p != page);
                self.fresh.retain(|p| *p != page);
                let next = self
                    .order
                    .get(index.min(self.order.len().saturating_sub(1)))
                    .cloned();
                match next {
                    Some(next) => self.open_page(next),
                    None => {
                        self.chosen = None;
                        self.open = None;
                    }
                }
                self.undo = Some((
                    Undo::Page {
                        page,
                        index,
                        removed,
                        fresh,
                    },
                    snap.clock,
                ));
            }
            Err(error) => self.notice(format!("Could not save that. {error}"), snap.clock),
        }
    }

    /// A deck that the window has emptied stays in the row, to be filled again or deleted.
    pub(crate) fn keep_deck(&mut self, page: &str) {
        if !self.fresh.iter().any(|p| p == page) {
            self.fresh.push(page.to_string());
        }
    }

    /// Takes a button of the open deck to the end of `page`. The window stays on
    /// the deck it shows, and the button that took the place is chosen.
    pub(crate) fn move_button(
        &mut self,
        store: &MacroStore,
        snap: &Snapshot,
        item: &Item,
        page: &str,
    ) {
        let Some(from) = self.open.clone() else {
            return;
        };
        if from == page {
            return;
        }
        let items = self.page_items(snap);
        let at = items.iter().position(|i| i == item).unwrap_or(0);
        match item {
            Item::Stored(id) => {
                let before = self.stored_after(snap, page);
                if let Err(error) = ops::move_button(store, id, page, before.as_deref()) {
                    self.notice(format!("Could not save that. {error}"), snap.clock);
                    return;
                }
            }
        }
        let remaining: Vec<&Item> = items.iter().filter(|i| *i != item).collect();
        self.chosen = remaining
            .get(at.min(remaining.len().saturating_sub(1)))
            .map(|i| (*i).clone());
        if remaining.is_empty() {
            self.keep_deck(&from);
        }
    }

    /// All decks: every deck with how many buttons it has, two columns.
    pub(crate) fn all_decks_list(&mut self, ui: &mut Ui, snap: &Snapshot) {
        let Some(anchor) = self.all_decks else {
            return;
        };
        let pages = self.order.clone();
        let counts: Vec<String> = pages
            .iter()
            .map(|page| {
                let n = model::page_items(&snap.stored_pairs(), page).len();
                model::count_label(n)
            })
            .collect();
        let entries: Vec<Entry> = pages
            .iter()
            .zip(&counts)
            .map(|(page, count)| Entry {
                picture: None,
                name: page.as_str(),
                note: Some(count.as_str()),
                chosen: self.open.as_deref() == Some(page.as_str()),
                enabled: true,
            })
            .collect();
        match list::list(
            ui,
            Id::NULL.with("buttons-all"),
            anchor,
            &entries,
            true,
            Columns::Two,
        ) {
            Some(Event::Picked(index)) => {
                self.all_decks = None;
                self.open_page(pages[index].clone());
                ui.ctx()
                    .memory_mut(|m| m.request_focus(tabs::tab_id(&pages[index])));
            }
            Some(Event::Closed) => {
                self.all_decks = None;
                ui.ctx()
                    .memory_mut(|m| m.request_focus(tabs::all_decks_id()));
            }
            None => {}
        }
    }
}
