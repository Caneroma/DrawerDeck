//! Linux media backend: MPRIS players on the user's session bus, system volume
//! through `wpctl` or `pactl`. Every bus call and external command is bounded.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::future::join_all;
use zbus::{ObjectPath, OwnedVariant, Variant};

use super::artwork::load_artwork_url;
use super::kwin::{self, ChordPress, KWinBus, KWinWindow, WindowMatch};
use super::kwin_script::{self, ANSWER_PATH, Answers, FOLLOW_PLUGIN, Question, Reply};
use super::logos::{LogoKey, LogoLookup, Logos};
use super::mpris::{
    ActiveTracker, PlayerCall, PlayerInfo, PropMap, PropValue, SnapshotInput, artwork_source,
    build_snapshot, is_player_bus_name, merge_duplicate_sources, parse_player, plan_on_group,
    program_of, tab_title,
};
use super::volume::{AudioControl, ControllerKeys, ProcessRunner};
use super::{
    Artwork, MediaBackend, MediaCommand, MediaError, MediaSnapshotData, SESSION_REASON,
    is_active_source, source_places,
};
use crate::input::InputController;
use crate::macros::script::ScriptFile;
use tokio::sync::watch;

/// Bound for each D-Bus call and each external command.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(2);
const ARTWORK_MEMORY: usize = 16;

const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";
const DBUS_SERVICE: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";

/// Arguments of a method call on a player.
#[derive(Debug, Clone, PartialEq)]
pub enum CallArgs {
    None,
    /// One signed 64-bit value (`Seek`).
    Offset(i64),
    /// Object path and position (`SetPosition`).
    SetPosition {
        track_id: String,
        position_us: i64,
    },
}

/// The D-Bus operations the backend needs. Tests provide a fake.
#[async_trait]
pub trait PlayerBus: KWinBus {
    async fn list_names(&self) -> Result<Vec<String>, MediaError>;
    async fn get_all(&self, bus_name: &str, interface: &str) -> Result<PropMap, MediaError>;
    async fn get(
        &self,
        bus_name: &str,
        interface: &str,
        property: &str,
    ) -> Result<PropValue, MediaError>;
    async fn set(
        &self,
        bus_name: &str,
        interface: &str,
        property: &str,
        value: PropValue,
    ) -> Result<(), MediaError>;
    async fn call(
        &self,
        bus_name: &str,
        interface: &str,
        method: &str,
        args: CallArgs,
    ) -> Result<(), MediaError>;
}

/// Session bus through zbus. Only this type talks to zbus.
pub struct ZbusPlayerBus {
    connection: zbus::Connection,
    /// The answers that KWin's scripts give over this connection.
    answers: Arc<Answers>,
    /// Whether the object that takes the answers is on this connection.
    served: tokio::sync::OnceCell<()>,
}

impl ZbusPlayerBus {
    pub async fn session() -> Result<Self, MediaError> {
        let connection = zbus::Connection::session()
            .await
            .map_err(|error| MediaError::Unavailable(format!("session bus: {error}")))?;
        Ok(Self::on(connection))
    }

    /// The same calls on a session bus that is already open.
    pub fn on(connection: zbus::Connection) -> Self {
        Self {
            connection,
            answers: Arc::default(),
            served: tokio::sync::OnceCell::new(),
        }
    }

    /// Starts taking KWin's answers on this connection, once.
    async fn serve_answers(&self) -> Result<(), MediaError> {
        self.served
            .get_or_try_init(|| async {
                let rule = format!(
                    "type='method_call',path='{ANSWER_PATH}',interface='{}'",
                    kwin_script::ANSWER_INTERFACE
                );
                let calls =
                    zbus::MessageStream::for_match_rule(rule.as_str(), &self.connection, None)
                        .await
                        .map_err(bus_error)?;
                tokio::spawn(take_answers(
                    self.connection.clone(),
                    Arc::clone(&self.answers),
                    calls,
                ));
                Ok::<(), MediaError>(())
            })
            .await
            .map(|_| ())
    }

    /// The unique name of the connection KWin is on, which alone may answer.
    pub(crate) async fn kwin_owner(&self) -> Result<String, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(DBUS_SERVICE),
                DBUS_PATH,
                Some(DBUS_SERVICE),
                "GetNameOwner",
                &(kwin::KWIN_SERVICE,),
            )
            .await
            .map_err(bus_error)?;
        reply.body().deserialize::<String>().map_err(bus_error)
    }

    /// Loads a KWin script under `word`, runs it, and waits for its answer when
    /// `answer` is given. The script is unloaded and its file removed in every
    /// case. The text is the one `kwin_script` made: nothing else is in it.
    async fn run_kwin_script(
        &self,
        word: &str,
        text: &str,
        answer: Option<tokio::sync::oneshot::Receiver<Reply>>,
    ) -> Result<Option<Reply>, MediaError> {
        let file = ScriptFile::create(
            std::env::temp_dir().join(format!("drawerdeck-kwin-{word}.js")),
            text,
        )
        .map_err(|error| MediaError::Unavailable(format!("script file: {error}")))?;
        let name = format!("drawerdeck-{word}");
        let path = file.path().to_string_lossy().into_owned();
        let outcome = async {
            let number: i32 = self
                .connection
                .call_method(
                    Some(kwin::KWIN_SERVICE),
                    "/Scripting",
                    Some("org.kde.kwin.Scripting"),
                    "loadScript",
                    &(path.as_str(), name.as_str()),
                )
                .await
                .map_err(bus_error)?
                .body()
                .deserialize()
                .map_err(bus_error)?;
            let script = format!("/Scripting/Script{number}");
            self.connection
                .call_method(
                    Some(kwin::KWIN_SERVICE),
                    script.as_str(),
                    Some("org.kde.kwin.Script"),
                    "run",
                    &(),
                )
                .await
                .map_err(bus_error)?;
            match answer {
                None => Ok(None),
                Some(answer) => tokio::time::timeout(kwin_script::ANSWER_WITHIN, answer)
                    .await
                    .map_err(|_| MediaError::Unavailable("KWin did not answer".to_string()))
                    .map(Result::ok),
            }
        }
        .await;
        let _ = self
            .connection
            .call_method(
                Some(kwin::KWIN_SERVICE),
                "/Scripting",
                Some("org.kde.kwin.Scripting"),
                "unloadScript",
                &(name.as_str(),),
            )
            .await;
        drop(file);
        outcome
    }

    /// Asks KWin one question and waits for its answer. Nothing but the answer
    /// that carries this word, from KWin's connection, is taken.
    async fn ask_kwin(&self, question: Question) -> Result<Reply, MediaError> {
        self.serve_answers().await?;
        let owner = self.kwin_owner().await?;
        let dest = self
            .connection
            .unique_name()
            .map(ToString::to_string)
            .ok_or_else(|| MediaError::Unavailable("no bus name for the answer".to_string()))?;
        let word = kwin_script::new_word();
        let text = match question {
            Question::Front => kwin_script::front_script(&word, &dest),
            Question::Stack => kwin_script::stack_script(&word, &dest),
        }
        .ok_or(MediaError::InvalidArgument)?;
        let answer = self.answers.expect(&word, question, &owner);
        let result = self.run_kwin_script(&word, &text, Some(answer)).await;
        self.answers.forget(&word);
        result?.ok_or_else(|| MediaError::Unavailable("KWin did not answer".to_string()))
    }

    /// What KWin keeps of the window with this uuid.
    async fn window_info(&self, uuid: &str) -> Result<HashMap<String, OwnedVariant>, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(kwin::KWIN_SERVICE),
                "/KWin",
                Some("org.kde.KWin"),
                "getWindowInfo",
                &(uuid,),
            )
            .await
            .map_err(bus_error)?;
        reply
            .body()
            .deserialize::<HashMap<String, OwnedVariant>>()
            .map_err(bus_error)
    }
}

fn bus_error(error: zbus::Error) -> MediaError {
    MediaError::Unavailable(format!("media bus call failed: {error}"))
}

/// The lasting front script on KWin: its answers, the KWin it runs in, and the script file.
pub struct FrontLink {
    /// The process in front as the script tells it; None when no window is there.
    pub answers: watch::Receiver<Option<Option<u32>>>,
    pub kwin: String,
    word: String,
    _file: ScriptFile,
}

impl ZbusPlayerBus {
    /// Loads and runs the lasting front script under its fixed name. A copy a crash left is
    /// unloaded first. The answers come to the link until `unfollow_front`.
    pub async fn follow_front(&self) -> Result<FrontLink, MediaError> {
        self.serve_answers().await?;
        let kwin = self.kwin_owner().await?;
        let dest = self
            .connection
            .unique_name()
            .map(ToString::to_string)
            .ok_or_else(|| MediaError::Unavailable("no bus name for the answer".to_string()))?;
        let word = kwin_script::new_word();
        let text = kwin_script::follow_script(&word, &dest).ok_or(MediaError::InvalidArgument)?;
        let file = ScriptFile::create(
            std::env::temp_dir().join(format!("drawerdeck-kwin-follow-{word}.js")),
            &text,
        )
        .map_err(|error| MediaError::Unavailable(format!("script file: {error}")))?;
        let answers = self.answers.expect_follow(&word, &kwin);
        let path = file.path().to_string_lossy().into_owned();
        let loaded = async {
            self.unload_follow().await;
            let number: i32 = self
                .connection
                .call_method(
                    Some(kwin::KWIN_SERVICE),
                    "/Scripting",
                    Some("org.kde.kwin.Scripting"),
                    "loadScript",
                    &(path.as_str(), FOLLOW_PLUGIN),
                )
                .await
                .map_err(bus_error)?
                .body()
                .deserialize()
                .map_err(bus_error)?;
            self.connection
                .call_method(
                    Some(kwin::KWIN_SERVICE),
                    format!("/Scripting/Script{number}").as_str(),
                    Some("org.kde.kwin.Script"),
                    "run",
                    &(),
                )
                .await
                .map(|_| ())
                .map_err(bus_error)
        }
        .await;
        if let Err(error) = loaded {
            self.unload_follow().await;
            self.answers.forget_follow(&word);
            return Err(error);
        }
        Ok(FrontLink {
            answers,
            kwin,
            word,
            _file: file,
        })
    }

