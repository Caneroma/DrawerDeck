use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use clap::Parser;
use deck_host::config::{DEFAULT_BIND, HostConfig, HostSection};
use deck_host::devices::DeviceStore;
use deck_host::identity::HostIdentity;
use deck_host::input::{InputController, InputSink, MockInputSink, platform_sink};
use deck_host::macros::{MacroRegistry, MacroService, MacroSettings};
use deck_host::pairing::{ApprovalRequest, PairingApprover, PairingManager};
use deck_host::qr::{encode_pairing_uri, render_terminal_qr};
use deck_host::server::{Server, ServerDeps, ensure_crypto_provider};
use deck_host::system::{MockSystemSource, NativeSystemSource, SystemService, SystemSource};
use deck_host::usage::{UsageConfig, UsageService, UsageSettings};
use deck_protocol::Scope;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

const DEV_BIND: &str = "127.0.0.1:47653";
const MACROS_TEMPLATE: &str = r#"# Deck host macros.
# Define host-owned macros as [[macros]] tables; see examples/macros.example.toml.
"#;

#[derive(Debug, Parser)]
#[command(name = "deck-host", version, about = "Deck host TLS WebSocket server")]
struct Cli {
    /// Directory for identity, devices, config, macros, and cache files.
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Path to the host TOML config file.
    #[arg(long)]
    config: Option<PathBuf>,

    /// Path to the macros TOML file.
    #[arg(long)]
    macros: Option<PathBuf>,

    /// Address to bind, such as 0.0.0.0:47653.
    #[arg(long)]
    bind: Option<String>,

    /// Use simulated usage, system telemetry, and input for local testing.
    #[arg(long)]
    dev: bool,

    /// Extra host:port address to advertise in the pairing payload.
    #[arg(long = "advertise")]
    advertise: Vec<String>,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    init_tracing();
    ensure_crypto_provider();
    if let Err(error) = run(cli).await {
        eprintln!("deck-host: {error}");
        std::process::exit(1);
    }
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = cli.data_dir.unwrap_or_else(default_data_dir);
    std::fs::create_dir_all(&data_dir)?;

    let config_path = cli.config.unwrap_or_else(|| data_dir.join("config.toml"));
    let mut config = HostConfig::load_or_create(&config_path)?;

    let dev = cli.dev || config.host.dev;
    config.host.dev = dev;
    let bind = match cli.bind {
        Some(bind) => bind,
        None if dev && config.host.bind == DEFAULT_BIND => DEV_BIND.to_string(),
        None => config.host.bind.clone(),
    };

    let macros_path = cli.macros.unwrap_or_else(|| data_dir.join("macros.toml"));
    ensure_macros_file(&macros_path, dev, &data_dir)?;
    let registry = MacroRegistry::load(&macros_path)?;
    let macros = MacroService::new(registry, MacroSettings::default());

    let identity = HostIdentity::load_or_create(&data_dir, config.host.name.as_deref())?;
    let devices = DeviceStore::load(&data_dir)?;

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

    let pairing = PairingManager::new(
        Duration::from_secs(config.host.pairing_ttl_secs),
        SystemTime::now(),
    );
    let approver: Arc<dyn PairingApprover> = Arc::new(TerminalApprover::new());
    let deps = ServerDeps {
        identity: identity.clone(),
        devices,
        pairing,
        approver,
        usage,
        system,
        macros,
        input,
    };
    let server = Server::new(deps);
    let pairing = server.pairing();

    let listener = TcpListener::bind(&bind).await?;
    let local_addr = listener.local_addr()?;
    let port = local_addr.port();
    let addresses = advertised_addresses(&config.host, &cli.advertise, port, dev);

    let initial_token = pairing.rotate_token(SystemTime::now());
    let reprint_interval =
        Duration::from_secs(config.host.pairing_ttl_secs.saturating_sub(60).max(30));

    tracing::info!(
        bind = %local_addr,
        dev,
        data_dir = %data_dir.display(),
        config = %config_path.display(),
        macros = %macros_path.display(),
        advertised = ?addresses,
        "deck-host starting"
    );
    print_pairing_panel(
        &identity,
        &addresses,
        &initial_token.token,
        Some(reprint_interval),
        dev,
    )?;

    spawn_qr_reprint(
        Arc::clone(&pairing),
        identity,
        addresses,
        reprint_interval,
        dev,
    );

    server.serve(listener).await?;
    Ok(())
}

fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
        .join("deck")
}

fn advertised_addresses(
    host: &HostSection,
    cli_advertise: &[String],
    port: u16,
    dev: bool,
) -> Vec<String> {
    let mut addresses = Vec::new();
    for address in host.advertised_addrs.iter().chain(cli_advertise.iter()) {
        push_unique(&mut addresses, address.trim());
    }
    for address in discover_lan_ipv4(port) {
        push_unique(&mut addresses, &address);
    }
    if dev {
        push_unique(&mut addresses, &format!("127.0.0.1:{port}"));
    }
    if addresses.is_empty() {
        addresses.push(format!("127.0.0.1:{port}"));
    }
    addresses
}

