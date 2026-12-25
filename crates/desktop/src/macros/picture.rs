//! The picture a macro button shows on the PC window. The rule is the phone's
//! (web/public/js/deck/model.js `pictureFor`), and both read the same cases in
//! web/test/deck/look-cases.json.

use deck_host::macros::icon::is_picture_name;

/// The pictures the window offers first, for a new button's choices and for the
/// search to rank above the rest of the library. A macro can carry any name of the
/// library (`look::icons::LIBRARY`), not only these.
pub const PICTURES: [&str; 51] = [
    "globe",
    "folder",
    "youtube-logo",
    "image",
    "envelope-simple",
    "note-pencil",
    "calculator",
    "microphone",
    "video-camera",
    "record",
    "broadcast",
    "headphones",
    "chat-circle-dots",
    "coffee",
    "moon",
    "bell-slash",
    "lightbulb",
    "lock-simple",
    "house",
    "star",
    "heart",
    "terminal-window",
    "code",
    "flask",
    "hammer",
    "rocket-launch",
    "lightning",
    "stack",
    "cloud-arrow-up",
    "git-pull-request",
    "github-logo",
    "article",
    "scissors",
    "game-controller",
    "power",
    "timer",
    "trash",
    "broom",
    "floppy-disk",
    "folder-open",
    "stop-circle",
    "flag",
    // What the choices for a new button fill in.
    "app-window",
    "keyboard",
    "file-code",
    "play",
    "skip-forward",
    "skip-back",
    "speaker-high",
    "speaker-low",
    "music-notes",
];

/// Symbols an older button may carry, with the picture for each. A symbol
/// matches when it is part of the text listed here.
const SYMBOLS: [(&str, &str); 24] = [
    ("▶▸", "play"),
    ("◀«", "skip-back"),
    ("»", "skip-forward"),
    ("+", "speaker-high"),
    ("−", "speaker-low"),
    ("×", "speaker-slash"),
    ("●◉○", "record"),
    ("■", "stop-circle"),
    ("▲↑⬆⇧^", "arrow-up"),
    ("▼↓⬇", "arrow-down"),
    ("⇥", "arrow-right"),
    ("↵", "check"),
    ("↻", "arrow-clockwise"),
    (">_", "terminal-window"),
    ("@", "globe"),
    ("/|", "code"),
    ("▤", "folder"),
    ("▣", "app-window"),
    ("?", "lightbulb"),
    ("!", "bell"),
    ("$", "lightning"),
    ("%", "flask"),
    ("#&=", "stack"),
    ("~", "broom"),
];

/// The picture name for a macro's icon text. A name the library does not have
/// shows a star. A symbol with no picture shows a globe when the macro has a site
/// icon, and a star otherwise.
pub fn picture_for(icon: &str, has_site_icon: bool) -> &'static str {
    let text = icon.trim();
    if is_picture_name(text) {
        let name = &text[1..];
        return crate::look::icons::LIBRARY
            .binary_search_by_key(&name, |row| row.0)
            .map_or("star", |at| crate::look::icons::LIBRARY[at].0);
    }
    if !text.is_empty()
        && let Some((_, picture)) = SYMBOLS.iter().find(|(chars, _)| chars.contains(text))
    {
        return picture;
    }
    if has_site_icon { "globe" } else { "star" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn shared_cases() -> Value {
        serde_json::from_str(include_str!("../../../../web/test/deck/look-cases.json"))
            .expect("shared cases are valid JSON")
    }

    #[test]
    fn the_names_are_the_fifty_one_pictures_the_window_offers_and_all_are_drawn() {
        assert_eq!(PICTURES.len(), 51);
        let mut unique = PICTURES.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 51);
        for name in PICTURES {
            assert!(
                crate::look::icons::glyph(name).is_some(),
                "{name} has no picture"
            );
        }
    }

    #[test]
    fn every_library_name_is_a_picture_a_macro_can_carry() {
        assert!(crate::look::icons::LIBRARY.len() > 1500);
        for (name, _, _) in crate::look::icons::LIBRARY {
            assert_eq!(picture_for(&format!(":{name}"), false), *name, "{name}");
        }
    }

    #[test]
    fn a_name_outside_the_library_shows_a_star_even_with_a_site_icon() {
        assert_eq!(picture_for(":no-such-picture", true), "star");
        assert_eq!(picture_for(":cow:o", false), "star");
    }

    #[test]
    fn a_picture_outside_the_first_fifty_one_is_drawn() {
        assert_eq!(picture_for(":cow", false), "cow");
        assert!(crate::look::icons::glyph("cow").is_some());
    }

    #[test]
    fn every_symbol_picture_is_one_of_the_named_pictures_or_a_known_name() {
        for (_, picture) in SYMBOLS {
            assert!(
                crate::look::icons::glyph(picture).is_some(),
                "{picture} has no picture"
            );
        }
    }

    #[test]
    fn pictures_match_the_shared_cases() {
        let cases = shared_cases();
        let pictures = cases["pictures"].as_array().expect("pictures list");
        assert!(pictures.len() > 10);
        for case in pictures {
            let icon = case["icon"].as_str().expect("icon");
            let site = case["siteIcon"].as_bool().expect("siteIcon");
            let picture = case["picture"].as_str().expect("picture");
            assert_eq!(
                picture_for(icon, site),
                picture,
                "icon {icon:?}, site {site}"
            );
        }
    }
}
