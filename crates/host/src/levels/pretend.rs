//! The level tools of a `--dev` host. Nothing here reads or sets this PC: the
//! PC's sound follows the pretended media backend, keys go to the pretended
//! input, and the microphone, the brightness, one program's sound and the outputs
//! are kept in memory. Everything can be set and read back.

use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use deck_protocol::Modifier;

use super::outputs::{Availability, Outputs, Port, Sink};
use super::tools::{LevelTools, Stream};
use crate::input::InputController;
use crate::media::{MediaCommand, MediaService};

/// The command of the one pretended program that is playing.
pub const PRETEND_PROGRAM: &str = "pretend-game";
const GAME_STREAM: u64 = 1;

struct State {
    mic: f64,
    light: f64,
    game: f64,
    outputs: Outputs,
}

pub struct PretendTools {
    media: MediaService,
    input: InputController,
    state: Mutex<State>,
}

/// The pretended tools of a dev host, over its pretended media and input.
pub fn pretend_tools(media: MediaService, input: InputController) -> Arc<dyn LevelTools> {
    Arc::new(PretendTools {
        media,
        input,
        state: Mutex::new(State::initial()),
    })
}

impl State {
    fn initial() -> Self {
        let speakers = Sink {
            name: "pretend-speakers".into(),
            description: "Speakers".into(),
            form_factor: "speaker".into(),
            bus: String::new(),
            icon_name: String::new(),
            ports: Vec::new(),
            active_port: None,
        };
        let headset = Sink {
            name: "pretend-headset".into(),
            description: "Headset".into(),
            form_factor: "headset".into(),
            bus: String::new(),
            icon_name: String::new(),
            ports: Vec::new(),
            active_port: None,
        };
        // Not connected: its one port is not available, so it is not there.
        let tv = Sink {
            name: "pretend-tv".into(),
            description: "TV".into(),
            form_factor: String::new(),
            bus: String::new(),
            icon_name: String::new(),
            ports: vec![Port {
                name: "pretend-tv-output".into(),
                description: "Not connected".into(),
                kind: String::new(),
                availability: Availability::NotAvailable,
            }],
            active_port: None,
        };
        Self {
            mic: 0.6,
            light: 0.7,
            game: 0.5,
            outputs: Outputs {
                default: Some("pretend-speakers".into()),
                sinks: vec![speakers, headset, tv],
            },
        }
    }
}

fn lock(state: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[async_trait]
impl LevelTools for PretendTools {
    async fn pc(&self) -> Option<f64> {
        self.media.snapshot().await.volume
    }

    async fn pc_now(&self) -> Option<f64> {
        self.media.snapshot_now().await.volume
    }

    async fn set_pc(&self, value: f64) -> bool {
        self.media
            .control(MediaCommand::SetVolume(value))
            .await
            .is_ok()
    }

    async fn mic(&self) -> Option<f64> {
        Some(lock(&self.state).mic)
    }

    async fn set_mic(&self, value: f64) -> bool {
        lock(&self.state).mic = value;
        true
    }

    async fn light(&self) -> Option<f64> {
        Some(lock(&self.state).light)
    }

    async fn set_light(&self, value: f64) -> bool {
        lock(&self.state).light = value;
        true
    }

    async fn streams(&self, command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        let state = lock(&self.state);
        if command == PRETEND_PROGRAM {
            Some(vec![Stream {
                id: GAME_STREAM,
                volume: Some(state.game),
            }])
        } else {
            Some(Vec::new())
        }
    }

    async fn set_stream(&self, id: u64, value: f64) -> bool {
        if id != GAME_STREAM {
            return false;
        }
        lock(&self.state).game = value;
        true
    }

    async fn press(&self, modifiers: &[Modifier], key: &str) -> bool {
        let input = self.input.clone();
        let modifiers = modifiers.to_vec();
        let key = key.to_string();
        tokio::task::spawn_blocking(move || input.press_chord(&modifiers, &key).is_ok())
            .await
            .unwrap_or(false)
    }

    fn keys_available(&self) -> bool {
        true
    }

    async fn outputs(&self) -> Option<Outputs> {
        Some(lock(&self.state).outputs.clone())
    }

    async fn set_default_output(&self, name: &str) -> bool {
        let mut state = lock(&self.state);
        if !state.outputs.sinks.iter().any(|sink| sink.name == name) {
            return false;
        }
        state.outputs.default = Some(name.to_string());
        true
    }

    async fn set_output_port(&self, name: &str, port: &str) -> bool {
        let mut state = lock(&self.state);
        let Some(sink) = state
            .outputs
            .sinks
            .iter_mut()
            .find(|sink| sink.name == name)
        else {
            return false;
        };
        if !sink.ports.iter().any(|known| known.name == port) {
            return false;
        }
        sink.active_port = Some(port.to_string());
        true
    }
}

#[cfg(test)]
#[path = "pretend_tests.rs"]
mod tests;
