use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use deck_host::health::{
    FIXED_SCRIPT, FixOutcome, HealthCheck, HealthFix, HealthProbe, HealthStatus, HostOs,
    SpawnError, Spawner, apply_linux_input_fix_with, enable_linux_input_command, run_health_checks,
};

const PACKAGED_RULES: &str = include_str!("../../../packaging/linux/70-deck-uinput.rules");
const PACKAGED_MODULES: &str = include_str!("../../../packaging/linux/deck-uinput.conf");

#[derive(Clone)]
struct FakeProbe {
    os: HostOs,
    loopback: bool,
    lan: Vec<String>,
    node: bool,
    writable: bool,
    ufw: Option<bool>,
    firewalld: bool,
}

impl FakeProbe {
    fn linux_ready() -> Self {
        Self {
            os: HostOs::Linux,
            loopback: false,
            lan: vec!["192.168.1.20".to_string()],
            node: true,
            writable: true,
            ufw: None,
            firewalld: false,
        }
    }
}

impl HealthProbe for FakeProbe {
    fn os(&self) -> HostOs {
        self.os
    }
    fn bind_is_loopback(&self) -> bool {
        self.loopback
    }
    fn lan_addresses(&self) -> Vec<String> {
        self.lan.clone()
    }
    fn uinput_node_exists(&self) -> bool {
        self.node
    }
    fn uinput_writable(&self) -> bool {
        self.writable
    }
    fn ufw_enabled(&self) -> Option<bool> {
        self.ufw
    }
    fn firewalld_running(&self) -> bool {
        self.firewalld
    }
}

fn find<'a>(checks: &'a [HealthCheck], id: &str) -> &'a HealthCheck {
    checks
        .iter()
        .find(|check| check.id == id)
        .expect("check is present")
}

#[test]
fn checks_run_in_network_input_firewall_order() {
    let checks = run_health_checks(&FakeProbe::linux_ready(), 47653, false);
    let ids: Vec<&str> = checks.iter().map(|check| check.id).collect();
    assert_eq!(ids, ["network", "input", "firewall"]);
}

#[test]
fn linux_writable_input_is_ok_without_fix() {
    let checks = run_health_checks(&FakeProbe::linux_ready(), 47653, false);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Ok);
    assert_eq!(input.title, "Mouse and keyboard control");
    assert_eq!(input.fix, None);
}

#[test]
fn linux_missing_uinput_node_requests_enable_fix() {
    let probe = FakeProbe {
        node: false,
        writable: false,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Action);
    assert_eq!(input.fix, Some(HealthFix::EnableLinuxInput));
    assert!(input.detail.contains("driver is not loaded"));
}

#[test]
fn linux_unwritable_uinput_requests_enable_fix() {
    let probe = FakeProbe {
        writable: false,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Action);
    assert_eq!(input.fix, Some(HealthFix::EnableLinuxInput));
    assert_eq!(
        input.detail,
        "This PC needs permission to create a virtual mouse and keyboard."
    );
}

#[test]
fn windows_input_is_ok_with_elevated_and_lock_screen_limits() {
    let probe = FakeProbe {
        os: HostOs::Windows,
        node: false,
        writable: false,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Ok);
    assert_eq!(input.fix, None);
    assert!(input.detail.contains("Elevated windows"));
    assert!(input.detail.contains("lock screen"));
}

#[test]
fn other_os_input_warns_without_fix() {
    let probe = FakeProbe {
        os: HostOs::Other,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Warn);
    assert_eq!(input.fix, None);
}

#[test]
fn dev_mode_input_is_simulated_and_ok() {
    let probe = FakeProbe {
        node: false,
        writable: false,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, true);
    let input = find(&checks, "input");
    assert_eq!(input.status, HealthStatus::Ok);
    assert_eq!(input.detail, "Simulated input in development mode");
    assert_eq!(input.fix, None);
}

