//! Desktop window settings stored as `desktop.json` in the data directory.
//!
//! Loading is tolerant: a missing or unreadable file gives the defaults, and so
//! does a file that is not valid JSON. Saving writes a temporary file next to
//! the target and renames it into place, so a crash never leaves a half-written
//! settings file behind.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use deck_host::config::HostConfig;

use crate::palettes::{self, DEFAULT_ID};

pub const SETTINGS_FILE_NAME: &str = "desktop.json";
/// Section shown when the file names none or an unknown one.
pub const DEFAULT_SECTION: &str = "connect";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopSettings {
    /// Closing the window minimises it and keeps the host running.
    pub keep_running_on_close: bool,
    /// Mirrors whether Open Deck is set to start when the user signs in.
    pub start_at_login: bool,
    /// Id of the colour theme. Always an id from `palettes::ALL`.
    pub theme_id: String,
    /// Id of the section the window last showed. Unknown ids are mapped by the window.
    pub last_section: String,
    /// Whether browsers may open the web app on this PC. The host reads it when
    /// it starts, so a change applies the next time Open Deck starts.
    pub web_enabled: bool,
    /// Whether Open Deck checks GitHub for a newer version about once a day.
    /// Nothing is installed without a click either way.
    pub auto_update_check: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            keep_running_on_close: true,
            start_at_login: false,
            theme_id: DEFAULT_ID.to_string(),
            last_section: DEFAULT_SECTION.to_string(),
            web_enabled: true,
            auto_update_check: true,
        }
    }
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SETTINGS_FILE_NAME)
}

/// Read the settings. Anything missing, unreadable or invalid yields defaults,
/// and unknown keys are ignored. Each key falls back on its own, so one bad
/// value does not reset the other. An unknown theme id loads as the Deck theme.
pub fn load(data_dir: &Path) -> DesktopSettings {
    let defaults = DesktopSettings::default();
    let Some(value) = fs::read_to_string(settings_path(data_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return defaults;
    };
    let flag =
        |key: &str, default: bool| value.get(key).and_then(Value::as_bool).unwrap_or(default);
    let theme_id = value
        .get("theme_id")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_ID);
    DesktopSettings {
        keep_running_on_close: flag("keep_running_on_close", defaults.keep_running_on_close),
        start_at_login: flag("start_at_login", defaults.start_at_login),
        theme_id: palettes::by_id(theme_id).id.to_string(),
        last_section: value
            .get("last_section")
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_SECTION)
            .to_string(),
        web_enabled: flag("web_enabled", defaults.web_enabled),
        auto_update_check: flag("auto_update_check", defaults.auto_update_check),
    }
}

/// Puts the browser switch into the host configuration the host is built from.
/// Called on every start, so the setting in `desktop.json` is the one in force.
pub fn apply_web_switch(settings: &DesktopSettings, config: &mut HostConfig) {
    config.web.enabled = settings.web_enabled;
}

