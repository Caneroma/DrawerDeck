use std::fs::OpenOptions;
use std::io::{IsTerminal, Write};
use std::net::SocketAddr;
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
const PANEL_LABEL_WIDTH: usize = 12;
const APPROVAL_LABEL_WIDTH: usize = 16;
const LINE_WIDTH: usize = 80;
const MACROS_TEMPLATE: &str = r##"# Deck host macros.
#
# Define host-owned commands as [[macros]] tables. Macros run only on this PC;
# phones receive each macro's label, description, group, and appearance, never
# its command, arguments, working directory, or environment.
#
# Example:
#   [[macros]]
#   id = "echo_hello"          # lowercase letters, digits, - or _
#   label = "Echo Hello"       # shown on the phone (1-48 characters)
#   description = "Print a greeting"
#   group = "Utilities"        # optional grouping on the phone
#   icon = ">_"                # optional short glyph
#   color = "#5EEAD4"          # optional #RRGGBB accent
#   confirm = false            # require confirmation on the phone
#   command = "echo"
#   args = ["hello"]           # passed as an argv array, never through a shell
#   timeout_secs = 30          # 1-3600 seconds
#   # cwd = "C:\\path\\to\\folder"
#   # env = { KEY = "value" }
#
# See examples/macros.example.toml for a complete file.
"##;

const HELP_AFTER: &str = "\
Examples:
  # Local simulated host for development (loopback only):
  deck-host --dev --data-dir .deck-dev --bind 127.0.0.1:47653

  # Live host on the LAN, advertising this PC's address:
  deck-host --advertise 192.168.1.20:47653

  # Custom config, macros, and data directory:
  deck-host --data-dir ./deck-data --config deck.toml --macros macros.toml

Run `deck-host --dev` to try pairing without provider credentials or PC input.";

#[derive(Debug, Parser)]
#[command(
    name = "deck-host",
    version,
    about = "Connect the Deck Android app to this PC over your local network.",
    after_help = HELP_AFTER
)]
struct Cli {
    /// Directory for all Deck data files and cache
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Host settings file (TOML); defaults in data dir
    #[arg(long)]
    config: Option<PathBuf>,

    /// Macros file (TOML); defaults in data dir
    #[arg(long)]
    macros: Option<PathBuf>,

    /// Address to listen on, e.g. 0.0.0.0:47653
    #[arg(long)]
    bind: Option<String>,

    /// Simulate usage, sensors, and input for testing
    #[arg(long)]
    dev: bool,

    /// Extra address:port for phones (may be repeated)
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
    tracing_subscriber::fmt()
        .compact()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .without_time()
        .with_ansi(std::io::stderr().is_terminal())
        .init();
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
    let addresses = advertised_addresses(&config.host, &cli.advertise, local_addr, dev);

    let initial_token = pairing.rotate_token(SystemTime::now());
    let reprint_interval =
        Duration::from_secs(config.host.pairing_ttl_secs.saturating_sub(60).max(30));

    tracing::debug!(
        bind = %local_addr,
        dev,
        data_dir = %data_dir.display(),
        config = %config_path.display(),
        macros = %macros_path.display(),
        advertised = ?addresses,
        "deck-host starting"
    );
    let panel_data = PairingPanelData {
        host_id: identity.host_id.clone(),
        host_name: identity.host_name.clone(),
        fingerprint: identity.fingerprint()?,
        addresses,
        data_dir: data_dir.display().to_string(),
        config_path: config_path.display().to_string(),
        macros_path: macros_path.display().to_string(),
        port,
        reprint_interval: Some(reprint_interval),
        dev,
    };
    print_pairing_panel(&panel_data, &initial_token.token, false)?;

    spawn_qr_reprint(Arc::clone(&pairing), panel_data, reprint_interval);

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
    local_addr: SocketAddr,
    dev: bool,
) -> Vec<String> {
    let port = local_addr.port();
    let bind_is_loopback = local_addr.ip().is_loopback();
    let loopback_addr = bind_is_loopback.then(|| local_addr.to_string());
    let discovered = if bind_is_loopback {
        Vec::new()
    } else {
        discover_lan_ipv4(port)
    };
    select_advertised_addresses(
        host,
        cli_advertise,
        port,
        dev,
        bind_is_loopback,
        loopback_addr.as_deref(),
        &discovered,
    )
}

