//! The link to Discord on this PC: its voice channel, mute and deafen, the channel buttons and
//! the alerts of its messages. `door` reaches Discord's app; `sign_in` keeps the owner's app
//! settings and tokens; `voice` holds what is known of the voice; `session` runs the connection.
//! Nothing here sends a token, a secret or a Discord id to a device.

pub mod door;
pub mod pictures;
pub mod session;
pub mod sign_in;
pub mod voice;

#[cfg(all(test, unix))]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use deck_protocol::{InfoKind, InfoTone, InfoValue, VoiceState};
use tokio::sync::{Notify, mpsc, watch};

use super::docker::CHOOSE_ON_PC;
use super::{AppLink, AppName, AppSpec, Does, Problem, Target};
use crate::alerts::service::AlertService;
use crate::connections::Connections;
use crate::connections::store::ConnectionsStore;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

pub const CLOSED: &str = "Discord is closed.";
pub const NOT_CONNECTED: &str = "Discord is not connected.";
pub const NOT_IN_CHANNEL: &str = "You are in no channel.";
pub const PERSON_GONE: &str = "They are not in your channel anymore.";
pub const DEVICE_GONE: &str = "That device is not connected.";
pub const CHANNEL_GONE: &str = "That channel is gone.";
pub const NOT_DONE: &str = "Discord did not do it.";
pub const NOT_ON_PC: &str = "Discord is not on this PC.";
pub const REFUSED: &str = "This Discord does not let other programs in.";
pub const SAID_NO: &str = "Discord said no.";
pub const WRONG_SECRET: &str = "The Client Secret is wrong.";
pub const NO_INTERNET: &str = "Discord's page did not answer. Is the PC online?";
pub const BAD_CLIENT_ID: &str = "The client ID has 17 to 20 digits.";
pub const BAD_SECRET: &str = "The secret is not valid.";
/// What a choice the person switched off refuses with.
pub const OFF_ON_PC: &str = "Off on the PC.";
/// What a device not in the Discord list sees on the buttons.
pub const NOT_FOR_DEVICE: &str = "Not for this device";

/// What the person chooses in the window for the devices on Discord's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    /// Mute and deafen.
    Mute,
    /// Join and leave voice channels.
    Join,
    /// Who is in a channel.
    Who,
    /// An alert for a mention.
    Mention,
    /// An alert for a direct message.
    Dm,
}

/// Whether that is switched on. Read from the connections at the moment of the act, never kept.
pub fn may(connections: &Connections, what: May) -> bool {
    let (name, default) = match what {
        May::Mute => ("mute", true),
        May::Join => ("join", true),
        May::Who => ("who", true),
        May::Mention => ("mention", true),
        May::Dm => ("dm", false),
    };
    connections
        .get(AppName::Discord.connection())
        .choice_or(name, default)
}

/// What the window's row shows for Discord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordState {
    Off,
    Closed,
    NotConnected,
    Asking,
    LookingForIt,
    Refused,
    SaidNo,
    /// Discord says the app's owner may sign in: this account is not the owner.
    NotOwner,
    WrongSecret,
    NoInternet,
    Connected,
}

/// Where the connection stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Looking,
    Closed,
    NotConnected,
    Asking,
    Refused,
    SaidNo,
    NotOwner,
    WrongSecret,
    NoInternet,
    Connected,
}

/// What `discord.json` holds, as far as the window asks at every frame. Never the secret.
#[derive(Clone)]
pub(super) struct Kept {
    pub client_id: String,
    pub secret: bool,
    pub tokens: bool,
}

impl From<&sign_in::Stored> for Kept {
    fn from(stored: &sign_in::Stored) -> Self {
        Self {
            client_id: stored.client_id.clone(),
            secret: !stored.secret.is_empty(),
            tokens: stored.has_tokens(),
        }
    }
}

