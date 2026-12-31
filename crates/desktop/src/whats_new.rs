//! "What is new": the changes of each release in plain words. It opens once after an
//! update, when the window is free, and again from Settings, Updates. The list is in
//! the app, so it needs no internet.

use deck_host::update::Version;
use eframe::egui::{
    self, Align, Context, Id, Key, Layout, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

use crate::app::{DeckApp, Screen};
use crate::buttons::deck::{self, Look};
use crate::buttons::overlay;
use crate::host::HostRuntime;
use crate::look::colors::{AMBER, BLUE, CORAL, CYAN_TINT, GREEN, PANEL, SOFT, TEXT, Tint, VIOLET};
use crate::look::{fonts, key};
use crate::update_ui::open_release_page;
use crate::update_words::read as read_version;

/// The version of this build.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The most releases an update lists, the newest first.
const MOST_SHOWN: usize = 3;
/// The releases Settings shows: this version's and the one before.
const SETTINGS_SHOWN: usize = 2;
/// The sentence that does not work on Wayland, where a file cannot be dropped on the window.
const DROP_SENTENCE: &str = " You can drop a file on the window.";

const EDGE: f32 = 28.0;
const BOX_WIDTH: f32 = 720.0;
const BOX_CORNER: u8 = 22;
const HEADER_FILL: egui::Color32 = egui::Color32::from_rgb(0x0F, 0x17, 0x28);
const HEADER_HEIGHT: f32 = 136.0;
const FOOTER_HEIGHT: f32 = 92.0;
const PAD_X: f32 = 30.0;
const TITLE_SIZE: f32 = 30.0;
const KEY_SIDE: f32 = 88.0;
const KEY_GAP: f32 = 10.0;
const BALL_SIDE: f32 = 48.0;
const BALL_CORNER: u8 = 14;
const BALL_ICON: f32 = 27.0;
const ITEM_GAP: f32 = 16.0;
const GOT_IT_WIDTH: f32 = 150.0;
const LIST_TOP: f32 = 18.0;
const RELEASE_HEADING: f32 = 36.0 + 24.0;
const TITLE_LINE: f32 = 24.0;
const WORDS_LINE: f32 = 21.0;

/// One thing that changed: its picture, its colour, a title and a few plain words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct News {
    pub picture: &'static str,
    pub colour: Tint,
    pub title: &'static str,
    pub words: &'static str,
}

/// The changes of one version, newest release first in `RELEASES`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Release {
    pub version: &'static str,
    pub news: &'static [News],
}

/// The lists, newest release first.
pub const RELEASES: &[Release] = &[
    Release {
        version: "0.3.2",
        news: &[
            News {
                picture: "music-notes",
                colour: VIOLET,
                title: "Media shows everything that plays",
                words: "Swipe between songs and videos. Each card has the colors of its cover.",
            },
            News {
                picture: "app-window",
                colour: BLUE,
                title: "Programs bring their own logo",
                words: "Icon and color come from the program. An icon you chose yourself stays.",
            },
            News {
                picture: "microphone-slash",
                colour: CORAL,
                title: "Mic and speaker buttons show the truth",
                words: "Their icon now follows the real mic and sound. An icon you had chosen for them is gone.",
            },
            News {
                picture: "rocket-launch",
                colour: CYAN_TINT,
                title: "Open something takes everything",
                words: "Programs, files, shortcuts and scripts, like a double click. You can drop a file on the window.",
            },
            News {
                picture: "gauge",
                colour: CYAN_TINT,
                title: "A better speed test",
                words: "It measures longer and says what your line is good for.",
            },
            News {
                picture: "plugs-connected",
                colour: BLUE,
                title: "Guides that go step by step",
                words: "Discord, OBS and GitHub show you what to press.",
            },
            News {
                picture: "copy",
                colour: GREEN,
                title: "Copy a button",
                words: "Choose a button, then Copy this button.",
            },
        ],
    },
    Release {
        version: "0.3.1",
        news: &[
            News {
                picture: "desktop-tower",
                colour: BLUE,
                title: "OBS, Docker, Steam and Discord",
                words: "Buttons for all of them. Switch them on under Connections.",
            },
            News {
                picture: "stack",
                colour: AMBER,
                title: "Decks that follow a program",
                words: "A deck can show itself when its program is in front.",
            },
        ],
    },
];