#[test]
fn loopback_only_network_warns_with_bind_guidance() {
    let probe = FakeProbe {
        loopback: true,
        lan: Vec::new(),
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let network = find(&checks, "network");
    assert_eq!(network.status, HealthStatus::Warn);
    assert!(network.detail.contains("listening on loopback only"));
    assert!(network.detail.contains("--bind 0.0.0.0:47653"));
    assert_eq!(network.fix, None);
}

#[test]
fn loopback_network_still_shows_in_dev_mode() {
    let probe = FakeProbe {
        loopback: true,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, true);
    let network = find(&checks, "network");
    assert_eq!(network.status, HealthStatus::Warn);
}

#[test]
fn lan_address_network_is_ok_with_port() {
    let probe = FakeProbe {
        lan: vec!["192.168.1.20".to_string(), "10.0.0.5".to_string()],
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let network = find(&checks, "network");
    assert_eq!(network.status, HealthStatus::Ok);
    assert_eq!(network.title, "Phone connection");
    assert!(
        network
            .detail
            .contains("192.168.1.20:47653, 10.0.0.5:47653")
    );
}

#[test]
fn no_lan_address_and_no_loopback_warns() {
    let probe = FakeProbe {
        lan: Vec::new(),
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let network = find(&checks, "network");
    assert_eq!(network.status, HealthStatus::Warn);
}

#[test]
fn ufw_enabled_warns_with_ufw_command() {
    let probe = FakeProbe {
        ufw: Some(true),
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let firewall = find(&checks, "firewall");
    assert_eq!(firewall.status, HealthStatus::Warn);
    assert_eq!(
        firewall.fix,
        Some(HealthFix::CopyCommand(
            "sudo ufw allow 47653/tcp".to_string()
        ))
    );
}

#[test]
fn firewalld_running_warns_with_firewall_cmd_command() {
    let probe = FakeProbe {
        firewalld: true,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let firewall = find(&checks, "firewall");
    assert_eq!(firewall.status, HealthStatus::Warn);
    assert_eq!(
        firewall.fix,
        Some(HealthFix::CopyCommand(
            "sudo firewall-cmd --add-port=47653/tcp --permanent && sudo firewall-cmd --reload"
                .to_string()
        ))
    );
}

#[test]
fn firewall_command_interpolates_the_port() {
    let probe = FakeProbe {
        ufw: Some(true),
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 50000, false);
    let firewall = find(&checks, "firewall");
    assert_eq!(
        firewall.fix,
        Some(HealthFix::CopyCommand(
            "sudo ufw allow 50000/tcp".to_string()
        ))
    );
    assert!(firewall.detail.contains("TCP port 50000"));
}

#[test]
fn nothing_running_firewall_is_ok() {
    let checks = run_health_checks(&FakeProbe::linux_ready(), 47653, false);
    let firewall = find(&checks, "firewall");
    assert_eq!(firewall.status, HealthStatus::Ok);
    assert_eq!(firewall.fix, None);
}

#[test]
fn ufw_disabled_or_unknown_firewall_is_ok() {
    for ufw in [Some(false), None] {
        let probe = FakeProbe {
            ufw,
            ..FakeProbe::linux_ready()
        };
        let checks = run_health_checks(&probe, 47653, false);
        assert_eq!(find(&checks, "firewall").status, HealthStatus::Ok);
    }
}

#[test]
fn dev_mode_skips_firewall_warning() {
    let probe = FakeProbe {
        ufw: Some(true),
        firewalld: true,
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, true);
    let firewall = find(&checks, "firewall");
    assert_eq!(firewall.status, HealthStatus::Ok);
    assert_eq!(firewall.fix, None);
}

#[test]
fn windows_firewall_is_ok_with_private_network_guidance() {
    let probe = FakeProbe {
        os: HostOs::Windows,
        ufw: Some(true),
        ..FakeProbe::linux_ready()
    };
    let checks = run_health_checks(&probe, 47653, false);
    let firewall = find(&checks, "firewall");
    assert_eq!(firewall.status, HealthStatus::Ok);
    assert_eq!(firewall.fix, None);
    assert!(firewall.detail.contains("Private networks"));
}

#[test]
fn enable_command_is_pkexec_sh_c_fixed_script() {
    let (program, args) = enable_linux_input_command();
    assert_eq!(program, "/usr/bin/pkexec");
    assert_eq!(args, vec!["/bin/sh", "-c", FIXED_SCRIPT]);
}

#[test]
fn fixed_script_has_no_interpolation_and_sets_errexit() {
    assert!(FIXED_SCRIPT.starts_with("set -eu\n"));
    assert!(!FIXED_SCRIPT.contains('{'));
    assert!(!FIXED_SCRIPT.contains('}'));
    assert!(!FIXED_SCRIPT.contains('$'));
}

#[test]
fn fixed_script_writes_the_packaged_udev_rule_exactly() {
    let rule = PACKAGED_RULES.trim_end();
    assert_eq!(
        rule,
        r#"KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput""#
    );
    assert!(FIXED_SCRIPT.contains(&format!(
        "printf '%s\\n' '{rule}' > /etc/udev/rules.d/70-deck-uinput.rules\n"
    )));
}

#[test]
fn fixed_script_writes_the_packaged_modules_load_line_exactly() {
    let module = PACKAGED_MODULES.trim_end();
    assert_eq!(module, "uinput");
    assert!(FIXED_SCRIPT.contains(&format!(
        "printf '%s\\n' '{module}' > /etc/modules-load.d/deck-uinput.conf\n"
    )));
}

#[test]
fn fixed_script_creates_target_directories_before_writing() {
    let mkdir = "\nmkdir -p /etc/udev/rules.d /etc/modules-load.d\n";
    assert!(FIXED_SCRIPT.starts_with("set -eu\n"));
    assert!(FIXED_SCRIPT.contains(mkdir));
    let mkdir_at = FIXED_SCRIPT.find(mkdir).expect("mkdir line");
    let rule_at = FIXED_SCRIPT
        .find("/etc/udev/rules.d/70-deck-uinput.rules")
        .expect("rule write");
    assert!(mkdir_at < rule_at);
}

#[test]
fn fixed_script_runs_modprobe_and_udev_commands() {
    assert!(FIXED_SCRIPT.contains("\nmodprobe uinput\n"));
    assert!(FIXED_SCRIPT.contains("\nudevadm control --reload-rules\n"));
    assert!(
        FIXED_SCRIPT.contains("\nudevadm trigger --subsystem-match=misc --sysname-match=uinput\n")
    );
}

/// Spawner that records every call and returns a fixed result, or never returns.
struct FakeSpawner {
    behavior: Behavior,
    calls: Mutex<Vec<(String, Vec<String>)>>,
}

#[derive(Clone, Copy)]
enum Behavior {
    Exit(Result<i32, SpawnError>),
    Hang,
}

impl FakeSpawner {
    fn new(behavior: Behavior) -> Self {
        Self {
            behavior,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn recorded(&self) -> Vec<(String, Vec<String>)> {
        self.calls.lock().expect("calls lock").clone()
    }
}

#[async_trait]
impl Spawner for FakeSpawner {
    async fn run(&self, program: &str, args: &[String]) -> Result<i32, SpawnError> {
        self.calls
            .lock()
            .expect("calls lock")
            .push((program.to_string(), args.to_vec()));
        match self.behavior {
            Behavior::Exit(result) => result,
            Behavior::Hang => std::future::pending().await,
        }
    }
}

async fn fix_with_exit(
    result: Result<i32, SpawnError>,
) -> (Result<FixOutcome, String>, FakeSpawner) {
    let spawner = FakeSpawner::new(Behavior::Exit(result));
    let outcome = apply_linux_input_fix_with(&spawner, Duration::from_secs(5)).await;
    (outcome, spawner)
}

#[tokio::test]
async fn fix_records_exact_pkexec_argv_once() {
    let (_, spawner) = fix_with_exit(Ok(0)).await;
    let calls = spawner.recorded();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "/usr/bin/pkexec");
    assert_eq!(calls[0].1, vec!["/bin/sh", "-c", FIXED_SCRIPT]);
}

#[tokio::test]
async fn fix_exit_zero_is_done() {
    let (outcome, _) = fix_with_exit(Ok(0)).await;
    assert_eq!(outcome, Ok(FixOutcome::Done));
}

#[tokio::test]
async fn fix_exit_126_is_cancelled() {
    let (outcome, _) = fix_with_exit(Ok(126)).await;
    assert_eq!(outcome, Ok(FixOutcome::Cancelled));
}

#[tokio::test]
async fn fix_exit_127_is_permission_error() {
    let (outcome, _) = fix_with_exit(Ok(127)).await;
    assert_eq!(
        outcome,
        Err(
            "Couldn't get permission, or a tool this step needs is missing. Use the manual steps."
                .to_string()
        )
    );
}

#[tokio::test]
async fn fix_other_nonzero_exit_is_generic_error() {
    for code in [1, 2, 255, -1] {
        let (outcome, _) = fix_with_exit(Ok(code)).await;
        assert_eq!(
            outcome,
            Err("The change didn't finish. Try again or use the manual steps.".to_string()),
            "exit code {code}"
        );
    }
}

#[tokio::test]
async fn fix_missing_pkexec_reports_polkit_message() {
    let (outcome, _) = fix_with_exit(Err(SpawnError::NotFound)).await;
    assert_eq!(
        outcome,
        Err(
            "This PC has no permission prompt installed (polkit). Use the manual steps."
                .to_string()
        )
    );
}

#[tokio::test]
async fn fix_spawn_failure_reports_generic_error() {
    let (outcome, _) = fix_with_exit(Err(SpawnError::Failed)).await;
    assert_eq!(
        outcome,
        Err("The change didn't finish. Try again or use the manual steps.".to_string())
    );
}

#[tokio::test]
async fn fix_times_out_when_spawner_never_exits() {
    let spawner = FakeSpawner::new(Behavior::Hang);
    let outcome = apply_linux_input_fix_with(&spawner, Duration::from_millis(20)).await;
    assert_eq!(
        outcome,
        Err("The permission prompt timed out. Try again or use the manual steps.".to_string())
    );
    assert_eq!(spawner.recorded().len(), 1);
}
