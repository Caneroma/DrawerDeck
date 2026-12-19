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

pub const SETTINGS_FILE_NAME: &str = "desktop.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopSettings {
    /// Closing the window minimises it and keeps the host running.
    pub keep_running_on_close: bool,
    /// Mirrors whether Deck Host is set to start when the user signs in.
    pub start_at_login: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            keep_running_on_close: true,
            start_at_login: false,
        }
    }
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SETTINGS_FILE_NAME)
}

/// Read the settings. Anything missing, unreadable or invalid yields defaults,
/// and unknown keys are ignored. Each key falls back on its own, so one bad
/// value does not reset the other.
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
    DesktopSettings {
        keep_running_on_close: flag("keep_running_on_close", defaults.keep_running_on_close),
        start_at_login: flag("start_at_login", defaults.start_at_login),
    }
}

/// Write the settings atomically. The file is owner-only on Unix.
pub fn save(data_dir: &Path, settings: &DesktopSettings) -> Result<(), String> {
    let describe = |error: std::io::Error| format!("couldn't save {SETTINGS_FILE_NAME}: {error}");
    let document = json!({
        "keep_running_on_close": settings.keep_running_on_close,
        "start_at_login": settings.start_at_login,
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
        };
        save(dir.path(), &settings).expect("save");
        assert_eq!(load(dir.path()), settings);
        assert!(!dir.path().join("desktop.json.tmp").exists());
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
            },
        )
        .expect("first save");
        save(
            dir.path(),
            &DesktopSettings {
                keep_running_on_close: true,
                start_at_login: true,
            },
        )
        .expect("second save");
        assert_eq!(
            load(dir.path()),
            DesktopSettings {
                keep_running_on_close: true,
                start_at_login: true,
            }
        );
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