/// The releases of `table` with news that are not newer than `now`, newest first. Nothing
/// at all when `now` has no entry with news of its own, or does not parse.
fn listed_until(table: &'static [Release], now: &str) -> Vec<&'static Release> {
    let Some(now) = Version::parse(now) else {
        return Vec::new();
    };
    let has_own = table
        .iter()
        .any(|release| !release.news.is_empty() && Version::parse(release.version) == Some(now));
    if !has_own {
        return Vec::new();
    }
    table
        .iter()
        .filter(|release| !release.news.is_empty())
        .filter(|release| Version::parse(release.version).is_some_and(|v| v <= now))
        .collect()
}

/// `to_show` for any table of releases, newest first.
fn to_show_in(
    table: &'static [Release],
    seen: Option<&str>,
    now: &str,
    used_before: bool,
) -> Vec<&'static Release> {
    if !used_before {
        return Vec::new();
    }
    let listed = listed_until(table, now);
    match seen.and_then(Version::parse) {
        Some(seen) => listed
            .into_iter()
            .filter(|release| Version::parse(release.version).is_some_and(|v| v > seen))
            .take(MOST_SHOWN)
            .collect(),
        None => listed.into_iter().take(1).collect(),
    }
}

/// The lists to show once after an update. Nothing on a fresh install (`used_before`
/// false). A known `seen` version shows every newer release up to `now`, at most
/// three; an unknown one shows only the newest release.
pub fn to_show(seen: Option<&str>, now: &str, used_before: bool) -> Vec<&'static Release> {
    to_show_in(RELEASES, seen, now, used_before)
}

/// The lists Settings shows at any time: this version's and the one before.
pub fn settings_list(now: &str) -> Vec<&'static Release> {
    listed_until(RELEASES, now)
        .into_iter()
        .take(SETTINGS_SHOWN)
        .collect()
}

/// What stands in the way of the once-list: nothing may be open over the window and
/// the first page of "Your Decks" must not be up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Gate {
    running: bool,
    first_page: bool,
    blocked: bool,
    sheet: bool,
    adding: bool,
    asked: bool,
}

/// Whether the window is free for the once-list.
fn free(gate: Gate) -> bool {
    gate.running && !gate.first_page && !gate.blocked && !gate.sheet && !gate.adding && !gate.asked
}

/// The words of a piece of news. On Wayland the sentence about dropping a file is left out.
pub fn words_for(news: &News, wayland: bool) -> String {
    if wayland {
        news.words.replace(DROP_SENTENCE, "")
    } else {
        news.words.to_string()
    }
}

/// What a closed list leaves behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Close {
    Got,
    Dismissed,
    GitHub,
}

/// The list on show: its releases, whether closing stores it as seen, and the
/// person's own first keys for the picture.
pub struct Showing {
    releases: Vec<&'static Release>,
    stores: bool,
    keys: Vec<Look>,
    fresh: bool,
}

/// The once-after-update lists waiting for the window to be free, and the list on show.
#[derive(Default)]
pub struct WhatsNew {
    waiting: Vec<&'static Release>,
    showing: Option<Showing>,
}

