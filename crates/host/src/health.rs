//! Host health checks for the desktop window, and the Linux helper that grants
//! virtual mouse and keyboard access.
//!
//! [`run_health_checks`] is pure: it reads the system only through a
//! [`HealthProbe`], so every branch can be tested with a fake. [`SystemProbe`] is
//! the real implementation.

mod probe;

use std::time::Duration;

use async_trait::async_trait;

pub use probe::SystemProbe;

/// Severity of one health check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    /// Nothing needs to change.
    Ok,
    /// Works, but a phone may not connect until something changes.
    Warn,
    /// Mouse and keyboard control will not work until the user acts.
    Action,
}

/// Fix the desktop window can offer for a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthFix {
    /// Runs [`apply_linux_input_fix`] through polkit.
    EnableLinuxInput,
    /// A shell command the user copies into a terminal.
    CopyCommand(String),
}

/// Result of one health check, ready for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheck {
    pub id: &'static str,
    pub status: HealthStatus,
    pub title: String,
    pub detail: String,
    pub fix: Option<HealthFix>,
}

/// Operating system family as seen by the health checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    Linux,
    Windows,
    Other,
}

/// Read-only view of the system used by [`run_health_checks`].
pub trait HealthProbe {
    fn os(&self) -> HostOs;
    /// True when the listener is bound to a loopback address only.
    fn bind_is_loopback(&self) -> bool;
    /// Non-loopback IPv4 addresses of this PC, as plain IP text.
    fn lan_addresses(&self) -> Vec<String>;
    /// Whether `/dev/uinput` exists.
    fn uinput_node_exists(&self) -> bool;
    /// Whether the current user can write to `/dev/uinput`.
    fn uinput_writable(&self) -> bool;
    /// `Some(true)` when ufw is enabled, `Some(false)` when it is disabled, and
    /// `None` when its configuration cannot be read.
    fn ufw_enabled(&self) -> Option<bool>;
    /// Whether firewalld reports that it is running.
    fn firewalld_running(&self) -> bool;
}

/// Runs every health check for a listener on `port`.
///
/// This call blocks for up to 2 seconds while it checks firewalld, so call it off
/// the UI thread.
///
/// In development mode the input check reports simulated input and the firewall
/// check is skipped, because simulated input never reaches the system firewall.
pub fn run_health_checks(probe: &dyn HealthProbe, port: u16, dev_mode: bool) -> Vec<HealthCheck> {
    vec![
        network_check(probe, port),
        input_check(probe, dev_mode),
        firewall_check(probe, port, dev_mode),
    ]
}

fn check(
    id: &'static str,
    status: HealthStatus,
    title: &str,
    detail: String,
    fix: Option<HealthFix>,
) -> HealthCheck {
    HealthCheck {
        id,
        status,
        title: title.to_string(),
        detail,
        fix,
    }
}

fn network_check(probe: &dyn HealthProbe, port: u16) -> HealthCheck {
    const TITLE: &str = "Phone connection";
    if probe.bind_is_loopback() {
        return check(
            "network",
            HealthStatus::Warn,
            TITLE,
            format!(
                "This host is listening on loopback only (this PC or an emulator). For a real phone, restart with --bind 0.0.0.0:{port}."
            ),
            None,
        );
    }
    let addresses: Vec<String> = probe
        .lan_addresses()
        .iter()
        .map(|ip| format!("{ip}:{port}"))
        .collect();
    if addresses.is_empty() {
        return check(
            "network",
            HealthStatus::Warn,
            TITLE,
            "No network address was found. Connect this PC to Wi-Fi or a network cable, then check again."
                .to_string(),
            None,
        );
    }
    check(
        "network",
        HealthStatus::Ok,
        TITLE,
        format!(
            "Phones on the same network can reach this PC at {}.",
            addresses.join(", ")
        ),
        None,
    )
}