    /// Unloads the lasting front script and stops taking its answers.
    pub async fn unfollow_front(&self, link: FrontLink) {
        self.unload_follow().await;
        self.answers.forget_follow(&link.word);
    }

    async fn unload_follow(&self) {
        let _ = self
            .connection
            .call_method(
                Some(kwin::KWIN_SERVICE),
                "/Scripting",
                Some("org.kde.kwin.Scripting"),
                "unloadScript",
                &(FOLLOW_PLUGIN,),
            )
            .await;
    }
}

/// Reads the calls that KWin's scripts make to this connection and hands each
/// answer to `answers`. Every call gets an empty reply, so that KWin never waits
/// on it; a call that is not an answer or is malformed changes nothing.
async fn take_answers(
    connection: zbus::Connection,
    answers: Arc<Answers>,
    mut calls: zbus::MessageStream,
) {
    while let Some(call) = calls.next().await {
        let Ok(message) = call else {
            continue;
        };
        let header = message.header();
        let sender = header
            .sender()
            .map_or_else(String::new, ToString::to_string);
        let member = header
            .member()
            .map_or_else(String::new, ToString::to_string);
        match member.as_str() {
            "Front" => {
                if let Ok((word, id, pid, minimized)) =
                    message
                        .body()
                        .deserialize::<(String, String, String, String)>()
                    && let Some(window) = kwin_script::parse_front(&id, &pid, &minimized)
                {
                    answers.deliver(&sender, &word, Reply::Front(window));
                }
            }
            "Follow" => {
                if let Ok((word, pid, present)) =
                    message.body().deserialize::<(String, String, String)>()
                    && let Some(pid) = kwin_script::parse_follow(&pid, &present)
                {
                    answers.deliver_follow(&sender, &word, pid);
                }
            }
            "Stack" => {
                if let Ok((word, list)) = message.body().deserialize::<(String, String)>()
                    && let Some(windows) = kwin_script::parse_stack(&list)
                {
                    answers.deliver(&sender, &word, Reply::Stack(windows));
                }
            }
            _ => {}
        }
        let _ = connection.reply(&header, &()).await;
    }
}

#[async_trait]
impl PlayerBus for ZbusPlayerBus {
    async fn list_names(&self) -> Result<Vec<String>, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(DBUS_SERVICE),
                DBUS_PATH,
                Some(DBUS_SERVICE),
                "ListNames",
                &(),
            )
            .await
            .map_err(bus_error)?;
        reply.body().deserialize::<Vec<String>>().map_err(bus_error)
    }

    async fn get_all(&self, bus_name: &str, interface: &str) -> Result<PropMap, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(bus_name),
                MPRIS_PATH,
                Some(PROPERTIES_IFACE),
                "GetAll",
                &(interface,),
            )
            .await
            .map_err(bus_error)?;
        let raw = reply
            .body()
            .deserialize::<HashMap<String, OwnedVariant>>()
            .map_err(bus_error)?;
        Ok(raw
            .into_iter()
            .filter_map(|(key, value)| to_prop(&value).map(|prop| (key, prop)))
            .collect())
    }

    async fn get(
        &self,
        bus_name: &str,
        interface: &str,
        property: &str,
    ) -> Result<PropValue, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(bus_name),
                MPRIS_PATH,
                Some(PROPERTIES_IFACE),
                "Get",
                &(interface, property),
            )
            .await
            .map_err(bus_error)?;
        let (value,) = reply
            .body()
            .deserialize::<(OwnedVariant,)>()
            .map_err(bus_error)?;
        to_prop(&value).ok_or_else(|| MediaError::Unavailable("unsupported property type".into()))
    }

    async fn set(
        &self,
        bus_name: &str,
        interface: &str,
        property: &str,
        value: PropValue,
    ) -> Result<(), MediaError> {
        let wire = match value {
            PropValue::Bool(flag) => Variant::from(flag),
            PropValue::String(text) => Variant::from(text),
            _ => return Err(MediaError::InvalidArgument),
        };
        self.connection
            .call_method(
                Some(bus_name),
                MPRIS_PATH,
                Some(PROPERTIES_IFACE),
                "Set",
                &(interface, property, wire),
            )
            .await
            .map_err(bus_error)?;
        Ok(())
    }

    async fn call(
        &self,
        bus_name: &str,
        interface: &str,
        method: &str,
        args: CallArgs,
    ) -> Result<(), MediaError> {
        let result = match args {
            CallArgs::None => {
                self.connection
                    .call_method(Some(bus_name), MPRIS_PATH, Some(interface), method, &())
                    .await
            }
            CallArgs::Offset(offset) => {
                self.connection
                    .call_method(
                        Some(bus_name),
                        MPRIS_PATH,
                        Some(interface),
                        method,
                        &(offset,),
                    )
                    .await
            }
            CallArgs::SetPosition {
                track_id,
                position_us,
            } => {
                let path =
                    ObjectPath::try_from(track_id).map_err(|_| MediaError::InvalidArgument)?;
                self.connection
                    .call_method(
                        Some(bus_name),
                        MPRIS_PATH,
                        Some(interface),
                        method,
                        &(path, position_us),
                    )
                    .await
            }
        };
        result.map(|_| ()).map_err(bus_error)
    }
}

/// One `krunner1` match: id, text (the window title), icon, category, relevance, properties.
/// `N` is the category's number type.
type RawWindow<N> = (
    String,
    String,
    String,
    N,
    f64,
    HashMap<String, OwnedVariant>,
);

/// The windows in a `Match` reply. KWin 6.8 announces `u` for the fourth field
/// but sends `i`; another version may send what it announces.
pub(crate) fn read_matches(body: &zbus::message::Body) -> Result<Vec<WindowMatch>, MediaError> {
    body.deserialize::<Vec<RawWindow<i32>>>()
        .map(window_matches)
        .or_else(|_| {
            body.deserialize::<Vec<RawWindow<u32>>>()
                .map(window_matches)
        })
        .map_err(bus_error)
}

fn window_matches<N>(raw: Vec<RawWindow<N>>) -> Vec<WindowMatch> {
    raw.into_iter()
        .map(|(id, title, ..)| WindowMatch { id, title })
        .collect()
}

#[async_trait]
impl KWinBus for ZbusPlayerBus {
    async fn match_windows(&self, query: &str) -> Result<Vec<WindowMatch>, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(kwin::KWIN_SERVICE),
                "/WindowsRunner",
                Some("org.kde.krunner1"),
                "Match",
                &(query,),
            )
            .await
            .map_err(bus_error)?;
        read_matches(&reply.body())
    }

    async fn run_window(&self, id: &str) -> Result<(), MediaError> {
        self.connection
            .call_method(
                Some(kwin::KWIN_SERVICE),
                "/WindowsRunner",
                Some("org.kde.krunner1"),
                "Run",
                &(id, ""),
            )
            .await
            .map(|_| ())
            .map_err(bus_error)
    }

    async fn window_class(&self, uuid: &str) -> Result<String, MediaError> {
        let info = self.window_info(uuid).await?;
        info.get("resourceClass")
            .and_then(|value| to_prop(value))
            .and_then(|value| value.as_str().map(str::to_string))
            .ok_or(MediaError::NotFound)
    }

    async fn window_pid(&self, uuid: &str) -> Result<u32, MediaError> {
        let info = self.window_info(uuid).await?;
        info.get("pid")
            .and_then(|value| to_prop(value))
            .and_then(|value| match value {
                PropValue::I64(pid) => u32::try_from(pid).ok(),
                PropValue::U64(pid) => u32::try_from(pid).ok(),
                _ => None,
            })
            .ok_or(MediaError::NotFound)
    }

    async fn stacking(&self) -> Result<Vec<KWinWindow>, MediaError> {
        match self.ask_kwin(Question::Stack).await? {
            Reply::Stack(windows) => Ok(windows),
            Reply::Front(_) => Err(MediaError::Unavailable("KWin answered oddly".to_string())),
        }
    }

    async fn front(&self) -> Result<Option<KWinWindow>, MediaError> {
        match self.ask_kwin(Question::Front).await? {
            Reply::Front(window) => Ok(window),
            Reply::Stack(_) => Err(MediaError::Unavailable("KWin answered oddly".to_string())),
        }
    }

    async fn put_back(
        &self,
        before: &str,
        program: &str,
        minimise: bool,
    ) -> Result<(), MediaError> {
        let word = kwin_script::new_word();
        let text = kwin_script::back_script(before, program, minimise)
            .ok_or(MediaError::InvalidArgument)?;
        self.run_kwin_script(&word, &text, None).await.map(|_| ())
    }

    async fn service_pid(&self) -> Result<u32, MediaError> {
        let reply = self
            .connection
            .call_method(
                Some(DBUS_SERVICE),
                DBUS_PATH,
                Some(DBUS_SERVICE),
                "GetConnectionUnixProcessID",
                &(kwin::KWIN_SERVICE,),
            )
            .await
            .map_err(bus_error)?;
        reply.body().deserialize::<u32>().map_err(bus_error)
    }
}