impl WhatsNew {
    /// Decides at start what to show. A fresh install stores this version at once and
    /// shows nothing.
    pub fn at_start(
        settings: &mut crate::settings_section::SettingsSection,
        used_before: bool,
    ) -> Self {
        let waiting = to_show(settings.news_seen(), VERSION, used_before);
        if !used_before {
            let _ = settings.mark_news_seen(VERSION);
        }
        Self {
            waiting,
            showing: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.showing.is_some()
    }
}

/// Whether the file of this start shows the once-list at all: a fresh install or one
/// with a list waiting.
pub fn used_before(data_dir: &std::path::Path) -> bool {
    crate::settings::settings_path(data_dir).exists() || data_dir.join("macros.toml").exists()
}

impl DeckApp {
    /// Opens the waiting list once the window is free, draws the list on show and
    /// stores it as seen when it closes.
    pub(crate) fn show_whats_new(&mut self, ctx: &Context) {
        if self.whats_new.showing.is_none()
            && !self.whats_new.waiting.is_empty()
            && self.whats_new_free(ctx)
        {
            let releases = std::mem::take(&mut self.whats_new.waiting);
            self.whats_new.showing = Some(Showing {
                releases,
                stores: true,
                keys: Vec::new(),
                fresh: true,
            });
        }
        let Some(mut showing) = self.whats_new.showing.take() else {
            return;
        };
        // Asked every frame: a logo is read once, and a new window needs its own pictures.
        showing.keys = self.whats_new_keys(ctx);
        let Some(close) = draw(ctx, &mut showing, self.shell.wayland) else {
            self.whats_new.showing = Some(showing);
            return;
        };
        if showing.stores
            && let Err(error) = self.settings.mark_news_seen(VERSION)
        {
            tracing::warn!(%error, "could not store the what is new version");
        }
        if close == Close::GitHub && !open_release_page(&release_page(VERSION)) {
            self.settings.set_note(
                "Couldn't open the browser. Open the release page on GitHub yourself.".to_string(),
            );
        }
    }

    /// Settings, Updates: the list of this version and the one before. Changes nothing stored.
    pub(crate) fn open_whats_new_from_settings(&mut self) {
        self.whats_new.showing = Some(Showing {
            releases: settings_list(VERSION),
            stores: false,
            keys: Vec::new(),
            fresh: true,
        });
    }

    /// Nothing else is open and the first page of "Your Decks" is not up.
    fn whats_new_free(&self, ctx: &Context) -> bool {
        let has_buttons = self
            .host
            .as_ref()
            .and_then(HostRuntime::macros)
            .is_some_and(|handles| !handles.store.list().is_empty());
        free(Gate {
            running: matches!(self.screen, Screen::Running(_)),
            first_page: !has_buttons && self.buttons.order.len() <= 1,
            blocked: self.shortcuts_blocked(ctx),
            sheet: self.shortcuts.is_open(),
            adding: self.buttons.adding.is_some(),
            asked: self.connections.asking.is_some(),
        })
    }

    /// The first keys of the first deck, as Your Decks draws them.
    fn whats_new_keys(&mut self, ctx: &Context) -> Vec<Look> {
        let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) else {
            return Vec::new();
        };
        deck::first_looks(&mut self.buttons, ctx, handles)
    }
}

/// The GitHub page of the release of `version`.
fn release_page(version: &str) -> String {
    format!("https://github.com/Caneroma/DrawerDeck/releases/tag/v{version}")
}

