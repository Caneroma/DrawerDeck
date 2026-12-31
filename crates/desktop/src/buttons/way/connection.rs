//! The buttons of the connections: the answers of "From your connections" on the
//! first page (`what.rs`), and each connection's own page of cards (`connection_page.rs`).
//! A connection is offered only while it is switched on, in the order GitHub, Google
//! Calendar, the AI programs and your own scripts. Its cards are the tiles that only
//! its page makes: they are not in "Show something".

#[cfg(test)]
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};

use deck_host::apps::{AppName, Does};
use deck_host::connections::handle::{ChatProgram, Listed};
use deck_host::connections::{CALENDAR, GITHUB, SCRIPTS};
use deck_host::macros::info::{InfoSpec, Shows};

use super::app_pick;
use super::find::{Found, Lead, Picture};
use super::info_page::{self, Pick};
use super::project_pick::For;
use super::results::{self, AMBER, BLUE, CORAL, CYAN, GREEN, SLATE, VIOLET};
use super::{Page, info_page::Ready};
use crate::buttons::choices;
use crate::look::colors::Tint;
use crate::macros::model::MacroForm;

/// One connection the page offers. The AI programs each have their own, and read the same chats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    GitHub,
    Calendar,
    Claude,
    Codex,
    OpenCode,
    Antigravity,
    Scripts,
    Obs,
    Docker,
    Steam,
    Discord,
}

/// One card of a connection's page: a tile, or "Open a project" (an ordinary website button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Tile(&'static Ready),
    Open,
    /// An app button of OBS, Docker or Steam: what it does; its target is chosen next when it needs one.
    App(Does),
    /// OBS' camera: a source that shows or hides, under its own name and picture.
    Camera,
}

pub const PULLS: Ready = Ready {
    shows: Shows::Pulls,
    title: "Pull requests",
    line: "How many are open, and their checks",
    picture: "git-pull-request",
    colour: BLUE,
};
pub const REVIEWS: Ready = Ready {
    shows: Shows::Reviews,
    title: "Reviews",
    line: "How many wait for you",
    picture: "eye",
    colour: AMBER,
};
pub const RELEASE: Ready = Ready {
    shows: Shows::Release,
    title: "Release",
    line: "Is it building, or does it wait for you",
    picture: "rocket-launch",
    colour: GREEN,
};
pub const WORKFLOW: Ready = Ready {
    shows: Shows::Workflow,
    title: "Workflow",
    line: "The newest run of one you choose",
    picture: "lightning",
    colour: CYAN,
};
pub const INBOX: Ready = Ready {
    shows: Shows::Inbox,
    title: "Issues and mentions",
    line: "What is new for you",
    picture: "chat-circle-dots",
    colour: VIOLET,
};
pub const MEETING: Ready = Ready {
    shows: Shows::Meeting,
    title: "Next meeting",
    line: "When it starts, and what it is",
    picture: "timer",
    colour: GREEN,
};
pub const TODAY: Ready = Ready {
    shows: Shows::Today,
    title: "Today",
    line: "How many are left",
    picture: "calendar-blank",
    colour: CYAN,
};
pub const CHATS: Ready = Ready {
    shows: Shows::Chats,
    title: "Your chats",
    line: "How many work, how many wait",
    picture: "chat-circle-dots",
    colour: CORAL,
};
pub const NEWEST_CHAT: Ready = Ready {
    shows: Shows::NewestChat,
    title: "Newest chat",
    line: "Its title, and what it does",
    picture: "article",
    colour: VIOLET,
};
pub const ALERT: Ready = Ready {
    shows: Shows::Alert,
    title: "Last alert",
    line: "The last alert of your scripts",
    picture: "bell-ringing",
    colour: BLUE,
};
/// The kinds that only a connection's page makes, and that a stored tile may still have:
/// the build of 0.3.0 is GitHub's and reads as before.
pub const BUILD: Ready = Ready {
    shows: Shows::Build,
    title: "Build (GitHub)",
    line: "Passed or failed",
    picture: "git-branch",
    colour: BLUE,
};