fn select_advertised_addresses(
    host: &HostSection,
    cli_advertise: &[String],
    port: u16,
    dev: bool,
    bind_is_loopback: bool,
    loopback_addr: Option<&str>,
    discovered_lan: &[String],
) -> Vec<String> {
    let mut addresses = Vec::new();
    for address in host.advertised_addrs.iter().chain(cli_advertise.iter()) {
        push_unique(&mut addresses, address.trim());
    }
    if bind_is_loopback {
        if let Some(address) = loopback_addr {
            push_unique(&mut addresses, address);
        }
    } else {
        for address in discovered_lan {
            push_unique(&mut addresses, address);
        }
        if dev {
            push_unique(&mut addresses, &format!("127.0.0.1:{port}"));
        }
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

#[derive(Clone)]
struct PairingPanelData {
    host_id: String,
    host_name: String,
    fingerprint: String,
    addresses: Vec<String>,
    data_dir: String,
    config_path: String,
    macros_path: String,
    port: u16,
    reprint_interval: Option<Duration>,
    dev: bool,
}

fn print_pairing_panel(
    data: &PairingPanelData,
    token: &str,
    refresh: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let uri = encode_pairing_uri(
        &data.host_id,
        &data.host_name,
        &data.addresses,
        &data.fingerprint,
        token,
    );
    let qr = render_terminal_qr(&uri)?;
    let panel = if refresh {
        format_pairing_refresh(data, &uri, &qr)
    } else {
        format_pairing_panel(data, &uri, &qr)
    };
    print!("{panel}");
    let _ = std::io::stdout().flush();
    Ok(())
}

fn push_labeled(out: &mut String, label: &str, value: &str, label_width: usize) {
    if !label.is_empty() && label_width + 2 + value.chars().count() <= LINE_WIDTH {
        out.push_str(&format!(
            "{label:<label_width$}  {value}\n",
            label_width = label_width
        ));
    } else if !label.is_empty() {
        out.push_str(label);
        out.push('\n');
        out.push_str("  ");
        out.push_str(value);
        out.push('\n');
    } else {
        out.push_str(&" ".repeat(label_width + 2));
        out.push_str(value);
        out.push('\n');
    }
}

fn push_addresses(out: &mut String, addresses: &[String]) {
    if addresses.is_empty() {
        push_labeled(out, "Addresses", "(none)", PANEL_LABEL_WIDTH);
        return;
    }
    let joined = addresses.join(", ");
    if PANEL_LABEL_WIDTH + 2 + joined.chars().count() <= LINE_WIDTH {
        push_labeled(out, "Addresses", &joined, PANEL_LABEL_WIDTH);
        return;
    }
    out.push_str("Addresses\n");
    for address in addresses {
        if 2 + address.chars().count() <= LINE_WIDTH {
            out.push_str("  ");
            out.push_str(address);
            out.push('\n');
        } else {
            push_labeled(out, "", address, PANEL_LABEL_WIDTH);
        }
    }
}

fn is_loopback_only(addresses: &[String]) -> bool {
    !addresses.is_empty() && addresses.iter().all(|address| is_loopback_address(address))
}

fn is_loopback_address(address: &str) -> bool {
    if let Ok(socket) = address.parse::<std::net::SocketAddr>() {
        return socket.ip().is_loopback();
    }
    let host = address
        .rsplit_once(':')
        .map_or(address, |(host, _port)| host)
        .trim_matches(['[', ']']);
    host.eq_ignore_ascii_case("localhost")
}

fn format_pairing_panel(data: &PairingPanelData, uri: &str, qr: &str) -> String {
    let mut out = String::new();
    out.push_str("D E C K   H O S T\n\n");
    out.push_str("Connect your phone to this PC.\n\n");

    push_labeled(&mut out, "Host name", &data.host_name, PANEL_LABEL_WIDTH);
    push_labeled(&mut out, "Host id", &data.host_id, PANEL_LABEL_WIDTH);
    let mode = if data.dev {
        "Development — simulated usage, sensors, and input"
    } else {
        "Live — real providers and PC sensors"
    };
    push_labeled(&mut out, "Mode", mode, PANEL_LABEL_WIDTH);
    push_addresses(&mut out, &data.addresses);
    push_labeled(&mut out, "Data dir", &data.data_dir, PANEL_LABEL_WIDTH);
    push_labeled(&mut out, "Config", &data.config_path, PANEL_LABEL_WIDTH);
    push_labeled(&mut out, "Macros", &data.macros_path, PANEL_LABEL_WIDTH);
    out.push_str("SHA-256 fingerprint\n  ");
    out.push_str(&data.fingerprint);
    out.push('\n');

    if data.dev && is_loopback_only(&data.addresses) {
        out.push('\n');
        out.push_str("Note: 127.0.0.1 works only on this PC or an emulator.\n");
        out.push_str("For a real phone, use --bind 0.0.0.0:47653 or --advertise.\n");
    } else if !data.dev {
        out.push('\n');
        out.push_str(&format!(
            "Use the same Wi-Fi/LAN as your phone. Allow TCP {} on private\n",
            data.port
        ));
        out.push_str("networks if your firewall asks.\n");
    }

    out.push('\n');
    out.push_str("PAIR A PHONE\n");
    out.push_str("  1. Open Deck on your phone and tap Scan QR on PC.\n");
    out.push_str("  2. Scan the QR code below, or paste the pairing link.\n");
    out.push_str("  3. Approve the request that appears here on this PC.\n");

    out.push('\n');
    out.push_str(qr);
    if !qr.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("Pairing link: {uri}\n"));

    out.push('\n');
    if let Some(interval) = data.reprint_interval {
        out.push_str(&format!(
            "A fresh code prints automatically every {} seconds. Each code is single-use.\n",
            interval.as_secs()
        ));
    }
    out.push_str("Only approve a phone you just tried to pair.\n");
    out
}

fn format_pairing_refresh(data: &PairingPanelData, uri: &str, qr: &str) -> String {
    let mut out = String::new();
    out.push_str("\nNEW PAIRING CODE\n\n");
    if let Some(interval) = data.reprint_interval {
        out.push_str(&format!(
            "A fresh code prints automatically every {} seconds.\n",
            interval.as_secs()
        ));
    }
    out.push_str("The previous code no longer works.\n\n");

    out.push_str(qr);
    if !qr.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("Pairing link: {uri}\n"));

    out.push('\n');
    out.push_str("Each code is single-use. Only approve a phone you just tried to pair.\n");
    out
}

