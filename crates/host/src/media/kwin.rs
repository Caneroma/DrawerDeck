//! Previous and next for a YouTube video in a browser tab, on KDE. The browser
//! has no native previous or next there, so a press brings the YouTube window
//! to the front through KWin and then sends the browser's Back key (previous)
//! or YouTube's own next key. The keys are fixed here; the phone never picks them.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::Modifier;

use super::MediaCommand;
use super::MediaError;
use super::mpris::{PlayerInfo, is_browser_bus_name, tab_title};
use crate::input::{InputController, InputError};

/// The KDE window service on the session bus. It is listed only while KWin runs.
pub const KWIN_SERVICE: &str = "org.kde.KWin";
/// Pause after KWin brings the window forward. Focus moves asynchronously, so a
/// key sent at once could still reach the window that had focus before.
pub const SETTLE: Duration = Duration::from_millis(200);
/// Gap between two looks for the window after the browser was asked to raise it.
pub const RAISE_POLL: Duration = Duration::from_millis(100);
/// Looks after the raise. The tab may have been in the background.
pub const RAISE_POLLS: usize = 5;

/// One window that KWin's window runner matched. `id` is `0_{uuid}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowMatch {
    pub id: String,
    pub title: String,
}

/// A window KWin lists: its id (`{uuid}`), the id of its process, and whether it
/// is minimised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KWinWindow {
    pub id: String,
    pub pid: u32,
    pub minimized: bool,
}

/// The KWin calls the media keys and the program keys need. Tests provide a fake.
#[async_trait]
pub trait KWinBus: Send + Sync {
    /// Windows whose title fits `query`.
    async fn match_windows(&self, query: &str) -> Result<Vec<WindowMatch>, MediaError>;
    /// Brings the window with this id to the front.
    async fn run_window(&self, id: &str) -> Result<(), MediaError>;
    /// The `resourceClass` of the window with this uuid.
    async fn window_class(&self, uuid: &str) -> Result<String, MediaError>;
    /// The id of the process the window with this uuid belongs to.
    async fn window_pid(&self, uuid: &str) -> Result<u32, MediaError>;
    /// The id of the process that serves KWin on the session bus, the desktop
    /// itself. Not known unless a bus says so.
    async fn service_pid(&self) -> Result<u32, MediaError> {
        Err(MediaError::NotFound)
    }
    /// The windows KWin stacks, bottom first, each with its process and state.
    async fn stacking(&self) -> Result<Vec<KWinWindow>, MediaError>;
    /// The window in front; none when no window is.
    async fn front(&self) -> Result<Option<KWinWindow>, MediaError>;
    /// Brings `before` (an id; `""` for none) to the front and, when `minimise`,
    /// minimises `program` (an id).
    async fn put_back(&self, before: &str, program: &str, minimise: bool)
    -> Result<(), MediaError>;
}

/// Presses one key chord. Production presses through the host's input controller.
pub trait ChordPress: Send + Sync {
    fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError>;
}

impl ChordPress for InputController {
    fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        InputController::press_chord(self, modifiers, key)
    }
}

/// The chord for a control: Alt+Left (browser Back) for previous, and Shift+N
/// (YouTube's next video) for next. `None` for every other control.
pub fn video_key(command: &MediaCommand) -> Option<(&'static [Modifier], &'static str)> {
    match command {
        MediaCommand::Previous => Some((&[Modifier::Alt], "left")),
        MediaCommand::Next => Some((&[Modifier::Shift], "n")),
        _ => None,
    }
}

/// Whether a `xesam:url` may belong to a YouTube video: youtube.com, www. or m.,
/// Shorts apart. Music is another host. The path tells no more than that: YouTube
/// changes pages without loading them anew, so the address can still be the first
/// page's. The window's title is what guards a press.
pub fn may_be_youtube_video_url(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..authority_end]
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let path = rest[authority_end..].split(['?', '#']).next().unwrap_or("");
    matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com"
    ) && path != "/shorts"
        && !path.starts_with("/shorts/")
}