/// Convert a D-Bus value to the backend's own type. Unsupported shapes return `None`.
fn to_prop(value: &Variant<'_>) -> Option<PropValue> {
    Some(match value {
        Variant::Str(text) => PropValue::String(text.as_str().to_string()),
        Variant::ObjectPath(path) => PropValue::ObjectPath(path.as_str().to_string()),
        Variant::Bool(flag) => PropValue::Bool(*flag),
        Variant::I64(number) => PropValue::I64(*number),
        Variant::I32(number) => PropValue::I64(i64::from(*number)),
        Variant::U64(number) => PropValue::U64(*number),
        Variant::U32(number) => PropValue::U64(u64::from(*number)),
        Variant::F64(number) => PropValue::F64(*number),
        Variant::Variant(inner) => return to_prop(inner),
        Variant::Array(items) => {
            let mut strings = Vec::with_capacity(items.len());
            for item in items.iter() {
                match item {
                    Variant::Str(text) => strings.push(text.as_str().to_string()),
                    _ => return None,
                }
            }
            PropValue::Strings(strings)
        }
        Variant::Dict(dict) => {
            let mut map = PropMap::new();
            for (key, entry) in dict.iter() {
                let (Variant::Str(key), Some(entry)) = (key, to_prop(entry)) else {
                    continue;
                };
                map.insert(key.as_str().to_string(), entry);
            }
            PropValue::Map(map)
        }
        _ => return None,
    })
}

/// Opens a connection to the session bus. Tests provide a fake.
#[async_trait]
pub trait BusConnector: Send + Sync {
    async fn connect(&self) -> Result<Arc<dyn PlayerBus>, MediaError>;
}

/// The user's session bus through zbus. The connection is bounded by `CALL_TIMEOUT`.
pub struct SessionBusConnector;

#[async_trait]
impl BusConnector for SessionBusConnector {
    async fn connect(&self) -> Result<Arc<dyn PlayerBus>, MediaError> {
        let bus: Arc<dyn PlayerBus> = Arc::new(bounded(ZbusPlayerBus::session()).await?);
        Ok(bus)
    }
}

/// Bounds one bus or command future. A timeout is an unavailable result.
async fn bounded<T>(future: impl Future<Output = Result<T, MediaError>>) -> Result<T, MediaError> {
    tokio::time::timeout(CALL_TIMEOUT, future)
        .await
        .unwrap_or_else(|_| {
            Err(MediaError::Unavailable(
                "media session did not answer".into(),
            ))
        })
}

#[derive(Default)]
struct Memory {
    tracker: ActiveTracker,
    selected: Option<String>,
    /// Artwork id to URL, oldest first. Filled by snapshots for every source.
    artwork: Vec<(String, String)>,
}

/// The active media sources seen in one read. Duplicate browser tabs are
/// already merged, and each merged source lists its other players as alternates.
struct PlayerSet {
    bus: Arc<dyn PlayerBus>,
    /// KWin is on the bus, so a YouTube video can be brought forward.
    kwin: bool,
    players: Vec<PlayerInfo>,
}

/// Pause before the backend tries the session bus again.
pub const RECONNECT_INTERVAL: Duration = Duration::from_secs(5);

/// The session bus connection, if one is held, and when the last attempt started.
#[derive(Default)]
struct Link {
    bus: Option<Arc<dyn PlayerBus>>,
    last_attempt: Option<tokio::time::Instant>,
}

pub struct LinuxMediaBackend {
    connector: Arc<dyn BusConnector>,
    audio: AudioControl,
    memory: Mutex<Memory>,
    link: Mutex<Link>,
    /// Held for a whole window press, so two presses never mix their keys.
    window_turn: tokio::sync::Mutex<()>,
    keys: Arc<dyn ChordPress>,
    logos: Logos,
}

/// The logo of a player's program, as a button would get it.
fn logo_of_player((entry, app): &LogoKey) -> Option<Vec<u8>> {
    let program = crate::programs::of_player(entry, app)?;
    crate::programs::logo::logo_of(&program).map(|logo| logo.png)
}

fn session_unavailable() -> MediaError {
    MediaError::Unavailable(SESSION_REASON.into())
}

impl LinuxMediaBackend {
    /// A backend on the user's session bus. Nothing connects until the first
    /// snapshot or control needs the bus.
    pub fn session(input: InputController) -> Self {
        let audio = AudioControl::new(
            Arc::new(ProcessRunner),
            Arc::new(ControllerKeys(input.clone())),
        );
        Self::new(Arc::new(SessionBusConnector), audio, Arc::new(input))
            .with_logos(Arc::new(logo_of_player))
    }

    /// Where the sources' logos come from; without this they have none.
    pub fn with_logos(mut self, lookup: LogoLookup) -> Self {
        self.logos = Logos::new(lookup);
        self
    }

    pub fn new(
        connector: Arc<dyn BusConnector>,
        audio: AudioControl,
        keys: Arc<dyn ChordPress>,
    ) -> Self {
        Self {
            connector,
            audio,
            memory: Mutex::new(Memory::default()),
            link: Mutex::new(Link::default()),
            window_turn: tokio::sync::Mutex::new(()),
            keys,
            logos: Logos::default(),
        }
    }

    /// The live bus. When none is held, connects at most once per
    /// `RECONNECT_INTERVAL` and returns `None` while the bus is down.
    async fn bus(&self) -> Option<Arc<dyn PlayerBus>> {
        {
            let mut link = lock(&self.link);
            if let Some(bus) = &link.bus {
                return Some(Arc::clone(bus));
            }
            if link
                .last_attempt
                .is_some_and(|at| at.elapsed() < RECONNECT_INTERVAL)
            {
                return None;
            }
            link.last_attempt = Some(tokio::time::Instant::now());
        }
        match self.connector.connect().await {
            Ok(bus) => {
                lock(&self.link).bus = Some(Arc::clone(&bus));
                Some(bus)
            }
            Err(error) => {
                tracing::debug!("media session bus unavailable: {error}");
                None
            }
        }
    }

    /// Drops the held bus after it stopped answering, so a later call reconnects.
    fn forget_bus(&self) {
        lock(&self.link).bus = None;
    }

    /// The bus and every name on it. A failed listing means the bus is gone.
    async fn bus_names(&self) -> Result<(Arc<dyn PlayerBus>, Vec<String>), MediaError> {
        let bus = self.bus().await.ok_or_else(session_unavailable)?;
        match bounded(bus.list_names()).await {
            Ok(names) => Ok((bus, names)),
            Err(error) => {
                self.forget_bus();
                Err(error)
            }
        }
    }

    async fn read_players(&self) -> Result<PlayerSet, MediaError> {
        let (bus, mut names) = self.bus_names().await?;
        let kwin = names.iter().any(|name| name == kwin::KWIN_SERVICE);
        names.retain(|name| is_player_bus_name(name));
        names.sort();
        let reads = names.iter().map(|name| read_player(bus.as_ref(), name));
        let active: Vec<PlayerInfo> = join_all(reads)
            .await
            .into_iter()
            .flatten()
            .filter(|player| is_active_source(player.state, &player.title, &player.artist))
            .collect();
        Ok(PlayerSet {
            bus,
            kwin,
            players: merge_duplicate_sources(active),
        })
    }

    fn active_index(&self, players: &[PlayerInfo]) -> Option<usize> {
        let memory = lock(&self.memory);
        memory
            .tracker
            .choose_active(players, memory.selected.as_deref())
    }

    /// Selects the source that owns this player, merged or not. The selection
    /// is kept as the source's own (primary) bus name.
    async fn select_player(&self, player_id: &str) -> Result<(), MediaError> {
        if !is_player_bus_name(player_id) {
            return Err(MediaError::NotFound);
        }
        let set = self.read_players().await?;
        let source = set
            .players
            .iter()
            .find(|player| {
                player.bus_name == player_id
                    || player
                        .alternates
                        .iter()
                        .any(|alt| alt.bus_name == player_id)
            })
            .ok_or(MediaError::NotFound)?;
        lock(&self.memory).selected = Some(source.bus_name.clone());
        Ok(())
    }
}

/// Both interfaces are read in parallel, so one player costs at most one bound.
async fn read_player(bus: &dyn PlayerBus, bus_name: &str) -> Option<PlayerInfo> {
    let (player, root) = tokio::join!(
        bounded(bus.get_all(bus_name, PLAYER_IFACE)),
        bounded(bus.get_all(bus_name, ROOT_IFACE)),
    );
    let player = player.ok()?;
    let root = root.unwrap_or_default();
    Some(parse_player(bus_name, &root, &player))
}

impl LinuxMediaBackend {
    async fn player_control(&self, command: &MediaCommand) -> Result<(), MediaError> {
        let set = self.read_players().await?;
        let index = self
            .active_index(&set.players)
            .ok_or(MediaError::NotFound)?;
        let source = &set.players[index];
        let (member, call) = match plan_on_group(command, source) {
            Ok(plan) => plan,
            Err(error) => {
                return if set.kwin
                    && kwin::offers_window_keys(source)
                    && kwin::video_key(command).is_some()
                {
                    self.press_video_key(&set, source, command).await
                } else {
                    Err(error)
                };
            }
        };
        let bus_name = member.bus_name.as_str();
        match call {
            PlayerCall::Method(method) => {
                bounded(set.bus.call(bus_name, PLAYER_IFACE, method, CallArgs::None)).await
            }
            PlayerCall::Seek(offset_us) => {
                bounded(
                    set.bus
                        .call(bus_name, PLAYER_IFACE, "Seek", CallArgs::Offset(offset_us)),
                )
                .await
            }
            PlayerCall::SetPosition {
                track_id,
                position_us,
            } => {
                bounded(set.bus.call(
                    bus_name,
                    PLAYER_IFACE,
                    "SetPosition",
                    CallArgs::SetPosition {
                        track_id,
                        position_us,
                    },
                ))
                .await
            }
            PlayerCall::SeekToAbsolute(target_us) => {
                let current = bounded(set.bus.get(bus_name, PLAYER_IFACE, "Position"))
                    .await?
                    .as_i64()
                    .unwrap_or(0);
                bounded(set.bus.call(
                    bus_name,
                    PLAYER_IFACE,
                    "Seek",
                    CallArgs::Offset(target_us.saturating_sub(current)),
                ))
                .await
            }
            PlayerCall::SetProperty { name, value } => {
                bounded(set.bus.set(bus_name, PLAYER_IFACE, name, value)).await
            }
        }
    }