const GITHUB_CARDS: [Card; 6] = [
    Card::Tile(&PULLS),
    Card::Tile(&REVIEWS),
    Card::Tile(&RELEASE),
    Card::Tile(&WORKFLOW),
    Card::Tile(&INBOX),
    Card::Open,
];
const CALENDAR_CARDS: [Card; 2] = [Card::Tile(&MEETING), Card::Tile(&TODAY)];
const CHAT_CARDS: [Card; 2] = [Card::Tile(&CHATS), Card::Tile(&NEWEST_CHAT)];
const SCRIPT_CARDS: [Card; 1] = [Card::Tile(&ALERT)];

/// The cards behind one card of a connection's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    /// Discord: join a channel, or leave the one the person is in.
    Channel,
    /// Discord: the mic's level, or what is heard.
    Volume,
    /// Discord: which mic, or which headset.
    Device,
    /// OBS: mute a source, or a wheel for its volume.
    ObsSound,
}

/// What a press on a card of a connection's page does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leads {
    Card(Card),
    More(Sub),
}

/// One card as a page shows it.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub title: &'static str,
    pub line: &'static str,
    pub picture: &'static str,
    pub colour: &'static str,
    pub leads: Leads,
}

const fn entry(
    title: &'static str,
    line: &'static str,
    picture: &'static str,
    colour: &'static str,
    leads: Leads,
) -> Entry {
    Entry {
        title,
        line,
        picture,
        colour,
        leads,
    }
}

const fn app(does: Does) -> Leads {
    Leads::Card(Card::App(does))
}

const OBS_PAGE: [Entry; 6] = [
    entry(
        "Scenes",
        "Up to four side by side",
        "squares-four",
        VIOLET,
        app(Does::Scenes),
    ),
    entry(
        "Record",
        "Shows how long it runs",
        "record",
        CORAL,
        app(Does::Record),
    ),
    entry(
        "Go live",
        "Asks you first",
        "broadcast",
        CORAL,
        app(Does::Live),
    ),
    entry(
        "Save the last minute",
        "Keeps a replay",
        "clock-counter-clockwise",
        VIOLET,
        app(Does::Replay),
    ),
    entry(
        "A source",
        "Show or hide it. A camera too",
        "app-window",
        BLUE,
        app(Does::Source),
    ),
    entry(
        "Sound of a source",
        "Mute it, or a wheel",
        "speaker-high",
        CYAN,
        Leads::More(Sub::ObsSound),
    ),
];

const DISCORD_PAGE: [Entry; 7] = [
    entry(
        "Voice card",
        "Who is in your channel, and for how long",
        "discord-logo",
        BLUE,
        app(Does::Voice),
    ),
    entry(
        "Channel",
        "Join one, or leave the one you are in",
        "arrow-right",
        GREEN,
        Leads::More(Sub::Channel),
    ),
    entry(
        "Mute",
        "Shows if Discord hears you",
        "microphone",
        GREEN,
        app(Does::Mute),
    ),
    entry(
        "Deafen",
        "Shows if you hear Discord",
        "headphones",
        GREEN,
        app(Does::Deafen),
    ),
    entry(
        "Volume",
        "Your mic, or what you hear",
        "speaker-high",
        CYAN,
        Leads::More(Sub::Volume),
    ),
    entry(
        "Device",
        "Which mic, or which headset",
        "headset",
        BLUE,
        Leads::More(Sub::Device),
    ),
    entry(
        "Push to Talk",
        "On, or Voice Activity",
        "hand-palm",
        VIOLET,
        app(Does::PushToTalk),
    ),
];

impl Sub {
    pub const ALL: [Sub; 4] = [Sub::Channel, Sub::Volume, Sub::Device, Sub::ObsSound];

