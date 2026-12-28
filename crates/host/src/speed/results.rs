//! The last results of the speed test, kept on the PC in `speed-tests.json` in the data folder: the
//! time and the three numbers of each, newest first. A file that cannot be read is no results.

use std::io;
use std::path::Path;

use deck_protocol::SpeedResult;
use serde::{Deserialize, Serialize};

/// How many results are kept.
pub const KEEP: usize = 3;

#[derive(Serialize, Deserialize)]
struct Stored {
    at_ms: u64,
    down_mbit: f64,
    up_mbit: f64,
    answer_ms: f64,
}

/// Puts a result first and keeps the newest `KEEP`.
pub fn push(list: &mut Vec<SpeedResult>, result: SpeedResult) {
    list.insert(0, result);
    list.truncate(KEEP);
}

/// The results in the file, newest first; none when the file is missing or cannot be read.
pub fn load(path: &Path) -> Vec<SpeedResult> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(stored) = serde_json::from_str::<Vec<Stored>>(&text) else {
        return Vec::new();
    };
    stored
        .into_iter()
        .take(KEEP)
        .map(|stored| SpeedResult {
            at_ms: stored.at_ms,
            down_mbit: stored.down_mbit,
            up_mbit: stored.up_mbit,
            answer_ms: stored.answer_ms,
        })
        .collect()
}

/// Writes the results, newest first.
pub fn save(path: &Path, list: &[SpeedResult]) -> io::Result<()> {
    let stored: Vec<Stored> = list
        .iter()
        .take(KEEP)
        .map(|result| Stored {
            at_ms: result.at_ms,
            down_mbit: result.down_mbit,
            up_mbit: result.up_mbit,
            answer_ms: result.answer_ms,
        })
        .collect();
    let text = serde_json::to_string(&stored).map_err(io::Error::other)?;
    std::fs::write(path, text)
}
