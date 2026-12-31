//! Pure MPRIS mapping: property values to player records, the active player
//! rule, command planning, and snapshot assembly. No D-Bus types appear here,
//! so every rule is testable without a bus.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::collections::{HashMap, HashSet};

use deck_protocol::{MediaSource, PlaybackState, RepeatMode};

use super::artwork::artwork_id;
use super::kwin::offers_window_keys;
use super::{MediaCommand, MediaError, MediaPlayerData, MediaSnapshotData, cut, source_places};

pub const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
pub const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
/// `playerctld` republishes the other players, so listing it would duplicate them.
const PROXY_NAMES: [&str; 1] = ["org.mpris.MediaPlayer2.playerctld"];

/// A D-Bus property value, with the wire types this backend reads.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    String(String),
    Strings(Vec<String>),
    I64(i64),
    U64(u64),
    F64(f64),
    Bool(bool),
    ObjectPath(String),
    Map(PropMap),
}

pub type PropMap = HashMap<String, PropValue>;

impl PropValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::I64(value) => Some(*value),
            Self::U64(value) => i64::try_from(*value).ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_object_path(&self) -> Option<&str> {
        match self {
            Self::ObjectPath(path) => Some(path),
            _ => None,
        }
    }
}

fn prop_str<'a>(map: &'a PropMap, key: &str) -> Option<&'a str> {
    map.get(key).and_then(PropValue::as_str)
}

fn prop_bool(map: &PropMap, key: &str) -> bool {
    map.get(key).and_then(PropValue::as_bool).unwrap_or(false)
}

/// Whether a bus name is a player that this backend should list.
pub fn is_player_bus_name(bus_name: &str) -> bool {
    bus_name.len() > MPRIS_PREFIX.len()
        && bus_name.starts_with(MPRIS_PREFIX)
        && !PROXY_NAMES.contains(&bus_name)
}

/// Display name used when the player does not publish `Identity`: the bus name
/// suffix without `.instanceNNN`, with the first letter capitalised.
pub fn fallback_name(bus_name: &str) -> String {
    let suffix = bus_name.strip_prefix(MPRIS_PREFIX).unwrap_or(bus_name);
    let base = match suffix.rfind(".instance") {
        Some(index) => {
            let digits = &suffix[index + ".instance".len()..];
            if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
                &suffix[..index]
            } else {
                suffix
            }
        }
        None => suffix,
    };
    let mut chars = base.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Media player".to_string(),
    }
}

/// Identity from the root interface, else the fallback name.
pub fn display_name(bus_name: &str, root: &PropMap) -> String {
    match prop_str(root, "Identity").map(str::trim) {
        Some(identity) if !identity.is_empty() => identity.to_string(),
        _ => fallback_name(bus_name),
    }
}

/// Player capabilities. A missing `Can*` property counts as not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub can_control: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
    /// The player publishes `Shuffle` (optional in MPRIS), so it can be set.
    pub can_shuffle: bool,
    /// The player publishes `LoopStatus` (optional in MPRIS), so it can be set.
    pub can_repeat: bool,
    /// The root interface says the player can raise its window (`CanRaise`).
    pub can_raise: bool,
}

/// One player as read from its MPRIS properties. `Position` is not here: it is
/// read after the players, for those that get a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    pub bus_name: String,
    pub name: String,
    /// The browser behind `name`, when that is a website's; else empty.
    pub app: String,
    /// `DesktopEntry` of the root interface: the id of the program's desktop entry.
    pub desktop_entry: String,
    pub state: PlaybackState,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: String,
    /// `None` when the player publishes no track or the NoTrack placeholder.
    pub track_id: Option<String>,
    pub duration_ms: u64,
    pub caps: Capabilities,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// `xesam:url` of the page or track, when the player publishes one.
    pub url: String,
    /// `kde:pid` from the metadata, the browser process id that plasma reports.
    pub pid: Option<u64>,
    /// Other players of the same browser tab, merged into this source by
    /// `merge_duplicate_sources`. Control falls back to them in order.
    pub alternates: Vec<PlayerInfo>,
}

