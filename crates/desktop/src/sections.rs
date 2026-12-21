//! The sections of the running window. To add a section, add a variant, one
//! entry in `SECTIONS`, and its label, id, header and shortcut. The sidebar,
//! the Ctrl+number shortcuts and the remembered choice follow from the list.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};

use crate::pages_layout::INTRO;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Connect,
    Macros,
    Pages,
    Settings,
    Updates,
}

pub const SECTIONS: [Section; 5] = [
    Section::Connect,
    Section::Macros,
    Section::Pages,
    Section::Settings,
    Section::Updates,
];

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Connect => "Connect",
            Section::Macros => "Macros",
            Section::Pages => "Pages",
            Section::Settings => "Settings",
            Section::Updates => "Updates",
        }
    }

    /// The large heading at the top of the section.
    pub fn title(self) -> &'static str {
        match self {
            Section::Connect => "Connect a phone",
            Section::Macros => "Macros",
            Section::Pages => "Pages",
            Section::Settings => "Settings",
            Section::Updates => "Updates",
        }
    }

    /// The one plain sentence under the heading.
    pub fn sentence(self) -> &'static str {
        match self {
            Section::Connect => {
                "Pair a phone or a browser with this PC. You approve each one here."
            }
            Section::Macros => {
                "The buttons your phones show. A change reaches every connected phone at once."
            }
            Section::Pages => INTRO,
            Section::Settings => "How Open Deck starts, looks and connects on this PC.",
            Section::Updates => {
                "See the version you have, check for a new one, and install it from here."
            }
        }
    }

    /// The hint shown on a sidebar button when only its icon is visible.
    pub fn tooltip(self) -> String {
        let number = SECTIONS
            .iter()
            .position(|s| *s == self)
            .map_or(0, |i| i + 1);
        format!("{} (Ctrl+{number})", self.label())
    }

    /// The name stored in `desktop.json`.
    pub fn id(self) -> &'static str {
        match self {
            Section::Connect => "connect",
            Section::Macros => "macros",
            Section::Pages => "pages",
            Section::Settings => "settings",
            Section::Updates => "updates",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        SECTIONS.into_iter().find(|section| section.id() == id)
    }

    /// The Ctrl+number shortcut for this section. The numbers follow the
    /// sidebar order, so the shortcut for a section is its position in the list.
    pub fn shortcut_key(self) -> Option<Key> {
        match self {
            Section::Connect => Some(Key::Num1),
            Section::Macros => Some(Key::Num2),
            Section::Pages => Some(Key::Num3),
            Section::Settings => Some(Key::Num4),
            Section::Updates => Some(Key::Num5),
        }
    }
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
    fn shortcuts_follow_sidebar_order_connect_macros_pages_settings_updates() {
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
                Some(Key::Num4),
                Some(Key::Num5),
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
    fn tooltips_name_the_section_and_its_shortcut() {
        assert_eq!(Section::Connect.tooltip(), "Connect (Ctrl+1)");
        assert_eq!(Section::Settings.tooltip(), "Settings (Ctrl+4)");
        assert_eq!(Section::Updates.tooltip(), "Updates (Ctrl+5)");
    }

    #[test]
    fn sentences_are_plain_and_end_with_a_full_stop() {
        for section in SECTIONS {
            let text = section.sentence();
            assert!(text.ends_with('.'), "{text}");
            assert!(!text.contains('!') && !text.contains('—'), "{text}");
        }
    }

    #[test]
    fn labels_are_plain_and_in_sidebar_order() {
        let labels: Vec<&str> = SECTIONS.iter().map(|section| section.label()).collect();
        assert_eq!(
            labels,
            ["Connect", "Macros", "Pages", "Settings", "Updates"]
        );
    }
}