    pub fn title(self) -> &'static str {
        match self {
            Sub::Channel => "Channel",
            Sub::Volume => "Volume",
            Sub::Device => "Device",
            Sub::ObsSound => "Sound of a source",
        }
    }

    pub fn connection(self) -> Connection {
        match self {
            Sub::ObsSound => Connection::Obs,
            _ => Connection::Discord,
        }
    }

    pub fn entries(self) -> [Entry; 2] {
        match self {
            Sub::Channel => [
                entry(
                    "Join one",
                    "Joins the channel you choose",
                    "arrow-right",
                    BLUE,
                    app(Does::Join),
                ),
                entry(
                    "Leave it",
                    "Leaves the channel you are in",
                    "phone-disconnect",
                    CORAL,
                    app(Does::Leave),
                ),
            ],
            Sub::Volume => [
                entry(
                    "Your mic",
                    "How loud you are in Discord",
                    "microphone",
                    SLATE,
                    app(Does::MicLevel),
                ),
                entry(
                    "What you hear",
                    "How loud Discord is for you",
                    "speaker-high",
                    CYAN,
                    app(Does::SoundLevel),
                ),
            ],
            Sub::Device => [
                entry(
                    "Which mic",
                    "Two to four side by side",
                    "microphone",
                    BLUE,
                    app(Does::MicDevice),
                ),
                entry(
                    "Which headset",
                    "Headset or speakers, side by side",
                    "headphones",
                    SLATE,
                    app(Does::SoundDevice),
                ),
            ],
            Sub::ObsSound => [
                entry(
                    "Mute it",
                    "The mic, or any source",
                    "speaker-slash",
                    SLATE,
                    app(Does::SourceMute),
                ),
                entry(
                    "A wheel",
                    "For one source",
                    "speaker-high",
                    CYAN,
                    app(Does::Sound),
                ),
            ],
        }
    }

    /// The page of cards that has the action `does`, when it is behind one.
    pub fn of(does: Does) -> Option<Sub> {
        Sub::ALL
            .into_iter()
            .find(|sub| sub.entries().iter().any(|entry| entry.leads == app(does)))
    }
}

/// The card of a connection's page that is shown as it is.
fn entry_of(card: &Card) -> Option<Entry> {
    let (title, line, picture, colour) = match card {
        Card::Tile(ready) => (ready.title, ready.line, ready.picture, ready.colour),
        Card::Open => (
            "Open a project",
            "Opens it in your browser",
            "folder-open",
            SLATE,
        ),
        Card::App(_) | Card::Camera => {
            let look = app_pick::look_of_card(card)?;
            (look.title, look.line, look.picture, look.colour)
        }
    };
    Some(entry(title, line, picture, colour, Leads::Card(*card)))
}

/// Whether the stored button `form` is what a card leads to: its card is marked "Now".
pub fn is_now(leads: Leads, form: &MacroForm) -> bool {
    let does = form.app.as_ref().map(|spec| spec.does);
    let shows = form.info.as_ref().map(|spec| marked(spec.shows));
    match leads {
        Leads::Card(Card::Tile(ready)) => shows == Some(ready.shows),
        Leads::Card(Card::App(card)) => does == Some(card),
        Leads::Card(Card::Camera) => app_pick::is_camera(form),
        Leads::Card(Card::Open) => false,
        Leads::More(sub) => does.and_then(Sub::of) == Some(sub),
    }
}

/// The cards of OBS, Docker and Steam: one for each thing their buttons do.
const OBS_CARDS: [Card; 8] = [
    Card::App(Does::Scenes),
    Card::App(Does::Record),
    Card::App(Does::Live),
    Card::App(Does::SourceMute),
    Card::App(Does::Sound),
    Card::App(Does::Replay),
    Card::App(Does::Source),
    Card::Camera,
];
const DOCKER_CARDS: [Card; 2] = [Card::App(Does::Container), Card::App(Does::Project)];
const STEAM_CARDS: [Card; 1] = [Card::App(Does::Play)];
/// Discord's cards in their two groups, in order: voice channel, mic and sound.
const DISCORD_CARDS: [Card; 10] = [
    Card::App(Does::Voice),
    Card::App(Does::Join),
    Card::App(Does::Leave),
    Card::App(Does::Mute),
    Card::App(Does::Deafen),
    Card::App(Does::MicLevel),
    Card::App(Does::SoundLevel),
    Card::App(Does::MicDevice),
    Card::App(Does::SoundDevice),
    Card::App(Does::PushToTalk),
];

/// Every tile a connection's page can make, and the one a stored build keeps.
pub const TILES: [&Ready; 10] = [
    &PULLS,
    &REVIEWS,
    &RELEASE,
    &WORKFLOW,
    &INBOX,
    &MEETING,
    &TODAY,
    &CHATS,
    &NEWEST_CHAT,
    &ALERT,
];

/// The look of a tile of a connection's page, or of a stored build: the card that has the kind.
pub fn ready_of(shows: Shows) -> Option<&'static Ready> {
    if shows == Shows::Build {
        return Some(&BUILD);
    }
    TILES.iter().copied().find(|tile| tile.shows == shows)
}