/// What the link knows of Discord now.
#[derive(Default)]
pub(super) struct Held {
    pub phase: Phase,
    /// None while there is no file.
    pub kept: Option<Kept>,
    pub voice: voice::Voice,
    /// The salt of the ids the devices see (kept in `discord.json`).
    pub salt: String,
    /// Discord's ids of the channels a join button shows: they come first in the list.
    pub buttons: BTreeSet<String>,
    /// The servers' names by Discord's id.
    pub servers: BTreeMap<String, String>,
    /// When the voice stream last read the voice state: a watcher of the voice tile or its sheet.
    pub voice_read: Option<tokio::time::Instant>,
    /// Discord's words for the last refused sign-in, and the account's name. Kept in memory only.
    pub said: String,
    pub account: String,
}

impl Held {
    /// Whether a sign-in with tokens is kept.
    pub fn linked(&self) -> bool {
        self.kept.as_ref().is_some_and(|kept| kept.tokens)
    }
}

pub(super) type Opener = Arc<dyn Fn() -> Option<(String, Vec<String>)> + Send + Sync>;

/// What the link's tasks share.
pub(super) struct Shared {
    pub data_dir: PathBuf,
    pub connections: Arc<ConnectionsStore>,
    pub alerts: AlertService,
    pub watchers: WatcherCount,
    pub held: Mutex<Held>,
    pub changed: Arc<watch::Sender<u64>>,
    /// Wakes the connection's task when a setting or the sign-in changed.
    pub reconfigured: Notify,
    pub driving: AtomicBool,
    /// The number of the sign-in that may go on: a new one, or a cancel, takes the next.
    pub signing: AtomicU64,
    pub session: Mutex<Option<mpsc::UnboundedSender<session::Cmd>>>,
    /// The newest setting asked for each key while one request for it is under way.
    pub newest: Mutex<HashMap<String, Option<(&'static str, serde_json::Value)>>>,
    /// When the names of the servers' voice channels were last read; held while a reading runs.
    pub names: tokio::sync::Mutex<Option<tokio::time::Instant>>,
    /// Held for each load-change-save of `discord.json`, and by the disconnect's removal.
    pub store: Mutex<()>,
    /// The pictures of the people in the voice channel, kept in the data folder.
    pub pictures: Arc<pictures::Store>,
    /// The folders where Discord's door may be; a test gives its own.
    pub doors: Vec<PathBuf>,
    pub web: sign_in::Web,
    pub opener: Opener,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    pub fn on(&self) -> bool {
        self.connections
            .current()
            .get(AppName::Discord.connection())
            .on
    }

    pub fn may(&self, what: May) -> bool {
        may(&self.connections.current(), what)
    }

    /// Whether the person switched off what a button of this kind does.
    pub fn switched_off(&self, does: Does) -> bool {
        match does {
            Does::Mute
            | Does::Deafen
            | Does::MicLevel
            | Does::SoundLevel
            | Does::MicDevice
            | Does::SoundDevice
            | Does::PushToTalk => !self.may(May::Mute),
            Does::Leave | Does::Join => !self.may(May::Join),
            _ => false,
        }
    }

    pub fn watched(&self) -> bool {
        *self.watchers.borrow() > 0 || self.alerts_watched()
    }

    /// Whether a device in the Discord list watches the alerts now.
    fn alerts_watched(&self) -> bool {
        let connection = self
            .connections
            .current()
            .get(AppName::Discord.connection());
        let watching = self.alerts.watching_devices();
        connection.on
            && connection
                .devices
                .iter()
                .any(|device| watching.contains(device))
    }

    /// Changes the kept file under one lock: loads it, changes it, saves it. With no file (a
    /// disconnect removed it) nothing is saved and false is returned; `create` starts a file that
    /// is missing (the sign-in).
    pub fn change_kept(
        &self,
        create: bool,
        change: impl FnOnce(&mut sign_in::Stored),
    ) -> std::io::Result<bool> {
        let _guard = self
            .store
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut stored = match sign_in::load(&self.data_dir) {
            Some(stored) => stored,
            None if create => sign_in::Stored::default(),
            None => return Ok(false),
        };
        change(&mut stored);
        sign_in::save(&self.data_dir, &stored)?;
        self.lock().kept = Some(Kept::from(&stored));
        Ok(true)
    }

    pub fn bump(&self) {
        self.changed.send_modify(|version| *version += 1);
    }

    pub fn set_phase(&self, phase: Phase) {
        self.lock().phase = phase;
        self.bump();
    }
}

/// The link to Discord on this PC.
pub struct DiscordLink {
    shared: Arc<Shared>,
}

impl DiscordLink {
    /// The link of this PC: Discord's own door, Discord's own web address. It connects for the
    /// alerts' watchers too, so it starts its own look at them.
    pub fn new(
        connections: Arc<ConnectionsStore>,
        data_dir: PathBuf,
        alerts: AlertService,
    ) -> Self {
        let link = Self::with_endpoints(
            connections,
            data_dir,
            alerts,
            door::places(),
            sign_in::WEB,
            Arc::new(|| find_discord(&crate::programs::without_icons())),
        );
        session::watch_alerts(Arc::downgrade(&link.shared));
        link
    }