/// Build a player record from the root and player interface properties.
/// Missing properties fall back to empty or off values.
pub fn parse_player(bus_name: &str, root: &PropMap, player: &PropMap) -> PlayerInfo {
    let empty = PropMap::new();
    let metadata = match player.get("Metadata") {
        Some(PropValue::Map(map)) => map,
        _ => &empty,
    };
    let track_id = metadata
        .get("mpris:trackid")
        .and_then(PropValue::as_object_path)
        .filter(|path| !path.is_empty() && *path != NO_TRACK)
        .map(str::to_string);
    let length_us = metadata
        .get("mpris:length")
        .and_then(PropValue::as_i64)
        .unwrap_or(0);

    let can_control = prop_bool(player, "CanControl");
    PlayerInfo {
        bus_name: bus_name.to_string(),
        name: display_name(bus_name, root),
        app: String::new(),
        desktop_entry: prop_str(root, "DesktopEntry")
            .unwrap_or("")
            .trim()
            .to_string(),
        state: playback_state(prop_str(player, "PlaybackStatus").unwrap_or("")),
        title: strip_notification_counter(prop_str(metadata, "xesam:title").unwrap_or(""))
            .trim()
            .to_string(),
        artist: metadata
            .get("xesam:artist")
            .map(artist_text)
            .unwrap_or_default(),
        album: prop_str(metadata, "xesam:album")
            .unwrap_or("")
            .trim()
            .to_string(),
        art_url: prop_str(metadata, "mpris:artUrl")
            .unwrap_or("")
            .trim()
            .to_string(),
        track_id,
        duration_ms: duration_ms_from_us(length_us),
        caps: Capabilities {
            can_control,
            can_play: prop_bool(player, "CanPlay"),
            can_pause: prop_bool(player, "CanPause"),
            can_seek: prop_bool(player, "CanSeek"),
            can_next: prop_bool(player, "CanGoNext"),
            can_previous: prop_bool(player, "CanGoPrevious"),
            can_shuffle: can_control && player.contains_key("Shuffle"),
            can_repeat: can_control && player.contains_key("LoopStatus"),
            can_raise: prop_bool(root, "CanRaise"),
        },
        shuffle: prop_bool(player, "Shuffle"),
        repeat: repeat_from_loop(prop_str(player, "LoopStatus").unwrap_or("None")),
        url: prop_str(metadata, "xesam:url")
            .unwrap_or("")
            .trim()
            .to_string(),
        pid: metadata
            .get("kde:pid")
            .and_then(PropValue::as_i64)
            .and_then(|pid| u64::try_from(pid).ok()),
        alternates: Vec::new(),
    }
}

/// Removes a leading notification counter such as "(3524) " that browsers put
/// in front of a tab title. Other parentheses are kept.
pub fn strip_notification_counter(title: &str) -> &str {
    let trimmed = title.trim_start();
    if let Some(rest) = trimmed.strip_prefix('(')
        && let Some(close) = rest.find(')')
    {
        let digits = &rest[..close];
        let after = &rest[close + 1..];
        if !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && after.starts_with(' ')
        {
            return after.trim_start();
        }
    }
    trimmed
}

/// The browser process id in a bus name such as `...chromium.instance4242`.
pub fn instance_pid(bus_name: &str) -> Option<u64> {
    let digits = bus_name.rsplit_once(".instance")?.1;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The application part of a player bus name: `chromium` for
/// `org.mpris.MediaPlayer2.chromium.instance4242`.
fn app_segment(bus_name: &str) -> &str {
    bus_name
        .strip_prefix(MPRIS_PREFIX)
        .unwrap_or(bus_name)
        .split('.')
        .next()
        .unwrap_or("")
}

const BROWSER_APPS: [&str; 8] = [
    "chromium",
    "chrome",
    "firefox",
    "brave",
    "edge",
    "vivaldi",
    "opera",
    "plasma-browser-integration",
];

pub fn is_browser_bus_name(bus_name: &str) -> bool {
    let app = app_segment(bus_name);
    BROWSER_APPS
        .iter()
        .any(|browser| app.eq_ignore_ascii_case(browser))
}

fn is_plasma_bus_name(bus_name: &str) -> bool {
    app_segment(bus_name).eq_ignore_ascii_case("plasma-browser-integration")
}

/// A browser's own name, which says nothing about the page it plays.
pub fn is_bare_browser_name(name: &str) -> bool {
    const BARE: [&str; 14] = [
        "chrome",
        "chromium",
        "google chrome",
        "firefox",
        "mozilla firefox",
        "brave",
        "brave browser",
        "edge",
        "microsoft edge",
        "vivaldi",
        "opera",
        "plasma-browser-integration",
        "plasma browser integration",
        "browser",
    ];
    let lower = name.trim().to_ascii_lowercase();
    BARE.contains(&lower.as_str())
}

/// A display name for the site behind a URL, such as `YouTube` for
/// `https://www.youtube.com/watch?v=...`. `None` when the URL has no host.
pub fn site_name(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if host == "music.youtube.com" {
        return Some("YouTube Music".into());
    }
    if host == "youtube.com" || host.ends_with(".youtube.com") {
        return Some("YouTube".into());
    }
    let labels: Vec<&str> = host
        .split('.')
        .filter(|label| !label.is_empty() && *label != "www")
        .collect();
    let label = match labels.len() {
        0 => return None,
        1 => labels[0],
        count => labels[count - 2],
    };
    let mut chars = label.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().collect::<String>() + chars.as_str())
}

