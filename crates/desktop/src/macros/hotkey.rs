//! Maps egui keys and modifiers to the host's hotkey names, and captures a
//! chord from one frame's input events. The names are the host's: every name
//! produced here is accepted by `deck_host::input::validate_key`.

use eframe::egui::{Event, Key, Modifiers};

/// The host name for a key, or `None` when the host does not accept the key.
pub fn key_name(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::A => "a",
        Key::B => "b",
        Key::C => "c",
        Key::D => "d",
        Key::E => "e",
        Key::F => "f",
        Key::G => "g",
        Key::H => "h",
        Key::I => "i",
        Key::J => "j",
        Key::K => "k",
        Key::L => "l",
        Key::M => "m",
        Key::N => "n",
        Key::O => "o",
        Key::P => "p",
        Key::Q => "q",
        Key::R => "r",
        Key::S => "s",
        Key::T => "t",
        Key::U => "u",
        Key::V => "v",
        Key::W => "w",
        Key::X => "x",
        Key::Y => "y",
        Key::Z => "z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::F1 => "f1",
        Key::F2 => "f2",
        Key::F3 => "f3",
        Key::F4 => "f4",
        Key::F5 => "f5",
        Key::F6 => "f6",
        Key::F7 => "f7",
        Key::F8 => "f8",
        Key::F9 => "f9",
        Key::F10 => "f10",
        Key::F11 => "f11",
        Key::F12 => "f12",
        Key::ArrowUp => "up",
        Key::ArrowDown => "down",
        Key::ArrowLeft => "left",
        Key::ArrowRight => "right",
        Key::Enter => "enter",
        Key::Escape => "escape",
        Key::Tab => "tab",
        Key::Backspace => "backspace",
        Key::Space => "space",
        Key::Insert => "insert",
        Key::Delete => "delete",
        Key::Home => "home",
        Key::End => "end",
        Key::PageUp => "page_up",
        Key::PageDown => "page_down",
        Key::MediaPlayPause => "play_pause",
        Key::MediaTrackNext => "next_track",
        Key::MediaTrackPrevious => "prev_track",
        Key::AudioVolumeUp => "volume_up",
        Key::AudioVolumeDown => "volume_down",
        Key::AudioVolumeMute => "mute",
        _ => return None,
    })
}

/// The keys whose character changes with the keyboard's layout. They are stored by the
/// place they stand on (as the host presses them again), not by the character typed.
const LAYOUT_KEYS: [Key; 5] = [
    Key::Plus,
    Key::Equals,
    Key::Minus,
    Key::Slash,
    Key::CloseBracket,
];

/// The place a key press stands on: the physical key for the layout keys, else the key itself.
/// None when a layout key stands on a place the host has no name for: such a key is not recorded.
/// A press and its release are the same key when their places are the same.
pub fn place_of(key: Key, physical: Option<Key>) -> Option<Key> {
    if !LAYOUT_KEYS.contains(&key) {
        return Some(key);
    }
    match physical {
        Some(place) if LAYOUT_KEYS.contains(&place) => Some(place),
        Some(_) => None,
        // Without the physical key, `+` is the `=` key, as on an American keyboard.
        None => Some(match key {
            Key::Plus => Key::Equals,
            other => other,
        }),
    }
}

/// The host name of a key press. For a layout key, it is the key where it stands on the
/// keyboard (`physical`), so that `+` on a US keyboard is `equal` (with Shift), on a German
/// one `bracket_right`, and a German `-` is `slash`. Other keys are named by their character,
/// as `key_name` names them. None when the place has no name the host knows.
pub fn name_of_press(key: Key, physical: Option<Key>) -> Option<&'static str> {
    if !LAYOUT_KEYS.contains(&key) {
        return key_name(key);
    }
    match place_of(key, physical)? {
        Key::Equals => Some("equal"),
        Key::Minus => Some("minus"),
        Key::Slash => Some("slash"),
        Key::CloseBracket => Some("bracket_right"),
        _ => None,
    }
}

/// Host modifier names for the modifiers held, in the order `ctrl`, `alt`,
/// `shift`, `meta`. `meta` comes from egui's `mac_cmd`, which only macOS sets,
/// so on Windows and Linux the Windows or Super key cannot be captured.
pub fn modifier_names(modifiers: Modifiers) -> Vec<&'static str> {
    let mut names = Vec::with_capacity(4);
    if modifiers.ctrl {
        names.push("ctrl");
    }
    if modifiers.alt {
        names.push("alt");
    }
    if modifiers.shift {
        names.push("shift");
    }
    if modifiers.mac_cmd {
        names.push("meta");
    }
    names
}