/// Write the settings atomically. The file is owner-only on Unix.
pub fn save(data_dir: &Path, settings: &DesktopSettings) -> Result<(), String> {
    let describe = |error: std::io::Error| format!("couldn't save {SETTINGS_FILE_NAME}: {error}");
    let document = json!({
        "keep_running_on_close": settings.keep_running_on_close,
        "start_at_login": settings.start_at_login,
        "theme_id": settings.theme_id,
        "last_section": settings.last_section,
        "web_enabled": settings.web_enabled,
        "auto_update_check": settings.auto_update_check,
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("couldn't encode {SETTINGS_FILE_NAME}: {error}"))?;
    fs::create_dir_all(data_dir).map_err(describe)?;

    let path = settings_path(data_dir);
    let temp_path = path.with_file_name(format!("{SETTINGS_FILE_NAME}.tmp"));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    {
        let mut file = options.open(&temp_path).map_err(describe)?;
        file.write_all(text.as_bytes()).map_err(describe)?;
        file.sync_all().map_err(describe)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o600)).map_err(describe)?;
    }
    fs::rename(&temp_path, &path).map_err(describe)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_running_and_do_not_start_at_login() {
        let defaults = DesktopSettings::default();
        assert!(defaults.keep_running_on_close);
        assert!(!defaults.start_at_login);
    }

    #[test]
    fn missing_file_loads_defaults() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert_eq!(load(dir.path()), DesktopSettings::default());
    }

    #[test]
    fn round_trip_keeps_both_values() {
        let dir = tempfile::tempdir().expect("temp dir");
        let settings = DesktopSettings {
            keep_running_on_close: false,
            start_at_login: true,
            theme_id: "nord".to_string(),
            last_section: "macros".to_string(),
            web_enabled: false,
            auto_update_check: false,
        };
        save(dir.path(), &settings).expect("save");
        assert_eq!(load(dir.path()), settings);
        assert!(!dir.path().join("desktop.json.tmp").exists());
    }

    #[test]
    fn browsers_are_allowed_by_default_and_a_file_without_the_key_keeps_that() {
        assert!(DesktopSettings::default().web_enabled);
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(settings_path(dir.path()), r#"{"start_at_login": true}"#).expect("write");
        assert!(load(dir.path()).web_enabled);
        fs::write(settings_path(dir.path()), r#"{"web_enabled": false}"#).expect("write");
        assert!(!load(dir.path()).web_enabled);
        fs::write(settings_path(dir.path()), r#"{"web_enabled": "no"}"#).expect("write");
        assert!(load(dir.path()).web_enabled);
    }

    #[test]
    fn automatic_update_checks_default_on_and_persist() {
        assert!(DesktopSettings::default().auto_update_check);
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(settings_path(dir.path()), r#"{"start_at_login": true}"#).expect("write");
        assert!(load(dir.path()).auto_update_check);
        let off = DesktopSettings {
            auto_update_check: false,
            ..DesktopSettings::default()
        };
        save(dir.path(), &off).expect("save");
        assert!(!load(dir.path()).auto_update_check);
        let text = fs::read_to_string(settings_path(dir.path())).expect("read");
        assert!(text.contains("\"auto_update_check\": false"));
    }

    #[test]
    fn the_browser_switch_is_written_into_the_host_config() {
        let mut config = deck_host::config::HostConfig::default();
        assert!(config.web.enabled);
        apply_web_switch(
            &DesktopSettings {
                web_enabled: false,
                ..DesktopSettings::default()
            },
            &mut config,
        );
        assert!(!config.web.enabled);
        apply_web_switch(&DesktopSettings::default(), &mut config);
        assert!(config.web.enabled);
    }

    #[test]
    fn save_creates_the_data_directory() {
        let dir = tempfile::tempdir().expect("temp dir");
        let nested = dir.path().join("nested").join("deck");
        save(&nested, &DesktopSettings::default()).expect("save");
        assert_eq!(load(&nested), DesktopSettings::default());
    }

    #[test]
    fn invalid_json_loads_defaults_without_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(settings_path(dir.path()), "{ not json").expect("write");
        assert_eq!(load(dir.path()), DesktopSettings::default());

        fs::write(
            settings_path(dir.path()),
            r#"{"keep_running_on_close": "maybe"}"#,
        )
        .expect("write");
        assert_eq!(load(dir.path()), DesktopSettings::default());
    }

    #[test]
    fn partial_json_fills_missing_keys_and_ignores_unknown_ones() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(
            settings_path(dir.path()),
            r#"{"start_at_login": true, "from_a_newer_version": 3}"#,
        )
        .expect("write");
        assert_eq!(
            load(dir.path()),
            DesktopSettings {
                keep_running_on_close: true,
                start_at_login: true,
                theme_id: DEFAULT_ID.to_string(),
                last_section: DEFAULT_SECTION.to_string(),
                web_enabled: true,
                auto_update_check: true,
            }
        );

        fs::write(settings_path(dir.path()), "{}").expect("write");
        assert_eq!(load(dir.path()), DesktopSettings::default());
    }

    #[test]
    fn save_replaces_an_existing_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        save(
            dir.path(),
            &DesktopSettings {
                keep_running_on_close: false,
                start_at_login: false,
                theme_id: DEFAULT_ID.to_string(),
                last_section: DEFAULT_SECTION.to_string(),
                web_enabled: true,
                auto_update_check: true,
            },
        )
        .expect("first save");
        save(
            dir.path(),
            &DesktopSettings {
                keep_running_on_close: true,
                start_at_login: true,
                theme_id: DEFAULT_ID.to_string(),
                last_section: DEFAULT_SECTION.to_string(),
                web_enabled: true,
                auto_update_check: true,
            },
        )
        .expect("second save");
        assert_eq!(
            load(dir.path()),
            DesktopSettings {
                keep_running_on_close: true,
                start_at_login: true,
                theme_id: DEFAULT_ID.to_string(),
                last_section: DEFAULT_SECTION.to_string(),
                web_enabled: true,
                auto_update_check: true,
            }
        );
    }

    #[test]
    fn theme_defaults_to_deck_and_round_trips() {
        assert_eq!(DesktopSettings::default().theme_id, "deck");
        let dir = tempfile::tempdir().expect("temp dir");
        let settings = DesktopSettings {
            theme_id: "catppuccin-mocha".to_string(),
            last_section: DEFAULT_SECTION.to_string(),
            web_enabled: true,
            ..DesktopSettings::default()
        };
        save(dir.path(), &settings).expect("save");
        assert_eq!(load(dir.path()), settings);
    }

    #[test]
    fn file_without_a_theme_key_loads_deck() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(
            settings_path(dir.path()),
            r#"{"keep_running_on_close": false, "start_at_login": false}"#,
        )
        .expect("write");
        let loaded = load(dir.path());
        assert_eq!(loaded.theme_id, "deck");
        assert!(!loaded.keep_running_on_close);
    }

    #[test]
    fn unknown_or_non_text_theme_ids_load_as_deck() {
        let dir = tempfile::tempdir().expect("temp dir");
        for text in [
            r#"{"theme_id": "light"}"#,
            r#"{"theme_id": ""}"#,
            r#"{"theme_id": 7}"#,
            r#"{"theme_id": "Nord"}"#,
        ] {
            fs::write(settings_path(dir.path()), text).expect("write");
            assert_eq!(load(dir.path()).theme_id, "deck", "{text}");
        }
    }

    #[test]
    fn known_theme_ids_are_kept_on_load() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(settings_path(dir.path()), r#"{"theme_id": "rose-pine"}"#).expect("write");
        assert_eq!(load(dir.path()).theme_id, "rose-pine");
    }

    #[cfg(unix)]
    #[test]
    fn saved_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temp dir");
        save(dir.path(), &DesktopSettings::default()).expect("save");
        let mode = fs::metadata(settings_path(dir.path()))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