    /// The link with its doors, its web address and its opener given: tests use a temp folder
    /// and a loopback address.
    pub fn with_endpoints(
        connections: Arc<ConnectionsStore>,
        data_dir: PathBuf,
        alerts: AlertService,
        doors: Vec<PathBuf>,
        web: &str,
        opener: Opener,
    ) -> Self {
        Self::with_picture_base(
            connections,
            data_dir,
            alerts,
            doors,
            web,
            pictures::CDN,
            opener,
        )
    }

    /// As `with_endpoints`, and the pictures come from `pictures_base` (a test's loopback address).
    pub fn with_picture_base(
        connections: Arc<ConnectionsStore>,
        data_dir: PathBuf,
        alerts: AlertService,
        doors: Vec<PathBuf>,
        web: &str,
        pictures_base: &str,
        opener: Opener,
    ) -> Self {
        let stored = sign_in::load(&data_dir);
        let held = Held {
            kept: stored.as_ref().map(Kept::from),
            salt: stored.map(|stored| stored.salt).unwrap_or_default(),
            ..Held::default()
        };
        let changed = Arc::new(watch::channel(0).0);
        let pictures = Arc::new(pictures::Store::new(
            &data_dir,
            pictures_base,
            Arc::clone(&changed),
        ));
        let link = Self {
            shared: Arc::new(Shared {
                data_dir,
                connections,
                alerts,
                watchers: new_watcher_count(),
                held: Mutex::new(held),
                changed: Arc::clone(&changed),
                pictures,
                reconfigured: Notify::new(),
                driving: AtomicBool::new(false),
                signing: AtomicU64::new(0),
                session: Mutex::new(None),
                newest: Mutex::new(HashMap::new()),
                names: tokio::sync::Mutex::new(None),
                store: Mutex::new(()),
                doors,
                web: sign_in::Web::new(web),
                opener,
            }),
        };
        session::follow_choices(&link.shared);
        link
    }

    /// What the window's row shows now.
    pub fn state(&self) -> DiscordState {
        if !self.shared.on() {
            return DiscordState::Off;
        }
        let held = self.shared.lock();
        match held.phase {
            Phase::Idle if !held.linked() => DiscordState::NotConnected,
            Phase::Idle | Phase::Looking => DiscordState::LookingForIt,
            Phase::Closed => DiscordState::Closed,
            Phase::NotConnected => DiscordState::NotConnected,
            Phase::Asking => DiscordState::Asking,
            Phase::Refused => DiscordState::Refused,
            Phase::SaidNo => DiscordState::SaidNo,
            Phase::NotOwner => DiscordState::NotOwner,
            Phase::WrongSecret => DiscordState::WrongSecret,
            Phase::NoInternet => DiscordState::NoInternet,
            Phase::Connected => DiscordState::Connected,
        }
    }

    /// The client id kept on this PC, for the window's field. None when none is kept.
    pub fn client_id(&self) -> Option<String> {
        let held = self.shared.lock();
        held.kept.as_ref().map(|kept| kept.client_id.clone())
    }

    /// Discord's words for the refused sign-in, for the window. Empty when there are none.
    pub fn said(&self) -> String {
        self.shared.lock().said.clone()
    }

    /// The name of the account the Discord app on this PC is signed in as. Empty when unknown.
    pub fn account(&self) -> String {
        self.shared.lock().account.clone()
    }

    /// Whether a secret is kept; it is never returned.
    pub fn has_secret(&self) -> bool {
        self.shared.lock().kept.as_ref().is_some_and(|k| k.secret)
    }