/// The chord for one key press: the held modifiers, then the key.
pub fn chord(key: Key, modifiers: Modifiers) -> Option<Vec<String>> {
    chord_at(key, None, modifiers)
}

/// `chord` for a press that also says where the key stands on the keyboard.
pub fn chord_at(key: Key, physical: Option<Key>, modifiers: Modifiers) -> Option<Vec<String>> {
    let name = name_of_press(key, physical)?;
    let mut keys: Vec<String> = modifier_names(modifiers)
        .into_iter()
        .map(String::from)
        .collect();
    keys.push(name.to_string());
    Some(keys)
}

/// The first key press in `events` that the host accepts, as a chord. Key
/// releases, key repeats, and keys the host does not know are skipped. A
/// modifier on its own never produces a chord.
pub fn capture(events: &[Event]) -> Option<Vec<String>> {
    events.iter().find_map(|event| match event {
        Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat: false,
            modifiers,
        } => chord_at(*key, *physical_key, *modifiers),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::input::accepted_key_names;
    use deck_host::macros::registry::MacroRegistry;
    use serde_json::json;

    const MAPPED_KEYS: [Key; 69] = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::Backspace,
        Key::Space,
        Key::Insert,
        Key::Delete,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::MediaPlayPause,
        Key::MediaTrackNext,
        Key::MediaTrackPrevious,
        Key::AudioVolumeUp,
        Key::AudioVolumeDown,
        Key::AudioVolumeMute,
    ];

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            ctrl: true,
            ..Default::default()
        }
    }

    fn host_accepts_chord(keys: &[String]) -> bool {
        let value = json!({
            "id": "chord",
            "label": "Chord",
            "kind": "hotkey",
            "keys": keys,
        });
        let definition = serde_json::from_value(value).expect("fixture parses");
        MacroRegistry::from_definitions(vec![definition]).is_ok()
    }

    #[test]
    fn every_mapped_key_has_a_name_the_host_accepts() {
        let accepted = accepted_key_names();
        for key in MAPPED_KEYS {
            let name = key_name(key).unwrap_or_else(|| panic!("{key:?} has no name"));
            assert!(
                accepted.contains(&name.to_string()),
                "{name:?} not accepted"
            );
            assert!(host_accepts_chord(&[name.to_string()]), "{name:?} rejected");
        }
    }

    /// The keys that change their character with the layout are stored by where they stand:
    /// `+` on a US keyboard is Shift and the `=` key, on a German one it is the key beside Enter.
    #[test]
    fn plus_minus_and_equals_are_stored_by_the_key_they_stand_on() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        let ctrl_shift = Modifiers {
            shift: true,
            ..ctrl
        };
        let press = |key, physical, modifiers| {
            capture(&[Event::Key {
                key,
                physical_key: physical,
                pressed: true,
                repeat: false,
                modifiers,
            }])
        };
        // US: Ctrl and Shift and the key with `=` on it.
        assert_eq!(
            press(Key::Plus, Some(Key::Equals), ctrl_shift),
            Some(vec!["ctrl".into(), "shift".into(), "equal".into()])
        );
        // German: Ctrl and the key beside Enter, which is the key the host presses again.
        assert_eq!(
            press(Key::Plus, Some(Key::CloseBracket), ctrl),
            Some(vec!["ctrl".into(), "bracket_right".into()])
        );
        assert_eq!(
            press(Key::Minus, Some(Key::Minus), ctrl),
            Some(vec!["ctrl".into(), "minus".into()])
        );
        assert_eq!(
            press(Key::Equals, Some(Key::Equals), ctrl),
            Some(vec!["ctrl".into(), "equal".into()])
        );
        // Without the key's position, `+` is the `=` key with Shift, as on a US keyboard.
        assert_eq!(
            press(Key::Plus, None, ctrl_shift),
            Some(vec!["ctrl".into(), "shift".into(), "equal".into()])
        );
    }

    /// Minus and Plus on a German keyboard stand on the keys that are Slash and the key beside
    /// Enter on an American one: the host presses the key where they stand. An American Plus and
    /// Minus stand on `=` and `-`.
    #[test]
    fn german_and_american_plus_and_minus_are_stored_by_their_place() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        let press = |key, physical| {
            capture(&[Event::Key {
                key,
                physical_key: physical,
                pressed: true,
                repeat: false,
                modifiers: ctrl,
            }])
        };
        // German: `-` is the key where Slash stands on an American keyboard.
        assert_eq!(
            press(Key::Minus, Some(Key::Slash)),
            Some(vec!["ctrl".into(), "slash".into()])
        );
        // German: `+` is the key beside Enter.
        assert_eq!(
            press(Key::Plus, Some(Key::CloseBracket)),
            Some(vec!["ctrl".into(), "bracket_right".into()])
        );
        // American: `-` and `=` stand on their own keys.
        assert_eq!(
            press(Key::Minus, Some(Key::Minus)),
            Some(vec!["ctrl".into(), "minus".into()])
        );
        assert_eq!(
            press(Key::Plus, Some(Key::Equals)),
            Some(vec!["ctrl".into(), "equal".into()])
        );
    }

    /// A key whose place is not one the host can press is not recorded at all: no other key
    /// is stored in its stead.
    #[test]
    fn a_key_whose_place_is_not_known_records_nothing() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        // A `-` whose place is the semicolon key: the host has no name for that place.
        assert_eq!(
            capture(&[Event::Key {
                key: Key::Minus,
                physical_key: Some(Key::Semicolon),
                pressed: true,
                repeat: false,
                modifiers: ctrl,
            }]),
            None
        );
        assert_eq!(name_of_press(Key::Minus, Some(Key::Semicolon)), None);
    }

    /// Every name the layout keys produce is one the host accepts.
    #[test]
    fn the_layout_key_names_are_names_the_host_accepts() {
        let accepted = accepted_key_names();
        for name in ["equal", "minus", "bracket_right", "slash"] {
            assert!(
                accepted.contains(&name.to_string()),
                "{name} is not accepted"
            );
        }
    }

    #[test]
    fn keys_the_host_does_not_know_have_no_name() {
        for key in [
            Key::Colon,
            Key::Comma,
            Key::Copy,
            Key::Paste,
            Key::F13,
            Key::MediaStop,
            Key::ShiftLeft,
            Key::ControlLeft,
        ] {
            assert_eq!(key_name(key), None, "{key:?} should have no name");
        }
    }

    #[test]
    fn modifier_names_follow_ctrl_alt_shift_meta_order() {
        let all = Modifiers {
            ctrl: true,
            alt: true,
            shift: true,
            mac_cmd: true,
            ..Default::default()
        };
        assert_eq!(modifier_names(all), ["ctrl", "alt", "shift", "meta"]);
        assert!(modifier_names(Modifiers::default()).is_empty());
    }

    #[test]
    fn every_modifier_combination_gives_a_chord_the_host_accepts() {
        for mask in 0u8..16 {
            let modifiers = Modifiers {
                ctrl: mask & 1 != 0,
                alt: mask & 2 != 0,
                shift: mask & 4 != 0,
                mac_cmd: mask & 8 != 0,
                ..Default::default()
            };
            let keys = chord(Key::S, modifiers).expect("S has a name");
            assert_eq!(keys.last().map(String::as_str), Some("s"));
            assert!(host_accepts_chord(&keys), "{keys:?} rejected");
        }
    }

    #[test]
    fn capture_returns_modifiers_then_the_key() {
        let events = [press(Key::S, ctrl())];
        assert_eq!(capture(&events), Some(vec!["ctrl".into(), "s".into()]));
    }

    #[test]
    fn capture_on_empty_input_is_none() {
        assert_eq!(capture(&[]), None);
    }

    #[test]
    fn capture_ignores_releases_repeats_and_unknown_keys() {
        let release = Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        let repeat = Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers::default(),
        };
        let unknown = press(Key::Colon, Modifiers::default());
        let wanted = press(Key::F5, Modifiers::default());
        assert_eq!(
            capture(&[release, repeat, unknown, wanted]),
            Some(vec!["f5".to_string()])
        );
    }

    #[test]
    fn capture_skips_non_key_events() {
        let events = [Event::Text("a".to_string())];
        assert_eq!(capture(&events), None);
    }
}
