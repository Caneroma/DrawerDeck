//! The sections of the running window and their switcher. To add a section,
//! add a variant, one entry in `SECTIONS`, and its label, id and shortcut. The
//! switcher, the Ctrl+number shortcuts and the remembered choice follow from the list.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use crate::segmented::segmented;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Connect,
    Macros,
    Pages,
    Settings,
}

pub const SECTIONS: [Section; 4] = [
    Section::Connect,
    Section::Macros,
    Section::Pages,
    Section::Settings,
];

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Connect => "Connect",
            Section::Macros => "Macros",
            Section::Pages => "Pages",
            Section::Settings => "Settings",
        }
    }

    /// The name stored in `desktop.json`.
    pub fn id(self) -> &'static str {
        match self {
            Section::Connect => "connect",
            Section::Macros => "macros",
            Section::Pages => "pages",
            Section::Settings => "settings",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        SECTIONS.into_iter().find(|section| section.id() == id)
    }

    /// The Ctrl+number shortcut for this section. The numbers follow the
    /// switcher order, so the shortcut for a segment is its position in the row.
    pub fn shortcut_key(self) -> Option<Key> {
        match self {
            Section::Connect => Some(Key::Num1),
            Section::Macros => Some(Key::Num2),
            Section::Pages => Some(Key::Num3),
            Section::Settings => Some(Key::Num4),
        }
    }
}

/// Segmented control with one segment per section. Returns the section the
/// person picked this frame, if any.
pub fn switcher(ui: &mut egui::Ui, current: Section) -> Option<Section> {
    let labels: Vec<&str> = SECTIONS.iter().map(|section| section.label()).collect();
    let selected = SECTIONS
        .iter()
        .position(|section| *section == current)
        .unwrap_or(0);
    segmented(ui, &labels, selected).map(|index| SECTIONS[index])
}

/// Consumes the first Ctrl+number shortcut pressed this frame and returns its section.
pub fn take_shortcut(ctx: &egui::Context) -> Option<Section> {
    SECTIONS.into_iter().find(|section| {
        section.shortcut_key().is_some_and(|key| {
            let shortcut = KeyboardShortcut::new(Modifiers::COMMAND, key);
            ctx.input_mut(|input| input.consume_shortcut(&shortcut))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_unknown_ids_are_none() {
        for section in SECTIONS {
            assert_eq!(Section::from_id(section.id()), Some(section));
        }
        assert_eq!(Section::from_id("lock"), None);
        assert_eq!(Section::from_id(""), None);
    }

    #[test]
    fn shortcuts_follow_switcher_order_connect_macros_pages_settings() {
        let keys: Vec<Option<Key>> = SECTIONS
            .iter()
            .map(|section| section.shortcut_key())
            .collect();
        assert_eq!(
            keys,
            [
                Some(Key::Num1),
                Some(Key::Num2),
                Some(Key::Num3),
                Some(Key::Num4)
            ]
        );
    }

    #[test]
    fn every_section_has_a_distinct_shortcut() {
        let keys: Vec<Key> = SECTIONS
            .iter()
            .filter_map(|section| section.shortcut_key())
            .collect();
        assert_eq!(keys.len(), SECTIONS.len());
        for (index, key) in keys.iter().enumerate() {
            assert!(!keys[index + 1..].contains(key), "{key:?} used twice");
        }
    }

    #[test]
    fn labels_are_plain_and_in_switcher_order() {
        let labels: Vec<&str> = SECTIONS.iter().map(|section| section.label()).collect();
        assert_eq!(labels, ["Connect", "Macros", "Pages", "Settings"]);
    }
}
