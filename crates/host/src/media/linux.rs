//! Linux media backend: MPRIS players on the user's session bus, system volume
//! through `wpctl` or `pactl`. Every bus call and external command is bounded.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::join_all;
use zbus::{ObjectPath, OwnedVariant, Variant};

use super::artwork::load_artwork_url;
use super::mpris::{
    ActiveTracker, PlayerCall, PlayerInfo, PropMap, PropValue, SnapshotInput, artwork_source,
    build_snapshot, is_player_bus_name, merge_duplicate_sources, parse_player, plan_on_group,
};
use super::volume::{AudioControl, ControllerKeys, ProcessRunner};
use super::{
    Artwork, MediaBackend, MediaCommand, MediaError, MediaSnapshotData, SESSION_REASON,
    is_active_source,
};
use crate::input::InputController;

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
pub trait PlayerBus: Send + Sync {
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
}

impl ZbusPlayerBus {
    pub async fn session() -> Result<Self, MediaError> {
        let connection = zbus::Connection::session()
            .await
            .map_err(|error| MediaError::Unavailable(format!("session bus: {error}")))?;
        Ok(Self { connection })
    }
}

fn bus_error(error: zbus::Error) -> MediaError {
    MediaError::Unavailable(format!("media bus call failed: {error}"))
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
    /// Artwork id to URL, oldest first. Filled by snapshots for the active player.
    artwork: Vec<(String, String)>,
}

/// The active media sources seen in one read. Duplicate browser tabs are
/// already merged, and each merged source lists its other players as alternates.
struct PlayerSet {
    bus: Arc<dyn PlayerBus>,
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
}

fn session_unavailable() -> MediaError {
    MediaError::Unavailable(SESSION_REASON.into())
}

impl LinuxMediaBackend {
    /// A backend on the user's session bus. Nothing connects until the first
    /// snapshot or control needs the bus.
    pub fn session(input: InputController) -> Self {
        let audio = AudioControl::new(Arc::new(ProcessRunner), Arc::new(ControllerKeys(input)));
        Self::new(Arc::new(SessionBusConnector), audio)
    }

    pub fn new(connector: Arc<dyn BusConnector>, audio: AudioControl) -> Self {
        Self {
            connector,
            audio,
            memory: Mutex::new(Memory::default()),
            link: Mutex::new(Link::default()),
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
        let (member, call) = plan_on_group(command, &set.players[index])?;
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
}

#[async_trait]
impl MediaBackend for LinuxMediaBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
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
            if let Some((id, url)) = active.and_then(|index| artwork_source(&set.players[index])) {
                remember_artwork(&mut memory.artwork, &id, &url);
            }
            active
        };

        let position_us = match active {
            Some(index) => bounded(set.bus.get(
                &set.players[index].bus_name,
                PLAYER_IFACE,
                "Position",
            ))
            .await
            .ok()
            .and_then(|value| value.as_i64()),
            None => None,
        };
        let audio = self.audio.read().await;
        build_snapshot(SnapshotInput {
            players: &set.players,
            active,
            position_us,
            volume: audio.volume,
            muted: audio.muted,
            now_ms: now_ms(),
        })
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
        let url = lock(&self.memory)
            .artwork
            .iter()
            .find(|(known, _)| known == artwork_id)
            .map(|(_, url)| url.clone())
            .ok_or(MediaError::NotFound)?;
        load_artwork_url(&url).await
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
    use crate::media::SESSION_REASON;
    use crate::media::mock::solid_png;
    use crate::media::volume::test_support::{FakeRunner, RecordingKeys};
    use deck_protocol::{PlaybackState, RepeatMode};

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
        /// When set, method calls never answer.
        hang_calls: bool,
        calls: Vec<String>,
        sets: Vec<String>,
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
            lock(&self.state)
                .calls
                .push(format!("{bus_name} {method} {args:?}"));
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
        LinuxMediaBackend::new(FakeConnector::new(bus, true), audio)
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

    /// One YouTube tab as the owner's machine reports it: Chromium's own player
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
    async fn position_is_read_only_for_the_active_player() {
        let bus = Arc::new(FakeBus::default());
        bus.add(SPOTIFY, "Playing", "Song");
        bus.add(FIREFOX, "Paused", "Video");
        let backend = backend(bus.clone(), silent_audio());
        backend.snapshot().await;
        let positions_read = lock(&bus.state).calls.len();
        assert_eq!(positions_read, 0, "snapshot does not call methods");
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
        let backend = LinuxMediaBackend::new(FakeConnector::new(bus, true), audio);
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
        let backend = LinuxMediaBackend::new(connector.clone(), audio);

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
        let backend = LinuxMediaBackend::new(connector.clone(), audio);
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
        let backend = LinuxMediaBackend::new(connector.clone(), audio);

        // Snapshots at t = 0, 1, ..., 10 seconds. Attempts happen at 0, 5 and 10.
        for _ in 0..=10 {
            assert!(!backend.snapshot().await.available);
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(connector.attempts(), 3);
    }

    const NO_TRACK_PATH: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
}
