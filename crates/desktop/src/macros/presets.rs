//! One-click starter buttons the editor offers. Nothing is added to a file
//! unless the person picks a preset. The lock screen is left out because it
//! is not portable across systems.

use super::model::{DEFAULT_TIMEOUT_SECS, MacroForm, slug};
use deck_host::macros::registry::MacroKind;

/// What a preset does when it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetAction {
    /// Presses this chord, in host key names.
    Hotkey(&'static [&'static str]),
    /// Opens a web link. The person fills in the address.
    Website,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub icon: &'static str,
    pub colour: &'static str,
    pub action: PresetAction,
}

pub const PRESETS: [Preset; 7] = [
    Preset {
        id: "play-pause",
        title: "Play / Pause",
        group: "Media",
        icon: "▶",
        colour: "#5EEAD4",
        action: PresetAction::Hotkey(&["play_pause"]),
    },
    Preset {
        id: "next-track",
        title: "Next track",
        group: "Media",
        icon: "»",
        colour: "#60A5FA",
        action: PresetAction::Hotkey(&["next_track"]),
    },
    Preset {
        id: "previous-track",
        title: "Previous track",
        group: "Media",
        icon: "«",
        colour: "#60A5FA",
        action: PresetAction::Hotkey(&["prev_track"]),
    },
    Preset {
        id: "volume-up",
        title: "Volume up",
        group: "Volume",
        icon: "+",
        colour: "#FBBF24",
        action: PresetAction::Hotkey(&["volume_up"]),
    },
    Preset {
        id: "volume-down",
        title: "Volume down",
        group: "Volume",
        icon: "−",
        colour: "#FBBF24",
        action: PresetAction::Hotkey(&["volume_down"]),
    },
    Preset {
        id: "mute",
        title: "Mute",
        group: "Volume",
        icon: "×",
        colour: "#F87171",
        action: PresetAction::Hotkey(&["mute"]),
    },
    Preset {
        id: "open-website",
        title: "Open a website",
        group: "Web",
        icon: "@",
        colour: "#C4B5FD",
        action: PresetAction::Website,
    },
];

/// Symbols offered in the icon grid, eight to a row. Each is 1 to 4 characters
/// and is drawn in the monospace face, which the window ships. Emoji are left
/// out: the window has no emoji font, so they would show as empty boxes.
pub const ICON_ROWS: [[&str; 8]; 5] = [
    ["▶", "◀", "»", "«", "+", "−", "×", "○"],
    ["■", "●", "◉", "◇", "◆", "▲", "▼", "▸"],
    ["↑", "↓", "⬆", "⬇", "⇧", "⇥", "↵", "↻"],
    [">_", "@", "#", "$", "%", "&", "*", "/"],
    ["?", "!", "=", "~", "^", "|", "▤", "▣"],
];

/// `title`, or `title` with a number added when its id is in `existing_ids`,
/// such as "Mute 2".
pub(super) fn numbered_title(title: &str, existing_ids: &[String]) -> String {
    let mut label = title.to_string();
    let mut number = 2;
    while existing_ids.contains(&slug(&label)) {
        label = format!("{title} {number}");
        number += 1;
    }
    label
}

impl Preset {
    /// A form for a new button made from this preset. When a button with the
    /// same id already exists, the title gets a number, such as "Mute 2".
    pub fn to_form(self, existing_ids: &[String]) -> MacroForm {
        let mut form = MacroForm {
            label: numbered_title(self.title, existing_ids),
            group: self.group.to_string(),
            icon: self.icon.to_string(),
            colour: self.colour.to_string(),
            timeout: DEFAULT_TIMEOUT_SECS.to_string(),
            ..MacroForm::default()
        };
        match self.action {
            PresetAction::Hotkey(keys) => {
                form.kind = MacroKind::Hotkey;
                form.chord = keys.iter().map(|key| (*key).to_string()).collect();
            }
            PresetAction::Website => form.kind = MacroKind::Url,
        }
        form
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros::hotkey::MEDIA_KEY_NAMES;
    use crate::macros::model::{SWATCHES, parse_hex};
    use deck_host::input::validate_key;
    use deck_host::macros::registry::MacroRegistry;

    #[test]
    fn icon_grid_has_forty_symbols_within_the_length_rule() {
        let icons: Vec<&str> = ICON_ROWS.iter().flatten().copied().collect();
        assert_eq!(icons.len(), 40);
        for icon in &icons {
            let chars = icon.chars().count();
            assert!((1..=4).contains(&chars), "{icon:?} has {chars} characters");
        }
    }

    #[test]
    fn icon_grid_has_no_repeats() {
        let mut icons: Vec<&str> = ICON_ROWS.iter().flatten().copied().collect();
        icons.sort_unstable();
        let before = icons.len();
        icons.dedup();
        assert_eq!(icons.len(), before);
    }

    #[test]
    fn presets_use_media_names_and_swatch_colours() {
        assert_eq!(PRESETS.len(), 7);
        for preset in PRESETS {
            assert!(SWATCHES.contains(&preset.colour), "{}", preset.title);
            assert!(parse_hex(preset.colour).is_some());
            if let PresetAction::Hotkey(keys) = preset.action {
                for key in keys {
                    assert!(MEDIA_KEY_NAMES.contains(key), "{key}");
                    assert!(validate_key(key), "{key}");
                }
            }
        }
    }

    #[test]
    fn preset_ids_are_unique_and_the_lock_screen_is_not_offered() {
        let mut ids: Vec<&str> = PRESETS.iter().map(|preset| preset.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before);
        assert!(!PRESETS.iter().any(|preset| preset.title.contains("Lock")));
    }

    #[test]
    fn every_preset_with_its_default_form_passes_the_host_validator() {
        for preset in PRESETS {
            let mut form = preset.to_form(&[]);
            if form.kind == MacroKind::Url {
                form.url = "https://example.com".into();
            }
            assert!(form.validate(&[]).is_empty(), "{}", preset.title);
            let definition = form.to_definition(&[]);
            assert!(MacroRegistry::from_definitions(vec![definition]).is_ok());
        }
    }

    #[test]
    fn to_form_fills_the_hotkey_chord_for_media_presets() {
        let form = PRESETS[0].to_form(&[]);
        assert_eq!(form.label, "Play / Pause");
        assert_eq!(form.kind, MacroKind::Hotkey);
        assert_eq!(form.chord, ["play_pause"]);
        assert_eq!(form.group, "Media");
        assert_eq!(form.colour, "#5EEAD4");
        assert!(form.url.is_empty());
    }

    #[test]
    fn website_preset_starts_with_a_blank_address() {
        let preset = PRESETS.iter().find(|preset| preset.id == "open-website");
        let form = preset.expect("website preset exists").to_form(&[]);
        assert_eq!(form.kind, MacroKind::Url);
        assert!(form.url.is_empty());
        assert!(form.chord.is_empty());
    }

    #[test]
    fn to_form_numbers_the_title_when_its_id_is_taken() {
        let taken = vec!["mute".to_string()];
        let mute = PRESETS
            .iter()
            .find(|preset| preset.id == "mute")
            .expect("mute");
        assert_eq!(mute.to_form(&taken).label, "Mute 2");
        let taken = vec!["mute".to_string(), "mute-2".to_string()];
        assert_eq!(mute.to_form(&taken).label, "Mute 3");
        assert_eq!(mute.to_form(&[]).label, "Mute");
    }
}
