//! Background host runtime for the desktop app.
//!
//! The GUI thread never touches Tokio. A dedicated OS thread owns a
//! multi-thread Tokio runtime, runs host initialization, binds the listener,
//! serves TLS/WebSocket connections, rotates pairing tokens, and reports to the
//! GUI through `std::sync::mpsc` channels.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use deck_host::config::{DEFAULT_BIND, HostConfig};
use deck_host::devices::DeviceStore;
use deck_host::discovery;
use deck_host::identity::HostIdentity;
use deck_host::input::{InputController, InputSink, MockInputSink, platform_sink};
use deck_host::layout::LayoutStore;
use deck_host::macros::starter::{STARTER_TEMPLATE, create_macros_file_if_missing};
use deck_host::macros::{
    MacroRegistry, MacroService, MacroSettings, MacroStore, SystemMacroActions,
};
use deck_host::media::{
    MediaBackend, MediaService, MediaSettings, MockMediaBackend, platform_backend,
};
use deck_host::pairing::{ApprovalRequest, ClientKind, PairingApprover, PairingManager};
use deck_host::power::{self, PowerBackend, RefusingPowerBackend};
use deck_host::qr::PairingInfo;
use deck_host::server::{DeviceAdmin, Server, ServerDeps, ensure_crypto_provider};
use deck_host::system::{MockSystemSource, NativeSystemSource, SystemService, SystemSource};
use deck_host::usage::{UsageConfig, UsageService, UsageSettings};
use deck_host::web::WebConfig;
use deck_protocol::Scope;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::helpers::{
    advertised_addresses, display_address, display_device_name, refresh_interval,
};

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
    pub ttl_secs: u64,
    pub initial_uri: String,
    /// `https://<address>/#pair=<token>&fp=…&host=…&name=…&addr=…` for browsers,
    /// carrying the app payload; `None` when no address is advertised.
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
        uri: String,
        browser_url: Option<String>,
    },
    Fatal(String),
}

/// A pairing request awaiting an explicit Approve/Deny in the window.
pub struct UiApproval {
    pub device_name: String,
    pub address: String,
    pub scopes: Vec<Scope>,
    /// True when a browser asks to pair.
    pub browser: bool,
    /// Name and last sighting of the phone this request replaces, if any.
    pub replaces: Option<(String, Option<u64>)>,
    pub reply: SyncSender<bool>,
}

/// `PairingApprover` that forwards the request to the GUI and blocks the
/// server's `spawn_blocking` task until the window answers. Dropping the reply
/// (for example when the window closes) denies the request.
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
        let approval = UiApproval {
            device_name: display_device_name(&request.device_name),
            address: display_address(request.remote_addr.as_deref()),
            scopes: request.scopes.clone(),
            browser: request.kind == ClientKind::Browser,
            replaces: request
                .replaces
                .as_ref()
                .map(|device| (display_device_name(&device.name), device.last_seen_ms)),
            reply,
        };
        if self.tx.send(approval).is_err() {
            return false;
        }
        reply_rx.recv().unwrap_or(false)
    }
}

/// The macro catalog as the window edits it: the file-backed store and the
/// live service that runs buttons and publishes them to phones.
pub struct MacroHandles {
    pub store: MacroStore,
    pub service: MacroService,
}

