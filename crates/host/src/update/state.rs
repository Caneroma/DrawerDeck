//! `update.json` in the data dir: when the last check ran, the newest version
//! seen, and the version the person dismissed. A missing or unreadable file
//! counts as "never checked".

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::error::UpdateError;

pub const STATE_FILE: &str = "update.json";
/// At most one automatic check in this many seconds.
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    #[serde(default)]
    pub last_check_unix: Option<u64>,
    #[serde(default)]
    pub last_seen_version: Option<String>,
    #[serde(default)]
    pub dismissed_version: Option<String>,
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn load(data_dir: &Path) -> UpdateState {
    std::fs::read(data_dir.join(STATE_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes the state through a temp file in the same folder, then renames it.
pub fn save(data_dir: &Path, state: &UpdateState) -> Result<(), UpdateError> {
    let bytes = serde_json::to_vec_pretty(state).map_err(|_| UpdateError::Save)?;
    std::fs::create_dir_all(data_dir).map_err(|_| UpdateError::Save)?;
    let temp = data_dir.join(format!(".{STATE_FILE}.tmp"));
    std::fs::write(&temp, bytes).map_err(|_| UpdateError::Save)?;
    std::fs::rename(&temp, data_dir.join(STATE_FILE)).map_err(|_| UpdateError::Save)
}

/// True when an automatic check may run. A last-check time in the future
/// (clock moved back) counts as due.
pub fn auto_check_due(state: &UpdateState, now: u64) -> bool {
    match state.last_check_unix {
        None => true,
        Some(last) if last > now => true,
        Some(last) => now - last >= AUTO_CHECK_INTERVAL_SECS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_wait_a_day() {
        let now = 1_000_000;
        let mut state = UpdateState::default();
        assert!(auto_check_due(&state, now));
        state.last_check_unix = Some(now - 60);
        assert!(!auto_check_due(&state, now));
        state.last_check_unix = Some(now - AUTO_CHECK_INTERVAL_SECS);
        assert!(auto_check_due(&state, now));
        state.last_check_unix = Some(now + 5);
        assert!(auto_check_due(&state, now));
    }
}