/// Whether a source gets the window keys: a YouTube address that may be a
/// video's, a title, and a browser among its members. Such a source can take
/// previous and next as key presses.
pub fn offers_window_keys(source: &PlayerInfo) -> bool {
    !tab_title(&source.title).is_empty()
        && may_be_youtube_video_url(&source.url)
        && std::iter::once(source)
            .chain(source.alternates.iter())
            .any(|member| is_browser_bus_name(&member.bus_name))
}

/// The uuid in a KRunner window id `0_{uuid}`. Other ids are not windows.
pub fn window_uuid(id: &str) -> Option<&str> {
    id.strip_prefix("0_").filter(|uuid| !uuid.is_empty())
}

/// What YouTube puts right after the video's name in a tab's title.
const YOUTUBE_SUFFIX: &str = " - youtube";

/// Whether a window is the tab's YouTube window: its title holds the video's
/// title directly followed by ` - YouTube`, so a page that only talks about the
/// video is not taken. `video_title` is the cleaned tab title.
pub fn is_video_window(window_title: &str, video_title: &str) -> bool {
    let video = video_title.trim().to_ascii_lowercase();
    !video.is_empty()
        && window_title
            .to_ascii_lowercase()
            .contains(&format!("{video}{YOUTUBE_SUFFIX}"))
}

/// Whether a window shows some YouTube page, whatever its video.
pub fn is_youtube_window(window_title: &str) -> bool {
    window_title.to_ascii_lowercase().contains(YOUTUBE_SUFFIX)
}

