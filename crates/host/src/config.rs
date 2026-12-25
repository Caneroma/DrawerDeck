//! Host configuration file structure, defaults, and load/create behavior.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::HostError;
use crate::system::SystemConfig;
use crate::usage::UsageConfig;

/// Default TCP address the host binds to outside of `--dev`.
pub const DEFAULT_BIND: &str = "0.0.0.0:47653";
/// Default pairing token lifetime in seconds.
pub const DEFAULT_PAIRING_TTL_SECS: u64 = 300;

/// Default contents written when the host config file does not exist yet.
pub const DEFAULT_CONFIG_TOML: &str = r#"# DrawerDeck configuration.
# Values below are defaults; omitted fields keep these defaults.
# Flags: --config/--macros select file paths, --bind overrides host.bind,
# --dev forces dev mode, and --advertise adds another advertised address.
# See examples/config.example.toml for an example configuration.

[host]
# Display name for this PC. Left out, it is this computer's name. Used only when
# the identity is first created; later changes are made in the PC window.
# name = "My PC"
# Address the host listens on. Use 0.0.0.0:47653 to accept LAN phones.
bind = "0.0.0.0:47653"
# Extra address:port entries advertised to phones (also --advertise).
advertised_addrs = []
# Pairing code lifetime in seconds; reprints every max(ttl - 60, 30)s.
pairing_ttl_secs = 300
# Simulated usage, sensors, and input for local testing (same as --dev).
dev = false

[usage]
# Seconds between manual refreshes of one provider (minimum 30).
manual_cooldown_secs = 60
# Seconds before a provider that is not installed or not signed in is checked again (minimum 120).
idle_retry_secs = 600
# Longest wait after rate limits or repeated errors, in seconds (minimum 300).
max_backoff_secs = 1800

[usage.claude]
# Read Claude Code usage limits from its local credentials file.
# Polls only while a phone is watching usage (minimum poll_secs 120).
enabled = true
poll_secs = 300
# Optional overrides:
# credentials_path = "C:\\Users\\you\\.claude\\.credentials.json"
# api_url = "https://api.anthropic.com/api/oauth/usage"

[usage.opencode]
# Read OpenCode Go usage. The named env var takes precedence if set; otherwise
# the host reads the active opencode-go key from OpenCode's local store (read-only).
enabled = true
poll_secs = 120
api_key_env = "OPENCODE_API_KEY"
# Optional path override for OpenCode's credentials database:
# credentials_db = "C:\\Users\\you\\.local\\share\\opencode\\opencode.db"
# usage_url = "https://opencode.ai/inference/go/v1/usage"

[usage.antigravity]
# Read Antigravity usage by running its CLI (1.5.22 or newer).
enabled = true
poll_secs = 180
command = "agy"

[system]
# How often PC metrics are sampled, in milliseconds.
sample_interval_ms = 1000
# Optional LibreHardwareMonitor web server for extra hardware sensors:
# lhm_url = "http://127.0.0.1:8085/data.json"

[web]
# Serve the browser app on this port and accept browser pairing. Turn off to
# refuse browsers. Other kinds of client are not affected.
enabled = true

[update]
# Check GitHub for a newer DrawerDeck about once a day. Turn off to never check;
# nothing is installed without a click either way.
check = true
"#;

/// Top-level host configuration file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HostConfig {
    pub host: HostSection,
    pub usage: UsageConfig,
    pub system: SystemConfig,
    pub web: WebSection,
    pub update: UpdateSection,
}

/// Update checks for the PC app.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateSection {
    /// When false, the PC app never asks GitHub for a newer release.
    pub check: bool,
}

impl Default for UpdateSection {
    fn default() -> Self {
        Self { check: true }
    }
}

/// Browser access to this PC (the web app on the same port).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WebSection {
    /// When false, browsers get a plain "off" page and cannot pair or connect.
    /// Other kinds of client are not affected.
    pub enabled: bool,
}

impl Default for WebSection {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Host identity, listen, and pairing settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HostSection {
    pub name: Option<String>,
    pub bind: String,
    pub advertised_addrs: Vec<String>,
    pub pairing_ttl_secs: u64,
    pub dev: bool,
}

impl Default for HostSection {
    fn default() -> Self {
        Self {
            name: None,
            bind: DEFAULT_BIND.to_string(),
            advertised_addrs: Vec::new(),
            pairing_ttl_secs: DEFAULT_PAIRING_TTL_SECS,
            dev: false,
        }
    }
}

impl HostConfig {
    /// Load the config at `path`. If the file is missing, create it with the
    /// default TOML template and return the parsed defaults.
    pub fn load_or_create(path: &Path) -> Result<Self, HostError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                write_new_file(path, DEFAULT_CONFIG_TOML.as_bytes())?;
                DEFAULT_CONFIG_TOML.to_string()
            }
            Err(error) => return Err(HostError::Io(error)),
        };
        Self::from_toml(&text)
            .map_err(|error| HostError::Config(format!("invalid config file: {error}")))
    }

    /// Parse a config from TOML text.
    pub fn from_toml(text: &str) -> Result<Self, HostError> {
        toml::from_str(text).map_err(|error| HostError::Config(format!("invalid config: {error}")))
    }
}

