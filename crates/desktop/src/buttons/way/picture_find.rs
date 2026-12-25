//! What typing finds in the picture library: the pictures whose words start
//! with what is typed. A picture whose whole name is what is typed comes first,
//! then one whose name starts with it, then the words written by hand, then the
//! library's own words, then its group. A word is found only from
//! its beginning, and every word typed must be found; the first word typed
//! decides the place. Pure.

use crate::look::icons::LIBRARY;
use crate::macros::picture::PICTURES;

/// The tiers a picture is found in, best first: the whole name, a name that
/// begins with the word, the words written by hand, the library's own words, the group.
pub const TIER_WHOLE: u8 = 0;
pub const TIER_NAME: u8 = 1;
pub const TIER_HAND: u8 = 2;
pub const TIER_WORDS: u8 = 3;
pub const TIER_GROUP: u8 = 4;
const _: () = assert!(
    TIER_WHOLE < TIER_NAME
        && TIER_NAME < TIER_HAND
        && TIER_HAND < TIER_WORDS
        && TIER_WORDS < TIER_GROUP
);

/// More words a picture is found by, written by hand. They are the words a
/// person types for it, where the library has none.
const HAND: [(&str, &str); 28] = [
    ("app-window", "program application"),
    ("globe", "web internet browser world"),
    ("folder", "files directory"),
    ("youtube-logo", "video"),
    ("image", "photo screenshot"),
    ("envelope-simple", "mail letter"),
    ("note-pencil", "write text"),
    ("microphone", "mic voice"),
    ("video-camera", "camera call"),
    ("headphones", "audio sound"),
    ("chat-circle-dots", "talk message"),
    ("moon", "sleep night"),
    ("bell-slash", "quiet mute notifications"),
    ("lightbulb", "idea light"),
    ("lock-simple", "lock security"),
    ("house", "home"),
    ("terminal-window", "console command shell"),
    ("game-controller", "play game"),
    ("music-notes", "song"),
    ("speaker-high", "volume loud sound"),
    ("speaker-low", "volume quiet sound"),
    ("play", "start pause"),
    ("skip-forward", "next"),
    ("skip-back", "previous"),
    ("floppy-disk", "save"),
    ("trash", "delete bin"),
    ("broadcast", "stream broadcast"),
    ("record", "record recording"),
];

/// The pictures that "Choose a picture" shows first, in their order: the
/// brands, then the sound, the PC, the music and the rest of its 88.
pub const FIRST: [&str; 88] = [
    "discord-logo",
    "steam-logo",
    "twitch-logo",
    "youtube-logo",
    "spotify-logo",
    "google-chrome-logo",
    "github-logo",
    "whatsapp-logo",
    "telegram-logo",
    "slack-logo",
    "microsoft-teams-logo",
    "open-ai-logo",
    "microphone",
    "microphone-slash",
    "speaker-high",
    "speaker-slash",
    "headphones",
    "headset",
    "game-controller",
    "joystick",
    "sword",
    "crosshair",
    "rocket-launch",
    "trophy",
    "camera",
    "video-camera",
    "video-camera-slash",
    "screencast",
    "monitor-play",
    "record",
    "broadcast",
    "webcam",
    "film-strip",
    "film-slate",
    "music-notes",
    "guitar",
    "piano-keys",
    "playlist",
    "radio",
    "equalizer",
    "waveform",
    "faders",
    "lightbulb",
    "lamp",
    "fan",
    "thermometer",
    "plug",
    "power",
    "battery-charging",
    "wifi-high",
    "bluetooth",
    "printer",
    "keyboard",
    "mouse",
    "mouse-simple",
    "desktop",
    "laptop",
    "cpu",
    "hard-drives",
    "folder-open",
    "file-code",
    "terminal-window",
    "code",
    "bug",
    "git-branch",
    "robot",
    "brain",
    "calculator",
    "calendar",
    "clock",
    "timer",
    "alarm",
    "bell",
    "envelope",
    "paper-plane-tilt",
    "chat-circle",
    "phone",
    "phone-call",
    "users",
    "coffee",
    "pizza",
    "car",
    "house",
    "shopping-cart",
    "heart",
    "star",
    "fire",
    "lightning",
];

/// The hand words of a picture, or none.
pub fn hand_words(name: &str) -> &'static str {
    HAND.iter()
        .find(|(of, _)| *of == name)
        .map_or("", |(_, words)| *words)
}

/// Splits text into its words, in small letters, at anything that is not a letter or a digit.
fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

/// The best tier in which a word typed is found, or none. A word is found when a
/// word of the text starts with it.
fn tier_of(word: &str, name: &str, hand: &str, words: &str, groups: &str) -> Option<u8> {
    let starts = |text: &str| words_of(text).any(|own| own.starts_with(word));
    if starts(name) {
        Some(TIER_NAME)
    } else if starts(hand) {
        Some(TIER_HAND)
    } else if starts(words) {
        Some(TIER_WORDS)
    } else if starts(groups) {
        Some(TIER_GROUP)
    } else {
        None
    }
}

/// The tier a picture is found in by `query`, or none when it is not found. A
/// query with no word finds everything in the first tier.
pub fn rank(query: &str, name: &str, hand: &str, words: &str, groups: &str) -> Option<u8> {
    let typed: Vec<String> = words_of(query).collect();
    let Some(first) = typed.first() else {
        return Some(TIER_WHOLE);
    };
    let mut place = None;
    for word in &typed {
        let tier = tier_of(word, name, hand, words, groups)?;
        if word == first {
            place = Some(tier);
        }
    }
    // The query is the whole name: that picture is the one meant, in the first tier.
    let whole = words_of(name).eq(typed.iter().cloned());
    place.map(|tier| if whole { TIER_WHOLE } else { tier })
}

/// The place of a picture in a search: its tier, then the window's own first,
/// then the names that lead with the first word, then the library's order.
type Order = (u8, bool, bool, usize);

/// The pictures of the library that `query` finds, best first. Within a tier the
/// window's own pictures come first (those of its set, and those with words
/// written for them), then those whose name starts with the first word typed,
/// then the library's order. A blank query shows the whole library as `browse`
/// does.
pub fn search(query: &str) -> Vec<&'static str> {
    let first = words_of(query).next();
    if first.is_none() {
        return browse();
    }
    let mut found: Vec<(Order, &'static str)> = LIBRARY
        .iter()
        .enumerate()
        .filter_map(|(index, &(name, groups, words))| {
            let spaced = name.replace('-', " ");
            let tier = rank(query, &spaced, hand_words(name), words, groups)?;
            let own = PICTURES.contains(&name) || !hand_words(name).is_empty();
            let leads = first
                .as_ref()
                .is_none_or(|word| spaced.to_lowercase().starts_with(word.as_str()));
            Some(((tier, !own, !leads, index), name))
        })
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, name)| name).collect()
}

/// The library as a blank search shows it: its pictures first, in their
/// order, then the rest by group, and inside a group by name.
fn browse() -> Vec<&'static str> {
    let mut rest: Vec<(&'static str, &'static str)> = LIBRARY
        .iter()
        .filter(|(name, _, _)| !FIRST.contains(name))
        .map(|&(name, groups, _)| (groups, name))
        .collect();
    rest.sort_unstable();
    FIRST
        .iter()
        .copied()
        .filter(|name| LIBRARY.iter().any(|(known, _, _)| known == name))
        .chain(rest.into_iter().map(|(_, name)| name))
        .collect()
}

#[cfg(test)]
#[path = "picture_find_tests.rs"]
mod tests;