impl Connection {
    /// Every connection, in the order the page offers them.
    pub const ALL: [Connection; 11] = [
        Connection::GitHub,
        Connection::Calendar,
        Connection::Claude,
        Connection::Codex,
        Connection::OpenCode,
        Connection::Antigravity,
        Connection::Scripts,
        Connection::Obs,
        Connection::Docker,
        Connection::Steam,
        Connection::Discord,
    ];

    /// The connection of an app's program.
    pub fn of_app(app: AppName) -> Self {
        match app {
            AppName::Obs => Connection::Obs,
            AppName::Docker => Connection::Docker,
            AppName::Steam => Connection::Steam,
            AppName::Discord => Connection::Discord,
        }
    }

    /// Whether its cards make buttons that act (OBS, Docker, Steam), not tiles that only show.
    pub fn does_things(self) -> bool {
        matches!(
            self,
            Connection::Obs | Connection::Docker | Connection::Steam | Connection::Discord
        )
    }

    /// The id the connections of the host know it by (and the row of the Connections page).
    pub fn id(self) -> &'static str {
        match self {
            Connection::GitHub => GITHUB,
            Connection::Calendar => CALENDAR,
            Connection::Claude => "Claude Code",
            Connection::Codex => "Codex",
            Connection::OpenCode => "OpenCode",
            Connection::Antigravity => "Antigravity",
            Connection::Scripts => SCRIPTS,
            Connection::Obs => AppName::Obs.connection(),
            Connection::Docker => AppName::Docker.connection(),
            Connection::Steam => AppName::Steam.connection(),
            Connection::Discord => AppName::Discord.connection(),
        }
    }

    /// The name, the picture and the colour of the connection, as its row on the Connections page.
    pub fn look(self) -> (&'static str, &'static str, Tint) {
        let id = self.id();
        crate::connections::LIST
            .iter()
            .find(|row| row.1 == id)
            .map(|row| (row.2, row.3, row.4))
            .expect("every connection has its row")
    }

    /// The name on the page and the first page.
    pub fn name(self) -> &'static str {
        self.look().0
    }

    /// The colour of the connection's picture on a chip: the swatch of its row's tint.
    pub fn swatch(self) -> &'static str {
        match self {
            Connection::GitHub => SLATE,
            Connection::Calendar => GREEN,
            Connection::Claude => CORAL,
            Connection::Codex => GREEN,
            Connection::OpenCode => CYAN,
            Connection::Antigravity => VIOLET,
            Connection::Scripts => BLUE,
            Connection::Obs => VIOLET,
            Connection::Docker => BLUE,
            Connection::Steam => SLATE,
            Connection::Discord => VIOLET,
        }
    }

    /// The cards of the connection's page, in order.
    pub fn cards(self) -> &'static [Card] {
        match self {
            Connection::GitHub => &GITHUB_CARDS,
            Connection::Calendar => &CALENDAR_CARDS,
            Connection::Claude
            | Connection::Codex
            | Connection::OpenCode
            | Connection::Antigravity => &CHAT_CARDS,
            Connection::Scripts => &SCRIPT_CARDS,
            Connection::Obs => &OBS_CARDS,
            Connection::Docker => &DOCKER_CARDS,
            Connection::Steam => &STEAM_CARDS,
            Connection::Discord => &DISCORD_CARDS,
        }
    }

    /// What the connection's page shows. OBS and Discord put what belongs together behind one
    /// card; the other pages show their cards as they are. The search finds every card of `cards`.
    pub fn entries(self) -> Vec<Entry> {
        match self {
            Connection::Obs => OBS_PAGE.to_vec(),
            Connection::Discord => DISCORD_PAGE.to_vec(),
            _ => self.cards().iter().filter_map(entry_of).collect(),
        }
    }

    /// The index of the AI program in the provider list of `results::PROVIDERS`: the
    /// provider a chats tile is made for. None for the other connections.
    pub fn provider(self) -> Option<usize> {
        let id = match self {
            Connection::Claude => "claude",
            Connection::Codex => "codex",
            Connection::OpenCode => "opencode",
            Connection::Antigravity => "antigravity",
            _ => return None,
        };
        results::PROVIDERS
            .iter()
            .position(|(provider, ..)| *provider == id)
    }

    /// Whether this connection is switched on in the host's list, the AI programs by their own switch.
    fn on_in(self, listed: &[Listed], programs: &[ChatProgram]) -> bool {
        match self.provider() {
            // Only a program the look found on this PC is offered; None: the look has not finished yet.
            Some(_) => programs.iter().any(|program| {
                program.name == self.id() && program.on && program.found == Some(true)
            }),
            None => listed.iter().any(|item| item.id == self.id() && item.on),
        }
    }
}