fn input_check(probe: &dyn HealthProbe, dev_mode: bool) -> HealthCheck {
    const TITLE: &str = "Mouse and keyboard control";
    if dev_mode {
        return check(
            "input",
            HealthStatus::Ok,
            TITLE,
            "Simulated input in development mode".to_string(),
            None,
        );
    }
    match probe.os() {
        HostOs::Linux if !probe.uinput_node_exists() => check(
            "input",
            HealthStatus::Action,
            TITLE,
            "The virtual mouse and keyboard driver is not loaded. The fix loads it and gives this user access."
                .to_string(),
            Some(HealthFix::EnableLinuxInput),
        ),
        HostOs::Linux if !probe.uinput_writable() => check(
            "input",
            HealthStatus::Action,
            TITLE,
            "This PC needs permission to create a virtual mouse and keyboard.".to_string(),
            Some(HealthFix::EnableLinuxInput),
        ),
        HostOs::Linux => check(
            "input",
            HealthStatus::Ok,
            TITLE,
            "Phone touchpad and keyboard input can control this PC.".to_string(),
            None,
        ),
        HostOs::Windows => check(
            "input",
            HealthStatus::Ok,
            TITLE,
            "Deck can move the mouse and type in normal windows. Elevated windows and the lock screen cannot be controlled."
                .to_string(),
            None,
        ),
        HostOs::Other => check(
            "input",
            HealthStatus::Warn,
            TITLE,
            "Mouse and keyboard control is not available on this operating system yet."
                .to_string(),
            None,
        ),
    }
}

fn firewall_check(probe: &dyn HealthProbe, port: u16, dev_mode: bool) -> HealthCheck {
    const TITLE: &str = "Firewall";
    if dev_mode {
        return check(
            "firewall",
            HealthStatus::Ok,
            TITLE,
            "Firewall checks are skipped in development mode.".to_string(),
            None,
        );
    }
    match probe.os() {
        HostOs::Linux => {
            if probe.firewalld_running() {
                return firewall_blocked_check(
                    TITLE,
                    port,
                    format!(
                        "sudo firewall-cmd --add-port={port}/tcp --permanent && sudo firewall-cmd --reload"
                    ),
                );
            }
            if probe.ufw_enabled() == Some(true) {
                return firewall_blocked_check(TITLE, port, format!("sudo ufw allow {port}/tcp"));
            }
            check(
                "firewall",
                HealthStatus::Ok,
                TITLE,
                format!(
                    "No active firewall was detected. If phones still cannot connect, check the firewall for TCP port {port}."
                ),
                None,
            )
        }
        HostOs::Windows => check(
            "firewall",
            HealthStatus::Ok,
            TITLE,
            "Windows asks once when Deck first listens. Allow Deck on Private networks so phones on the same Wi-Fi can connect."
                .to_string(),
            None,
        ),
        HostOs::Other => check(
            "firewall",
            HealthStatus::Ok,
            TITLE,
            "Firewall checks are not available on this operating system.".to_string(),
            None,
        ),
    }
}

fn firewall_blocked_check(title: &str, port: u16, command: String) -> HealthCheck {
    check(
        "firewall",
        HealthStatus::Warn,
        title,
        format!(
            "A firewall is running and may block phones from reaching TCP port {port}. Run this command once in a terminal to allow it."
        ),
        Some(HealthFix::CopyCommand(command)),
    )
}

/// Shell script that makes `/dev/uinput` usable by the logged-in user.
///
/// This is a fixed compile-time constant. Nothing from the network, the phone, the
/// config, the environment or user text is interpolated into it. It runs as root
/// through polkit, so that must stay true.
pub const FIXED_SCRIPT: &str = r#"set -eu
mkdir -p /etc/udev/rules.d /etc/modules-load.d
printf '%s\n' 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' > /etc/udev/rules.d/70-deck-uinput.rules
printf '%s\n' 'uinput' > /etc/modules-load.d/deck-uinput.conf
modprobe uinput
udevadm control --reload-rules
udevadm trigger --subsystem-match=misc --sysname-match=uinput
"#;

/// Time allowed for the polkit prompt and the script before the child is killed.
pub const FIX_TIMEOUT: Duration = Duration::from_secs(90);

const PKEXEC_PATH: &str = "/usr/bin/pkexec";
const AUTH_DENIED_MESSAGE: &str =
    "Couldn't get permission, or a tool this step needs is missing. Use the manual steps.";
