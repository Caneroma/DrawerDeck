//! The tools a level button uses: the PC's sound, the microphone, one program's
//! sound streams, the screen brightness and key presses. Each one is asked for on
//! its own, so a PC that lacks one of them offers the others.

use async_trait::async_trait;
use deck_protocol::Modifier;

use super::outputs::Outputs;

/// One output stream of a program: the sound server's index and its level, when
/// it can be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub id: u64,
    pub volume: Option<f64>,
}

#[async_trait]
pub trait LevelTools: Send + Sync {
    /// The PC's output level, 0 to 1; None when it cannot be read. May be the last sample a
    /// watcher was sent, so it is not for a check of a set.
    async fn pc(&self) -> Option<f64>;
    /// The PC's output level read now, to check a set: never an older sample. By default `pc`.
    async fn pc_now(&self) -> Option<f64> {
        self.pc().await
    }
    /// Sets the PC's output level (already in range). False when it did not work.
    async fn set_pc(&self, value: f64) -> bool;

    /// The default microphone's level; None when it cannot be read.
    async fn mic(&self) -> Option<f64>;
    async fn set_mic(&self, value: f64) -> bool;

    /// The screen brightness, 0 to 1; None when it cannot be read.
    async fn light(&self) -> Option<f64>;
    async fn set_light(&self, value: f64) -> bool;

    /// The output streams of the program `command` with `args` that play now.
    /// None when the sound server cannot be asked; an empty list is no stream.
    async fn streams(&self, command: &str, args: &[String]) -> Option<Vec<Stream>>;
    /// Sets one output stream's level. Never mutes it.
    async fn set_stream(&self, id: u64, value: f64) -> bool;

    /// Presses one key chord: down and up, once. False when it did not work.
    async fn press(&self, modifiers: &[Modifier], key: &str) -> bool;

    /// Whether key presses can be made on this PC at all.
    fn keys_available(&self) -> bool;

    /// The sound server's outputs and its default one, as they are now. None when
    /// they cannot be read, or when this PC does not offer outputs at all.
    async fn outputs(&self) -> Option<Outputs> {
        None
    }
    /// Makes the output `name` the default. Never moves a stream that plays now.
    /// False when it did not work.
    async fn set_default_output(&self, _name: &str) -> bool {
        false
    }
    /// Makes the port `port` of the output `name` the active one. False when it did not work.
    async fn set_output_port(&self, _name: &str, _port: &str) -> bool {
        false
    }
}