fn push_unique(addresses: &mut Vec<String>, candidate: &str) {
    if candidate.is_empty() || addresses.iter().any(|existing| existing == candidate) {
        return;
    }
    addresses.push(candidate.to_string());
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
        push_unique(&mut found, &format!("{}:{port}", v4.ip));
    }
    found
}

fn print_pairing_panel(
    identity: &HostIdentity,
    addresses: &[String],
    token: &str,
    reprint_interval: Option<Duration>,
    dev: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let fingerprint = identity.fingerprint()?;
    let uri = encode_pairing_uri(
        &identity.host_id,
        &identity.host_name,
        addresses,
        &fingerprint,
        token,
    );
    let qr = render_terminal_qr(&uri)?;

    println!();
    println!(
        "Deck host \"{}\" ({})",
        identity.host_name, identity.host_id
    );
    println!("Mode: {}", if dev { "dev (simulated)" } else { "live" });
    println!("Fingerprint (SHA-256): {fingerprint}");
    println!("Addresses: {}", addresses.join(", "));
    if let Some(interval) = reprint_interval {
        println!(
            "Pairing code refreshes in {} seconds and expires after its TTL.",
            interval.as_secs()
        );
    }
    println!();
    println!("{qr}");
    println!("Pairing link: {uri}");
    println!("Scan the QR or paste the link in the Deck app, then approve the request here.");
    println!();
    Ok(())
}

fn spawn_qr_reprint(
    pairing: Arc<PairingManager>,
    identity: HostIdentity,
    addresses: Vec<String>,
    interval: Duration,
    dev: bool,
) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let token = pairing.rotate_token(SystemTime::now());
            if let Err(error) =
                print_pairing_panel(&identity, &addresses, &token.token, Some(interval), dev)
            {
                tracing::warn!(error = %error, "failed to print refreshed pairing code");
            }
        }
    });
}

fn ensure_macros_file(
    path: &Path,
    dev: bool,
    data_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let contents = if dev {
        dev_macros_toml(data_dir)
    } else {
        MACROS_TEMPLATE.to_string()
    };

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => {
            file.write_all(contents.as_bytes())?;
            file.sync_all()?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn dev_macros_toml(data_dir: &Path) -> String {
    let dir = data_dir.to_string_lossy();
    let dir = toml_string(&dir);
    let (echo_command, echo_args, list_command, list_args) = dev_platform_macros(&dir);

    format!(
        r##"# Deck dev sample macros (generated for --dev).
[[macros]]
id = "echo_hello"
label = "Echo Hello"
description = "Print a greeting (dev sample)"
group = "Dev"
icon = ">_"
color = "#5EEAD4"
confirm = false
command = "{echo_command}"
args = {echo_args}
timeout_secs = 10

[[macros]]
id = "list_data_directory"
label = "List Data Directory"
description = "List the Deck data directory (dev sample)"
group = "Dev"
icon = ">_"
color = "#60A5FA"
confirm = false
command = "{list_command}"
args = {list_args}
timeout_secs = 10
"##
    )
}

#[cfg(windows)]
fn dev_platform_macros(dir: &str) -> (String, String, String, String) {
    (
        "cmd".to_string(),
        r#"["/C", "echo hello"]"#.to_string(),
        "cmd".to_string(),
        format!(r#"["/C", "dir", {dir}]"#),
    )
}

#[cfg(not(windows))]
fn dev_platform_macros(dir: &str) -> (String, String, String, String) {
    (
        "sh".to_string(),
        r#"["-c", "echo hello"]"#.to_string(),
        "sh".to_string(),
        format!(r#"["-c", "ls -la \"$1\"", "deck", {dir}]"#),
    )
}

fn toml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                out.push_str(&format!("\\u{:04X}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

struct TerminalApprover {
    stdin_lock: Mutex<()>,
}

impl TerminalApprover {
    fn new() -> Self {
        Self {
            stdin_lock: Mutex::new(()),
        }
    }
}

impl PairingApprover for TerminalApprover {
    fn approve(&self, request: &ApprovalRequest) -> bool {
        let _guard = self
            .stdin_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let scopes = if request.scopes.is_empty() {
            "no scopes".to_string()
        } else {
            request
                .scopes
                .iter()
                .map(|scope| scope_label(*scope))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let address = request.remote_addr.as_deref().unwrap_or("unknown address");
        print!(
            "Approve \"{}\" requesting {} from {}? [y/N] ",
            request.device_name, scopes, address
        );
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(_) => {
                let answer = line.trim().to_ascii_lowercase();
                answer == "y" || answer == "yes"
            }
            Err(_) => false,
        }
    }
}

fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::UsageRead => "usage read",
        Scope::SystemRead => "system read",
        Scope::MacrosRead => "macros read",
        Scope::MacrosRun => "macros run",
        Scope::InputControl => "input control",
        Scope::Unspecified => "unspecified",
    }
}