fn spawn_qr_reprint(pairing: Arc<PairingManager>, data: PairingPanelData, interval: Duration) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let token = pairing.rotate_token(SystemTime::now());
            if let Err(error) = print_pairing_panel(&data, &token.token, true) {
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
        r##"# Sample macros generated for --dev (safe local commands for testing).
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
        print!("{}", format_approval_request(request));
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(_) => parse_approval_answer(&line),
            Err(_) => false,
        }
    }
}

fn format_approval_request(request: &ApprovalRequest) -> String {
    let mut out = String::from("\nPAIRING REQUEST\n\n");
    push_labeled(
        &mut out,
        "Device",
        &request.device_name,
        APPROVAL_LABEL_WIDTH,
    );
    let address = request.remote_addr.as_deref().unwrap_or("unknown address");
    push_labeled(&mut out, "Address", address, APPROVAL_LABEL_WIDTH);
    if request.scopes.is_empty() {
        push_labeled(&mut out, "Requested access", "None", APPROVAL_LABEL_WIDTH);
    } else {
        for (index, scope) in request.scopes.iter().enumerate() {
            let label = if index == 0 { "Requested access" } else { "" };
            push_labeled(&mut out, label, scope_label(*scope), APPROVAL_LABEL_WIDTH);
        }
    }
    out.push('\n');
    out.push_str("Only approve if you just scanned a pairing code on this PC.\n");
    out.push_str("Approve this phone? [y/N] ");
    out
}

fn parse_approval_answer(line: &str) -> bool {
    let answer = line.trim().to_ascii_lowercase();
    answer == "y" || answer == "yes"
}

fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::UsageRead => "Usage limits",
        Scope::SystemRead => "PC metrics",
        Scope::MacrosRead => "Macros (view)",
        Scope::MacrosRun => "Macros (run)",
        Scope::InputControl => "Mouse & keyboard",
        Scope::Unspecified => "Unspecified access",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_panel(dev: bool, addresses: &[&str]) -> PairingPanelData {
        PairingPanelData {
            host_id: "00000000-0000-4000-8000-000000000001".to_string(),
            host_name: "Studio PC".to_string(),
            fingerprint: "ab".repeat(32),
            addresses: addresses.iter().map(|a| (*a).to_string()).collect(),
            data_dir: "/var/lib/deck".to_string(),
            config_path: "/var/lib/deck/config.toml".to_string(),
            macros_path: "/var/lib/deck/macros.toml".to_string(),
            port: 47653,
            reprint_interval: Some(Duration::from_secs(240)),
            dev,
        }
    }

    fn sample_uri(token: &str) -> String {
        format!(
            "deck://pair?v=1&host=00000000-0000-4000-8000-000000000001&name=Studio%20PC&addr=127.0.0.1%3A47653&fp={}&token={token}",
            "cd".repeat(32)
        )
    }

    fn assert_lines_within_width(text: &str) {
        for line in text.lines() {
            assert!(
                line.chars().count() <= LINE_WIDTH,
                "line exceeds {LINE_WIDTH} columns ({}): {line}",
                line.chars().count()
            );
        }
    }

    #[test]
    fn dev_panel_has_hierarchy_metadata_qr_and_link() {
        let data = sample_panel(true, &["127.0.0.1:47653"]);
        let uri = sample_uri("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
        let qr = render_terminal_qr(&uri).expect("qr renders");
        let panel = format_pairing_panel(&data, &uri, &qr);

        assert!(panel.contains("D E C K   H O S T"));
        assert!(panel.contains("Connect your phone to this PC."));
        assert!(panel.contains("Host name"));
        assert!(panel.contains("Studio PC"));
        assert!(panel.contains(&data.host_id));
        assert!(panel.contains("Development — simulated usage, sensors, and input"));
        assert!(!panel.contains("Live — real providers and PC sensors"));
        assert!(panel.contains("127.0.0.1:47653"));
        assert!(panel.contains("Data dir"));
        assert!(panel.contains("/var/lib/deck"));
        assert!(panel.contains("Config"));
        assert!(panel.contains("Macros"));
        assert!(panel.contains("SHA-256 fingerprint"));
        assert!(panel.contains(&data.fingerprint));
        assert!(panel.contains("--bind 0.0.0.0:47653"));
        assert!(panel.contains("--advertise"));
        assert!(panel.contains("PAIR A PHONE"));
        assert!(panel.contains("Scan QR on PC"));
        assert!(panel.contains("paste the pairing link"));
        assert!(panel.contains("Approve the request"));
        assert!(panel.contains("A fresh code prints automatically every 240 seconds."));
        assert!(panel.contains("single-use"));
        assert!(panel.contains("Only approve a phone you just tried to pair."));
        assert!(panel.contains(&qr));
        assert!(panel.contains(&format!("Pairing link: {uri}\n")));

        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        for line in panel.lines() {
            if line.contains(token) {
                assert!(
                    line.starts_with("Pairing link: deck://pair?"),
                    "token leaked into unrelated panel line: {line}"
                );
            }
        }
    }

    #[test]
    fn panel_text_fits_eighty_columns_and_wraps_long_values() {
        let mut data = sample_panel(
            true,
            &[
                "192.168.100.200:47653",
                "192.168.100.201:47653",
                "127.0.0.1:47653",
            ],
        );
        data.data_dir =
            "/home/user/very/long/path/that/needs/its/own/line/data-directory".to_string();
        data.config_path =
            "/home/user/very/long/path/that/needs/its/own/line/config.toml".to_string();
        data.macros_path =
            "/home/user/very/long/path/that/needs/its/own/line/macros.toml".to_string();
        let uri = "deck://pair?v=1&short=1";
        let panel = format_pairing_panel(&data, uri, "QR");
        assert_lines_within_width(&panel);

        let refresh = format_pairing_refresh(&data, uri, "QR");
        assert_lines_within_width(&refresh);

        let approval = format_approval_request(&ApprovalRequest {
            device_name: "Pixel 9 Pro XL with a long but plausible device name".to_string(),
            scopes: vec![
                Scope::UsageRead,
                Scope::SystemRead,
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::InputControl,
            ],
            remote_addr: Some("192.168.100.200:51234".to_string()),
        });
        assert_lines_within_width(&approval);
    }

    #[test]
    fn live_panel_distinguishes_live_mode_and_lan_note() {
        let data = sample_panel(false, &["192.168.1.20:47653"]);
        let uri = sample_uri("token");
        let panel = format_pairing_panel(&data, &uri, "QR");

        assert!(panel.contains("Live — real providers and PC sensors"));
        assert!(!panel.contains("Development — simulated usage"));
        assert!(panel.contains("Use the same Wi-Fi/LAN as your phone."));
        assert!(panel.contains("Allow TCP 47653 on private"));
        assert!(!panel.contains("--bind 0.0.0.0:47653"));
        assert!(panel.contains("Pairing link: deck://pair?"));
        assert!(panel.contains("QR"));
    }

    #[test]
    fn dev_panel_with_lan_address_skips_loopback_note() {
        let data = sample_panel(true, &["192.168.1.20:47653", "127.0.0.1:47653"]);
        let panel = format_pairing_panel(&data, "deck://pair?v=1", "QR");
        assert!(!panel.contains("Note: 127.0.0.1 works only on this PC"));
        assert!(!panel.contains("Allow TCP 47653"));
    }

    #[test]
    fn loopback_address_detection() {
        assert!(is_loopback_only(&["127.0.0.1:47653".to_string()]));
        assert!(is_loopback_only(&["[::1]:47653".to_string()]));
        assert!(is_loopback_only(&["localhost:47653".to_string()]));
        assert!(!is_loopback_only(&[]));
        assert!(!is_loopback_only(&[
            "192.168.1.20:47653".to_string(),
            "127.0.0.1:47653".to_string()
        ]));
    }

    #[test]
    fn loopback_bind_skips_discovered_addresses_and_shows_lan_note() {
        let discovered = vec![
            "192.168.0.123:47653".to_string(),
            "172.18.0.1:47653".to_string(),
        ];
        let addresses = select_advertised_addresses(
            &HostSection::default(),
            &[],
            47653,
            true,
            true,
            Some("127.0.0.1:47653"),
            &discovered,
        );
        assert_eq!(addresses, vec!["127.0.0.1:47653".to_string()]);

        let mut data = sample_panel(true, &[]);
        data.addresses = addresses;
        let panel = format_pairing_panel(&data, "deck://pair?v=1", "QR");
        assert!(panel.contains("Note: 127.0.0.1 works only on this PC or an emulator."));
        assert!(panel.contains("127.0.0.1:47653"));
        assert!(!panel.contains("192.168.0.123"));
        assert!(!panel.contains("172.18.0.1"));
    }

    #[test]
    fn loopback_bind_keeps_explicit_addresses_without_discovery() {
        let host = HostSection {
            advertised_addrs: vec!["192.168.1.4:1234".to_string()],
            ..HostSection::default()
        };
        let addresses = select_advertised_addresses(
            &host,
            &["10.0.0.5:47653".to_string()],
            47653,
            true,
            true,
            Some("127.0.0.1:47653"),
            &["192.168.0.123:47653".to_string()],
        );
        assert_eq!(
            addresses,
            vec![
                "192.168.1.4:1234".to_string(),
                "10.0.0.5:47653".to_string(),
                "127.0.0.1:47653".to_string(),
            ]
        );
        assert!(
            !addresses
                .iter()
                .any(|address| address == "192.168.0.123:47653")
        );

        let non_dev = select_advertised_addresses(
            &HostSection::default(),
            &[],
            47653,
            false,
            true,
            Some("[::1]:47653"),
            &["192.168.0.123:47653".to_string()],
        );
        assert_eq!(non_dev, vec!["[::1]:47653".to_string()]);
    }

    #[test]
    fn non_loopback_bind_keeps_discovered_and_dev_loopback_behavior() {
        let host = HostSection::default();
        let discovered = vec![
            "192.168.0.123:47653".to_string(),
            "172.18.0.1:47653".to_string(),
        ];
        let dev_addresses =
            select_advertised_addresses(&host, &[], 47653, true, false, None, &discovered);
        assert_eq!(
            dev_addresses,
            vec![
                "192.168.0.123:47653".to_string(),
                "172.18.0.1:47653".to_string(),
                "127.0.0.1:47653".to_string(),
            ]
        );

        let live_addresses = select_advertised_addresses(
            &HostSection::default(),
            &["10.0.0.5:47653".to_string()],
            47653,
            false,
            false,
            None,
            &["192.168.0.123:47653".to_string()],
        );
        assert_eq!(
            live_addresses,
            vec![
                "10.0.0.5:47653".to_string(),
                "192.168.0.123:47653".to_string(),
            ]
        );
    }

    #[test]
    fn refresh_panel_is_distinct_and_concise() {
        let data = sample_panel(true, &["127.0.0.1:47653"]);
        let uri = sample_uri("fresh-token");
        let qr = "QR-REFRESH-STUB\n";
        let refresh = format_pairing_refresh(&data, &uri, qr);

        assert!(refresh.starts_with("\nNEW PAIRING CODE\n"));
        assert!(refresh.contains("A fresh code prints automatically every 240 seconds."));
        assert!(refresh.contains("The previous code no longer works."));
        assert!(refresh.contains(qr));
        assert!(refresh.contains(&format!("Pairing link: {uri}\n")));
        assert!(refresh.contains("single-use"));
        assert!(refresh.contains("Only approve a phone you just tried to pair."));
        assert!(!refresh.contains("Host name"));
        assert!(!refresh.contains("Data dir"));
        assert!(!refresh.contains(&data.fingerprint));
        assert!(!refresh.contains("INFO"));
        assert!(!refresh.contains("WARN"));
    }

    #[test]
    fn approval_request_is_calm_explicit_and_lists_all_scopes() {
        let request = ApprovalRequest {
            device_name: "Pixel 9".to_string(),
            scopes: vec![
                Scope::UsageRead,
                Scope::SystemRead,
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::InputControl,
            ],
            remote_addr: Some("192.168.1.50:51234".to_string()),
        };
        let prompt = format_approval_request(&request);

        assert!(prompt.starts_with("\nPAIRING REQUEST\n\n"));
        assert!(prompt.contains("Device"));
        assert!(prompt.contains("Pixel 9"));
        assert!(prompt.contains("Address"));
        assert!(prompt.contains("192.168.1.50:51234"));
        assert!(prompt.contains("Requested access"));
        assert!(prompt.contains("Usage limits"));
        assert!(prompt.contains("PC metrics"));
        assert!(prompt.contains("Macros (view)"));
        assert!(prompt.contains("Macros (run)"));
        assert!(prompt.contains("Mouse & keyboard"));
        assert!(prompt.contains("Only approve if you just scanned a pairing code on this PC."));
        assert!(prompt.ends_with("Approve this phone? [y/N] "));
        assert!(!prompt.contains("token"));
    }

    #[test]
    fn approval_request_handles_missing_address_and_empty_scopes() {
        let prompt = format_approval_request(&ApprovalRequest {
            device_name: "Test Phone".to_string(),
            scopes: vec![],
            remote_addr: None,
        });
        assert!(prompt.contains("unknown address"));
        assert!(prompt.contains("Requested access  None"));

        let unspecified = format_approval_request(&ApprovalRequest {
            device_name: "Old Phone".to_string(),
            scopes: vec![Scope::Unspecified],
            remote_addr: Some("10.0.0.5:1234".to_string()),
        });
        assert!(unspecified.contains("Unspecified access"));
    }

    #[test]
    fn approval_answers_default_to_deny() {
        assert!(parse_approval_answer("y\n"));
        assert!(parse_approval_answer("Y\n"));
        assert!(parse_approval_answer("yes\n"));
        assert!(parse_approval_answer("  YeS  \n"));
        assert!(!parse_approval_answer("\n"));
        assert!(!parse_approval_answer("n\n"));
        assert!(!parse_approval_answer("no\n"));
        assert!(!parse_approval_answer("yep\n"));
        assert!(!parse_approval_answer("yes please\n"));
        assert!(!parse_approval_answer(""));
    }

    #[test]
    fn macros_template_is_comment_only_and_documents_fields() {
        assert!(MACROS_TEMPLATE.contains("See examples/macros.example.toml"));
        assert!(MACROS_TEMPLATE.contains("timeout_secs"));
        for line in MACROS_TEMPLATE.lines() {
            let trimmed = line.trim();
            assert!(
                trimmed.is_empty() || trimmed.starts_with('#'),
                "template should not define active macros: {line}"
            );
        }
    }
}