/// The connection whose page a stored tile is changed on, by its kind (and its program for the chats).
pub fn of_change(spec: &InfoSpec) -> Option<Connection> {
    match spec.shows {
        Shows::Pulls
        | Shows::Reviews
        | Shows::Build
        | Shows::Release
        | Shows::Workflow
        | Shows::Inbox => Some(Connection::GitHub),
        Shows::Meeting | Shows::Today => Some(Connection::Calendar),
        Shows::Alert => Some(Connection::Scripts),
        Shows::Chats | Shows::NewestChat => match spec.provider.as_deref()? {
            "claude" => Some(Connection::Claude),
            "codex" => Some(Connection::Codex),
            "opencode" => Some(Connection::OpenCode),
            "antigravity" => Some(Connection::Antigravity),
            _ => None,
        },
        _ => None,
    }
}

/// The card a stored tile's kind is marked with "Now" on its page: a build is GitHub's pull requests.
pub fn marked(shows: Shows) -> Shows {
    match shows {
        Shows::Build => Shows::Pulls,
        other => other,
    }
}

/// The connections that are switched on, in the order the page offers them.
/// Discord is offered only while it is signed in (`linked`), as well as switched on.
pub fn active_of(listed: &[Listed], programs: &[ChatProgram], linked: bool) -> Vec<Connection> {
    Connection::ALL
        .into_iter()
        .filter(|connection| {
            connection.on_in(listed, programs) && (*connection != Connection::Discord || linked)
        })
        .collect()
}

static ACTIVE: Mutex<Vec<Connection>> = Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    static TEST_ACTIVE: RefCell<Option<Vec<Connection>>> = const { RefCell::new(None) };
}

fn lock() -> MutexGuard<'static, Vec<Connection>> {
    ACTIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps the connections that are on, as the window last read them.
pub fn set_active(active: Vec<Connection>) {
    // Tests run side by side: each keeps its own.
    #[cfg(test)]
    answer_for_this_test(active);
    #[cfg(not(test))]
    {
        *lock() = active;
    }
}

/// The connections that are on now: the window's reading, or the test's answer.
pub fn active_now() -> Vec<Connection> {
    #[cfg(test)]
    if let Some(active) = TEST_ACTIVE.with(|cell| cell.borrow().clone()) {
        return active;
    }
    lock().clone()
}

/// The connections the test says are on.
#[cfg(test)]
pub fn answer_for_this_test(active: Vec<Connection>) {
    TEST_ACTIVE.with(|cell| *cell.borrow_mut() = Some(active));
}

/// The words a tile is found by, besides its name.
fn words_of(shows: Shows) -> &'static str {
    match shows {
        Shows::Pulls => "pull pulls requests pr open checks github",
        Shows::Reviews => "reviews review wait approve github",
        Shows::Release => "release releases version publish build github",
        Shows::Workflow => "workflow workflows ci actions run build github",
        Shows::Inbox => "issues issue mentions mention inbox new github notifications",
        Shows::Meeting => "meeting next calendar event appointment",
        Shows::Today => "today calendar meetings left",
        Shows::Chats => "chats chat ai work wait claude opencode antigravity",
        Shows::NewestChat => "newest chat last title ai claude opencode antigravity",
        Shows::Alert => "alert alerts script scripts last notice",
        _ => "",
    }
}

/// The fit of the row that says to connect a connection first: after every result that fits.
const CONNECT_RANK: u8 = 100;

/// The words of "Open a project".
const OPEN_WORDS: &str = "open project repository repo browser github";