    /// Whether a sign-in with tokens is kept on this PC (the window's "Connected" part).
    pub fn is_linked(&self) -> bool {
        self.shared.lock().linked()
    }

    /// Starts the sign-in: Discord asks the person, then the tokens are kept. Returns at once;
    /// the state says how it goes.
    pub fn sign_in(&self, client_id: &str, secret: &str) -> Result<(), &'static str> {
        if !sign_in::valid_client_id(client_id) {
            return Err(BAD_CLIENT_ID);
        }
        if !sign_in::valid_secret(secret) {
            return Err(BAD_SECRET);
        }
        let Some(number) = session::begin(&self.shared, client_id, secret) else {
            // The file could not be kept: the state says Not connected.
            return Ok(());
        };
        let shared = Arc::clone(&self.shared);
        let (client_id, secret) = (client_id.to_string(), secret.to_string());
        tokio::spawn(async move {
            session::sign_in(&shared, number, client_id, secret).await;
        });
        Ok(())
    }

    /// Signs in with the kept secret: after a failed sign-in the window no longer has it.
    pub fn sign_in_again(&self, client_id: &str) -> Result<(), &'static str> {
        let stored = sign_in::load(&self.shared.data_dir).ok_or(BAD_SECRET)?;
        self.sign_in(client_id, &stored.secret)
    }

    /// Ends a sign-in that waits: a yes that comes later is dropped, and a token that came is
    /// revoked. The id and secret stay.
    pub fn cancel_sign_in(&self) {
        session::cancel(&self.shared);
    }

    /// Revokes the tokens and deletes the kept file, also when the revoke fails.
    pub async fn disconnect(&self) -> std::io::Result<()> {
        session::disconnect(&self.shared).await
    }

    /// Whether the person's list of devices may see the channel with this device id (wire id).
    /// The id is the one the devices see: `Voice` carries them, never Discord's own.
    pub fn channel_of_wire(&self, wire: &str) -> Option<String> {
        let held = self.shared.lock();
        let salt = held.salt.clone();
        held.voice
            .rows
            .iter()
            .find(|row| voice::wire_id(&salt, &row.id) == wire)
            .map(|row| row.id.clone())
    }

    /// The Voice a device gets: the person's state and the channels as the device may see them.
    pub fn voice_for_device(&self) -> deck_protocol::Voice {
        self.shared.lock().voice_read = Some(tokio::time::Instant::now());
        let held = self.shared.lock();
        let state = if !self.shared.on() {
            VoiceState::NotConnected
        } else {
            match held.phase {
                Phase::Closed => VoiceState::Closed,
                Phase::Connected => match held.voice.here {
                    Some(_) => VoiceState::InChannel,
                    None => VoiceState::Alone,
                },
                Phase::Idle if !held.linked() => VoiceState::NotConnected,
                Phase::Idle | Phase::Looking | Phase::Asking => VoiceState::Looking,
                Phase::NotConnected
                | Phase::Refused
                | Phase::SaidNo
                | Phase::NotOwner
                | Phase::WrongSecret
                | Phase::NoInternet => VoiceState::NotConnected,
            }
        };
        let voice = &held.voice;
        let connected = held.phase == Phase::Connected;
        let here = voice.here.as_ref();
        let mut sent = deck_protocol::Voice {
            state: state as i32,
            channel: here.map(|h| h.name.clone()).unwrap_or_default(),
            server: here.map(|h| h.server.clone()).unwrap_or_default(),
            since_ms: here.map(|h| h.since_ms).unwrap_or_default(),
            people: if connected {
                voice
                    .people
                    .iter()
                    .map(|person| deck_protocol::voice::Person {
                        name: person.name.clone(),
                        talks: person.talks,
                        muted: person.muted,
                        me: person.me,
                        picture: self.picture_wire(&held.salt, person),
                        id: if person.me {
                            String::new()
                        } else {
                            voice::wire_id(&held.salt, &person.key)
                        },
                        volume: person.volume,
                        hushed: person.hushed,
                    })
                    .collect()
            } else {
                Vec::new()
            },
            muted: voice.muted,
            deafened: voice.deafened,
            people_hidden: false,
            mute_off: false,
            join_off: false,
            sound: if connected {
                voice.sound.as_ref().map(|sound| deck_protocol::VoiceSound {
                    mic_level: sound.mic_level,
                    sound_level: sound.sound_level,
                    push_to_talk: sound.push_to_talk,
                })
            } else {
                None
            },
            channels: if connected {
                voice
                    .rows
                    .iter()
                    .take(voice::MAX_SENT)
                    .map(|row| deck_protocol::voice::VoiceChannel {
                        id: voice::wire_id(&held.salt, &row.id),
                        name: row.name.clone(),
                        server: row.server.clone(),
                        inside: inside_of(voice, row),
                        here: here.is_some_and(|h| h.id == row.id),
                    })
                    .collect()
            } else {
                Vec::new()
            },
        };
        // What the person switched off does not leave the PC.
        if !self.shared.may(May::Mute) {
            sent.muted = false;
            sent.deafened = false;
            sent.mute_off = true;
            sent.sound = None;
            for person in &mut sent.people {
                person.id.clear();
                person.volume = 0;
                person.hushed = false;
            }
        }
        if !self.shared.may(May::Join) {
            sent.channels.clear();
            sent.join_off = true;
        }
        if !self.shared.may(May::Who) {
            sent.people_hidden = true;
            sent.people.clear();
            sent.channels.iter_mut().for_each(|c| c.inside = 0);
        }
        sent
    }

    /// The wire id of a person's picture to show now, empty until the picture is kept.
    fn picture_wire(&self, salt: &str, person: &voice::Person) -> String {
        if person.avatar.is_empty() {
            return String::new();
        }
        let wire = voice::picture_id(salt, &person.key, &person.avatar);
        self.shared.pictures.shown(&person.key, &wire)
    }

    /// The picture of a person in the channel now, by the wire id shown for it; None for any other.
    pub fn picture_for(&self, wire: &str) -> Option<Arc<Vec<u8>>> {
        let shown = {
            let held = self.shared.lock();
            held.phase == Phase::Connected
                && held.voice.people.iter().any(|person| {
                    !person.avatar.is_empty() && self.picture_wire(&held.salt, person) == wire
                })
        };
        if !shown {
            return None;
        }
        self.shared.pictures.get(wire)
    }

    /// Mute and deafen, the leave and the channel's join, asked of Discord.
    pub async fn set_voice(
        &self,
        muted: Option<bool>,
        deafened: Option<bool>,
        leave: bool,
    ) -> Result<(), &'static str> {
        session::set_voice(&self.shared, muted, deafened, leave).await
    }

    /// The mic and sound levels and switches, asked of Discord (the levels in Discord's range).
    pub fn set_sound(
        &self,
        mic_level: Option<u32>,
        sound_level: Option<u32>,
        push_to_talk: Option<bool>,
    ) -> Result<(), &'static str> {
        let asks = voice::sound_asks(mic_level, sound_level, push_to_talk);
        session::set_sound(&self.shared, asks)
    }

    /// The volume (0 to 200) or the mute for this PC of a person in the channel, by the id the device
    /// got from `Voice.Person.id`.
    pub fn set_person(
        &self,
        wire: &str,
        volume: Option<u32>,
        hushed: Option<bool>,
    ) -> Result<(), &'static str> {
        session::set_person(&self.shared, wire, volume, hushed)
    }

    /// Joins the channel with this Discord id, as the person's press asks.
    pub async fn join(&self, discord_id: &str) -> Result<(), &'static str> {
        session::join(&self.shared, discord_id).await
    }

    /// Brings Discord up on the PC: starts it from this PC's programs list when it is not open.
    pub async fn show(&self) -> Result<(), &'static str> {
        let find = Arc::clone(&self.shared.opener);
        let found = tokio::task::spawn_blocking(move || find())
            .await
            .ok()
            .flatten();
        let (command, args) = found.ok_or(NOT_ON_PC)?;
        crate::macros::service::open_for_link(&command, &args).await
    }

    /// Whether the connection's text of messages may be shown (the choice "text", off at first).
    pub fn shows_text(&self) -> bool {
        self.shared
            .connections
            .current()
            .get(AppName::Discord.connection())
            .choices
            .get("text")
            .copied()
            .unwrap_or(false)
    }

    /// Switches the showing of message text on or off, and keeps it.
    pub fn set_shows_text(&self, on: bool) -> Result<(), crate::connections::store::SaveError> {
        self.shared.connections.update(|connections| {
            connections
                .get_mut(AppName::Discord.connection())
                .choices
                .insert("text".to_string(), on);
        })?;
        self.shared.bump();
        Ok(())
    }
}