/// Draws the list over the window. Returns how it closed, once it has.
fn draw(ctx: &Context, showing: &mut Showing, wayland: bool) -> Option<Close> {
    let screen = ctx.content_rect();
    let width = (screen.width() - 2.0 * EDGE).clamp(0.0, BOX_WIDTH);
    let height = (screen.height() - 2.0 * EDGE).clamp(0.0, natural_height(&showing.releases));
    let rect = Rect::from_center_size(screen.center(), vec2(width, height));
    let fresh = std::mem::take(&mut showing.fresh);
    let enter = ctx.input(|input| input.key_pressed(Key::Enter));
    let mut picked = None;
    let closed = overlay::dialog(
        ctx,
        Id::NULL.with("whats-new"),
        rect,
        overlay::DIM,
        fresh,
        |ui, inside| {
            ui.painter().rect_filled(inside, BOX_CORNER, PANEL);
            let header = Rect::from_min_size(inside.min, vec2(inside.width(), HEADER_HEIGHT));
            let footer = Rect::from_min_max(
                pos2(inside.left(), inside.bottom() - FOOTER_HEIGHT),
                inside.max,
            );
            let list = Rect::from_min_max(
                pos2(inside.left(), header.bottom()),
                pos2(inside.right(), footer.top()),
            );
            ui.painter().rect_filled(
                header,
                egui::CornerRadius {
                    nw: BOX_CORNER,
                    ne: BOX_CORNER,
                    sw: 0,
                    se: 0,
                },
                HEADER_FILL,
            );
            // The words stop before the keys, which stand at the right.
            let words_right =
                header.right() - PAD_X - keys_width(showing.keys.len()) - KEY_GAP * 2.0;
            let words = Rect::from_min_max(
                pos2(header.left() + PAD_X, header.top() + 24.0),
                pos2(words_right, header.bottom() - 16.0),
            );
            let mut title_area = ui.new_child(UiBuilder::new().max_rect(words));
            header_words(&mut title_area);
            keys_row(ui, header, &showing.keys);
            let heading = ui.allocate_rect(inside, Sense::hover());
            heading.widget_info(|| WidgetInfo::labeled(egui::Role::Dialog, true, "What is new"));
            let mut body = ui.new_child(UiBuilder::new().max_rect(list));
            list_of(&mut body, &showing.releases, wayland);
            let got_it = Id::NULL.with("whats-new-got-it");
            let mut foot =
                ui.new_child(UiBuilder::new().max_rect(footer.shrink2(vec2(PAD_X, 18.0))));
            foot.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let github = key::Button {
                    picture: Some("arrow-square-out"),
                    ..key::Button::new(Id::NULL.with("whats-new-github"), "All changes on GitHub")
                };
                if key::button(ui, &github).acted {
                    picked = Some(Close::GitHub);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let got = key::Button {
                        lit: true,
                        tint: BLUE,
                        width: key::Width::Exact(GOT_IT_WIDTH, key::BUTTON.lip + 44.0),
                        ..key::Button::new(got_it, "Got it")
                    };
                    if fresh {
                        ui.memory_mut(|memory| memory.request_focus(got_it));
                    }
                    if key::button(ui, &got).acted || enter {
                        picked = Some(Close::Got);
                    }
                });
            });
        },
    );
    picked.or(closed.then_some(Close::Dismissed))
}

/// The title and the sentence about what was updated, in the header's left side.
fn header_words(ui: &mut Ui) {
    ui.label(
        RichText::new("What is new")
            .font(fonts::medium(TITLE_SIZE))
            .color(TEXT),
    );
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "DrawerDeck was updated to {}. Your decks and devices are all still here.",
                read_version(VERSION)
            ))
            .font(fonts::text(16.0))
            .color(SOFT),
        )
        .wrap(),
    );
}

/// The width of `count` keys in a row.
fn keys_width(count: usize) -> f32 {
    let count = count as f32;
    count * KEY_SIDE + (count - 1.0).max(0.0) * KEY_GAP
}

/// The height the box takes for `releases`: its header and footer, and each release's
/// heading and news (two lines for the longer words).
fn natural_height(releases: &[&'static Release]) -> f32 {
    let heading = if releases.len() > 1 {
        RELEASE_HEADING
    } else {
        0.0
    };
    let list: f32 = releases
        .iter()
        .map(|release| {
            heading
                + release
                    .news
                    .iter()
                    .map(|news| {
                        let lines = if news.words.len() > 80 { 2.0 } else { 1.0 };
                        BALL_SIDE.max(TITLE_LINE + lines * WORDS_LINE) + ITEM_GAP
                    })
                    .sum::<f32>()
        })
        .sum();
    HEADER_HEIGHT + FOOTER_HEIGHT + LIST_TOP + list + 8.0
}

/// The person's first keys, to look at only, at the header's right side.
fn keys_row(ui: &mut Ui, header: Rect, keys: &[Look]) {
    let width = keys_width(keys.len());
    let left = header.right() - PAD_X - width;
    let top = header.center().y - KEY_SIDE / 2.0;
    for (index, look) in keys.iter().enumerate() {
        let spot = Rect::from_min_size(
            pos2(left + index as f32 * (KEY_SIDE + KEY_GAP), top),
            vec2(KEY_SIDE, KEY_SIDE),
        );
        let id = Id::NULL.with(("whats-new-key", index));
        deck::preview_key(
            &mut ui.new_child(UiBuilder::new().max_rect(spot)),
            id,
            look,
            KEY_SIDE,
        );
    }
}

/// The releases: a heading for each one, then its news, each with a coloured ball.
fn list_of(ui: &mut Ui, releases: &[&'static Release], wayland: bool) {
    // The room at both sides is PAD_X; a heading per release shows only when there are more.
    let headings = releases.len() > 1;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.add_space(PAD_X);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - PAD_X);
                    for (index, release) in releases.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(24.0);
                        }
                        if headings {
                            ui.add(egui::Label::new(
                                RichText::new(format!("Version {}", read_version(release.version)))
                                    .font(fonts::medium(17.0))
                                    .color(SOFT),
                            ));
                            ui.add_space(12.0);
                        }
                        for news in release.news {
                            news_item(ui, news, wayland);
                            ui.add_space(ITEM_GAP);
                        }
                    }
                });
            });
            ui.add_space(8.0);
        });
}

