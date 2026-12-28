//! "Not allowed yet" in the editor: a button that came from a file does not run until the
//! person allows it. Its whole command or script is shown first, then Allow stands.

use deck_host::macros::MacroStore;
use deck_host::macros::deck_file::{self, DeckFile};
use eframe::egui::{self, Id, Rect, ScrollArea, Ui};

use super::model::Item;
use super::{ButtonsView, Snapshot};
use crate::look::colors::{SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button};

/// The room under the band before the column's own parts.
/// The list of the whole command or script: at most this high, then it scrolls.
const LIST_HEIGHT: f32 = 84.0;
const WORDS: &str = "It came from a file. It does not run until you allow it.";

impl ButtonsView {
    /// Shows the band of a chosen button that is not allowed yet; returns the height it took
    /// (none when the button is allowed or nothing is chosen).
    pub(crate) fn allow_band(
        &mut self,
        ui: &mut Ui,
        snap: &Snapshot,
        store: &MacroStore,
        at: Rect,
    ) -> f32 {
        let Some(Item::Stored(id)) = self.edit.item.clone() else {
            return 0.0;
        };
        let Some(def) = snap.definition(&id).filter(|def| !def.allowed) else {
            return 0.0;
        };
        let file = DeckFile {
            name: def.group.clone(),
            buttons: vec![def.clone()],
        };
        let whole = deck_file::rows(&file, self.programs.list())
            .into_iter()
            .next()
            .map(|row| row.whole)
            .unwrap_or_default();
        let seen = self.whole_seen.as_deref() == Some(id.as_str());
        let mut body = super::edit_parts::place(ui, at);
        let top = body.min_rect().top();
        body.label(
            egui::RichText::new("Not allowed yet")
                .font(fonts::medium(16.0))
                .color(TEXT),
        );
        body.label(
            egui::RichText::new(WORDS)
                .font(fonts::text(14.0))
                .color(SOFT),
        );
        if seen {
            ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .auto_shrink([false, true])
                .show(&mut body, |ui| {
                    for line in &whole {
                        ui.label(egui::RichText::new(line).monospace().color(TEXT));
                    }
                });
        }
        if seen {
            body.add_space(8.0);
        }
        body.horizontal(|ui| {
            let see = Button {
                picture: Some("eye"),
                ..Button::new(
                    Id::NULL.with("allow-see"),
                    if seen { "Hide it" } else { "See it" },
                )
            };
            if key::button(ui, &see).acted {
                self.whole_seen = if seen { None } else { Some(id.clone()) };
            }
            let allow = Button {
                enabled: seen,
                tint: crate::look::colors::GREEN,
                lit: seen,
                ..Button::new(Id::NULL.with("allow-it"), "Allow")
            };
            if key::button(ui, &allow).acted {
                allow_stored(store, def, &id);
                self.whole_seen = None;
            }
        });
        // The band takes what it drew; the column below starts under it.
        (body.min_rect().bottom() - top).max(0.0)
    }
}

/// Stores the button `id` as allowed: the host runs it from now on.
fn allow_stored(store: &MacroStore, def: &deck_host::macros::MacroDefinition, id: &str) {
    let mut allowed = def.clone();
    allowed.allowed = true;
    debug_assert_eq!(allowed.id, id);
    let _ = store.upsert(allowed);
}
