//! Background host runtime for the desktop app.
//!
//! The GUI thread never touches Tokio. A dedicated OS thread owns a
//! multi-thread Tokio runtime, runs host initialization, binds the listener,
//! serves TLS/WebSocket connections, rotates pairing tokens, and reports to the
//! GUI through `std::sync::mpsc` channels.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use deck_host::config::{DEFAULT_BIND, HostConfig};
use deck_host::devices::DeviceStore;
use deck_host::discovery::{self, Advertiser};
use deck_host::identity::HostIdentity;
use deck_host::input::{
    InputController, InputSink, MockInputSink, PretendDesktop, platform_desktop, platform_sink,
};
use deck_host::layout::LayoutStore;
use deck_host::macros::starter::{STARTER_TEMPLATE, create_macros_file_if_missing};
use deck_host::macros::{
    MacroRegistry, MacroService, MacroSettings, MacroStore, SystemMacroActions, probes,
};
use deck_host::media::{
    MediaBackend, MediaService, MediaSettings, MockMediaBackend, platform_backend,
};
use deck_host::pairing::{
    ApprovalRequest, ClientKind, DepartureFlag, PairingApprover, PairingManager,
};
use deck_host::power::{self, PowerBackend, RefusingPowerBackend};
use deck_host::qr::PairingInfo;
use deck_host::server::{DeviceAdmin, Server, ServerDeps, ensure_crypto_provider};
use deck_host::system::{MockSystemSource, NativeSystemSource, SystemService, SystemSource};
use deck_host::timers::ring::this_pc_sound;
use deck_host::timers::{PcAlarm, Tell, TellSlot};
use deck_host::usage::{UsageConfig, UsageService};
use deck_host::web::WebConfig;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::helpers::{advertised_addresses, display_device_name, refresh_interval};

/// Loopback default bind used by `--dev` when the config keeps the stock bind.
pub const DEV_BIND: &str = "127.0.0.1:47653";

/// Launch settings parsed from optional command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub data_dir: std::path::PathBuf,
    pub dev: bool,
    pub bind: Option<String>,
    /// Start the window minimised (used by the sign-in entry).
    pub minimized: bool,
}

/// Snapshot sent to the GUI once the listener is bound and the first pairing
/// code is ready.
#[derive(Debug, Clone)]
pub struct HostInfo {
    pub host_name: String,
    pub addresses: Vec<String>,
    pub data_dir: String,
    /// `https://<address>/#pair=<token>&fp=…&host=…&name=…&addr=…` for browsers;
    /// `None` when no address is advertised.
    pub initial_browser_url: Option<String>,
    pub bind: SocketAddr,
    pub bind_is_loopback: bool,
    pub port: u16,
    pub dev: bool,
}

/// Events from the host thread to the GUI.
#[derive(Debug)]
pub enum HostEvent {
    Ready(HostInfo),
    PairingCode {
        browser_url: Option<String>,
    },
    /// The PC's addresses changed (the network changed): the window shows these, and the code is made new.
    Addresses(Vec<String>),
    Fatal(String),
}

/// A pairing request awaiting an explicit Approve/Deny in the window.
pub struct UiApproval {
    /// Different for every request, so that two cards are never the same widget.
    pub id: u64,
    pub device_name: String,
    /// True when a browser asks to pair.
    pub browser: bool,
    /// Name and last sighting of the phone this request replaces, if any.
    pub replaces: Option<(String, Option<u64>)>,
    /// When the server stops waiting and the card goes.
    pub deadline: Instant,
    /// Set when the device left; the card goes then.
    pub departed: DepartureFlag,
    pub reply: SyncSender<bool>,
}

/// How often a waiting approver looks whether the device has left.
const DEVICE_CHECK_INTERVAL: Duration = Duration::from_millis(100);

/// `PairingApprover` that forwards the request to the GUI and blocks the
/// server's `spawn_blocking` task until the window answers or the request's
/// deadline passes. Dropping the reply (for example when the window closes)
/// denies the request.
pub struct GuiApprover {
    tx: Sender<UiApproval>,
}

impl GuiApprover {
    pub fn new(tx: Sender<UiApproval>) -> Self {
        Self { tx }
    }
}