/// Title used to recognise one tab reported by two players: no notification
/// counter, no " - YouTube" suffix, case and surrounding space ignored.
pub fn tab_title(title: &str) -> String {
    let lower = strip_notification_counter(title)
        .trim()
        .to_ascii_lowercase();
    lower
        .strip_suffix(" - youtube")
        .unwrap_or(&lower)
        .trim()
        .to_string()
}

/// Plasma's browser integration reports the browser's `kde:pid`, which is the
/// pid in the browser's own bus name.
fn pid_link(plasma: &PlayerInfo, other: &PlayerInfo) -> bool {
    is_plasma_bus_name(&plasma.bus_name)
        && plasma.pid.is_some()
        && (plasma.pid == instance_pid(&other.bus_name) || plasma.pid == other.pid)
}

fn same_browser_tab(a: &PlayerInfo, b: &PlayerInfo) -> bool {
    if !is_browser_bus_name(&a.bus_name) || !is_browser_bus_name(&b.bus_name) {
        return false;
    }
    if pid_link(a, b) || pid_link(b, a) {
        return true;
    }
    let title = tab_title(&a.title);
    !title.is_empty() && title == tab_title(&b.title)
}

fn richness(player: &PlayerInfo) -> usize {
    [&player.artist, &player.art_url, &player.url]
        .iter()
        .filter(|text| !text.is_empty())
        .count()
}

/// Merges players that are the same browser tab into one source per tab.
/// The richest member (artist, artwork, url) is the source; the others become
/// its `alternates`, and missing text is filled from them. A browser source
/// is named by its site when the browser name alone is shown.
pub fn merge_duplicate_sources(players: Vec<PlayerInfo>) -> Vec<PlayerInfo> {
    let count = players.len();
    let mut parent: Vec<usize> = (0..count).collect();
    for a in 0..count {
        for b in a + 1..count {
            if same_browser_tab(&players[a], &players[b]) {
                let root_a = find_root(&parent, a);
                let root_b = find_root(&parent, b);
                if root_a != root_b {
                    parent[root_b] = root_a;
                }
            }
        }
    }
    let roots: Vec<usize> = (0..count).map(|index| find_root(&parent, index)).collect();
    let mut order: Vec<usize> = Vec::new();
    let mut groups: HashMap<usize, Vec<PlayerInfo>> = HashMap::new();
    for (player, root) in players.into_iter().zip(roots) {
        if !groups.contains_key(&root) {
            order.push(root);
        }
        groups.entry(root).or_default().push(player);
    }
    order
        .into_iter()
        .filter_map(|root| groups.remove(&root))
        .map(combine_group)
        .collect()
}

fn find_root(parent: &[usize], mut index: usize) -> usize {
    while parent[index] != index {
        index = parent[index];
    }
    index
}

fn combine_group(mut members: Vec<PlayerInfo>) -> PlayerInfo {
    members.sort_by(|a, b| {
        richness(b)
            .cmp(&richness(a))
            .then_with(|| a.bus_name.cmp(&b.bus_name))
    });
    let mut primary = members.remove(0);
    for other in &members {
        if primary.title.is_empty() {
            primary.title = other.title.clone();
        }
        if primary.artist.is_empty() {
            primary.artist = other.artist.clone();
        }
        if primary.album.is_empty() {
            primary.album = other.album.clone();
        }
        if primary.art_url.is_empty() {
            primary.art_url = other.art_url.clone();
        }
        if primary.url.is_empty() {
            primary.url = other.url.clone();
        }
    }
    let generic = std::iter::once(&primary)
        .chain(members.iter())
        .any(|player| is_bare_browser_name(&player.name) || is_plasma_bus_name(&player.bus_name));
    if generic && let Some(site) = site_name(&primary.url) {
        primary.app = std::iter::once(&primary)
            .chain(members.iter())
            .find(|member| !is_plasma_bus_name(&member.bus_name))
            .filter(|member| is_browser_bus_name(&member.bus_name))
            .map(browser_of)
            .unwrap_or_default();
        primary.name = site;
    }
    primary.alternates = members;
    primary
}

