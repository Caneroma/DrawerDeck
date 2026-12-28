//! The parts of obs-websocket 5 the link reads: the answer to the password challenge, the
//! events that change what the link knows, and the first reads of a session.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{Held, Item, Output, ReadKey};

pub const RPC_VERSION: u32 = 1;
/// The close code OBS sends when the `Identify` password was wrong.
pub const AUTH_FAILED: u16 = 4009;
/// The event categories the link takes: General, Scenes, Inputs, Outputs and SceneItems.
pub const SUBSCRIPTIONS: u32 = (1 << 0) | (1 << 2) | (1 << 3) | (1 << 6) | (1 << 7);

const PAUSED: &str = "OBS_WEBSOCKET_OUTPUT_PAUSED";
pub const RESUMED: &str = "OBS_WEBSOCKET_OUTPUT_RESUMED";

/// The `authentication` string: base64(sha256(base64(sha256(password + salt)) + challenge)).
pub fn auth(password: &str, salt: &str, challenge: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{password}{salt}")));
    STANDARD.encode(Sha256::digest(format!("{secret}{challenge}")))
}

/// An output as a status answer tells it; the start is the time the output has run for.
pub fn status(answer: &Value, now: u64) -> Output {
    let active = answer["outputActive"].as_bool().unwrap_or(false);
    let ran_for = answer["outputDuration"].as_u64().unwrap_or(0);
    Output {
        active,
        paused: answer["outputPaused"].as_bool().unwrap_or(false),
        started_ms: active.then(|| now.saturating_sub(ran_for)),
    }
}

/// The items of a scene from its `GetSceneItemList` answer.
pub fn items(answer: &Value) -> Vec<Item> {
    answer["sceneItems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Item {
                id: item["sceneItemId"].as_u64()?,
                source: item["sourceName"].as_str()?.to_string(),
                enabled: item["sceneItemEnabled"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// Applies one event to what the link knows. True when that may have changed something.
pub fn apply_event(held: &mut Held, kind: &str, data: &Value, now: u64) -> bool {
    match kind {
        "CurrentProgramSceneChanged" => {
            held.scene = data["sceneName"].as_str().map(str::to_string);
            true
        }
        "SceneItemEnableStateChanged" => {
            let (Some(scene), Some(id), Some(enabled)) = (
                data["sceneName"].as_str(),
                data["sceneItemId"].as_u64(),
                data["sceneItemEnabled"].as_bool(),
            ) else {
                return false;
            };
            let item = held
                .items
                .get_mut(scene)
                .and_then(|items| items.iter_mut().find(|item| item.id == id));
            match item {
                Some(item) => {
                    item.enabled = enabled;
                    true
                }
                None => false,
            }
        }
        // A scene whose items changed is read again the next time a button asks.
        "SceneItemCreated" | "SceneItemRemoved" => {
            let Some(scene) = data["sceneName"].as_str() else {
                return false;
            };
            held.items.remove(scene);
            held.attempted.remove(&ReadKey::Scene(scene.to_string()));
            true
        }
        "InputVolumeChanged" => {
            let (Some(name), Some(mul)) =
                (data["inputName"].as_str(), data["inputVolumeMul"].as_f64())
            else {
                return false;
            };
            let muted = held.inputs.get(name).is_some_and(|level| level.muted);
            held.inputs
                .insert(name.to_string(), super::Level { mul, muted });
            true
        }
        // Only an input whose level is known takes a mute change; the read brings the rest.
        "InputMuteStateChanged" => {
            let (Some(name), Some(muted)) =
                (data["inputName"].as_str(), data["inputMuted"].as_bool())
            else {
                return false;
            };
            match held.inputs.get_mut(name) {
                Some(level) => {
                    level.muted = muted;
                    true
                }
                None => false,
            }
        }
        "RecordStateChanged" => {
            held.record = output_event(held.record, data, now);
            true
        }
        "StreamStateChanged" => {
            held.stream = output_event(held.stream, data, now);
            true
        }
        "ReplayBufferStateChanged" => {
            held.replay = data["outputActive"].as_bool().unwrap_or(false);
            true
        }
        _ => false,
    }
}

fn output_event(previous: Output, data: &Value, now: u64) -> Output {
    if !data["outputActive"].as_bool().unwrap_or(false) {
        return Output::default();
    }
    let state = data["outputState"].as_str().unwrap_or_default();
    let paused = match state {
        PAUSED => true,
        RESUMED => false,
        _ => previous.paused,
    };
    let started_ms = if previous.active {
        previous.started_ms.or(Some(now))
    } else {
        Some(now)
    };
    Output {
        active: true,
        paused,
        started_ms,
    }
}
