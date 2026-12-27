//! `--dev`: a pretended voice for the mic level. No mic of this PC is opened.

use async_trait::async_trait;
use tokio::time::Instant;

use super::{MicSource, Recording, level};

/// A mic that a pretended voice speaks into: bursts of speech with quiet between.
pub struct PretendMic;

#[async_trait]
impl MicSource for PretendMic {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        Some(Box::new(Voice {
            started: Instant::now(),
        }))
    }
}

struct Voice {
    started: Instant,
}

#[async_trait]
impl Recording for Voice {
    async fn next_level(&mut self) -> Option<f64> {
        tokio::time::sleep(level::WINDOW).await;
        let seconds = self.started.elapsed().as_secs_f64();
        let burst = (seconds * 0.9).sin().max(0.0);
        Some((0.05 + 0.7 * burst * burst).clamp(0.0, 1.0))
    }

    async fn end(self: Box<Self>) {}
}