const DID_NOT_FINISH_MESSAGE: &str = "The change didn't finish. Try again or use the manual steps.";
pub const NO_POLKIT_MESSAGE: &str =
    "This PC has no permission prompt installed (polkit). Use the manual steps.";
const TIMED_OUT_MESSAGE: &str =
    "The permission prompt timed out. Try again or use the manual steps.";
#[cfg(not(target_os = "linux"))]
const NOT_LINUX_MESSAGE: &str = "This change only applies to Linux.";

/// Outcome of a successful call to the Linux input fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixOutcome {
    /// The script ran and exited successfully.
    Done,
    /// The user dismissed the permission prompt.
    Cancelled,
}

/// Failure to start or wait for a child process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnError {
    /// The program does not exist on this PC.
    NotFound,
    /// The program could not be run or waited on.
    Failed,
}

/// Runs a program and reports its exit code.
///
/// The production implementation is [`SystemSpawner`]. Tests inject fakes so that
/// no elevated command is ever started.
#[async_trait]
pub trait Spawner: Send + Sync {
    /// Returns the exit code, or -1 when the child was ended by a signal.
    async fn run(&self, program: &str, args: &[String]) -> Result<i32, SpawnError>;
}

/// Spawner that runs real processes with their output discarded.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSpawner;

#[cfg(target_os = "linux")]
#[async_trait]
impl Spawner for SystemSpawner {
    async fn run(&self, program: &str, args: &[String]) -> Result<i32, SpawnError> {
        let status = tokio::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .status()
            .await;
        match status {
            Ok(status) => Ok(status.code().unwrap_or(-1)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(SpawnError::NotFound),
            Err(_) => Err(SpawnError::Failed),
        }
    }
}

/// Program and arguments that run [`FIXED_SCRIPT`] as root through polkit.
pub fn enable_linux_input_command() -> (String, Vec<String>) {
    (
        PKEXEC_PATH.to_string(),
        vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            FIXED_SCRIPT.to_string(),
        ],
    )
}

/// Runs the Linux input fix through polkit with the production spawner.
#[cfg(target_os = "linux")]
pub async fn apply_linux_input_fix() -> Result<FixOutcome, String> {
    // Check the absolute path before spawning, so a PC without polkit gets the
    // polkit message and nothing is started.
    if !std::path::Path::new(PKEXEC_PATH).is_file() {
        return Err(NO_POLKIT_MESSAGE.to_string());
    }
    apply_linux_input_fix_with(&SystemSpawner, FIX_TIMEOUT).await
}

/// Runs the Linux input fix through polkit.
#[cfg(not(target_os = "linux"))]
pub async fn apply_linux_input_fix() -> Result<FixOutcome, String> {
    Err(NOT_LINUX_MESSAGE.to_string())
}

/// Runs [`enable_linux_input_command`] with `spawner`, failing with a timeout error
/// once `timeout` has passed.
///
/// On timeout the spawner future is dropped. [`SystemSpawner`] sets `kill_on_drop`,
/// so the child is killed.
pub async fn apply_linux_input_fix_with(
    spawner: &dyn Spawner,
    timeout: Duration,
) -> Result<FixOutcome, String> {
    let (program, args) = enable_linux_input_command();
    match tokio::time::timeout(timeout, spawner.run(&program, &args)).await {
        Ok(result) => map_spawn_result(result),
        Err(_) => Err(TIMED_OUT_MESSAGE.to_string()),
    }
}

fn map_spawn_result(result: Result<i32, SpawnError>) -> Result<FixOutcome, String> {
    match result {
        Ok(0) => Ok(FixOutcome::Done),
        // pkexec: 126 means the user dismissed the authentication dialog.
        Ok(126) => Ok(FixOutcome::Cancelled),
        // pkexec: 127 means authorisation failed or pkexec could not run. The
        // script can also exit 127 when one of its tools is missing.
        Ok(127) => Err(AUTH_DENIED_MESSAGE.to_string()),
        Ok(_) => Err(DID_NOT_FINISH_MESSAGE.to_string()),
        Err(SpawnError::NotFound) => Err(NO_POLKIT_MESSAGE.to_string()),
        Err(SpawnError::Failed) => Err(DID_NOT_FINISH_MESSAGE.to_string()),
    }
}