/// The people in a channel: the people held there now for the one the person is in, else the last look.
fn inside_of(voice: &voice::Voice, row: &voice::Row) -> u32 {
    if voice.here.as_ref().is_some_and(|here| here.id == row.id) {
        voice.people.len() as u32
    } else {
        row.inside
    }
}

/// The Discord entry of this PC's programs list, if there is one.
fn find_discord(programs: &[crate::programs::Program]) -> Option<(String, Vec<String>)> {
    programs
        .iter()
        .find(|program| is_discord(program))
        .map(|program| (program.command.clone(), program.args.clone()))
}

fn is_discord(program: &crate::programs::Program) -> bool {
    let lower = program
        .command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let file = lower.strip_suffix(".exe").unwrap_or(&lower);
    program.name.eq_ignore_ascii_case("Discord")
        || file == "discord"
        || program
            .args
            .iter()
            .any(|arg| arg == "com.discordapp.Discord")
}

/// A channel's button saved without its channel (a deck file without names).
fn without_channel(spec: &AppSpec) -> bool {
    spec.does == Does::Join && spec.target.is_empty()
}

/// The name of the device a device button shows: the one the PC uses now, found by its id, or by
/// its name when no id fits (Discord's own example uses the name as the id). None when it is not
/// in Discord's list.
fn device_name(voice: &voice::Voice, does: Does) -> Option<String> {
    let sound = voice.sound.as_ref()?;
    let (id, list) = match does {
        Does::MicDevice => (&sound.mic_device, &sound.mic_devices),
        Does::SoundDevice => (&sound.sound_device, &sound.sound_devices),
        _ => return None,
    };
    list.iter()
        .find(|device| device.id == *id)
        .or_else(|| list.iter().find(|device| device.name == *id))
        .map(|device| device.name.clone())
}