/// Whether a window's `resourceClass` belongs to a browser (Chrome, Chromium,
/// Brave, Edge, Vivaldi, Opera, Firefox and relatives, or an installed Chrome
/// web app). A terminal or an editor is not one.
pub fn is_browser_class(resource_class: &str) -> bool {
    /// Browsers by the first word of their class, such as `firefox-esr`.
    const BROWSERS: [&str; 11] = [
        "chromium",
        "chrome",
        "brave",
        "msedge",
        "edge",
        "vivaldi",
        "opera",
        "firefox",
        "librewolf",
        "waterfox",
        "floorp",
    ];
    let class = resource_class.trim().to_ascii_lowercase();
    // an installed Chrome web app: `crx_{id}`, or `chrome-{app}-{profile}`
    if class.starts_with("crx_")
        || class
            .strip_prefix("chrome-")
            .is_some_and(|rest| rest.contains('-'))
    {
        return true;
    }
    if class.starts_with("google-chrome") || class.starts_with("microsoft-edge") {
        return true;
    }
    let first = class.split(['-', '.', '_']).next().unwrap_or("");
    BROWSERS.contains(&first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::mpris::{PlayerInfo, fallback_name};
    use deck_protocol::{PlaybackState, RepeatMode};

    #[test]
    fn only_previous_and_next_have_a_window_key() {
        assert_eq!(
            video_key(&MediaCommand::Previous),
            Some((&[Modifier::Alt][..], "left"))
        );
        assert_eq!(
            video_key(&MediaCommand::Next),
            Some((&[Modifier::Shift][..], "n"))
        );
        assert_eq!(video_key(&MediaCommand::Play), None);
        assert_eq!(video_key(&MediaCommand::Pause), None);
    }

    #[test]
    fn youtube_pages_on_the_three_hosts_qualify_whatever_their_path() {
        // the address can still be that of the first page, long after a video opened
        for url in [
            "https://www.youtube.com/watch?v=abc",
            "https://youtube.com/watch?v=abc&t=5",
            "https://m.youtube.com/watch?v=abc",
            "https://www.youtube.com/",
            "https://www.youtube.com",
            "https://www.youtube.com/results?search_query=a",
            "https://www.youtube.com/@channel",
        ] {
            assert!(may_be_youtube_video_url(url), "{url}");
        }
    }

    #[test]
    fn shorts_music_other_sites_and_broken_addresses_do_not_qualify() {
        for url in [
            "https://www.youtube.com/shorts",
            "https://www.youtube.com/shorts/abc",
            "https://m.youtube.com/shorts/abc?feature=share",
            "https://music.youtube.com/watch?v=abc",
            "https://music.youtube.com/",
            "https://example.com/watch?v=abc",
            "youtube.com/watch?v=abc",
            "",
        ] {
            assert!(!may_be_youtube_video_url(url), "{url}");
        }
    }

    fn tab(bus_name: &str, title: &str, url: &str) -> PlayerInfo {
        PlayerInfo {
            app: String::new(),
            desktop_entry: String::new(),
            bus_name: bus_name.to_string(),
            name: fallback_name(bus_name),
            state: PlaybackState::Playing,
            title: title.to_string(),
            artist: String::new(),
            album: String::new(),
            art_url: String::new(),
            track_id: None,
            duration_ms: 0,
            caps: Default::default(),
            shuffle: false,
            repeat: RepeatMode::Off,
            url: url.to_string(),
            pid: None,
            alternates: Vec::new(),
        }
    }

    #[test]
    fn a_youtube_video_in_a_browser_tab_with_a_title_offers_the_keys() {
        let source = tab(
            "org.mpris.MediaPlayer2.plasma-browser-integration",
            "Sample video",
            "https://www.youtube.com/watch?v=abc",
        );
        assert!(offers_window_keys(&source));
    }

    #[test]
    fn a_tab_without_title_or_browser_and_a_short_do_not_offer_them() {
        let plasma = "org.mpris.MediaPlayer2.plasma-browser-integration";
        assert!(!offers_window_keys(&tab(
            plasma,
            "  ",
            "https://www.youtube.com/watch?v=abc"
        )));
        assert!(!offers_window_keys(&tab(
            "org.mpris.MediaPlayer2.spotify",
            "Sample video",
            "https://www.youtube.com/watch?v=abc"
        )));
        assert!(!offers_window_keys(&tab(
            plasma,
            "Sample video",
            "https://www.youtube.com/shorts/abc"
        )));
    }

    #[test]
    fn window_ids_give_their_uuid_only_with_the_window_prefix() {
        assert_eq!(window_uuid("0_3f2a"), Some("3f2a"));
        assert_eq!(window_uuid("1_3f2a"), None);
        assert_eq!(window_uuid("0_"), None);
        assert_eq!(window_uuid("3f2a"), None);
    }

    #[test]
    fn a_window_counts_when_its_title_has_the_video_and_youtube() {
        assert!(is_video_window(
            "Sample video - YouTube - Google Chrome",
            "sample video"
        ));
        assert!(is_video_window("SAMPLE VIDEO - youtube", "sample video"));
        assert!(!is_video_window(
            "Other video - YouTube - Chrome",
            "sample video"
        ));
        assert!(!is_video_window("Sample video - Konsole", "sample video"));
        assert!(!is_video_window("Sample video - YouTube", ""));
    }

    #[test]
    fn a_window_that_only_talks_about_the_video_is_not_its_window() {
        for title in [
            "Sample video youtube - Google Search - Google Chrome",
            "Sample video - Google Search - YouTube tips - Google Chrome",
        ] {
            assert!(!is_video_window(title, "sample video"), "{title}");
        }
    }

    #[test]
    fn counters_and_browser_names_around_the_youtube_title_are_fine() {
        for title in [
            "(3) Sample video - YouTube - Google Chrome",
            "Sample video - YouTube \u{2014} Mozilla Firefox",
        ] {
            assert!(is_video_window(title, "sample video"), "{title}");
        }
    }

    #[test]
    fn browsers_and_their_web_apps_are_browser_classes() {
        for class in [
            "google-chrome",
            "chromium-browser",
            "chromium",
            "brave-browser",
            "msedge",
            "microsoft-edge",
            "vivaldi-stable",
            "opera",
            "firefox",
            "firefox-esr",
            "crx_abcdefghijklmnop",
            "chrome-youtube.com__-Default",
        ] {
            assert!(is_browser_class(class), "{class} is a browser");
        }
    }

    #[test]
    fn terminals_editors_and_empty_classes_are_not_browsers() {
        for class in ["konsole", "kitty", "code", "org.kde.dolphin", ""] {
            assert!(!is_browser_class(class), "{class} is not a browser");
        }
    }
}