/// Values the host thread publishes once they exist, for the window to use.
#[derive(Default)]
struct HostSlots {
    admin: OnceLock<DeviceAdmin>,
    macros: OnceLock<MacroHandles>,
    layout: OnceLock<Arc<LayoutStore>>,
    runtime: OnceLock<tokio::runtime::Handle>,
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
                // Do not wait for in-flight provider requests when closing.
                runtime.shutdown_background();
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
            .ok_or_else(|| "Open Deck is not running.".to_string())?;
        admin
            .remove_device(device_id)
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// Turn power controls on or off for one paired phone. Turning them off
    /// closes its live connection at once; turning them on applies on the
    /// phone's next connect. Returns whether a device with that id existed.
    pub fn set_power_control(&self, device_id: &str, enabled: bool) -> Result<bool, String> {
        let admin = self
            .slots
            .admin
            .get()
            .ok_or_else(|| "Open Deck is not running.".to_string())?;
        admin
            .set_power_control(device_id, enabled)
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// Remove the older copies of phones listed more than once. Returns how many
    /// were removed.
    pub fn remove_older_duplicates(&self) -> Result<usize, String> {
        let admin = self
            .slots
            .admin
            .get()
            .ok_or_else(|| "Open Deck is not running.".to_string())?;
        admin
            .remove_older_duplicates()
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// Remove every paired phone. Their live connections are closed and none of
    /// them can authenticate again. Returns how many devices were removed.
    pub fn revoke_all_devices(&self) -> Result<usize, String> {
        let admin = self
            .slots
            .admin
            .get()
            .ok_or_else(|| "Open Deck is not running.".to_string())?;
        admin
            .remove_all_devices()
            .map_err(|error| format!("could not update devices.json: {error}"))
    }

    /// The macro catalog, once the host has started. `None` before that.
    pub fn macros(&self) -> Option<&MacroHandles> {
        self.slots.macros.get()
    }

    /// The page layout the phones watch. The window edits it through the same
    /// store the router saves to, so a saved change reaches connected phones.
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
        UsageSettings::default(),
    )
    .await;

    let input = if dev {
        let sink: Arc<dyn InputSink> = Arc::new(MockInputSink::new());
        InputController::new(sink)
    } else {
        InputController::new(platform_sink())
    };
    let macros = MacroService::with_icon_dir(
        registry,
        MacroSettings::default(),
        Arc::new(SystemMacroActions::new(input.clone())),
        data_dir.join("macro-icons"),
    );
    macros.sweep_icons();
    let _ = slots.macros.set(MacroHandles {
        store: MacroStore::new(macros_path.clone(), macros.clone()),
        service: macros.clone(),
    });
    let media_backend: Arc<dyn MediaBackend> = if dev {
        Arc::new(MockMediaBackend::new())
    } else {
        platform_backend(input.clone()).await
    };
    let media = MediaService::start(media_backend, MediaSettings::default());

    let ttl_secs = config.host.pairing_ttl_secs;
    let pairing = PairingManager::new(Duration::from_secs(ttl_secs), SystemTime::now());
    let approver: Arc<dyn PairingApprover> = Arc::new(GuiApprover::new(approvals_tx));
    let layout = Arc::new(LayoutStore::load(data_dir.join("layout.toml")));
    let _ = slots.layout.set(Arc::clone(&layout));
    let power: Arc<dyn PowerBackend> = if dev {
        Arc::new(RefusingPowerBackend)
    } else {
        power::platform_backend()
    };
    let deps = ServerDeps {
        identity: identity.clone(),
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
        web: WebConfig::embedded(config.web.enabled),
    };
    let server = Server::new(deps);
    let pairing = server.pairing();
    let _ = slots.admin.set(server.device_admin());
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
        discover_lan_ipv4(port)
    };
    let addresses = advertised_addresses(&config.host, local_addr, dev, &discovered);
    let _advertiser = discovery::start_best_effort(
        &identity.host_id,
        &identity.host_name,
        local_addr,
        &addresses,
    );

    let initial_token = pairing.rotate_token(SystemTime::now());
    let initial = PairingInfo {
        host_id: &identity.host_id,
        host_name: &identity.host_name,
        addresses: &addresses,
        fingerprint_hex: &fingerprint,
        token_hex: &initial_token.token,
    };
    let initial_uri = initial.deck_uri();
    let initial_browser_url = initial.browser_url();
    let interval = refresh_interval(ttl_secs);
    let info = HostInfo {
        host_name: identity.host_name.clone(),
        addresses: addresses.clone(),
        data_dir: data_dir.display().to_string(),
        ttl_secs,
        initial_uri,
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
        interval,
    });

    let result = tokio::select! {
        _ = &mut shutdown_rx => Ok(()),
        result = server.serve(listener) => result
            .map_err(|error| format!("The Open Deck server stopped unexpectedly: {error}")),
    };
    refresh.abort();
    result
}