/// The device a device button shows: the one the PC uses now when it is one of the button's
/// choices, else "Another mic" or "Another headset", so that no other device's name leaves the PC.
/// The device in use not being in Discord's list shows nothing; None only without the settings.
fn shown_device(voice: &voice::Voice, spec: &AppSpec) -> Option<String> {
    voice.sound.as_ref()?;
    let Some(name) = device_name(voice, spec.does) else {
        return Some(String::new());
    };
    let chosen = if spec.targets.is_empty() {
        std::slice::from_ref(&spec.target)
    } else {
        spec.targets.as_slice()
    };
    if chosen.contains(&name) {
        return Some(name);
    }
    Some(
        if spec.does == Does::MicDevice {
            "Another mic"
        } else {
            "Another headset"
        }
        .into(),
    )
}

fn device_label(does: Does) -> &'static str {
    if does == Does::MicDevice {
        "Input Device"
    } else {
        "Output Device"
    }
}

/// A button for what the person switched off.
fn off_on_pc() -> InfoValue {
    InfoValue {
        value: "Off on the PC".to_string(),
        ..dimmed()
    }
}

fn dimmed() -> InfoValue {
    InfoValue {
        kind: InfoKind::Old as i32,
        dimmed: true,
        ..Default::default()
    }
}

/// The word of a Join button under its channel's name: who is in it, or that the person is.
fn join_word(here: bool, inside: u32) -> String {
    match (here, inside) {
        (true, _) => "You are in".into(),
        (false, 0) => "Nobody inside".into(),
        (false, count) => format!("{count} inside"),
    }
}

pub(super) fn why(phase: Phase) -> &'static str {
    match phase {
        Phase::Closed => CLOSED,
        Phase::Refused => REFUSED,
        Phase::SaidNo | Phase::NotOwner => SAID_NO,
        Phase::WrongSecret => WRONG_SECRET,
        Phase::NoInternet => NO_INTERNET,
        _ => NOT_CONNECTED,
    }
}