    /// Previous or next for a YouTube video: bring its window to the front, then
    /// send the key. The key goes to whatever window has focus, so the order matters.
    async fn press_video_key(
        &self,
        set: &PlayerSet,
        source: &PlayerInfo,
        command: &MediaCommand,
    ) -> Result<(), MediaError> {
        let Some((modifiers, key)) = kwin::video_key(command) else {
            return Err(MediaError::Unsupported);
        };
        let _turn = self.window_turn.lock().await;
        let window = video_window(set, source).await?;
        bounded(set.bus.run_window(&window)).await?;
        tokio::time::sleep(kwin::SETTLE).await;
        let keys = Arc::clone(&self.keys);
        let pressed = tokio::task::spawn_blocking(move || keys.press_chord(modifiers, key));
        match tokio::time::timeout(CALL_TIMEOUT, pressed).await {
            Ok(Ok(Ok(()))) => Ok(()),
            _ => Err(MediaError::Unavailable("the key could not be sent".into())),
        }
    }
}

fn no_video_window() -> MediaError {
    MediaError::Unavailable("the video's browser window is not open".into())
}

/// The id of the source's YouTube window. When none is open and a member can
/// raise, the browser is asked to raise, and the window is looked for again.
/// Last, the only YouTube window is taken: just after a press the window and
/// the player can name different videos.
async fn video_window(set: &PlayerSet, source: &PlayerInfo) -> Result<String, MediaError> {
    let title = tab_title(&source.title);
    if let Some(id) = find_video_window(set, &title).await? {
        return Ok(id);
    }
    let raiser = std::iter::once(source)
        .chain(source.alternates.iter())
        .find(|member| member.caps.can_raise)
        .ok_or_else(no_video_window)?;
    bounded(
        set.bus
            .call(&raiser.bus_name, ROOT_IFACE, "Raise", CallArgs::None),
    )
    .await?;
    for _ in 0..kwin::RAISE_POLLS {
        tokio::time::sleep(kwin::RAISE_POLL).await;
        if let Some(id) = find_video_window(set, &title).await? {
            return Ok(id);
        }
    }
    // only after the raise is the video's tab sure to be the open one
    only_youtube_window(set).await?.ok_or_else(no_video_window)
}

/// The first window that is this video's and belongs to a browser.
async fn find_video_window(set: &PlayerSet, title: &str) -> Result<Option<String>, MediaError> {
    let matches = bounded(set.bus.match_windows(title)).await?;
    for window in matches {
        if kwin::is_video_window(&window.title, title) && is_browser_window(set, &window).await {
            return Ok(Some(window.id));
        }
    }
    Ok(None)
}

/// The browser window with a YouTube title, if there is exactly one.
async fn only_youtube_window(set: &PlayerSet) -> Result<Option<String>, MediaError> {
    let matches = bounded(set.bus.match_windows("YouTube")).await?;
    let mut only: Option<String> = None;
    for window in matches {
        if kwin::is_youtube_window(&window.title) && is_browser_window(set, &window).await {
            // a second window means no guess; the same one listed again does not count
            if only.as_ref().is_some_and(|id| *id != window.id) {
                return Ok(None);
            }
            only = Some(window.id);
        }
    }
    Ok(only)
}

/// Whether a matched window is a browser's. A window that cannot be asked
/// about is not taken.
async fn is_browser_window(set: &PlayerSet, window: &WindowMatch) -> bool {
    let Some(uuid) = kwin::window_uuid(&window.id) else {
        return false;
    };
    bounded(set.bus.window_class(uuid))
        .await
        .is_ok_and(|class| kwin::is_browser_class(&class))
}

#[async_trait]
impl MediaBackend for LinuxMediaBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
        self.snapshot_read(false).await
    }

    async fn snapshot_now(&self) -> MediaSnapshotData {
        self.snapshot_read(true).await
    }

    async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
        match command {
            MediaCommand::SetVolume(volume) => self.audio.set_volume(volume).await,
            MediaCommand::SetMute(muted) => self.audio.set_mute(muted).await,
            MediaCommand::SelectPlayer(player_id) => self.select_player(&player_id).await,
            other => self.player_control(&other).await,
        }
    }

    async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError> {
        if let Some(logo) = self.logos.get(artwork_id) {
            return Ok(logo);
        }
        let url = lock(&self.memory)
            .artwork
            .iter()
            .find(|(known, _)| known == artwork_id)
            .map(|(_, url)| url.clone())
            .ok_or(MediaError::NotFound)?;
        load_artwork_url(&url).await
    }
}

impl LinuxMediaBackend {
    /// The snapshot; `fresh` reads the PC's volume and mute now rather than from the short cache.
    async fn snapshot_read(&self, fresh: bool) -> MediaSnapshotData {
        let set = match self.read_players().await {
            Ok(set) => set,
            Err(_) => return MediaSnapshotData::unavailable(SESSION_REASON),
        };
        let active = {
            let mut guard = lock(&self.memory);
            let memory = &mut *guard;
            memory.tracker.observe(&set.players);
            let selection_gone = memory.selected.as_ref().is_some_and(|selected| {
                !set.players
                    .iter()
                    .any(|player| player.bus_name == *selected)
            });
            if selection_gone {
                memory.selected = None;
            }
            let active = memory
                .tracker
                .choose_active(&set.players, memory.selected.as_deref());
            for index in source_places(set.players.len(), active) {
                if let Some((id, url)) = artwork_source(&set.players[index]) {
                    remember_artwork(&mut memory.artwork, &id, &url);
                }
            }
            active
        };

        // Side by side, each with its own bound: a slow player adds nothing to the others.
        let places = source_places(set.players.len(), active);
        let reads = places.iter().map(|&index| {
            let bus_name = &set.players[index].bus_name;
            bounded(set.bus.get(bus_name, PLAYER_IFACE, "Position"))
        });
        let mut positions = vec![None; set.players.len()];
        for (&index, value) in places.iter().zip(join_all(reads).await) {
            positions[index] = value.ok().and_then(|value| value.as_i64());
        }
        let audio = if fresh {
            self.audio.read_fresh().await
        } else {
            self.audio.read().await
        };
        let mut data = build_snapshot(SnapshotInput {
            players: &set.players,
            active,
            positions_us: &positions,
            window_keys: set.kwin,
            volume: audio.volume,
            muted: audio.muted,
            now_ms: now_ms(),
        });
        for (source, &index) in data.sources.iter_mut().zip(&places) {
            source.logo_id = self.logos.id(program_of(&set.players[index]));
        }
        data
    }
}

