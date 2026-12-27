//! Real system probe for the health checks: device node access, network interfaces,
//! the ufw configuration file, and `firewall-cmd`. Each read is local and bounded.

use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::{HealthProbe, HostOs};

const UINPUT_PATH: &str = "/dev/uinput";
const UFW_CONFIG_PATH: &str = "/etc/ufw/ufw.conf";
const FIREWALL_STATE_TIMEOUT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Reads the running system for [`super::run_health_checks`].
#[derive(Debug, Clone, Copy)]
pub struct SystemProbe {
    bind: SocketAddr,
}

impl SystemProbe {
    /// Creates a probe for a listener bound to `bind`.
    pub fn new(bind: SocketAddr) -> Self {
        Self { bind }
    }
}

impl HealthProbe for SystemProbe {
    fn os(&self) -> HostOs {
        if cfg!(target_os = "linux") {
            HostOs::Linux
        } else if cfg!(windows) {
            HostOs::Windows
        } else {
            HostOs::Other
        }
    }

    fn bind_is_loopback(&self) -> bool {
        self.bind.ip().is_loopback()
    }

    fn lan_addresses(&self) -> Vec<String> {
        let Ok(interfaces) = if_addrs::get_if_addrs() else {
            return Vec::new();
        };
        let mut found: Vec<String> = Vec::new();
        for interface in interfaces {
            let if_addrs::IfAddr::V4(v4) = interface.addr else {
                continue;
            };
            let ip = v4.ip;
            if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() {
                continue;
            }
            let text = ip.to_string();
            if !found.contains(&text) {
                found.push(text);
            }
        }
        found
    }

    fn uinput_node_exists(&self) -> bool {
        cfg!(target_os = "linux") && std::fs::metadata(UINPUT_PATH).is_ok()
    }

    fn uinput_writable(&self) -> bool {
        cfg!(target_os = "linux") && is_writable(UINPUT_PATH)
    }

    fn ufw_enabled(&self) -> Option<bool> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        std::fs::read_to_string(UFW_CONFIG_PATH)
            .ok()
            .and_then(|contents| parse_ufw_enabled(&contents))
    }

    fn firewalld_running(&self) -> bool {
        cfg!(target_os = "linux")
            && run_with_timeout("firewall-cmd", &["--state"], FIREWALL_STATE_TIMEOUT) == Some(0)
    }
}

/// Reads the `ENABLED=` value from ufw's configuration. The last assignment wins.
fn parse_ufw_enabled(contents: &str) -> Option<bool> {
    let mut enabled = None;
    for line in contents.lines() {
        let Some(value) = line.trim().strip_prefix("ENABLED=") else {
            continue;
        };
        enabled = match value.trim().trim_matches('"').to_ascii_lowercase().as_str() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        };
    }
    enabled
}

#[cfg(unix)]
fn is_writable(path: &str) -> bool {
    let Ok(c_path) = std::ffi::CString::new(path) else {
        return false;
    };
    // SAFETY: `c_path` is a valid NUL-terminated string that lives for the call.
    unsafe { libc::access(c_path.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(unix))]
fn is_writable(_path: &str) -> bool {
    false
}

/// Runs `program` and returns its exit code, or `None` when it cannot start, does
/// not finish within `timeout` (it is killed), or ends without a code.
fn run_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<i32> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::process_tree::quiet(&mut command);
    let mut child = command.spawn().ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL_INTERVAL),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_ufw_enabled;

    #[test]
    fn parse_ufw_enabled_reads_yes_no_and_unknown() {
        assert_eq!(parse_ufw_enabled("ENABLED=yes\n"), Some(true));
        assert_eq!(parse_ufw_enabled("ENABLED=\"no\"\n"), Some(false));
        assert_eq!(parse_ufw_enabled("# ENABLED=yes\nLOGLEVEL=low\n"), None);
        assert_eq!(parse_ufw_enabled("ENABLED=maybe\n"), None);
        assert_eq!(parse_ufw_enabled("ENABLED=no\nENABLED=yes\n"), Some(true));
    }
}