impl PairingApprover for GuiApprover {
    fn approve(&self, request: &ApprovalRequest) -> bool {
        let (reply, reply_rx) = sync_channel(1);
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let approval = UiApproval {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            device_name: display_device_name(&request.device_name),
            browser: request.kind == ClientKind::Browser,
            replaces: request
                .replaces
                .as_ref()
                .map(|device| (display_device_name(&device.name), device.last_seen_ms)),
            deadline: request.deadline,
            departed: request.departed.clone(),
            reply,
        };
        if self.tx.send(approval).is_err() {
            return false;
        }
        // Looks at the device again at least every tenth of a second, so the
        // answer is given up as soon as the device has left.
        loop {
            if request.departed.has_left() {
                return false;
            }
            let left = request.deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            match reply_rx.recv_timeout(left.min(DEVICE_CHECK_INTERVAL)) {
                Ok(answer) => return answer && !request.departed.has_left(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
}

/// The macro catalog as the window edits it: the file-backed store and the
/// live service that runs buttons and publishes them to phones.
pub struct MacroHandles {
    pub store: Arc<MacroStore>,
    pub service: MacroService,
}

/// Values the host thread publishes once they exist, for the window to use.
#[derive(Default)]
struct HostSlots {
    admin: OnceLock<DeviceAdmin>,
    macros: OnceLock<MacroHandles>,
    /// The sound, mic and brightness of this PC, for the wheels and sliders of the deck.
    levels: OnceLock<deck_host::levels::LevelService>,
    /// The info tiles' values, for the window's preview of an info tile.
    infos: OnceLock<deck_host::infos::service::InfoService>,
    layout: OnceLock<Arc<LayoutStore>>,
    runtime: OnceLock<tokio::runtime::Handle>,
    /// Sends the PC's new name to the pairing code refresher.
    names: OnceLock<tokio::sync::mpsc::UnboundedSender<String>>,
    /// Where a timer's message goes: the tray's, once the tray stands.
    tell: Arc<TellSlot>,
    /// The PC's timers, for the question at Quit.
    timers: OnceLock<deck_host::timers::TimerService>,
    /// The connections' handle for the Connections section.
    connections: OnceLock<deck_host::connections::handle::Handle>,
    /// The links of OBS, Docker and Steam, for the window's rows and their pictures.
    apps: OnceLock<deck_host::apps::AppLinks>,
    asks: OnceLock<deck_host::asks::handle::AskHandle>,
    /// OpenCode's asks switch: the host's one function binds the program and sets the switch.
    opencode: OnceLock<deck_host::asks::opencode_switch::OpenCodeSwitch>,
    /// The AI chats, as the host reads them (for the window's tests).
    #[cfg(test)]
    chats: OnceLock<deck_host::chats::ChatService>,
    /// What devices ask the window to show (`ShowOnPc`), read by the window.
    wishes: std::sync::Mutex<Option<std::sync::mpsc::Receiver<deck_host::show_on_pc::ShowOnPc>>>,
}

/// Handle to the host OS thread. Dropping or stopping it signals shutdown and
/// joins the thread so the listener port is released before a retry.
pub struct HostRuntime {
    shutdown: Option<oneshot::Sender<()>>,
    join: Option<JoinHandle<()>>,
    /// Filled in by the host thread once the server exists.
    slots: Arc<HostSlots>,
}

impl HostRuntime {
    /// Spawn the dedicated host thread. Startup failures are reported through
    /// `events_tx` as `HostEvent::Fatal`; only thread spawn failure returns
    /// `Err` immediately.
    pub fn spawn(
        launch: LaunchConfig,
        events_tx: Sender<HostEvent>,
        approvals_tx: Sender<UiApproval>,
    ) -> Result<Self, String> {
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let slots = Arc::new(HostSlots::default());
        let slots_for_thread = Arc::clone(&slots);
        let join = std::thread::Builder::new()
            .name("deck-host-runtime".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .thread_name("deck-host-tokio")
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = events_tx.send(HostEvent::Fatal(format!(
                            "Couldn't start the host runtime: {error}"
                        )));
                        return;
                    }
                };
                let result = runtime.block_on(run_host(
                    launch,
                    events_tx.clone(),
                    approvals_tx,
                    shutdown_rx,
                    slots_for_thread,
                ));
                if let Err(message) = result {
                    let _ = events_tx.send(HostEvent::Fatal(message));
                }
                // Connections drop here and release held mouse buttons, so this waits briefly for
                // that, but not for in-flight provider requests.
                runtime.shutdown_timeout(Duration::from_millis(250));
            })
            .map_err(|error| format!("Couldn't start the host thread: {error}"))?;
        Ok(Self {
            shutdown: Some(shutdown_tx),
            join: Some(join),
            slots,
        })
    }

    /// Remove a paired phone. Its live connection is closed and it can no longer
    /// authenticate. Returns whether a device with that id existed.
    pub fn revoke_device(&self, device_id: &str) -> Result<bool, String> {
        let admin = self
            .slots
            .admin
            .get()
            .ok_or_else(|| "DrawerDeck is not running.".to_string())?;
        admin
            .remove_device(device_id)
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// Ends the connections of one phone, as Disconnect on the PC does; it stays paired. False when none was open.
    pub fn disconnect_device(&self, device_id: &str) -> bool {
        self.slots
            .admin
            .get()
            .is_some_and(|admin| admin.disconnect(device_id))
    }

    /// Where the system's messages of the timers go from now on: the tray's connection.
    pub fn tell_through(&self, tell: Arc<dyn Tell>) {
        self.slots.tell.set(tell);
    }

    /// The connections as the window handles them (the list, the switches, the sign-in). None until the host runs.
    pub fn connections(&self) -> Option<deck_host::connections::handle::Handle> {
        self.slots.connections.get().cloned()
    }

    /// The links of OBS, Docker and Steam as the window uses them. None until the host runs.
    pub fn apps(&self) -> Option<deck_host::apps::AppLinks> {
        self.slots.apps.get().cloned()
    }

    /// Answering the AI chats from a device, as the window handles it. None until the host
    /// runs, or when this PC has no folder for Claude Code's settings.
    pub fn asks(&self) -> Option<deck_host::asks::handle::AskHandle> {
        self.slots.asks.get().cloned()
    }

    /// The AI chats as the host reads them: this PC's programs, or the pretended ones of a dev host.
    #[cfg(test)]
    pub fn chats(&self) -> Option<deck_host::chats::ChatService> {
        self.slots.chats.get().cloned()
    }

    /// OpenCode's answer switch, as the window handles it. None until the host runs. On a dev
    /// host it is off and cannot be turned on: the host reads nothing of this PC.
    pub fn opencode(&self) -> Option<deck_host::asks::opencode_switch::OpenCodeSwitch> {
        self.slots.opencode.get().cloned()
    }

    /// What devices asked the window to show since the last call, oldest first. Empty until the host runs.
    pub fn take_wishes(&self) -> Vec<deck_host::show_on_pc::ShowOnPc> {
        let guard = self
            .slots
            .wishes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .as_ref()
            .map_or_else(Vec::new, |wishes| wishes.try_iter().collect())
    }

    /// The timers that run now, as (name, time left). Empty until the host runs.
    pub fn running_timers(&self) -> Vec<(String, std::time::Duration)> {
        self.slots
            .timers
            .get()
            .map_or_else(Vec::new, deck_host::timers::TimerService::running)
    }

    /// The ids of the phones with a live connection now. Empty until the host runs.
    pub fn connected_device_ids(&self) -> Vec<String> {
        self.slots
            .admin
            .get()
            .map_or_else(Vec::new, DeviceAdmin::connected_device_ids)
    }

    /// Tells the running host the PC's new name: the pairing code is made new with it at once.
    /// Phones hear the name the next time DrawerDeck starts.
    pub fn set_pairing_name(&self, name: &str) -> Result<(), String> {
        let names = self
            .slots
            .names
            .get()
            .ok_or_else(|| "DrawerDeck is not running.".to_string())?;
        names
            .send(name.to_string())
            .map_err(|_| "DrawerDeck is not running.".to_string())
    }

    /// Grants or revokes rights of one paired phone together, as the Settings
    /// switches do. Its live connection closes once, when a right changed; the
    /// phone signs in again with the rights it has now. Returns whether a device
    /// with that id existed.
    pub fn set_rights(
        &self,
        device_id: &str,
        rights: &[(deck_protocol::Scope, bool)],
    ) -> Result<bool, String> {
        let admin = self
            .slots
            .admin
            .get()
            .ok_or_else(|| "DrawerDeck is not running.".to_string())?;
        admin
            .set_rights(device_id, rights)
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// The macro catalog, once the host has started. `None` before that.
    pub fn macros(&self) -> Option<&MacroHandles> {
        self.slots.macros.get()
    }

    /// The page layout the phones watch. The window edits it through the same
    /// store the router saves to, so a saved change reaches connected phones.
    /// The level service of the server: reads and sets the wheels and sliders of the deck.
    pub fn levels(&self) -> Option<deck_host::levels::LevelService> {
        self.slots.levels.get().cloned()
    }

    /// The info tiles' service, for the window's preview of an info tile. None until the host runs.
    pub fn infos(&self) -> Option<deck_host::infos::service::InfoService> {
        self.slots.infos.get().cloned()
    }

    pub fn layout(&self) -> Option<&Arc<LayoutStore>> {
        self.slots.layout.get()
    }

    /// The host's Tokio runtime. The window enters it around calls that start
    /// macro runs, because those spawn tasks on the current runtime.
    pub fn runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        self.slots.runtime.get().cloned()
    }

    /// Ask the host to stop and wait for the thread to finish. Any pending
    /// approval must already have been dropped or answered by the caller.
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for HostRuntime {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

async fn run_host(
    launch: LaunchConfig,
    events_tx: Sender<HostEvent>,
    approvals_tx: Sender<UiApproval>,
    mut shutdown_rx: oneshot::Receiver<()>,
    slots: Arc<HostSlots>,
) -> Result<(), String> {
    ensure_crypto_provider();

    let data_dir = launch.data_dir.clone();
    let data_dir_display = data_dir.display();
    std::fs::create_dir_all(&data_dir)
        .map_err(|error| format!("Couldn't create data directory {data_dir_display}: {error}"))?;

    let config_path = data_dir.join("config.toml");
    let mut config = HostConfig::load_or_create(&config_path)
        .map_err(|error| format!("Couldn't load {}: {error}", config_path.display()))?;

    let dev = launch.dev || config.host.dev;
    config.host.dev = dev;
    // The window's browser switch is the setting in force for this start.
    crate::settings::apply_web_switch(&crate::settings::load(&data_dir), &mut config);
    let bind = match launch.bind.as_deref().map(str::trim) {
        Some(bind) if !bind.is_empty() => bind.to_string(),
        _ if dev && config.host.bind == DEFAULT_BIND => DEV_BIND.to_string(),
        _ => config.host.bind.clone(),
    };

    let macros_path = data_dir.join("macros.toml");
    ensure_macros_file(&macros_path)
        .map_err(|error| format!("Couldn't prepare {}: {error}", macros_path.display()))?;
    let registry = MacroRegistry::load(&macros_path)
        .map_err(|error| format!("Couldn't load {}: {error}", macros_path.display()))?;

    let identity = HostIdentity::load_or_create(&data_dir, config.host.name.as_deref())
        .map_err(|error| format!("Couldn't load or create the host identity: {error}"))?;
    let fingerprint = identity
        .fingerprint()
        .map_err(|error| format!("Couldn't read the host fingerprint: {error}"))?;
    let devices = DeviceStore::load(&data_dir)
        .map_err(|error| format!("Couldn't load paired devices: {error}"))?;

    let system_source: Box<dyn SystemSource> = if dev {
        Box::new(MockSystemSource::new())
    } else {
        Box::new(NativeSystemSource::new(config.system.lhm_url.clone()))
    };
    let system = SystemService::start(
        system_source,
        Duration::from_millis(config.system.sample_interval_ms),
    );

    let adapters = if dev {
        UsageConfig::dev_adapters()
    } else {
        config.usage.build_adapters()
    };
    let usage = UsageService::start(
        adapters,
        Some(data_dir.join("cache").join("usage.bin")),
        config.usage.settings(),
    )
    .await;

    let input = if dev {
        let sink: Arc<dyn InputSink> = Arc::new(MockInputSink::new());
        InputController::new(sink).with_desktop(Arc::new(PretendDesktop::default()))
    } else {
        InputController::new(platform_sink()).with_desktop(platform_desktop())
    };
    let power: Arc<dyn PowerBackend> = if dev {
        Arc::new(RefusingPowerBackend)
    } else {
        power::platform_backend()
    };
    // A dev host pretends the steps of a button of several steps: nothing real is done.
    let actions: Arc<dyn deck_host::macros::MacroActions> = if dev {
        Arc::new(SystemMacroActions::pretending(
            input.clone(),
            Arc::clone(&power),
        ))
    } else {
        Arc::new(SystemMacroActions::new(input.clone(), Arc::clone(&power)))
    };
    let apps_actions = Arc::clone(&actions);
    let macros = MacroService::with_icon_dir(
        registry,
        MacroSettings::default(),
        actions,
        data_dir.join("macro-icons"),
    );
    macros.sweep_icons();
    let store = Arc::new(MacroStore::new(macros_path.clone(), macros.clone()));
    if !dev {
        deck_host::macros::logo_refresh::start(Arc::clone(&store));
    }
    let _ = slots.macros.set(MacroHandles {
        store,
        service: macros.clone(),
    });
    let (media_backend, probes_of_pc): (
        Arc<dyn MediaBackend>,
        Arc<dyn deck_host::macros::StateProbes>,
    ) = if dev {
        let pretended = Arc::new(MockMediaBackend::new());
        let backend: Arc<dyn MediaBackend> = pretended.clone();
        (backend, probes::pretended(pretended))
    } else {
        (
            platform_backend(input.clone()).await,
            probes::this_pc(data_dir.join(probes::PROGRAM_MICS_FILE)),
        )
    };
    macros.watch_states(Arc::clone(&probes_of_pc));
    // The mic level: a dev host hears a pretended voice only. This PC's mic is read only while a
    // device watches the level and a mic button of the PC is on the deck.
    let mic_source: Arc<dyn deck_host::mic::MicSource> = if dev {
        Arc::new(deck_host::mic::pretend::PretendMic)
    } else {
        deck_host::mic::platform_source()
    };
    let mic = deck_host::mic::MicService::start(probes_of_pc, mic_source, macros.clone());
    let media = MediaService::start(media_backend, MediaSettings::default());

    let ttl_secs = config.host.pairing_ttl_secs;
    let pairing = PairingManager::new(Duration::from_secs(ttl_secs), SystemTime::now());
    let approver: Arc<dyn PairingApprover> = Arc::new(GuiApprover::new(approvals_tx));
    let layout = Arc::new(LayoutStore::load(data_dir.join("layout.toml")));
    let _ = slots.layout.set(Arc::clone(&layout));
    let keys = input.clone();
    let quitting_macros = macros.clone();
    let levels = deck_host::levels::tools_for(dev, media.clone(), input.clone());
    // A dev host rings nothing and shows no message: its timers are the pretended ones.
    let timers = if dev {
        deck_host::timers::TimerService::quiet(macros.clone())
    } else {
        let alarm = PcAlarm::new(this_pc_sound(), slots.tell.clone());
        deck_host::timers::TimerService::new(macros.clone(), Arc::new(alarm))
    };
    let _ = slots.timers.set(timers.clone());
    // A dev host shows pretended chats only: never this PC's programs, as the command-line host.
    let chats = if dev {
        deck_host::chats::ChatService::pretend()
    } else {
        deck_host::chats::ChatService::system()
    };
    #[cfg(test)]
    let _ = slots.chats.set(chats.clone());
    let alerts = deck_host::alerts::service::AlertService::start(
        macros.clone(),
        chats.clone(),
        deck_host::connections::store::ConnectionsStore::load(Some(
            data_dir.join(deck_host::connections::store::FILE_NAME),
        )),
    );
    let connections_alerts = alerts.clone();
    let usage_for_infos = usage.clone();
    let (wish_tx, wish_rx) = std::sync::mpsc::channel();
    if let Ok(mut wishes) = slots.wishes.lock() {
        *wishes = Some(wish_rx);
    }
    let apps =
        deck_host::apps::AppLinks::for_host(dev, alerts.clone(), data_dir.clone(), apps_actions);
    let deps = ServerDeps {
        identity: identity.clone(),
        apps: apps.clone(),
        devices,
        pairing,
        approver,
        usage,
        system,
        macros,
        media,
        input,
        layout,
        power,
        levels,
        chats: chats.clone(),
        timers,
        alerts,
        mic,
        web: WebConfig::embedded(config.web.enabled),
        show_on_pc: Some(wish_tx),
    };
    let server = Server::new(deps).with_speed(deck_host::speed::SpeedService::this_pc(Some(
        data_dir.join("speed-tests.json"),
    )));
    // A dev host shows pretended disks for the info tiles only: never this PC's, as the command-line host.
    let server = if dev {
        server.with_info_sources(Arc::new(
            deck_host::infos::service::NativeSources::pretend(usage_for_infos.clone())
                .with_alerts(connections_alerts.clone())
                .with_apps(apps.clone()),
        ))
    } else {
        server
    };
    let pairing = server.pairing();
    let _ = slots.admin.set(server.device_admin());
    let connections =
        deck_host::connections::handle::Handle::new(connections_alerts, server.device_admin());
    // Codex: its hook's entry in its hooks file (a folder of its own for a dev host, never the
    // real one), and its answers. Both as the connections store has them, read at the start.
    let codex_book = chats
        .codex_book()
        .unwrap_or_else(deck_host::chats::codex::CodexBook::new);
    let codex_home = if dev {
        data_dir.join("codex-home")
    } else {
        deck_host::codex_hooks::codex_home()
    };
    let codex = Arc::new(deck_host::codex_switch::CodexSwitch::new(
        codex_home,
        data_dir.clone(),
        codex_book,
        server.asks(),
        tokio::runtime::Handle::current(),
    ));
    connections.bind_codex(Arc::clone(&codex));
    // Your own scripts: their door on Windows, open while the connection is on.
    #[cfg(windows)]
    {
        let door = Arc::new(deck_host::connections::scripts_door::ScriptDoorSwitch::new(
            data_dir.clone(),
            tokio::runtime::Handle::current(),
        ));
        connections.bind_scripts_door(Arc::clone(&door));
        let scripts_on = connections
            .list()
            .iter()
            .any(|listed| listed.id == deck_host::connections::SCRIPTS && listed.on);
        door.set_on(scripts_on);
    }
    let codex_on = connections
        .programs()
        .iter()
        .any(|program| program.name == deck_host::connections::CODEX && program.on);
    // The listener runs again when the hooks file holds our entry; a switch saved on also has the entry.
    if codex_on {
        codex.resume();
        let _ = codex.set_on(true, &deck_host::codex_hooks::own_program());
    }
    connections.bind_apps(apps.clone());
    let _ = slots.apps.set(apps);
    let _ = slots.connections.set(connections);
    if let Some(config_dir) = deck_host::asks::handle::default_config_dir() {
        let asks = deck_host::asks::handle::AskHandle::new(
            server.asks(),
            server.device_admin(),
            config_dir,
            data_dir.clone(),
        );
        // After a restart the switch stands as Claude Code's settings file has it: our entry
        // there keeps the listener on its port, so the window shows Working, not Off, until then.
        asks.resume();
        // Codex's answers follow the rights the devices hold now, while Codex is on.
        let any_right = asks.devices().iter().any(|device| device.answers);
        codex.set_answers(codex_on && any_right);
        let _ = slots.asks.set(asks);
    }
    let opencode = deck_host::asks::opencode_switch::start_opencode_switch(
        &server.asks(),
        &config_path,
        dev,
        config.asks.opencode,
    );
    let _ = slots.opencode.set(opencode);
    let _ = slots.levels.set(server.levels());
    let _ = slots.infos.set(server.infos());
    let _ = slots.runtime.set(tokio::runtime::Handle::current());

    let listener = TcpListener::bind(&bind)
        .await
        .map_err(|error| format!("Couldn't listen on {bind}: {error}"))?;
    let local_addr = listener
        .local_addr()
        .map_err(|error| format!("Couldn't read the listening address: {error}"))?;
    let port = local_addr.port();
    let bind_is_loopback = local_addr.ip().is_loopback();
    let discovered = if bind_is_loopback {
        Vec::new()
    } else {
        deck_host::lan::lan_socket_addresses(port)
    };
    let addresses = advertised_addresses(&config.host, local_addr, dev, &discovered);
    let advertiser = discovery::start_best_effort(
        &identity.host_id,
        &identity.host_name,
        local_addr,
        &addresses,
    );
    // Phones may move to another network while the window is open: the addresses are read again every few
    // seconds. Loopback binds have no network to change.
    let watch: Option<AddressWatch> = (!bind_is_loopback).then(|| {
        let host = config.host.clone();
        Box::new(move |current: &[String]| {
            let discovered = deck_host::lan::lan_socket_addresses(port);
            let next = advertised_addresses(&host, local_addr, dev, &discovered);
            addresses_to_switch_to(current, &discovered, next)
        }) as AddressWatch
    });

    let initial_token = pairing.rotate_token(SystemTime::now());
    let initial = PairingInfo {
        host_id: &identity.host_id,
        host_name: &identity.host_name,
        addresses: &addresses,
        fingerprint_hex: &fingerprint,
        token_hex: &initial_token.token,
    };
    let initial_browser_url = initial.browser_url();
    let interval = refresh_interval(ttl_secs);
    let info = HostInfo {
        host_name: identity.host_name.clone(),
        addresses: addresses.clone(),
        data_dir: data_dir.display().to_string(),
        initial_browser_url,
        bind: local_addr,
        bind_is_loopback,
        port,
        dev,
    };

    tracing::info!(
        bind = %local_addr,
        dev,
        data_dir = %data_dir.display(),
        advertised = ?addresses,
        "deck desktop host starting"
    );

    // The window sends a new name through this from the moment it is Ready.
    let (name_tx, names) = tokio::sync::mpsc::unbounded_channel::<String>();
    let _ = slots.names.set(name_tx);
    if events_tx.send(HostEvent::Ready(info)).is_err() {
        return Ok(());
    }

    let refresh = spawn_qr_refresh(QrRefresh {
        pairing: Arc::clone(&pairing),
        events_tx: events_tx.clone(),
        host_id: identity.host_id.clone(),
        host_name: identity.host_name.clone(),
        fingerprint,
        addresses,
        local_addr,
        advertiser,
        interval,
        watch,
        names,
    });

    let result = tokio::select! {
        _ = &mut shutdown_rx => Ok(()),
        result = server.serve(listener) => result
            .map_err(|error| format!("The DrawerDeck server stopped unexpectedly: {error}")),
    };
    refresh.abort();
    // No key stays down when the host ends.
    keys.release_all_keys();
    // Nor a recording of a program that was muted by a button.
    quitting_macros.release_program_mics().await;
    // A microphone that a talk button opened is muted again, before the runtime stops (at most 2 s).
    let _ = tokio::time::timeout(TALKS_END_WITHIN, quitting_macros.end_talks()).await;
    result
}

/// The longest the host waits, as it ends, for the microphones that talk buttons hold to be closed.
const TALKS_END_WITHIN: Duration = Duration::from_secs(2);

/// How often the PC's addresses are read again while the window is open.
const LAN_CHECK_INTERVAL: Duration = Duration::from_secs(5);

/// Reads the addresses again: given the ones in use, returns the new list when it must be used (see
/// `addresses_to_switch_to`).
type AddressWatch = Box<dyn Fn(&[String]) -> Option<Vec<String>> + Send>;

/// The new address list when the PC has an address now and the list differs from the one in use; `None` otherwise.
/// With no address at all (Wi-Fi off) the code and its addresses stay as they are, until there is one again.
pub(crate) fn addresses_to_switch_to(
    current: &[String],
    discovered: &[String],
    next: Vec<String>,
) -> Option<Vec<String>> {
    if discovered.is_empty() || next == current {
        None
    } else {
        Some(next)
    }
}

struct QrRefresh {
    pairing: Arc<PairingManager>,
    events_tx: Sender<HostEvent>,
    host_id: String,
    host_name: String,
    fingerprint: String,
    addresses: Vec<String>,
    local_addr: SocketAddr,
    advertiser: Option<Advertiser>,
    interval: Duration,
    watch: Option<AddressWatch>,
    names: tokio::sync::mpsc::UnboundedReceiver<String>,
}

impl QrRefresh {
    /// Sends the code with the addresses in use. False when the window is gone.
    fn send_code(&self, token_hex: &str) -> bool {
        let info = PairingInfo {
            host_id: &self.host_id,
            host_name: &self.host_name,
            addresses: &self.addresses,
            fingerprint_hex: &self.fingerprint,
            token_hex,
        };
        self.events_tx
            .send(HostEvent::PairingCode {
                browser_url: info.browser_url(),
            })
            .is_ok()
    }

    /// Uses the new addresses: the announcement on the network is started again with them. The old one is
    /// stopped off the runtime, since stopping it waits for the network thread.
    /// Uses the PC's new name from now on: the announcement on the network carries it, and the
    /// pairing code is made new with it. The old announcement is stopped off the runtime.
    fn rename(&mut self, name: String) {
        self.host_name = name;
        if let Some(old) = self.advertiser.take() {
            tokio::task::spawn_blocking(move || drop(old));
        }
        self.advertiser = discovery::start_best_effort(
            &self.host_id,
            &self.host_name,
            self.local_addr,
            &self.addresses,
        );
    }

    fn switch_addresses(&mut self, next: Vec<String>) {
        tracing::info!(addresses = ?next, "the PC's addresses changed; the pairing code is made new");
        if let Some(old) = self.advertiser.take() {
            tokio::task::spawn_blocking(move || drop(old));
        }
        self.advertiser =
            discovery::start_best_effort(&self.host_id, &self.host_name, self.local_addr, &next);
        self.addresses = next;
    }
}

fn spawn_qr_refresh(mut config: QrRefresh) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(config.interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        let mut lan_check = tokio::time::interval(LAN_CHECK_INTERVAL);
        lan_check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        lan_check.tick().await;
        loop {
            tokio::select! {
                token = config.pairing.next_token(&mut ticker) => {
                    if !config.send_code(&token.token) {
                        break;
                    }
                }
                Some(name) = config.names.recv() => {
                    config.rename(name);
                    let token = config.pairing.rotate_token(SystemTime::now());
                    ticker.reset();
                    if !config.send_code(&token.token) {
                        break;
                    }
                }
                _ = lan_check.tick(), if config.watch.is_some() => {
                    let next = config
                        .watch
                        .as_ref()
                        .and_then(|watch| watch(&config.addresses));
                    let Some(next) = next else {
                        continue;
                    };
                    config.switch_addresses(next);
                    let token = config.pairing.rotate_token(SystemTime::now());
                    ticker.reset();
                    let shown = config.addresses.clone();
                    if config.events_tx.send(HostEvent::Addresses(shown)).is_err()
                        || !config.send_code(&token.token)
                    {
                        break;
                    }
                }
            }
        }
    })
}

/// Create the starter macros file on first run. An existing file is never overwritten.
fn ensure_macros_file(path: &Path) -> Result<(), std::io::Error> {
    create_macros_file_if_missing(path, STARTER_TEMPLATE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::pairing::APPROVAL_TIMEOUT;
    use deck_protocol::Scope;

    fn sample_request(name: &str, addr: Option<&str>) -> ApprovalRequest {
        ApprovalRequest {
            device_name: name.to_string(),
            scopes: vec![
                Scope::UsageRead,
                Scope::SystemRead,
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::InputControl,
            ],
            remote_addr: addr.map(str::to_string),
            kind: ClientKind::Native,
            replaces: None,
            deadline: Instant::now() + APPROVAL_TIMEOUT,
            departed: DepartureFlag::default(),
        }
    }

    #[test]
    fn gui_approver_forwards_sanitized_request_and_returns_decision() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        let approver = GuiApprover::new(tx);
        let worker = std::thread::spawn(move || {
            approver.approve(&sample_request(
                "Pixel\n9 Pro",
                Some(" 192.168.1.50:51234\n"),
            ))
        });
        let approval = rx.recv().expect("approval arrives in GUI");
        assert_eq!(approval.device_name, "Pixel 9 Pro");
        approval.reply.send(true).expect("reply sends");
        assert!(worker.join().expect("approver thread"));
    }

    #[test]
    fn gui_approver_denies_when_reply_false_or_dropped() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        let approver = Arc::new(GuiApprover::new(tx));
        let first = Arc::clone(&approver);
        let worker = std::thread::spawn(move || first.approve(&sample_request("Phone", None)));
        let approval = rx.recv().expect("approval arrives");
        approval.reply.send(false).expect("reply sends");
        assert!(!worker.join().expect("approver thread"));

        // Dropping the pending request without replying denies.
        let second = Arc::clone(&approver);
        let worker = std::thread::spawn(move || second.approve(&sample_request("Phone", None)));
        let approval = rx.recv().expect("approval arrives");
        drop(approval);
        assert!(!worker.join().expect("approver thread"));
    }

    #[test]
    fn gui_approver_forwards_the_phone_a_request_replaces() {
        let (tx, rx) = std::sync::mpsc::channel();
        let approver = GuiApprover::new(tx);
        let mut request = sample_request("Pixel 9", None);
        request.replaces = Some(deck_host::devices::DeviceSummary {
            device_id: "old".to_string(),
            name: "Pixel 9".to_string(),
            last_seen_ms: Some(1_700_000_000_000),
            paired_at_ms: 1,
        });
        let worker = std::thread::spawn(move || approver.approve(&request));
        let approval = rx.recv().expect("forwarded");
        assert_eq!(
            approval.replaces,
            Some(("Pixel 9".to_string(), Some(1_700_000_000_000)))
        );
        approval.reply.send(false).expect("reply");
        assert!(!worker.join().expect("join"));
    }

    #[test]
    fn gui_approver_gives_up_when_the_device_leaves() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        let approver = GuiApprover::new(tx);
        let request = sample_request("Phone", None);
        let departed = request.departed.clone();
        let (answer_tx, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || answer_tx.send(approver.approve(&request)));
        let _approval = rx.recv().expect("approval arrives");
        departed.set_left();
        assert_eq!(answer.recv_timeout(Duration::from_millis(500)), Ok(false));
    }