#[async_trait]
impl AppLink for DiscordLink {
    fn watch(&self) -> WatcherGuard {
        let guard = WatcherGuard::acquire(&self.shared.watchers);
        session::ensure(&self.shared);
        guard
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.shared.changed.subscribe()
    }

    fn value(&self, spec: &AppSpec) -> InfoValue {
        let shared = &self.shared;
        if !shared.on() {
            return dimmed();
        }
        if shared.switched_off(spec.does) {
            return off_on_pc();
        }
        if without_channel(spec) {
            return InfoValue {
                line: CHOOSE_ON_PC.into(),
                ..dimmed()
            };
        }
        let mut held = shared.lock();
        if held.phase != Phase::Connected {
            return dimmed();
        }
        let ok = |label: &str, value: &str| InfoValue {
            kind: InfoKind::Ok as i32,
            label: label.into(),
            value: value.into(),
            ..Default::default()
        };
        let mut value = match spec.does {
            Does::Mute => {
                if held.voice.muted {
                    InfoValue {
                        value: "Muted".into(),
                        tone: InfoTone::Failed as i32,
                        ..ok("Mute", "")
                    }
                } else {
                    InfoValue {
                        value: "Mic on".into(),
                        lit: true,
                        tone: InfoTone::Good as i32,
                        ..ok("Mute", "")
                    }
                }
            }
            Does::Deafen => {
                if held.voice.deafened {
                    InfoValue {
                        value: "Deafened".into(),
                        tone: InfoTone::Failed as i32,
                        ..ok("Deafen", "")
                    }
                } else {
                    InfoValue {
                        value: "Sound on".into(),
                        lit: true,
                        tone: InfoTone::Good as i32,
                        ..ok("Deafen", "")
                    }
                }
            }
            Does::Leave => match held.voice.here.as_ref() {
                Some(here) => ok("", &here.name),
                None => dimmed(),
            },
            Does::Join => {
                held.buttons.insert(spec.target.clone());
                let row = held
                    .voice
                    .rows
                    .iter()
                    .find(|row| row.id == spec.target)
                    .cloned();
                match row {
                    Some(row) => {
                        let here = held.voice.here.as_ref().is_some_and(|h| h.id == row.id);
                        InfoValue {
                            lit: here,
                            value: join_word(here, inside_of(&held.voice, &row)),
                            ..ok("", "")
                        }
                    }
                    None => dimmed(),
                }
            }
            Does::MicLevel | Does::SoundLevel => match held.voice.sound.as_ref() {
                Some(sound) => {
                    let (label, level, max) = if spec.does == Does::MicLevel {
                        ("Input Volume", sound.mic_level, voice::MAX_MIC)
                    } else {
                        ("Output Volume", sound.sound_level, voice::MAX_SOUND)
                    };
                    InfoValue {
                        value: format!("{level}%"),
                        meter: Some(f64::from(level) / f64::from(max)),
                        lit: !(if spec.does == Does::MicLevel {
                            held.voice.muted
                        } else {
                            held.voice.deafened
                        }),
                        ..ok(label, "")
                    }
                }
                None => dimmed(),
            },
            Does::MicDevice | Does::SoundDevice => match shown_device(&held.voice, spec) {
                Some(name) => ok(device_label(spec.does), &name),
                None => dimmed(),
            },
            Does::PushToTalk => match held.voice.sound.as_ref() {
                Some(sound) => {
                    let on = sound.push_to_talk;
                    InfoValue {
                        value: if on { "On" } else { "Voice Activity" }.into(),
                        lit: on,
                        // Off is a resting tile, not a failure.
                        tone: if on {
                            InfoTone::Good as i32
                        } else {
                            InfoTone::Unspecified as i32
                        },
                        ..ok("Push to Talk", "")
                    }
                }
                None => dimmed(),
            },
            Does::Voice => {
                let name = held
                    .voice
                    .here
                    .as_ref()
                    .map(|h| h.name.clone())
                    .unwrap_or_else(|| "Not in a channel".into());
                ok("Voice", &name)
            }
            _ => dimmed(),
        };
        // Who is inside is not told: the button keeps only the channel's name.
        if spec.does == Does::Join && !shared.may(May::Who) {
            value.value.clear();
        }
        value
    }