/// One piece of news: its ball, its title and its words.
fn news_item(ui: &mut Ui, news: &News, wayland: bool) {
    ui.horizontal(|ui| {
        let (ball, _) = ui.allocate_exact_size(vec2(BALL_SIDE, BALL_SIDE), Sense::hover());
        ui.painter()
            .rect_filled(ball, BALL_CORNER, news.colour.deep);
        key::picture(
            ui.painter(),
            ball.center(),
            news.picture,
            BALL_ICON,
            news.colour.bright,
        );
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(
                RichText::new(news.title)
                    .font(fonts::medium(17.0))
                    .color(TEXT),
            ));
            ui.add(
                egui::Label::new(
                    RichText::new(words_for(news, wayland))
                        .font(fonts::text(15.0))
                        .color(SOFT),
                )
                .wrap(),
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &[News] = &[News {
        picture: "copy",
        colour: GREEN,
        title: "One",
        words: "Words.",
    }];

    /// A table with four releases of news, newest first, and one without news.
    const FOUR: &[Release] = &[
        Release {
            version: "0.5.0",
            news: ONE,
        },
        Release {
            version: "0.4.0",
            news: ONE,
        },
        Release {
            version: "0.3.5",
            news: &[],
        },
        Release {
            version: "0.3.4",
            news: ONE,
        },
        Release {
            version: "0.3.3",
            news: ONE,
        },
    ];

    fn versions(list: &[&Release]) -> Vec<&'static str> {
        list.iter().map(|release| release.version).collect()
    }

    fn open_gate() -> Gate {
        Gate {
            running: true,
            first_page: false,
            blocked: false,
            sheet: false,
            adding: false,
            asked: false,
        }
    }

    /// The version of this build has a list: the test holds for today's file and for a release that adds one.
    #[test]
    fn the_running_version_has_an_entry_in_the_table() {
        assert!(
            RELEASES.iter().any(|release| release.version == VERSION),
            "{VERSION} has no entry in whats_new.rs"
        );
    }

    #[test]
    fn a_fresh_install_shows_nothing_whatever_it_stored() {
        assert!(to_show(None, "0.3.2", false).is_empty());
        assert!(to_show(Some("0.3.0"), "0.3.2", false).is_empty());
    }

    #[test]
    fn a_known_version_shows_the_releases_above_it_up_to_now() {
        assert_eq!(versions(&to_show(Some("0.3.1"), "0.3.2", true)), ["0.3.2"]);
        assert_eq!(
            versions(&to_show(Some("0.3.0"), "0.3.2", true)),
            ["0.3.2", "0.3.1"],
            "someone who skipped a version sees both, the newest first"
        );
    }

    #[test]
    fn an_unknown_version_used_before_shows_only_the_newest_release() {
        assert_eq!(versions(&to_show(None, "0.3.2", true)), ["0.3.2"]);
        assert_eq!(
            versions(&to_show(Some("not a version"), "0.3.2", true)),
            ["0.3.2"]
        );
    }

    #[test]
    fn the_same_or_an_older_version_shows_nothing() {
        assert!(to_show(Some("0.3.2"), "0.3.2", true).is_empty());
        assert!(to_show(Some("0.3.3"), "0.3.2", true).is_empty());
    }

    #[test]
    fn a_running_version_without_an_entry_of_news_shows_nothing_and_a_bad_one_neither() {
        assert!(to_show(None, "0.9.0", true).is_empty());
        assert!(to_show(None, "0.3.0", true).is_empty());
        assert!(to_show(None, "later", true).is_empty());
        assert!(settings_list("0.9.0").is_empty());
    }

    #[test]
    fn at_most_three_releases_are_listed_newest_first_and_empty_ones_are_skipped() {
        assert_eq!(
            versions(&to_show_in(FOUR, Some("0.3.0"), "0.5.0", true)),
            ["0.5.0", "0.4.0", "0.3.4"]
        );
        assert_eq!(versions(&to_show_in(FOUR, None, "0.5.0", true)), ["0.5.0"]);
    }

    #[test]
    fn settings_lists_this_version_and_the_one_before_at_any_time() {
        assert_eq!(versions(&settings_list("0.3.2")), ["0.3.2", "0.3.1"]);
        assert_eq!(versions(&settings_list("0.3.1")), ["0.3.1"]);
        assert_eq!(versions(&to_show_in(FOUR, None, "0.4.0", true)), ["0.4.0"]);
    }

    #[test]
    fn on_wayland_the_sentence_about_dropping_a_file_is_left_out() {
        let rocket = *RELEASES[0]
            .news
            .iter()
            .find(|news| news.picture == "rocket-launch")
            .expect("the news of Open something");
        assert!(words_for(&rocket, false).ends_with("You can drop a file on the window."));
        assert_eq!(
            words_for(&rocket, true),
            "Programs, files, shortcuts and scripts, like a double click."
        );
        assert_eq!(
            words_for(&RELEASES[1].news[0], true),
            RELEASES[1].news[0].words
        );
    }

    #[test]
    fn the_window_waits_while_anything_stands_in_its_way() {
        assert!(free(open_gate()));
        for gate in [
            Gate {
                running: false,
                ..open_gate()
            },
            Gate {
                first_page: true,
                ..open_gate()
            },
            Gate {
                blocked: true,
                ..open_gate()
            },
            Gate {
                sheet: true,
                ..open_gate()
            },
            Gate {
                adding: true,
                ..open_gate()
            },
            Gate {
                asked: true,
                ..open_gate()
            },
        ] {
            assert!(!free(gate), "{gate:?} must wait");
        }
    }

    /// A frame with `events`, run against the list on show. Returns how it closed.
    fn frame(
        ctx: &egui::Context,
        showing: &mut Showing,
        events: Vec<egui::Event>,
    ) -> Option<Close> {
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 640.0))),
            events,
            ..egui::RawInput::default()
        });
        let closed = draw(ctx, showing, false);
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
        closed
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn showing() -> Showing {
        Showing {
            releases: settings_list("0.3.2"),
            stores: true,
            keys: Vec::new(),
            fresh: true,
        }
    }

    /// The list stays open until something closes it; Escape and Enter close it.
    #[test]
    fn the_list_stays_open_until_escape_or_got_it_closes_it() {
        let ctx = egui::Context::default();
        let mut list = showing();
        assert_eq!(frame(&ctx, &mut list, Vec::new()), None);
        assert_eq!(frame(&ctx, &mut list, Vec::new()), None);
        assert_eq!(
            frame(&ctx, &mut list, vec![key(Key::Escape)]),
            Some(Close::Dismissed)
        );

        let ctx = egui::Context::default();
        let mut list = showing();
        assert_eq!(frame(&ctx, &mut list, Vec::new()), None);
        assert_eq!(
            frame(&ctx, &mut list, vec![key(Key::Enter)]),
            Some(Close::Got)
        );
    }
}
