//! The sections of the PC window: Your Decks, Devices, Pages, Connections and
//! Settings. The side menu lists them in `MENU`, from the top down; Ctrl+1 to
//! Ctrl+5 open them in that order (`SHORTCUTS`). "Your Decks" (`Decks`, drawn by
//! `buttons/`) holds the decks and their buttons; "Pages" (`Pages`, drawn by
//! `extras.rs`) chooses the pages of the phone and tablet; "Connections" (`Connections`,
//! drawn by `connections/`) chooses what may send alerts or be used on the devices.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Decks,
    Devices,
    Pages,
    Connections,
    Settings,
}

/// The sections in the side menu, in order, from the top down.
pub const MENU: [Section; 5] = [
    Section::Decks,
    Section::Devices,
    Section::Pages,
    Section::Connections,
    Section::Settings,
];

/// The Ctrl+number shortcuts follow the menu from the top down: Ctrl+1 is the
/// first entry, Ctrl+5 the last.
pub const SHORTCUTS: [(Key, Section); 5] = [
    (Key::Num1, Section::Decks),
    (Key::Num2, Section::Devices),
    (Key::Num3, Section::Pages),
    (Key::Num4, Section::Connections),
    (Key::Num5, Section::Settings),
];

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Decks => "Your Decks",
            Section::Devices => "Devices",
            Section::Pages => "Pages",
            Section::Connections => "Connections",
            Section::Settings => "Settings",
        }
    }

    /// The heading at the top of the section.
    pub fn title(self) -> &'static str {
        self.label()
    }

    /// The one plain sentence under the heading.
    pub fn sentence(self) -> &'static str {
        match self {
            Section::Decks => "Click a button to change it.",
            Section::Devices => "",
            Section::Pages => "Choose which pages your phone and tablet show.",
            Section::Connections => {
                "Choose what may send you alerts or be used on your devices. Passwords and links stay on this PC."
            }
            Section::Settings => "",
        }
    }

    /// The name stored in `desktop.json`.
    pub fn id(self) -> &'static str {
        match self {
            Section::Decks => "buttons",
            Section::Devices => "devices",
            Section::Pages => "extras",
            Section::Connections => "connections",
            Section::Settings => "settings",
        }
    }

    /// The section a stored name opens. "extras" is the phone page switches.
    /// Names from earlier versions map to the section that holds their contents
    /// now: "page-list" (the list of decks, which is part of Your Decks), connect,
    /// macros, pages (the phone page switches) and updates.
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "buttons" | "page-list" | "macros" => Some(Section::Decks),
            "devices" | "connect" => Some(Section::Devices),
            "extras" | "pages" => Some(Section::Pages),
            "connections" => Some(Section::Connections),
            "settings" | "updates" => Some(Section::Settings),
            _ => None,
        }
    }
}

/// Consumes the first Ctrl+number shortcut pressed this frame and returns its section.
pub fn take_shortcut(ctx: &egui::Context) -> Option<Section> {
    SHORTCUTS.into_iter().find_map(|(key, section)| {
        let shortcut = KeyboardShortcut::new(Modifiers::COMMAND, key);
        ctx.input_mut(|input| input.consume_shortcut(&shortcut))
            .then_some(section)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every section.
    const ALL: [Section; 5] = [
        Section::Decks,
        Section::Devices,
        Section::Pages,
        Section::Connections,
        Section::Settings,
    ];

    #[test]
    fn ids_round_trip_and_unknown_ids_are_none() {
        for section in ALL {
            assert_eq!(Section::from_id(section.id()), Some(section));
        }
        assert_eq!(Section::from_id("lock"), None);
        assert_eq!(Section::from_id(""), None);
    }

    #[test]
    fn stored_sections_from_earlier_versions_open_where_their_contents_are_now() {
        assert_eq!(Section::from_id("connect"), Some(Section::Devices));
        assert_eq!(Section::from_id("macros"), Some(Section::Decks));
        assert_eq!(Section::from_id("pages"), Some(Section::Pages));
        assert_eq!(Section::from_id("updates"), Some(Section::Settings));
    }

    #[test]
    fn the_menu_lists_your_decks_devices_pages_and_settings() {
        let labels: Vec<&str> = MENU.iter().map(|section| section.label()).collect();
        assert_eq!(
            labels,
            ["Your Decks", "Devices", "Pages", "Connections", "Settings"]
        );
    }

    #[test]
    fn a_stored_connections_section_opens_connections_and_settings_stays_settings() {
        assert_eq!(
            Section::from_id("connections"),
            Some(Section::Connections),
            "the id a last section is stored with"
        );
        assert_eq!(Section::from_id("settings"), Some(Section::Settings));
        assert_eq!(Section::Connections.id(), "connections");
    }

    #[test]
    fn the_lines_under_the_titles_call_a_set_of_buttons_a_deck() {
        let line = |id: &str| Section::from_id(id).expect("known").sentence();
        assert_eq!(line("buttons"), "Click a button to change it.");
        assert_eq!(
            line("extras"),
            "Choose which pages your phone and tablet show."
        );
    }

    #[test]
    fn a_last_section_stored_by_an_earlier_version_opens_the_section_with_its_contents() {
        let label = |id: &str| Section::from_id(id).expect("known").label();
        // "buttons" was the deck editor and "page-list" the list of decks; "extras"
        // and, before it, "pages" were the switches for what the phone shows.
        assert_eq!(label("buttons"), "Your Decks");
        assert_eq!(label("page-list"), "Your Decks");
        assert_eq!(label("extras"), "Pages");
        assert_eq!(label("pages"), "Pages");
        assert_eq!(label("macros"), "Your Decks");
    }

    #[test]
    fn every_menu_entry_has_a_shortcut_and_the_keys_are_distinct() {
        for section in MENU {
            assert!(
                SHORTCUTS.iter().any(|(_, s)| *s == section),
                "{section:?} has no shortcut"
            );
        }
        let keys: Vec<Key> = SHORTCUTS.iter().map(|(key, _)| *key).collect();
        for (index, key) in keys.iter().enumerate() {
            assert!(!keys[index + 1..].contains(key), "{key:?} used twice");
        }
    }

    #[test]
    fn the_shortcuts_follow_the_menu_from_the_top_down() {
        let target = |key: Key| {
            SHORTCUTS
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, section)| *section)
        };
        for (index, section) in MENU.into_iter().enumerate() {
            let key = SHORTCUTS[index].0;
            assert_eq!(
                target(key),
                Some(section),
                "{key:?} opens the {index}th entry"
            );
        }
    }

    #[test]
    fn devices_and_settings_have_no_line_under_their_titles_as_in_the_mock_up() {
        assert_eq!(Section::Devices.sentence(), "");
        assert_eq!(Section::Settings.sentence(), "");
    }

    #[test]
    fn sentences_are_plain_and_end_with_a_full_stop() {
        for section in ALL {
            let text = section.sentence();
            if text.is_empty() {
                continue;
            }
            assert!(text.ends_with('.'), "{text}");
            assert!(!text.contains('!') && !text.contains('—'), "{text}");
        }
    }

    #[test]
    fn titles_follow_the_menu_names_and_say_drawerdeck_not_open_deck() {
        for section in ALL {
            assert_eq!(section.title(), section.label());
            assert!(!section.sentence().contains("Open Deck"));
        }
    }
}
