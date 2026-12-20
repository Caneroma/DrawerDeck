//! Maps egui keys and modifiers to the host's hotkey names, and captures a
//! chord from one frame's input events. The names are the host's: every name
//! produced here is accepted by `deck_host::input::validate_key`.

use eframe::egui::{Event, Key, Modifiers};

/// Media key names. Most keyboards have none of these, so the editor lists
/// them apart from the ordinary keys.
pub const MEDIA_KEY_NAMES: [&str; 6] = [
    "play_pause",
    "next_track",
    "prev_track",
    "volume_up",
    "volume_down",
    "mute",
];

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
    let name = key_name(key)?;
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
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } => chord(*key, *modifiers),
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

    #[test]
    fn keys_the_host_does_not_know_have_no_name() {
        for key in [
            Key::Colon,
            Key::Minus,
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
    fn media_key_names_are_the_host_names_for_media_keys() {
        assert_eq!(
            MEDIA_KEY_NAMES,
            [
                "play_pause",
                "next_track",
                "prev_track",
                "volume_up",
                "volume_down",
                "mute"
            ]
        );
        for name in MEDIA_KEY_NAMES {
            assert!(host_accepts_chord(&[name.to_string()]), "{name:?} rejected");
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