    async fn run(&self, spec: &AppSpec, row: Option<&str>) -> Result<(), &'static str> {
        let shared = Arc::clone(&self.shared);
        if shared.switched_off(spec.does) {
            return Err(OFF_ON_PC);
        }
        if without_channel(spec) {
            return Err(CHOOSE_ON_PC);
        }
        let phase = shared.lock().phase;
        if phase != Phase::Connected {
            return Err(why(phase));
        }
        match spec.does {
            Does::Mute | Does::MicLevel => {
                let muted = shared.lock().voice.muted;
                session::set_voice(&shared, Some(!muted), None, false).await
            }
            Does::Deafen | Does::SoundLevel => {
                let deafened = shared.lock().voice.deafened;
                session::set_voice(&shared, None, Some(!deafened), false).await
            }
            Does::PushToTalk => {
                let on = shared
                    .lock()
                    .voice
                    .sound
                    .as_ref()
                    .is_some_and(|sound| sound.push_to_talk);
                session::set_sound(&shared, voice::sound_asks(None, None, Some(!on)))
            }
            Does::MicDevice | Does::SoundDevice => {
                let name = row.unwrap_or(spec.target.as_str());
                session::pick_device(&shared, spec.does == Does::MicDevice, name).await
            }
            Does::Leave => {
                if shared.lock().voice.here.is_none() {
                    return Err(NOT_IN_CHANNEL);
                }
                session::set_voice(&shared, None, None, true).await
            }
            Does::Join => session::join(&shared, &spec.target).await,
            Does::Voice => Ok(()),
            _ => Err(NOT_DONE),
        }
    }

    fn chosen(&self, spec: &AppSpec) -> Option<String> {
        device_name(&self.shared.lock().voice, spec.does)
    }

    fn level(&self, spec: &AppSpec) -> Option<f64> {
        let shared = &self.shared;
        if !shared.may(May::Mute) {
            return None;
        }
        let held = shared.lock();
        let sound = held.voice.sound.as_ref()?;
        match spec.does {
            Does::MicLevel => Some(f64::from(sound.mic_level) / f64::from(voice::MAX_MIC)),
            Does::SoundLevel => Some(f64::from(sound.sound_level) / f64::from(voice::MAX_SOUND)),
            _ => None,
        }
    }

    async fn set_level(&self, spec: &AppSpec, value: f64) -> Result<(), &'static str> {
        let (mic, max) = match spec.does {
            Does::MicLevel => (true, voice::MAX_MIC),
            Does::SoundLevel => (false, voice::MAX_SOUND),
            _ => return Err("This button is not a level."),
        };
        let level = (value.clamp(0.0, 1.0) * f64::from(max)).round() as u32;
        let asks = if mic {
            voice::sound_asks(Some(level), None, None)
        } else {
            voice::sound_asks(None, Some(level), None)
        };
        session::set_sound(&self.shared, asks)
    }

    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem> {
        let _watching = self.watch();
        session::wait_connected(&self.shared).await?;
        if matches!(does, Does::MicDevice | Does::SoundDevice) {
            let held = self.shared.lock();
            let devices = held.voice.sound.as_ref().map(|sound| {
                if does == Does::MicDevice {
                    sound.mic_devices.clone()
                } else {
                    sound.sound_devices.clone()
                }
            });
            return Ok(devices
                .unwrap_or_default()
                .into_iter()
                .map(|device| Target {
                    id: device.name.clone(),
                    name: device.name,
                    line: String::new(),
                    picture: None,
                })
                .collect());
        }
        if does != Does::Join {
            return Ok(Vec::new());
        }
        // The reading runs on in its own task: a window that stops waiting still gets all of it.
        let shared = Arc::clone(&self.shared);
        let reading = tokio::spawn(async move {
            session::read_names(&shared, session::NAMES_WINDOW).await;
        });
        let _ = tokio::time::timeout(session::NAMES_WAIT, reading).await;
        let held = self.shared.lock();
        Ok(held
            .voice
            .rows
            .iter()
            .map(|row| Target {
                id: row.id.clone(),
                name: row.name.clone(),
                line: row.server.clone(),
                picture: None,
            })
            .collect())
    }
}