/// What a query finds among the cards of the connections: every card of a connection that
/// is on, named by its connection ("GitHub: Pull requests"). When a card of a connection
/// that is off fits, one row says to connect it first, and leads to Connections.
pub fn found(query: &str, active: &[Connection]) -> Vec<(u8, Found)> {
    let mut hits = Vec::new();
    let mut off: Option<(u8, Connection)> = None;
    for connection in Connection::ALL {
        let (name, _, _) = connection.look();
        for card in connection.cards() {
            let (title, line, words, picture, colour) = match card {
                Card::Tile(ready) => (
                    ready.title,
                    ready.line,
                    words_of(ready.shows),
                    ready.picture,
                    ready.colour,
                ),
                Card::Open => (
                    "Open a project",
                    "Opens it in your browser",
                    OPEN_WORDS,
                    "folder-open",
                    results::SLATE,
                ),
                Card::App(_) | Card::Camera => {
                    let Some(look) = app_pick::look_of_card(card) else {
                        continue;
                    };
                    (look.title, look.line, look.words, look.picture, look.colour)
                }
            };
            // The connection's own name counts too: "obs" finds the OBS buttons.
            let Some(fit) = choices::fit(query, &format!("{name}: {title}"), words) else {
                continue;
            };
            if !active.contains(&connection) {
                if off.is_none_or(|(best, _)| fit > best) {
                    off = Some((fit, connection));
                }
                continue;
            }
            let lead = match card {
                Card::Open => Lead::Page(Page::Project(For::Open)),
                Card::Camera => Lead::Page(Page::Camera),
                Card::App(does) => match app_pick::lead(*does) {
                    Some(lead) => lead,
                    None => continue,
                },
                Card::Tile(ready) => match ready.shows {
                    Shows::Release => Lead::Page(Page::Project(For::Release)),
                    Shows::Workflow => Lead::Page(Page::Project(For::Workflow)),
                    shows => {
                        let pick = Pick {
                            shows: Some(shows),
                            provider: connection.provider().unwrap_or(0),
                            ..Pick::default()
                        };
                        match info_page::form(&pick, "") {
                            Ok(form) => Lead::Form(Box::new(form)),
                            Err(_) => continue,
                        }
                    }
                },
            };
            hits.push((
                fit,
                Found {
                    picture: Picture::Symbol(picture),
                    colour,
                    title: format!("{name}: {title}"),
                    line: line.to_string(),
                    lead,
                    inside: None,
                },
            ));
        }
    }
    // A game is found by its own name, while Steam is on.
    if active.contains(&Connection::Steam) && !query.trim().is_empty() {
        hits.extend(games_found(query, &app_pick::games()));
    }
    // A voice channel is found by its name, while Discord is on and signed in.
    if active.contains(&Connection::Discord) && !query.trim().is_empty() {
        hits.extend(channels_found(query, &app_pick::channels()));
    }
    if let Some((_, connection)) = off {
        let (name, picture, _) = connection.look();
        // Ranked after what is on: a connection that is off never outranks a result.
        hits.push((
            CONNECT_RANK,
            Found {
                picture: Picture::Symbol(picture),
                colour: connection.swatch(),
                title: match connection {
                    Connection::Scripts => "Turn on your own scripts first".to_string(),
                    _ => format!("Connect {name} first"),
                },
                line: "Switch it on under Connections.".to_string(),
                lead: Lead::Connections,
                inside: None,
            },
        ));
    }
    hits
}

/// The games whose names fit `query`, each one press from its button.
fn games_found(query: &str, games: &[app_pick::Row]) -> Vec<(u8, Found)> {
    games
        .iter()
        .filter_map(|game| {
            let fit = choices::fit(query, &game.name, "")?;
            let made = app_pick::form(Does::Play, &game.id, &game.name)?;
            Some((
                fit,
                Found {
                    picture: Picture::Symbol(app_pick::card(Does::Play).picture),
                    colour: SLATE,
                    title: format!("{}: {}", Connection::Steam.name(), game.name),
                    line: app_pick::card(Does::Play).line.to_string(),
                    lead: Lead::Form(Box::new(made)),
                    inside: None,
                },
            ))
        })
        .collect()
}

/// The voice channels whose names fit `query`, each one press from its button.
fn channels_found(query: &str, channels: &[app_pick::Row]) -> Vec<(u8, Found)> {
    let card = app_pick::card(Does::Join);
    channels
        .iter()
        .filter_map(|channel| {
            let fit = choices::fit(query, &channel.name, "")?;
            let made = app_pick::form(Does::Join, &channel.id, &channel.name)?;
            Some((
                fit,
                Found {
                    picture: Picture::Symbol(card.picture),
                    colour: card.colour,
                    title: format!("{}: {}", Connection::Discord.name(), channel.name),
                    line: channel.line.clone(),
                    lead: Lead::Form(Box::new(made)),
                    inside: None,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