/// The browser's own short name. Chrome and Brave are on the bus as `chromium`, so what the
/// browser calls itself goes first.
fn browser_of(member: &PlayerInfo) -> String {
    if !is_bare_browser_name(&member.name) {
        let app = app_segment(&member.bus_name);
        return fallback_name(&format!("{MPRIS_PREFIX}{app}"));
    }
    let name = member.name.trim();
    let name = ["Google ", "Mozilla ", "Microsoft "]
        .iter()
        .find_map(|maker| name.strip_prefix(maker))
        .unwrap_or(name);
    name.strip_suffix(" Browser").unwrap_or(name).to_string()
}

/// What a source's program is known by: the desktop entry and the bus name's
/// program. The browser itself rather than plasma's integration, when both report.
pub fn program_of(player: &PlayerInfo) -> (String, String) {
    let member = members(player)
        .find(|member| !is_plasma_bus_name(&member.bus_name))
        .unwrap_or(player);
    (
        member.desktop_entry.clone(),
        app_segment(&member.bus_name).to_string(),
    )
}

/// The player and then its alternates, in the order a control tries them.
fn members(player: &PlayerInfo) -> impl Iterator<Item = &PlayerInfo> {
    std::iter::once(player).chain(player.alternates.iter())
}

/// The members to try for a control, primary first. Returns the first member
/// whose capabilities allow the command, or the primary's refusal.
pub fn plan_on_group<'a>(
    command: &MediaCommand,
    player: &'a PlayerInfo,
) -> Result<(&'a PlayerInfo, PlayerCall), MediaError> {
    let mut first_error = None;
    for candidate in members(player) {
        match plan_player_call(command, candidate) {
            Ok(call) => return Ok((candidate, call)),
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }
    Err(first_error.unwrap_or(MediaError::Unsupported))
}

/// `xesam:artist` is a string array in MPRIS. Some players send one string.
fn artist_text(value: &PropValue) -> String {
    match value {
        PropValue::String(text) => text.trim().to_string(),
        PropValue::Strings(names) => names
            .iter()
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

pub fn playback_state(status: &str) -> PlaybackState {
    match status {
        "Playing" => PlaybackState::Playing,
        "Paused" => PlaybackState::Paused,
        _ => PlaybackState::Stopped,
    }
}

pub fn repeat_from_loop(status: &str) -> RepeatMode {
    match status {
        "Track" => RepeatMode::Track,
        "Playlist" => RepeatMode::All,
        _ => RepeatMode::Off,
    }
}

pub fn loop_status(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Track => "Track",
        RepeatMode::All => "Playlist",
        RepeatMode::Off | RepeatMode::Unspecified => "None",
    }
}

/// MPRIS lengths are microseconds. Zero or negative means unknown.
pub fn duration_ms_from_us(length_us: i64) -> u64 {
    u64::try_from(length_us / 1000).unwrap_or(0)
}

/// Artwork id and URL for the player, when the URL is one this backend loads.
pub fn artwork_source(player: &PlayerInfo) -> Option<(String, String)> {
    let url = player.art_url.as_str();
    if url.starts_with("file://") || url.starts_with("https://") {
        Some((artwork_id(url), url.to_string()))
    } else {
        None
    }
}

/// Remembers which players were playing when, so the active player rule can
/// pick the one that started most recently. Updated once per snapshot.
#[derive(Debug, Default)]
pub struct ActiveTracker {
    tick: u64,
    last_playing: Option<String>,
    /// Tick at which each player last changed to Playing. Removed when it stops.
    playing_since: HashMap<String, u64>,
    /// Tick of the most recent sample in which each player was Playing.
    last_active: HashMap<String, u64>,
}

impl ActiveTracker {
    pub fn observe(&mut self, players: &[PlayerInfo]) {
        self.tick += 1;
        let present: HashSet<&str> = players.iter().map(|p| p.bus_name.as_str()).collect();
        self.playing_since
            .retain(|name, _| present.contains(name.as_str()));
        self.last_active
            .retain(|name, _| present.contains(name.as_str()));
        if self
            .last_playing
            .as_deref()
            .is_some_and(|name| !present.contains(name))
        {
            self.last_playing = None;
        }
        for player in players {
            if player.state == PlaybackState::Playing {
                if !self.playing_since.contains_key(&player.bus_name) {
                    self.playing_since
                        .insert(player.bus_name.clone(), self.tick);
                    self.last_playing = Some(player.bus_name.clone());
                }
                self.last_active.insert(player.bus_name.clone(), self.tick);
            } else {
                self.playing_since.remove(&player.bus_name);
            }
        }
    }

    /// Index of the active player. Order: the selection while it exists, the
    /// playing player that started most recently, the last player that started
    /// playing, the most recently active one, then the first by name.
    pub fn choose_active(&self, players: &[PlayerInfo], selected: Option<&str>) -> Option<usize> {
        if let Some(index) =
            selected.and_then(|name| players.iter().position(|p| p.bus_name == name))
        {
            return Some(index);
        }
        let playing = (0..players.len()).filter(|&i| players[i].state == PlaybackState::Playing);
        if let Some(index) = best_by(players, playing, |name| {
            self.playing_since.get(name).copied().unwrap_or(0)
        }) {
            return Some(index);
        }
        if let Some(index) = self
            .last_playing
            .as_deref()
            .and_then(|name| players.iter().position(|p| p.bus_name == name))
        {
            return Some(index);
        }
        best_by(players, 0..players.len(), |name| {
            self.last_active.get(name).copied().unwrap_or(0)
        })
    }
}

/// Index with the largest key. Ties go to the smaller bus name.
fn best_by(
    players: &[PlayerInfo],
    candidates: impl Iterator<Item = usize>,
    key: impl Fn(&str) -> u64,
) -> Option<usize> {
    candidates.min_by(|&a, &b| {
        key(&players[b].bus_name)
            .cmp(&key(&players[a].bus_name))
            .then_with(|| players[a].bus_name.cmp(&players[b].bus_name))
    })
}

/// A D-Bus call that carries out one control on one player.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCall {
    /// A method on `org.mpris.MediaPlayer2.Player` without arguments.
    Method(&'static str),
    /// `Seek`, offset in microseconds.
    Seek(i64),
    /// `SetPosition` with the current track id, position in microseconds.
    SetPosition { track_id: String, position_us: i64 },
    /// Absolute target without a track id. The backend reads `Position` and
    /// sends `Seek` with the difference.
    SeekToAbsolute(i64),
    /// `Set` on `org.mpris.MediaPlayer2.Player`.
    SetProperty {
        name: &'static str,
        value: PropValue,
    },
}

/// Map a player control to its MPRIS call. Volume, mute and player selection
/// are not player calls and return `Unsupported` here.
pub fn plan_player_call(
    command: &MediaCommand,
    player: &PlayerInfo,
) -> Result<PlayerCall, MediaError> {
    let caps = player.caps;
    let allowed = |allowed: bool| {
        if allowed {
            Ok(())
        } else {
            Err(MediaError::Unsupported)
        }
    };
    match command {
        MediaCommand::Play => {
            allowed(caps.can_play)?;
            Ok(PlayerCall::Method("Play"))
        }
        MediaCommand::Pause => {
            allowed(caps.can_pause)?;
            Ok(PlayerCall::Method("Pause"))
        }
        MediaCommand::PlayPause => {
            allowed(caps.can_play || caps.can_pause)?;
            Ok(PlayerCall::Method("PlayPause"))
        }
        MediaCommand::Stop => {
            allowed(caps.can_control)?;
            Ok(PlayerCall::Method("Stop"))
        }
        MediaCommand::Next => {
            allowed(caps.can_next)?;
            Ok(PlayerCall::Method("Next"))
        }
        MediaCommand::Previous => {
            allowed(caps.can_previous)?;
            Ok(PlayerCall::Method("Previous"))
        }
        MediaCommand::SeekBy { offset_ms } => {
            allowed(caps.can_seek)?;
            Ok(PlayerCall::Seek(offset_ms.saturating_mul(1000)))
        }
        MediaCommand::SeekTo { position_ms } => {
            allowed(caps.can_seek)?;
            let position_us = i64::try_from(position_ms.saturating_mul(1000)).unwrap_or(i64::MAX);
            Ok(match &player.track_id {
                Some(track_id) => PlayerCall::SetPosition {
                    track_id: track_id.clone(),
                    position_us,
                },
                None => PlayerCall::SeekToAbsolute(position_us),
            })
        }
        MediaCommand::SetShuffle(on) => {
            allowed(caps.can_shuffle)?;
            Ok(PlayerCall::SetProperty {
                name: "Shuffle",
                value: PropValue::Bool(*on),
            })
        }
        MediaCommand::SetRepeat(mode) => {
            allowed(caps.can_repeat)?;
            Ok(PlayerCall::SetProperty {
                name: "LoopStatus",
                value: PropValue::String(loop_status(*mode).to_string()),
            })
        }
        MediaCommand::SetVolume(_) | MediaCommand::SetMute(_) | MediaCommand::SelectPlayer(_) => {
            Err(MediaError::Unsupported)
        }
    }
}

/// Inputs for one snapshot. The caller has already read the players.
pub struct SnapshotInput<'a> {
    pub players: &'a [PlayerInfo],
    pub active: Option<usize>,
    /// Microseconds, in the order of `players`; a missing one is unknown.
    pub positions_us: &'a [Option<i64>],
    /// KWin is on the bus, so previous and next can be pressed for a YouTube video.
    pub window_keys: bool,
    pub volume: Option<f64>,
    pub muted: Option<bool>,
    pub now_ms: u64,
}

/// What one source's card shows. The logo is the backend's to add.
fn source_of(
    player: &PlayerInfo,
    position_us: Option<i64>,
    window_keys: bool,
    now_ms: u64,
) -> MediaSource {
    let position_ms = position_us
        .map(|us| u64::try_from(us.max(0) / 1000).unwrap_or(0))
        .unwrap_or(0);
    // A control falls back to the alternates, so a capability counts when any member has it.
    let any = |has: fn(&Capabilities) -> bool| members(player).any(|member| has(&member.caps));
    // Previous and next are offered for a YouTube video when KWin is there
    // (the native ones stay as they are).
    let keys = window_keys && offers_window_keys(player);
    // The state is read from the member that setting it would use.
    let shuffle = members(player)
        .find(|member| member.caps.can_shuffle)
        .unwrap_or(player)
        .shuffle;
    let repeat = members(player)
        .find(|member| member.caps.can_repeat)
        .unwrap_or(player)
        .repeat;
    MediaSource {
        id: player.bus_name.clone(),
        name: cut(&player.name),
        app: player.app.clone(),
        state: player.state as i32,
        title: cut(&player.title),
        artist: cut(&player.artist),
        artwork_id: artwork_source(player).map(|(id, _)| id).unwrap_or_default(),
        logo_id: String::new(),
        position_ms: if player.duration_ms > 0 {
            position_ms.min(player.duration_ms)
        } else {
            position_ms
        },
        position_updated_at_ms: now_ms,
        duration_ms: player.duration_ms,
        can_control: any(|caps| caps.can_control),
        can_seek: any(|caps| caps.can_seek),
        can_next: any(|caps| caps.can_next) || keys,
        can_previous: any(|caps| caps.can_previous) || keys,
        can_shuffle: any(|caps| caps.can_shuffle),
        can_repeat: any(|caps| caps.can_repeat),
        shuffle,
        repeat: repeat as i32,
    }
}

pub fn build_snapshot(input: SnapshotInput<'_>) -> MediaSnapshotData {
    let players = input
        .players
        .iter()
        .map(|player| MediaPlayerData {
            id: player.bus_name.clone(),
            name: player.name.clone(),
            state: player.state,
        })
        .collect();
    let mut data = MediaSnapshotData {
        players,
        volume: input.volume,
        muted: input.muted,
        position_updated_at_ms: input.now_ms,
        ..MediaSnapshotData::unavailable("")
    };
    data.available = true;
    data.unavailable_reason.clear();

    for index in source_places(input.players.len(), input.active) {
        let player = &input.players[index];
        let source = source_of(
            player,
            input.positions_us.get(index).copied().flatten(),
            input.window_keys,
            input.now_ms,
        );
        if input.active == Some(index) {
            data.album = player.album.clone();
            data.show(&source);
        }
        data.sources.push(source);
    }
    data
}
