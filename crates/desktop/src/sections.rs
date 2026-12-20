//! The sections of the running window and their switcher. To add a section,
//! add a variant, one entry in `SECTIONS` and its label and id. The switcher,
//! the Ctrl+number shortcuts and the remembered choice follow from the list.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use crate::segmented::segmented;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Connect,
    Macros,
    Settings,
}

pub const SECTIONS: [Section; 3] = [Section::Connect, Section::Macros, Section::Settings];

/// Ctrl+1 is the first entry of `SECTIONS`, Ctrl+2 the second, and so on.
const SHORTCUT_KEYS: [Key; 4] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4];

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Connect => "Connect",
            Section::Macros => "Macros",
            Section::Settings => "Settings",
        }
    }

    /// The name stored in `desktop.json`.
    pub fn id(self) -> &'static str {
        match self {
            Section::Connect => "connect",
            Section::Macros => "macros",
            Section::Settings => "settings",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        SECTIONS.into_iter().find(|section| section.id() == id)
    }

    fn index(self) -> usize {
        SECTIONS
            .iter()
            .position(|section| *section == self)
            .unwrap_or(0)
    }

    /// The Ctrl+number shortcut for this section, if one is defined.
    pub fn shortcut_key(self) -> Option<Key> {
        SHORTCUT_KEYS.get(self.index()).copied()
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
        assert_eq!(Section::from_id("pages"), None);
        assert_eq!(Section::from_id(""), None);
    }

    #[test]
    fn first_three_sections_have_ctrl_one_to_three() {
        assert_eq!(Section::Connect.shortcut_key(), Some(Key::Num1));
        assert_eq!(Section::Macros.shortcut_key(), Some(Key::Num2));
        assert_eq!(Section::Settings.shortcut_key(), Some(Key::Num3));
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
    fn labels_are_plain_and_unique() {
        let labels: Vec<&str> = SECTIONS.iter().map(|section| section.label()).collect();
        assert_eq!(labels, ["Connect", "Macros", "Settings"]);
    }
}