/// Create a new file (and parent directory) with owner-only permissions on
/// Unix, failing if the file already exists.
pub(crate) fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), HostError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_contract() {
        let config = HostConfig::default();
        assert_eq!(config.host.name, None);
        assert_eq!(config.host.bind, "0.0.0.0:47653");
        assert!(config.host.advertised_addrs.is_empty());
        assert_eq!(config.host.pairing_ttl_secs, 300);
        assert!(!config.host.dev);
        assert_eq!(config.usage.claude.poll_secs, 300);
        assert_eq!(config.usage.opencode.poll_secs, 120);
        assert_eq!(config.usage.opencode.credentials_db, None);
        assert_eq!(config.usage.antigravity.poll_secs, 180);
        assert_eq!(config.usage.manual_cooldown_secs, 60);
        assert_eq!(config.usage.idle_retry_secs, 600);
        assert_eq!(config.usage.max_backoff_secs, 1800);
        assert_eq!(config.system.sample_interval_ms, 1000);
        assert_eq!(config.system.lhm_url, None);
        assert!(config.web.enabled);
        assert!(config.update.check);

        let parsed = HostConfig::from_toml(DEFAULT_CONFIG_TOML).expect("default kernel parses");
        assert_eq!(parsed.host.bind, config.host.bind);
        assert_eq!(parsed.host.pairing_ttl_secs, 300);
        assert!(!parsed.host.dev);
        assert_eq!(parsed.system.sample_interval_ms, 1000);
        assert!(parsed.web.enabled);
        assert!(parsed.update.check);
        assert_eq!(parsed.usage.opencode.api_key_env, "OPENCODE_API_KEY");
        assert_eq!(parsed.usage.opencode.credentials_db, None);
        assert_eq!(parsed.usage.manual_cooldown_secs, 60);
        assert_eq!(parsed.usage.idle_retry_secs, 600);
        assert_eq!(parsed.usage.max_backoff_secs, 1800);
    }

    #[test]
    fn missing_file_is_created_and_reloaded() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("config.toml");
        let loaded = HostConfig::load_or_create(&path).expect("created config loads");
        assert_eq!(loaded.host.bind, "0.0.0.0:47653");
        assert!(path.exists());
        let contents = fs::read_to_string(&path).expect("read config");
        assert_eq!(contents, DEFAULT_CONFIG_TOML);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let reloaded = HostConfig::load_or_create(&path).expect("reloads");
        assert_eq!(reloaded.host.bind, "0.0.0.0:47653");
    }

    #[test]
    fn custom_values_and_missing_sections_use_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            r#"
[host]
name = "Workstation"
bind = "127.0.0.1:9999"
advertised_addrs = ["192.168.1.4:9999"]
pairing_ttl_secs = 120
dev = true

[system]
lhm_url = "http://127.0.0.1:8085/data.json"
"#,
        )
        .expect("write config");
        let config = HostConfig::load_or_create(&path).expect("parses custom config");
        assert_eq!(config.host.name.as_deref(), Some("Workstation"));
        assert_eq!(config.host.bind, "127.0.0.1:9999");
        assert_eq!(
            config.host.advertised_addrs,
            vec!["192.168.1.4:9999".to_string()]
        );
        assert_eq!(config.host.pairing_ttl_secs, 120);
        assert!(config.host.dev);
        assert_eq!(config.system.sample_interval_ms, 1000);
        assert_eq!(
            config.system.lhm_url.as_deref(),
            Some("http://127.0.0.1:8085/data.json")
        );
        assert_eq!(config.usage.claude.poll_secs, 300);
        assert_eq!(config.usage.manual_cooldown_secs, 60);
    }

    #[test]
    fn web_enabled_defaults_on_and_can_be_turned_off() {
        let defaults = HostConfig::from_toml("").expect("empty config parses");
        assert!(defaults.web.enabled);
        let off = HostConfig::from_toml("[web]\nenabled = false\n").expect("web section parses");
        assert!(!off.web.enabled);
    }

    #[test]
    fn update_checks_default_on_and_can_be_turned_off() {
        let defaults = HostConfig::from_toml("").expect("empty config parses");
        assert!(defaults.update.check);
        let off = HostConfig::from_toml("[update]\ncheck = false\n").expect("update parses");
        assert!(!off.update.check);
    }

    #[test]
    fn invalid_toml_is_a_config_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("config.toml");
        fs::write(&path, "this is not toml = [").expect("write config");
        let error = HostConfig::load_or_create(&path).expect_err("rejects invalid config");
        assert!(matches!(error, HostError::Config(_)));
    }
}