    #[test]
    fn gui_approver_ignores_an_answer_once_the_device_has_left() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        let approver = GuiApprover::new(tx);
        let request = sample_request("Phone", None);
        let departed = request.departed.clone();
        let (answer_tx, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || answer_tx.send(approver.approve(&request)));
        let approval = rx.recv().expect("approval arrives");
        departed.set_left();
        approval
            .reply
            .send(true)
            .expect("the approver is still waiting");
        assert_eq!(answer.recv_timeout(Duration::from_secs(5)), Ok(false));
    }

    #[test]
    fn gui_approver_stops_waiting_at_the_deadline() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        let approver = GuiApprover::new(tx);
        let mut request = sample_request("Phone", None);
        request.deadline = Instant::now() + Duration::from_millis(100);
        let (answer_tx, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || answer_tx.send(approver.approve(&request)));
        let approval = rx.recv().expect("approval arrives");
        assert_eq!(answer.recv_timeout(Duration::from_secs(5)), Ok(false));
        assert!(
            approval.reply.send(true).is_err(),
            "a late approve goes nowhere"
        );
    }

    #[test]
    fn gui_approver_denies_when_gui_channel_is_closed() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        drop(rx);
        let approver = GuiApprover::new(tx);
        assert!(!approver.approve(&sample_request("Phone", Some("10.0.0.5:1234"))));
    }

    /// A dev window reads no AI chat of this PC: its chat programs are the pretended ones.
    #[test]
    fn a_dev_window_reads_no_ai_chats_of_this_pc() {
        let dir = tempfile::tempdir().expect("temp dir");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        assert!(matches!(
            events_rx.recv_timeout(Duration::from_secs(30)),
            Ok(HostEvent::Ready(_))
        ));
        let chats = runtime.chats().expect("chats");
        assert!(
            !chats.reads_this_pc(),
            "a dev window never reads this PC's programs"
        );
        runtime.stop();
    }

    /// A dev window's macros have a sound: the pretended one that the volume steps set and read.
    /// The host gives its macros the sound itself, so a window that starts the host has it too.
    #[test]
    fn a_dev_window_gives_its_macros_the_pretended_sound() {
        let dir = tempfile::tempdir().expect("temp dir");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        assert!(matches!(
            events_rx.recv_timeout(Duration::from_secs(30)),
            Ok(HostEvent::Ready(_))
        ));
        let macros = runtime.macros().expect("macros").service.clone();
        assert!(
            macros.has_sound(),
            "a volume step of a dev window has a sound to set and read"
        );
        runtime.stop();
    }

    /// A try with `--dev` reads and sets pretended levels, never those of this PC.
    #[test]
    fn a_dev_window_uses_pretended_levels() {
        use deck_host::macros::level::{LevelHow, LevelOf, LevelSpec};

        let dir = tempfile::tempdir().expect("temp dir");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        assert!(matches!(
            events_rx.recv_timeout(Duration::from_secs(30)),
            Ok(HostEvent::Ready(_))
        ));
        let levels = runtime.levels().expect("levels");
        let asked: Vec<(String, LevelSpec)> = [LevelOf::Mic, LevelOf::Light]
            .into_iter()
            .map(|of| {
                let spec = LevelSpec {
                    of,
                    how: LevelHow::Wheel,
                    command: String::new(),
                    args: Vec::new(),
                    right: Vec::new(),
                    left: Vec::new(),
                };
                (format!("{of:?}"), spec)
            })
            .collect();
        let values: Vec<Option<f64>> = runtime
            .runtime_handle()
            .expect("runtime")
            .block_on(levels.observe(&asked))
            .into_iter()
            .map(|state| state.value)
            .collect();
        assert_eq!(values, [Some(0.6), Some(0.7)]);
        runtime.stop();
    }

    #[test]
    fn host_runtime_reports_bind_failure_then_starts_and_releases_port_on_retry() {
        let dir = tempfile::tempdir().expect("temp dir");
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("bind occupied port");
        let addr = occupied.local_addr().expect("occupied addr");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some(addr.to_string()),
            minimized: false,
        };

        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch.clone(), events_tx, approvals_tx).expect("spawn");
        match events_rx
            .recv_timeout(Duration::from_secs(30))
            .expect("fatal event within timeout")
        {
            HostEvent::Fatal(message) => {
                assert!(
                    message.contains("Couldn't listen on"),
                    "message was: {message}"
                );
            }
            other => panic!("expected Fatal, got {other:?}"),
        }
        runtime.stop();

        // Free the port, then retry exactly as the window's Retry button does.
        drop(occupied);
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("respawn");
        let info = match events_rx
            .recv_timeout(Duration::from_secs(30))
            .expect("ready event within timeout")
        {
            HostEvent::Ready(info) => info,
            other => panic!("expected Ready, got {other:?}"),
        };
        assert_eq!(info.addresses, vec![addr.to_string()]);
        assert_eq!(info.port, addr.port());
        assert!(info.bind_is_loopback);
        assert!(info.dev);
        assert_eq!(info.data_dir, dir.path().display().to_string());
        assert!(dir.path().join("config.toml").exists());
        assert!(dir.path().join("macros.toml").exists());
        assert!(dir.path().join("identity").join("host.json").exists());

        // The listener is live on the bound port.
        std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .expect("host accepts TCP connections");

        // Shutdown joins the host thread and releases the port for another try.
        runtime.stop();
        let rebind = std::net::TcpListener::bind(addr).expect("port released after stop");
        drop(rebind);
    }

    #[test]
    fn revoke_device_removes_a_paired_phone_from_the_running_host() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load store");
        let record = store
            .add("Pixel 9".into(), vec![1, 2, 3], &[Scope::UsageRead])
            .expect("add device");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };

        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        match events_rx
            .recv_timeout(Duration::from_secs(30))
            .expect("ready event within timeout")
        {
            HostEvent::Ready(_) => {}
            other => panic!("expected Ready, got {other:?}"),
        }

        assert_eq!(runtime.revoke_device("missing"), Ok(false));
        assert_eq!(runtime.revoke_device(&record.device_id), Ok(true));
        assert_eq!(runtime.revoke_device(&record.device_id), Ok(false));
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        assert!(saved.list().is_empty(), "removal is persisted");
        runtime.stop();
    }

    #[test]
    fn a_new_pc_name_makes_the_pairing_code_new_with_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        match events_rx
            .recv_timeout(Duration::from_secs(30))
            .expect("ready event within timeout")
        {
            HostEvent::Ready(_) => {}
            other => panic!("expected Ready, got {other:?}"),
        }

        runtime.set_pairing_name("Studio PC").expect("name sent");
        let url = loop {
            match events_rx
                .recv_timeout(Duration::from_secs(30))
                .expect("a new pairing code")
            {
                HostEvent::PairingCode {
                    browser_url: Some(url),
                } => break url,
                _ => continue,
            }
        };
        assert!(url.contains("name=Studio%20PC"), "{url}");
        runtime.stop();
    }

    #[test]
    fn set_rights_grants_and_revokes_the_scopes_on_the_running_host() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load store");
        let record = store
            .add("Pixel 9".into(), vec![1, 2, 3], &[Scope::UsageRead])
            .expect("add device");
        let launch = LaunchConfig {
            data_dir: dir.path().to_path_buf(),
            dev: true,
            bind: Some("127.0.0.1:0".to_string()),
            minimized: false,
        };

        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let (approvals_tx, _approvals_rx) = std::sync::mpsc::channel();
        let runtime = HostRuntime::spawn(launch, events_tx, approvals_tx).expect("spawn");
        match events_rx
            .recv_timeout(Duration::from_secs(30))
            .expect("ready event within timeout")
        {
            HostEvent::Ready(_) => {}
            other => panic!("expected Ready, got {other:?}"),
        }

        let power = [(Scope::SystemPower, true), (Scope::ChatsRead, true)];
        assert_eq!(runtime.set_rights("missing", &power), Ok(false));
        assert_eq!(runtime.set_rights(&record.device_id, &power), Ok(true));
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        let scopes = &saved.get(&record.device_id).expect("device").scope_numbers;
        assert!(scopes.contains(&(Scope::SystemPower as i32)));
        assert!(scopes.contains(&(Scope::ChatsRead as i32)));

        let off = [(Scope::SystemPower, false), (Scope::ChatsRead, false)];
        assert_eq!(runtime.set_rights(&record.device_id, &off), Ok(true));
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        let scopes = &saved.get(&record.device_id).expect("device").scope_numbers;
        assert!(!scopes.contains(&(Scope::SystemPower as i32)));
        assert!(!scopes.contains(&(Scope::ChatsRead as i32)));
        assert!(
            scopes.contains(&(Scope::UsageRead as i32)),
            "other rights stay"
        );
        runtime.stop();
    }

    #[test]
    fn macros_template_is_created_once_with_starter_contents() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("macros.toml");
        ensure_macros_file(&path).expect("template created");
        let contents = std::fs::read_to_string(&path).expect("read template");
        assert_eq!(contents, STARTER_TEMPLATE);
        assert!(contents.contains("See examples/macros.example.toml"));
        assert!(!contents.contains("[[macros]]"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        std::fs::write(&path, "# custom\n").expect("overwrite");
        ensure_macros_file(&path).expect("existing file kept");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "# custom\n");
    }

    #[test]
    fn a_change_of_address_brings_a_new_code_and_no_change_brings_none() {
        let current = vec!["192.168.1.20:47653".to_string()];
        let found = vec!["10.0.0.7:47653".to_string()];
        // another address: switch to the new list
        let next = vec!["10.0.0.7:47653".to_string()];
        assert_eq!(
            addresses_to_switch_to(&current, &found, next.clone()),
            Some(next)
        );
        // the same addresses: nothing is made new
        assert_eq!(
            addresses_to_switch_to(&current, &current, current.clone()),
            None
        );
    }

    #[test]
    fn with_no_address_at_all_the_old_code_stays() {
        let current = vec!["192.168.1.20:47653".to_string()];
        // Wi-Fi off: nothing found, even though the list the host would build differs
        let next = vec!["127.0.0.1:47653".to_string()];
        assert_eq!(addresses_to_switch_to(&current, &[], next), None);
    }
}