struct QrRefresh {
    pairing: Arc<PairingManager>,
    events_tx: Sender<HostEvent>,
    host_id: String,
    host_name: String,
    fingerprint: String,
    addresses: Vec<String>,
    interval: Duration,
}

fn spawn_qr_refresh(config: QrRefresh) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(config.interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let token = config.pairing.rotate_token(SystemTime::now());
            let info = PairingInfo {
                host_id: &config.host_id,
                host_name: &config.host_name,
                addresses: &config.addresses,
                fingerprint_hex: &config.fingerprint,
                token_hex: &token.token,
            };
            let event = HostEvent::PairingCode {
                uri: info.deck_uri(),
                browser_url: info.browser_url(),
            };
            if config.events_tx.send(event).is_err() {
                break;
            }
        }
    })
}

fn discover_lan_ipv4(port: u16) -> Vec<String> {
    let interfaces = match if_addrs::get_if_addrs() {
        Ok(interfaces) => interfaces,
        Err(error) => {
            tracing::debug!(error = %error, "could not enumerate network interfaces");
            return Vec::new();
        }
    };
    let mut found = Vec::new();
    for interface in interfaces {
        let if_addrs::IfAddr::V4(v4) = interface.addr else {
            continue;
        };
        if v4.ip.is_loopback() || v4.ip.is_unspecified() {
            continue;
        }
        let address = format!("{}:{port}", v4.ip);
        if !found.contains(&address) {
            found.push(address);
        }
    }
    found
}

/// Create the starter macros file on first run. An existing file is never overwritten.
fn ensure_macros_file(path: &Path) -> Result<(), std::io::Error> {
    create_macros_file_if_missing(path, STARTER_TEMPLATE)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(approval.address, "192.168.1.50:51234");
        assert_eq!(approval.scopes.len(), 5);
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
        assert_eq!(approval.address, "unknown address");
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
    fn gui_approver_denies_when_gui_channel_is_closed() {
        let (tx, rx) = std::sync::mpsc::channel::<UiApproval>();
        drop(rx);
        let approver = GuiApprover::new(tx);
        assert!(!approver.approve(&sample_request("Phone", Some("10.0.0.5:1234"))));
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
        assert!(info.initial_uri.starts_with("deck://pair?v=1"));
        assert!(info.initial_uri.contains("addr=127.0.0.1%3A"));
        assert_eq!(info.ttl_secs, 300);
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
    fn set_power_control_grants_and_revokes_the_scope_on_the_running_host() {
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

        assert_eq!(runtime.set_power_control("missing", true), Ok(false));
        assert_eq!(runtime.set_power_control(&record.device_id, true), Ok(true));
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        assert!(
            saved
                .get(&record.device_id)
                .expect("device")
                .scope_numbers
                .contains(&(Scope::SystemPower as i32))
        );

        assert_eq!(
            runtime.set_power_control(&record.device_id, false),
            Ok(true)
        );
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        assert!(
            !saved
                .get(&record.device_id)
                .expect("device")
                .scope_numbers
                .contains(&(Scope::SystemPower as i32))
        );
        runtime.stop();
    }

    #[test]
    fn revoke_all_devices_removes_every_paired_phone_from_the_running_host() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load store");
        store
            .add("Pixel 9".into(), vec![1, 2, 3], &[Scope::UsageRead])
            .expect("add first device");
        store
            .add("Old Tablet".into(), vec![4, 5, 6], &[Scope::SystemRead])
            .expect("add second device");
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

        assert_eq!(runtime.revoke_all_devices(), Ok(2));
        assert_eq!(runtime.revoke_all_devices(), Ok(0));
        let saved = DeviceStore::load(dir.path()).expect("reload store");
        assert!(saved.list().is_empty(), "removal is persisted");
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
}