fn remember_artwork(entries: &mut Vec<(String, String)>, id: &str, url: &str) {
    entries.retain(|(known, _)| known != id);
    entries.push((id.to_string(), url.to_string()));
    while entries.len() > ARTWORK_MEMORY {
        entries.remove(0);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::input::InputError;
    use crate::media::SESSION_REASON;
    use crate::media::kwin::{ChordPress, KWIN_SERVICE, KWinBus, KWinWindow, WindowMatch};
    use crate::media::mock::solid_png;
    use crate::media::volume::test_support::{FakeRunner, RecordingKeys};
    use deck_protocol::{Modifier, PlaybackState, RepeatMode};

    const SPOTIFY: &str = "org.mpris.MediaPlayer2.spotify";
    const FIREFOX: &str = "org.mpris.MediaPlayer2.firefox.instance123";
    const CHROMIUM: &str = "org.mpris.MediaPlayer2.chromium.instance456";

    #[derive(Default)]
    struct FakeState {
        names: Vec<String>,
        fail_list: bool,
        hang_list: bool,
        players: HashMap<String, PropMap>,
        roots: HashMap<String, PropMap>,
        positions: HashMap<String, i64>,
        hanging: HashSet<String>,
        /// These answer everything but their position.
        hang_position: HashSet<String>,
        /// When set, method calls never answer.
        hang_calls: bool,
        calls: Vec<String>,
        sets: Vec<String>,
        /// KWin's windows and each window's `resourceClass`.
        windows: Vec<(WindowMatch, String)>,
        /// Match finds nothing until a `Raise` was called.
        hidden_until_raise: bool,
        raised: bool,
        fail_run: bool,
    }

    /// In-memory bus. Calls for a player in `hanging` never answer.
    #[derive(Default)]
    struct FakeBus {
        state: Mutex<FakeState>,
    }

    impl FakeBus {
        fn add(&self, bus_name: &str, status: &str, title: &str) {
            let mut state = lock(&self.state);
            state.names.push(bus_name.to_string());
            state
                .players
                .insert(bus_name.to_string(), player_props(status, title));
            let mut root = PropMap::new();
            root.insert(
                "Identity".into(),
                PropValue::String(super::super::mpris::fallback_name(bus_name)),
            );
            state.roots.insert(bus_name.to_string(), root);
            state.positions.insert(bus_name.to_string(), 10_000_000);
        }

        fn remove(&self, bus_name: &str) {
            let mut state = lock(&self.state);
            state.names.retain(|name| name != bus_name);
            state.players.remove(bus_name);
        }

        fn set_metadata(&self, bus_name: &str, key: &str, value: PropValue) {
            let mut state = lock(&self.state);
            let props = state.players.get_mut(bus_name).expect("player exists");
            let PropValue::Map(metadata) = props.get_mut("Metadata").expect("metadata") else {
                panic!("metadata is a map");
            };
            metadata.insert(key.into(), value);
        }

        fn set_identity(&self, bus_name: &str, identity: &str) {
            let mut state = lock(&self.state);
            let root = state.roots.get_mut(bus_name).expect("player exists");
            root.insert("Identity".into(), PropValue::String(identity.into()));
        }

        fn set_capability(&self, bus_name: &str, key: &str, value: bool) {
            let mut state = lock(&self.state);
            let props = state.players.get_mut(bus_name).expect("player exists");
            props.insert(key.into(), PropValue::Bool(value));
        }

        fn calls(&self) -> Vec<String> {
            lock(&self.state).calls.clone()
        }

        fn sets(&self) -> Vec<String> {
            lock(&self.state).sets.clone()
        }
    }

    fn player_props(status: &str, title: &str) -> PropMap {
        let mut metadata = PropMap::new();
        metadata.insert("xesam:title".into(), PropValue::String(title.into()));
        metadata.insert(
            "mpris:trackid".into(),
            PropValue::ObjectPath("/org/mpris/MediaPlayer2/track/1".into()),
        );
        metadata.insert("mpris:length".into(), PropValue::I64(200_000_000));
        let mut props = PropMap::new();
        props.insert("PlaybackStatus".into(), PropValue::String(status.into()));
        props.insert("Metadata".into(), PropValue::Map(metadata));
        // a player that publishes these can shuffle and repeat
        props.insert("Shuffle".into(), PropValue::Bool(false));
        props.insert("LoopStatus".into(), PropValue::String("None".into()));
        for can in [
            "CanControl",
            "CanPlay",
            "CanPause",
            "CanSeek",
            "CanGoNext",
            "CanGoPrevious",
        ] {
            props.insert(can.into(), PropValue::Bool(true));
        }
        props
    }

    #[async_trait]
    impl PlayerBus for FakeBus {
        async fn list_names(&self) -> Result<Vec<String>, MediaError> {
            let (hang, fail, names) = {
                let state = lock(&self.state);
                (state.hang_list, state.fail_list, state.names.clone())
            };
            if hang {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
            if fail {
                return Err(MediaError::Unavailable("no bus".into()));
            }
            Ok(names)
        }

        async fn get_all(&self, bus_name: &str, interface: &str) -> Result<PropMap, MediaError> {
            self.wait_if_hanging(bus_name).await;
            let state = lock(&self.state);
            let source = if interface == PLAYER_IFACE {
                &state.players
            } else {
                &state.roots
            };
            source
                .get(bus_name)
                .cloned()
                .ok_or_else(|| MediaError::Unavailable("no such player".into()))
        }

        async fn get(
            &self,
            bus_name: &str,
            _interface: &str,
            _property: &str,
        ) -> Result<PropValue, MediaError> {
            self.wait_if_hanging(bus_name).await;
            if lock(&self.state).hang_position.contains(bus_name) {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
            lock(&self.state)
                .positions
                .get(bus_name)
                .map(|position| PropValue::I64(*position))
                .ok_or_else(|| MediaError::Unavailable("no position".into()))
        }

        async fn set(
            &self,
            bus_name: &str,
            _interface: &str,
            property: &str,
            value: PropValue,
        ) -> Result<(), MediaError> {
            lock(&self.state)
                .sets
                .push(format!("{bus_name} {property}={value:?}"));
            Ok(())
        }

        async fn call(
            &self,
            bus_name: &str,
            _interface: &str,
            method: &str,
            args: CallArgs,
        ) -> Result<(), MediaError> {
            self.wait_if_hanging(bus_name).await;
            if lock(&self.state).hang_calls {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
            let mut state = lock(&self.state);
            if method == "Raise" {
                state.raised = true;
            }
            state.calls.push(format!("{bus_name} {method} {args:?}"));
            Ok(())
        }
    }

    impl FakeBus {
        async fn wait_if_hanging(&self, bus_name: &str) {
            let hanging = lock(&self.state).hanging.contains(bus_name);
            if hanging {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        }
    }

    /// Connector that hands out a shared fake bus while `reachable` is set.
    /// Every connect attempt is counted.
    struct FakeConnector {
        bus: Arc<FakeBus>,
        state: Mutex<ConnectState>,
    }

    struct ConnectState {
        reachable: bool,
        attempts: u32,
    }

    impl FakeConnector {
        fn new(bus: Arc<FakeBus>, reachable: bool) -> Arc<Self> {
            Arc::new(Self {
                bus,
                state: Mutex::new(ConnectState {
                    reachable,
                    attempts: 0,
                }),
            })
        }

        fn set_reachable(&self, reachable: bool) {
            lock(&self.state).reachable = reachable;
        }

        fn attempts(&self) -> u32 {
            lock(&self.state).attempts
        }
    }

    #[async_trait]
    impl BusConnector for FakeConnector {
        async fn connect(&self) -> Result<Arc<dyn PlayerBus>, MediaError> {
            let mut state = lock(&self.state);
            state.attempts += 1;
            if !state.reachable {
                return Err(MediaError::Unavailable("no session bus".into()));
            }
            let bus: Arc<dyn PlayerBus> = self.bus.clone();
            Ok(bus)
        }
    }

    fn backend(bus: Arc<FakeBus>, runner: Arc<FakeRunner>) -> LinuxMediaBackend {
        let audio = AudioControl::new(runner, Arc::new(RecordingKeys::default()));
        let keys = Arc::new(FakeChords {
            bus: Arc::clone(&bus),
        });
        LinuxMediaBackend::new(FakeConnector::new(bus, true), audio, keys)
    }

    fn silent_audio() -> Arc<FakeRunner> {
        Arc::new(FakeRunner::default())
    }

    #[tokio::test]
    async fn an_empty_bus_is_available_with_no_players() {
        let bus = Arc::new(FakeBus::default());
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.available);
        assert!(snapshot.players.is_empty());
        assert_eq!(snapshot.title, "");
    }

    #[tokio::test]
    async fn an_idle_browser_entry_is_not_listed_or_made_active() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Stopped", "");
        bus.add(SPOTIFY, "Playing", "Sample Song");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.available);
        assert_eq!(snapshot.players.len(), 1);
        assert_eq!(snapshot.players[0].id, SPOTIFY);
        assert_eq!(snapshot.active_player_id, SPOTIFY);
        assert_eq!(snapshot.title, "Sample Song");
    }

    #[tokio::test]
    async fn with_only_idle_entries_the_snapshot_is_available_and_empty() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Stopped", "");
        bus.add(FIREFOX, "Stopped", "");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.available);
        assert!(snapshot.unavailable_reason.is_empty());
        assert!(snapshot.players.is_empty());
        assert!(snapshot.active_player_id.is_empty());
        assert!(snapshot.title.is_empty());
        assert!(!snapshot.can_control);
    }

    #[tokio::test]
    async fn a_paused_player_with_a_title_stays_listed() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Paused", "Sample Show");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert_eq!(snapshot.players.len(), 1);
        assert_eq!(snapshot.players[0].state, PlaybackState::Paused);
        assert_eq!(snapshot.active_player_id, CHROMIUM);
    }

    const PLASMA: &str = "org.mpris.MediaPlayer2.plasma-browser-integration";

    /// One YouTube tab as KDE reports it: Chromium's own player
    /// plus the plasma browser integration, which carries the kde:pid.
    fn youtube_tab(bus: &FakeBus, chromium_state: &str, plasma_state: &str) {
        bus.add(
            CHROMIUM,
            chromium_state,
            "(3524) My First Ever GTA VI Speedrun - YouTube",
        );
        bus.set_identity(CHROMIUM, "Chrome");
        bus.add(PLASMA, plasma_state, "My First Ever GTA VI Speedrun");
        bus.set_metadata(
            PLASMA,
            "xesam:artist",
            PropValue::String("DarkViperAU".into()),
        );
        bus.set_metadata(
            PLASMA,
            "xesam:url",
            PropValue::String("https://www.youtube.com/watch?v=abc".into()),
        );
        bus.set_metadata(PLASMA, "kde:pid", PropValue::I64(456));
    }

    #[tokio::test]
    async fn one_youtube_tab_is_one_source_named_by_its_site() {
        let bus = Arc::new(FakeBus::default());
        youtube_tab(&bus, "Playing", "Playing");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert_eq!(snapshot.players.len(), 1);
        assert_eq!(snapshot.players[0].name, "YouTube");
        assert_eq!(snapshot.players[0].id, PLASMA);
        assert_eq!(snapshot.active_player_id, PLASMA);
        assert_eq!(snapshot.title, "My First Ever GTA VI Speedrun");
        assert_eq!(snapshot.artist, "DarkViperAU");
        let source = &snapshot.sources[0];
        assert_eq!(
            (source.name.as_str(), source.app.as_str()),
            ("YouTube", "Chrome")
        );
    }

    #[tokio::test]
    async fn a_control_on_the_merged_tab_reaches_the_player_that_accepts_it() {
        let bus = Arc::new(FakeBus::default());
        youtube_tab(&bus, "Playing", "Playing");
        bus.set_capability(PLASMA, "CanPause", false);
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend.snapshot().await;
        backend.control(MediaCommand::Pause).await.expect("pause");
        let calls = bus.calls();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].starts_with(CHROMIUM), "got {calls:?}");
    }

    #[tokio::test]
    async fn a_stopped_tab_with_a_title_is_not_a_source() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Stopped", "Old video - YouTube");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.available);
        assert!(snapshot.players.is_empty());
        assert!(snapshot.active_player_id.is_empty());
        assert!(!snapshot.can_control);
    }

    #[tokio::test]
    async fn a_paused_source_without_a_title_is_not_a_source() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Paused", "");
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.players.is_empty());
        assert!(snapshot.title.is_empty());
    }

    #[tokio::test]
    async fn a_selection_on_an_alternate_player_selects_its_source() {
        let bus = Arc::new(FakeBus::default());
        youtube_tab(&bus, "Playing", "Playing");
        let backend = backend(bus, silent_audio());
        backend
            .control(MediaCommand::SelectPlayer(CHROMIUM.into()))
            .await
            .expect("the chromium member belongs to the source");
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.active_player_id, PLASMA);
    }

    #[tokio::test]
    async fn a_failing_bus_reports_the_session_reason() {
        let bus = Arc::new(FakeBus::default());
        lock(&bus.state).fail_list = true;
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(!snapshot.available);
        assert_eq!(snapshot.unavailable_reason, SESSION_REASON);
    }

    #[tokio::test(start_paused = true)]
    async fn a_bus_that_never_answers_reports_the_session_reason_in_time() {
        let bus = Arc::new(FakeBus::default());
        lock(&bus.state).hang_list = true;
        let started = tokio::time::Instant::now();
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(!snapshot.available);
        assert!(started.elapsed() <= CALL_TIMEOUT + Duration::from_millis(10));
    }

    #[tokio::test]
    async fn the_playing_player_is_active_with_its_position_and_artwork() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Sample Song");
        bus.add(CHROMIUM, "Paused", "Sample Show");
        lock(&bus.state)
            .positions
            .insert(SPOTIFY.into(), 42_000_000);
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert_eq!(snapshot.active_player_id, SPOTIFY);
        assert_eq!(snapshot.title, "Sample Song");
        assert_eq!(snapshot.position_ms, 42_000);
        assert_eq!(snapshot.state, PlaybackState::Playing);
        assert_eq!(snapshot.players.len(), 2);
        assert_eq!(snapshot.players[0].name, "Chromium");
    }

    #[tokio::test]
    async fn every_source_has_its_position_and_the_active_one_fills_the_top_fields() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(FIREFOX, "Paused", "Video");
        lock(&bus.state)
            .positions
            .insert(FIREFOX.into(), 70_000_000);
        bus.set_capability(FIREFOX, "CanGoNext", false);
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        let ids: Vec<&str> = snapshot.sources.iter().map(|s| s.id.as_str()).collect();
        let players: Vec<&str> = snapshot.players.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, players);
        let [video, song] = &snapshot.sources[..] else {
            panic!("two sources");
        };
        assert_eq!((video.title.as_str(), video.position_ms), ("Video", 70_000));
        assert_eq!(video.state(), PlaybackState::Paused);
        assert!(!video.can_next && video.can_previous);
        assert_eq!(snapshot.active_player_id, song.id);
        assert_eq!(
            (&snapshot.title, snapshot.position_ms, snapshot.can_next),
            (&song.title, song.position_ms, song.can_next)
        );
        assert_eq!(video.logo_id, "", "without a lookup there is no logo");
    }

    #[tokio::test(start_paused = true)]
    async fn slow_positions_are_read_side_by_side() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(FIREFOX, "Paused", "Video");
        bus.add(CHROMIUM, "Paused", "Show");
        lock(&bus.state)
            .hang_position
            .extend([FIREFOX.to_string(), CHROMIUM.to_string()]);
        let started = tokio::time::Instant::now();
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(started.elapsed() <= CALL_TIMEOUT + Duration::from_millis(10));
        assert_eq!(snapshot.sources.len(), 3);
        assert_eq!(snapshot.position_ms, 10_000);
    }

    #[tokio::test]
    async fn the_cover_of_a_source_that_is_not_active_is_served_too() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("cover.png");
        std::fs::write(&path, solid_png(8, 8, [1, 2, 3])).expect("write png");
        let url = url::Url::from_file_path(&path).expect("file url");
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(FIREFOX, "Paused", "Video");
        bus.set_metadata(FIREFOX, "mpris:artUrl", PropValue::String(url.to_string()));
        let backend = backend(bus, silent_audio());
        let snapshot = backend.snapshot().await;
        let cover = &snapshot.sources[0].artwork_id;
        assert!(backend.artwork(cover).await.is_ok());
    }

    #[tokio::test]
    async fn a_logo_comes_with_a_later_snapshot_and_is_served() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        lock(&bus.state)
            .roots
            .get_mut(SPOTIFY)
            .expect("root")
            .insert("DesktopEntry".into(), PropValue::String("spotify".into()));
        let backend = backend(bus, silent_audio()).with_logos(Arc::new(|key: &LogoKey| {
            (*key == ("spotify".to_string(), "spotify".to_string())).then(|| b"logo".to_vec())
        }));
        let mut id = String::new();
        for _ in 0..200 {
            id = backend.snapshot().await.sources[0].logo_id.clone();
            if !id.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let logo = backend.artwork(&id).await.expect("logo");
        assert_eq!(logo.data, b"logo");
    }

    #[tokio::test]
    async fn a_selected_paused_player_stays_active_when_another_starts() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Paused", "Song");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend
            .control(MediaCommand::SelectPlayer(SPOTIFY.into()))
            .await
            .expect("select");
        backend.snapshot().await;
        bus.add(FIREFOX, "Playing", "Video");
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.active_player_id, SPOTIFY);
        assert_eq!(snapshot.state, PlaybackState::Paused);
        assert!(bus.calls().is_empty(), "nothing is paused or started");
    }

    #[tokio::test(start_paused = true)]
    async fn a_hung_player_does_not_block_the_others() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(FIREFOX, "Paused", "Video");
        lock(&bus.state).hanging.insert(FIREFOX.into());
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.available);
        assert_eq!(snapshot.active_player_id, SPOTIFY);
        assert_eq!(snapshot.players.len(), 1, "the hung player is left out");
    }

    #[tokio::test]
    async fn artwork_from_a_file_url_is_served_by_id() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("cover.png");
        std::fs::write(&path, solid_png(8, 8, [1, 2, 3])).expect("write png");
        let url = url::Url::from_file_path(&path)
            .expect("file url")
            .to_string();

        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.set_metadata(SPOTIFY, "mpris:artUrl", PropValue::String(url.clone()));
        let backend = backend(bus, silent_audio());
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.artwork_id, super::super::artwork::artwork_id(&url));
        let artwork = backend
            .artwork(&snapshot.artwork_id)
            .await
            .expect("artwork");
        assert_eq!(artwork.mime_type, "image/png");
        assert_eq!(
            backend.artwork("0000000000000000").await,
            Err(MediaError::NotFound)
        );
    }

    #[tokio::test]
    async fn an_unsupported_artwork_scheme_is_not_offered() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.set_metadata(
            SPOTIFY,
            "mpris:artUrl",
            PropValue::String("data:image/png;base64,AAAA".into()),
        );
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert_eq!(snapshot.artwork_id, "");
    }

    #[tokio::test]
    async fn next_goes_to_the_active_player() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let backend = backend(bus.clone(), silent_audio());
        backend.control(MediaCommand::Next).await.expect("next");
        assert_eq!(
            bus.calls(),
            vec![format!("{SPOTIFY} Next {:?}", CallArgs::None)]
        );
    }

    #[tokio::test]
    async fn a_disallowed_action_is_refused_before_any_bus_call() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Playing", "Show");
        bus.set_capability(CHROMIUM, "CanGoNext", false);
        let backend = backend(bus.clone(), silent_audio());
        assert_eq!(
            backend.control(MediaCommand::Next).await,
            Err(MediaError::Unsupported)
        );
        assert!(bus.calls().is_empty());
    }

    #[tokio::test]
    async fn control_with_no_players_is_not_found() {
        let backend = backend(Arc::new(FakeBus::default()), silent_audio());
        assert_eq!(
            backend.control(MediaCommand::Play).await,
            Err(MediaError::NotFound)
        );
    }

    #[tokio::test]
    async fn select_player_changes_the_active_player_until_it_disappears() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(CHROMIUM, "Paused", "Show");
        let backend = backend(bus.clone(), silent_audio());
        backend
            .control(MediaCommand::SelectPlayer(CHROMIUM.into()))
            .await
            .expect("select");
        assert_eq!(backend.snapshot().await.active_player_id, CHROMIUM);

        bus.remove(CHROMIUM);
        let snapshot = backend.snapshot().await;
        assert_eq!(
            snapshot.active_player_id, SPOTIFY,
            "the selection is cleared and the playing player wins"
        );
    }

    #[tokio::test]
    async fn selecting_an_unknown_or_proxy_name_is_not_found() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let backend = backend(bus, silent_audio());
        for id in [
            "org.mpris.MediaPlayer2.nobody",
            "org.mpris.MediaPlayer2.playerctld",
            "org.freedesktop.DBus",
        ] {
            assert_eq!(
                backend.control(MediaCommand::SelectPlayer(id.into())).await,
                Err(MediaError::NotFound),
                "{id}"
            );
        }
    }

    #[tokio::test]
    async fn seek_without_a_track_id_reads_position_then_seeks_the_difference() {
        let bus = Arc::new(FakeBus::default());
        bus.add(CHROMIUM, "Playing", "Show");
        bus.set_metadata(
            CHROMIUM,
            "mpris:trackid",
            PropValue::ObjectPath(NO_TRACK_PATH.into()),
        );
        let backend = backend(bus.clone(), silent_audio());
        backend
            .control(MediaCommand::SeekTo {
                position_ms: 30_000,
            })
            .await
            .expect("seek");
        assert_eq!(
            bus.calls(),
            vec![format!(
                "{CHROMIUM} Seek {:?}",
                CallArgs::Offset(20_000_000)
            )]
        );
    }

    #[tokio::test]
    async fn seek_with_a_track_id_uses_set_position() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let backend = backend(bus.clone(), silent_audio());
        backend
            .control(MediaCommand::SeekTo {
                position_ms: 90_000,
            })
            .await
            .expect("seek");
        assert_eq!(
            bus.calls(),
            vec![format!(
                "{SPOTIFY} SetPosition {:?}",
                CallArgs::SetPosition {
                    track_id: "/org/mpris/MediaPlayer2/track/1".into(),
                    position_us: 90_000_000,
                }
            )]
        );
    }

    #[tokio::test]
    async fn shuffle_and_repeat_write_the_player_properties() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let backend = backend(bus.clone(), silent_audio());
        backend
            .control(MediaCommand::SetShuffle(true))
            .await
            .expect("shuffle");
        backend
            .control(MediaCommand::SetRepeat(RepeatMode::Track))
            .await
            .expect("repeat");
        assert_eq!(
            bus.sets(),
            vec![
                format!("{SPOTIFY} Shuffle={:?}", PropValue::Bool(true)),
                format!(
                    "{SPOTIFY} LoopStatus={:?}",
                    PropValue::String("Track".into())
                ),
            ]
        );
    }

    #[tokio::test]
    async fn volume_is_read_from_wpctl_and_set_through_it() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let runner = Arc::new(FakeRunner::default());
        runner.answer("wpctl get-volume", Ok("Volume: 0.45 [MUTED]\n"));
        runner.answer("wpctl set-volume", Ok(""));
        let backend = backend(bus, runner.clone());
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.volume, Some(0.45));
        assert_eq!(snapshot.muted, Some(true));
        backend
            .control(MediaCommand::SetVolume(0.3))
            .await
            .expect("set volume");
        assert_eq!(
            runner.calls().last().map(String::as_str),
            Some("wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.30")
        );
    }

    #[tokio::test]
    async fn mute_falls_back_to_the_media_key_without_tools() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let keys = Arc::new(RecordingKeys::default());
        let audio = AudioControl::new(silent_audio(), keys.clone());
        let backend =
            LinuxMediaBackend::new(FakeConnector::new(bus, true), audio, Arc::new(NoKeys));
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.volume, None, "unknown volume is absent");
        assert_eq!(snapshot.muted, None);
        backend
            .control(MediaCommand::SetMute(true))
            .await
            .expect("mute");
        assert_eq!(
            keys.pressed.lock().unwrap().clone(),
            vec!["mute".to_string()]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_hanging_volume_tool_does_not_stall_the_snapshot() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let runner = Arc::new(FakeRunner {
            hang: true,
            ..FakeRunner::default()
        });
        let started = tokio::time::Instant::now();
        let snapshot = backend(bus, runner).snapshot().await;
        assert!(snapshot.available);
        assert_eq!(snapshot.volume, None);
        assert!(started.elapsed() <= CALL_TIMEOUT * 2 + Duration::from_millis(10));
    }

    #[tokio::test(start_paused = true)]
    async fn a_control_that_never_answers_is_unavailable_within_the_bound() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        lock(&bus.state).hang_calls = true;
        let backend = backend(bus, silent_audio());
        let started = tokio::time::Instant::now();
        assert!(matches!(
            backend.control(MediaCommand::Next).await,
            Err(MediaError::Unavailable(_))
        ));
        assert!(started.elapsed() <= CALL_TIMEOUT + Duration::from_millis(10));
    }

    #[tokio::test(start_paused = true)]
    async fn a_player_that_hangs_on_properties_is_left_out_of_control() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        lock(&bus.state).hanging.insert(SPOTIFY.into());
        let backend = backend(bus, silent_audio());
        assert_eq!(
            backend.control(MediaCommand::Play).await,
            Err(MediaError::NotFound)
        );
    }

    #[test]
    fn remembered_artwork_is_capped_at_sixteen_and_keeps_the_newest() {
        let mut entries = Vec::new();
        for index in 0..ARTWORK_MEMORY + 4 {
            remember_artwork(
                &mut entries,
                &format!("id{index}"),
                &format!("file:///{index}"),
            );
        }
        assert_eq!(entries.len(), ARTWORK_MEMORY);
        assert_eq!(entries[0].0, "id4");
        assert_eq!(entries.last().map(|(id, _)| id.as_str()), Some("id19"));
    }

    #[test]
    fn dbus_values_convert_to_backend_values() {
        assert_eq!(
            to_prop(&Variant::from("text")),
            Some(PropValue::String("text".into()))
        );
        assert_eq!(to_prop(&Variant::from(true)), Some(PropValue::Bool(true)));
        assert_eq!(to_prop(&Variant::from(7_i64)), Some(PropValue::I64(7)));
        assert_eq!(
            to_prop(&Variant::from(vec!["a", "b"])),
            Some(PropValue::Strings(vec!["a".into(), "b".into()]))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_bus_that_is_down_at_start_is_reported_then_connected_later() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let connector = FakeConnector::new(bus, false);
        let audio = AudioControl::new(silent_audio(), Arc::new(RecordingKeys::default()));
        let backend = LinuxMediaBackend::new(connector.clone(), audio, Arc::new(NoKeys));

        let first = backend.snapshot().await;
        assert!(!first.available);
        assert_eq!(first.unavailable_reason, SESSION_REASON);
        assert_eq!(connector.attempts(), 1);

        connector.set_reachable(true);
        tokio::time::advance(RECONNECT_INTERVAL).await;
        let second = backend.snapshot().await;
        assert!(second.available);
        assert_eq!(second.title, "Song");
        assert_eq!(connector.attempts(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_bus_is_reported_and_reconnects_after_the_interval() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        let connector = FakeConnector::new(bus.clone(), true);
        let audio = AudioControl::new(silent_audio(), Arc::new(RecordingKeys::default()));
        let backend = LinuxMediaBackend::new(connector.clone(), audio, Arc::new(NoKeys));
        assert!(backend.snapshot().await.available);

        // The bus goes away: listing names fails and the held bus is dropped.
        lock(&bus.state).fail_list = true;
        connector.set_reachable(false);
        let dropped = backend.snapshot().await;
        assert!(!dropped.available);
        assert_eq!(dropped.unavailable_reason, SESSION_REASON);

        // The bus is back, but the retry waits for the interval.
        lock(&bus.state).fail_list = false;
        connector.set_reachable(true);
        assert!(!backend.snapshot().await.available);
        assert_eq!(connector.attempts(), 1);

        tokio::time::advance(RECONNECT_INTERVAL).await;
        let back = backend.snapshot().await;
        assert!(back.available);
        assert_eq!(back.title, "Song");
        assert_eq!(connector.attempts(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn bus_retries_are_at_most_one_every_five_seconds() {
        let bus = Arc::new(FakeBus::default());
        let connector = FakeConnector::new(bus, false);
        let audio = AudioControl::new(silent_audio(), Arc::new(RecordingKeys::default()));
        let backend = LinuxMediaBackend::new(connector.clone(), audio, Arc::new(NoKeys));

        // Snapshots at t = 0, 1, ..., 10 seconds. Attempts happen at 0, 5 and 10.
        for _ in 0..=10 {
            assert!(!backend.snapshot().await.available);
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(connector.attempts(), 3);
    }

    const NO_TRACK_PATH: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

    /// KWin's window service and its windows, as the press reads them.
    impl FakeBus {
        fn add_kwin(&self) {
            lock(&self.state).names.push(KWIN_SERVICE.to_string());
        }

        fn add_window(&self, id: &str, title: &str, class: &str) {
            lock(&self.state).windows.push((
                WindowMatch {
                    id: id.to_string(),
                    title: title.to_string(),
                },
                class.to_string(),
            ));
        }

        fn set_root(&self, bus_name: &str, key: &str, value: bool) {
            let mut state = lock(&self.state);
            let root = state.roots.get_mut(bus_name).expect("player exists");
            root.insert(key.into(), PropValue::Bool(value));
        }

        fn log(&self) -> Vec<String> {
            lock(&self.state).calls.clone()
        }
    }

    #[async_trait]
    impl KWinBus for FakeBus {
        async fn stacking(&self) -> Result<Vec<KWinWindow>, MediaError> {
            Err(MediaError::NotFound)
        }
        async fn front(&self) -> Result<Option<KWinWindow>, MediaError> {
            Err(MediaError::NotFound)
        }
        async fn put_back(&self, _: &str, _: &str, _: bool) -> Result<(), MediaError> {
            Err(MediaError::NotFound)
        }
        async fn match_windows(&self, query: &str) -> Result<Vec<WindowMatch>, MediaError> {
            let mut state = lock(&self.state);
            state.calls.push(format!("match {query}"));
            if state.hidden_until_raise && !state.raised {
                return Ok(Vec::new());
            }
            let wanted = query.to_ascii_lowercase();
            Ok(state
                .windows
                .iter()
                .filter(|(window, _)| window.title.to_ascii_lowercase().contains(&wanted))
                .map(|(window, _)| window.clone())
                .collect())
        }

        async fn run_window(&self, id: &str) -> Result<(), MediaError> {
            let mut state = lock(&self.state);
            state.calls.push(format!("run {id}"));
            if state.fail_run {
                return Err(MediaError::Unavailable("window run failed".into()));
            }
            Ok(())
        }

        async fn window_class(&self, uuid: &str) -> Result<String, MediaError> {
            let mut state = lock(&self.state);
            state.calls.push(format!("class {uuid}"));
            state
                .windows
                .iter()
                .find(|(window, _)| window.id == format!("0_{uuid}"))
                .map(|(_, class)| class.clone())
                .ok_or(MediaError::NotFound)
        }

        async fn window_pid(&self, _uuid: &str) -> Result<u32, MediaError> {
            Err(MediaError::NotFound)
        }
    }

    /// Records each chord in the bus log, so the order of calls is one list.
    struct FakeChords {
        bus: Arc<FakeBus>,
    }

    impl ChordPress for FakeChords {
        fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
            lock(&self.bus.state)
                .calls
                .push(format!("key {modifiers:?} {key}"));
            Ok(())
        }
    }

    struct NoKeys;

    impl ChordPress for NoKeys {
        fn press_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
            Ok(())
        }
    }

    const QUERY: &str = "my first ever gta vi speedrun";
    const BROWSER_WINDOW: &str = "My First Ever GTA VI Speedrun - YouTube - Google Chrome";
    const TERMINAL_WINDOW: &str = "My First Ever GTA VI Speedrun - YouTube - Konsole";

    /// A YouTube tab with KWin on the bus, and no native previous or next.
    fn kde_youtube(bus: &FakeBus) {
        youtube_tab(bus, "Playing", "Playing");
        bus.add_kwin();
        for name in [PLASMA, CHROMIUM] {
            bus.set_capability(name, "CanGoNext", false);
            bus.set_capability(name, "CanGoPrevious", false);
        }
    }

    fn youtube_url(bus: &FakeBus, url: &str) {
        bus.set_metadata(PLASMA, "xesam:url", PropValue::String(url.into()));
    }

    #[tokio::test]
    async fn a_youtube_video_with_kde_offers_previous_and_next() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(snapshot.can_previous && snapshot.can_next);
    }

    #[tokio::test]
    async fn without_kde_a_youtube_video_offers_no_previous_or_next() {
        let bus = Arc::new(FakeBus::default());
        youtube_tab(&bus, "Playing", "Playing");
        for name in [PLASMA, CHROMIUM] {
            bus.set_capability(name, "CanGoNext", false);
            bus.set_capability(name, "CanGoPrevious", false);
        }
        let snapshot = backend(bus, silent_audio()).snapshot().await;
        assert!(!snapshot.can_previous && !snapshot.can_next);
    }

    #[tokio::test]
    async fn shorts_and_music_offer_no_previous_or_next_even_with_kde() {
        for url in [
            "https://www.youtube.com/shorts/sample",
            "https://music.youtube.com/watch?v=sample",
        ] {
            let bus = Arc::new(FakeBus::default());
            kde_youtube(&bus);
            youtube_url(&bus, url);
            let snapshot = backend(bus, silent_audio()).snapshot().await;
            assert!(!snapshot.can_previous && !snapshot.can_next, "{url}");
        }
    }

    #[tokio::test]
    async fn a_native_next_stays_native_and_sends_no_key() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.set_capability(PLASMA, "CanGoNext", true);
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend.control(MediaCommand::Next).await.expect("next");
        let log = bus.log();
        assert_eq!(log, vec![format!("{PLASMA} Next None")]);
    }

    #[tokio::test]
    async fn previous_brings_the_window_forward_then_presses_alt_left() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend
            .control(MediaCommand::Previous)
            .await
            .expect("previous");
        assert_eq!(
            bus.log(),
            vec![
                format!("match {QUERY}"),
                "class w1".to_string(),
                "run 0_w1".to_string(),
                "key [Alt] left".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn next_brings_the_window_forward_then_presses_shift_n() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend.control(MediaCommand::Next).await.expect("next");
        assert_eq!(
            bus.log(),
            vec![
                format!("match {QUERY}"),
                "class w1".to_string(),
                "run 0_w1".to_string(),
                "key [Shift] n".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn a_terminal_with_the_video_title_is_not_taken() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_t", TERMINAL_WINDOW, "konsole");
        let backend = backend(Arc::clone(&bus), silent_audio());
        assert!(backend.control(MediaCommand::Previous).await.is_err());
        let log = bus.log();
        assert!(log.iter().all(|call| !call.starts_with("run ")), "{log:?}");
        assert!(log.iter().all(|call| !call.starts_with("key ")), "{log:?}");
    }

    #[tokio::test]
    async fn the_browser_window_is_taken_when_a_terminal_has_the_same_title() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_t", TERMINAL_WINDOW, "konsole");
        bus.add_window("0_b", BROWSER_WINDOW, "chromium");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend
            .control(MediaCommand::Previous)
            .await
            .expect("previous");
        let log = bus.log();
        assert!(log.contains(&"run 0_b".to_string()), "{log:?}");
        assert!(!log.contains(&"run 0_t".to_string()), "{log:?}");
    }

    #[tokio::test]
    async fn a_window_that_is_not_there_is_raised_then_found_on_a_later_look() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.set_root(PLASMA, "CanRaise", true);
        lock(&bus.state).hidden_until_raise = true;
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend
            .control(MediaCommand::Previous)
            .await
            .expect("previous after the raise");
        assert_eq!(
            bus.log(),
            vec![
                format!("match {QUERY}"),
                format!("{PLASMA} Raise None"),
                format!("match {QUERY}"),
                "class w1".to_string(),
                "run 0_w1".to_string(),
                "key [Alt] left".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn a_window_that_never_appears_is_an_error_after_five_looks_and_no_key() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.set_root(PLASMA, "CanRaise", true);
        let backend = backend(Arc::clone(&bus), silent_audio());
        let result = backend.control(MediaCommand::Previous).await;
        assert!(
            matches!(result, Err(MediaError::Unavailable(_))),
            "{result:?}"
        );
        let log = bus.log();
        let looks: Vec<_> = log.iter().filter(|c| c.starts_with("match ")).collect();
        let mut wanted = vec![format!("match {QUERY}"); 6];
        wanted.push("match YouTube".to_string());
        assert_eq!(looks, wanted.iter().collect::<Vec<_>>());
        assert_eq!(
            log.iter().filter(|call| call.contains(" Raise ")).count(),
            1
        );
        assert!(log.iter().all(|call| !call.starts_with("key ")), "{log:?}");
    }

    #[tokio::test]
    async fn without_a_raise_and_no_window_it_is_an_error_and_no_key() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        let backend = backend(Arc::clone(&bus), silent_audio());
        assert!(backend.control(MediaCommand::Next).await.is_err());
        assert_eq!(bus.log(), vec![format!("match {QUERY}")]);
    }

    /// What Chrome shows just after Next, while the player still has the old title.
    const NEXT_WINDOW: &str = "Another Video - YouTube - Google Chrome";

    fn kde_youtube_that_can_raise() -> Arc<FakeBus> {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.set_root(PLASMA, "CanRaise", true);
        bus
    }

    #[tokio::test]
    async fn a_second_press_with_the_old_title_takes_the_only_youtube_window() {
        let bus = kde_youtube_that_can_raise();
        bus.add_window("0_w1", NEXT_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend.control(MediaCommand::Next).await.expect("next");
        let mut wanted = vec![format!("match {QUERY}"), format!("{PLASMA} Raise None")];
        wanted.extend(vec![format!("match {QUERY}"); 5]);
        wanted
            .extend(["match YouTube", "class w1", "run 0_w1", "key [Shift] n"].map(str::to_string));
        assert_eq!(bus.log(), wanted);
    }

    #[tokio::test]
    async fn two_youtube_windows_and_neither_with_the_title_send_no_key() {
        let bus = kde_youtube_that_can_raise();
        bus.add_window("0_w1", NEXT_WINDOW, "google-chrome");
        bus.add_window(
            "0_w2",
            "Third Video - YouTube - Google Chrome",
            "google-chrome",
        );
        let backend = backend(Arc::clone(&bus), silent_audio());
        assert!(backend.control(MediaCommand::Next).await.is_err());
        let log = bus.log();
        assert!(log.contains(&"match YouTube".to_string()), "{log:?}");
        assert!(log.iter().all(|call| !call.starts_with("run ")), "{log:?}");
        assert!(log.iter().all(|call| !call.starts_with("key ")), "{log:?}");
    }

    #[tokio::test]
    async fn without_a_raise_the_only_youtube_window_is_not_guessed() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_w1", NEXT_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        assert!(backend.control(MediaCommand::Next).await.is_err());
        assert_eq!(bus.log(), vec![format!("match {QUERY}")]);
    }

    #[tokio::test]
    async fn the_guess_passes_over_a_terminal_titled_like_youtube() {
        let bus = kde_youtube_that_can_raise();
        bus.add_window("0_t", "Another Video - YouTube - Konsole", "konsole");
        bus.add_window("0_b", NEXT_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        backend.control(MediaCommand::Next).await.expect("next");
        let log = bus.log();
        assert!(log.contains(&"run 0_b".to_string()), "{log:?}");
        assert!(!log.contains(&"run 0_t".to_string()), "{log:?}");
    }

    /// A `Match` reply as it arrives from the bus, with `number` as the fourth field.
    macro_rules! match_reply {
        ($number:expr) => {{
            let properties = HashMap::from([("subtext".to_string(), Variant::from("Window"))]);
            let rows = vec![(
                "0_{w1}",
                BROWSER_WINDOW,
                "icon",
                $number,
                0.8_f64,
                properties,
            )];
            zbus::Message::method_call("/WindowsRunner", "Match")
                .build(&rows)
                .expect("a message")
        }};
    }

    fn assert_reads_the_window(reply: &zbus::Message, signature: &str) {
        let body = reply.body();
        assert_eq!(body.signature().to_string(), signature);
        assert_eq!(
            read_matches(&body).expect("windows"),
            vec![WindowMatch {
                id: "0_{w1}".into(),
                title: BROWSER_WINDOW.into(),
            }]
        );
    }

    #[test]
    fn a_match_reply_with_a_signed_number_is_read() {
        // what KWin 6.8 sends, though it announces u
        assert_reads_the_window(&match_reply!(100_i32), "a(sssida{sv})");
    }

    #[test]
    fn a_match_reply_with_an_unsigned_number_is_read() {
        assert_reads_the_window(&match_reply!(100_u32), "a(sssuda{sv})");
    }

    #[tokio::test]
    async fn a_video_opened_from_the_home_page_keeps_that_address_and_gets_the_key() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        youtube_url(&bus, "https://www.youtube.com/");
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        let snapshot = backend.snapshot().await;
        assert!(snapshot.can_previous && snapshot.can_next);
        backend.control(MediaCommand::Next).await.expect("next");
        assert_eq!(bus.log().last().expect("a call"), "key [Shift] n");
    }

    #[tokio::test]
    async fn a_failed_run_sends_no_key() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        lock(&bus.state).fail_run = true;
        let backend = backend(Arc::clone(&bus), silent_audio());
        assert!(backend.control(MediaCommand::Previous).await.is_err());
        assert!(bus.log().iter().all(|call| !call.starts_with("key ")));
    }

    #[tokio::test]
    async fn two_presses_at_once_do_not_mix_their_keys() {
        let bus = Arc::new(FakeBus::default());
        kde_youtube(&bus);
        bus.add_window("0_w1", BROWSER_WINDOW, "google-chrome");
        let backend = backend(Arc::clone(&bus), silent_audio());
        let (first, second) = tokio::join!(
            backend.control(MediaCommand::Previous),
            backend.control(MediaCommand::Next),
        );
        first.expect("previous");
        second.expect("next");
        let log = bus.log();
        assert_eq!(log.len(), 8, "{log:?}");
        // each press is one block of four calls that ends with its key
        assert!(log[3].starts_with("key "), "{log:?}");
        assert!(log[7].starts_with("key "), "{log:?}");
        assert_eq!(
            log.iter().filter(|call| call.starts_with("key ")).count(),
            2
        );
    }
}
