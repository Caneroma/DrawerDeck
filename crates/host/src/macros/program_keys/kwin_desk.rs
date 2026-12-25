//! The desk of KDE on Linux: the windows KWin stacks, the one in front, and the
//! calls that bring a window forward and put the focus back. Only KWin answers
//! these; on any other desktop the desk is unsupported.

use async_trait::async_trait;
use tokio::sync::OnceCell;

use super::{Desk, DeskError, Window};
use crate::media::kwin::{KWinBus, KWinWindow};
use crate::media::linux::ZbusPlayerBus;

/// KWin's desk, over the session bus. The bus is opened at the first use.
pub struct KWinDesk {
    bus: OnceCell<ZbusPlayerBus>,
}

impl KWinDesk {
    pub fn new() -> Self {
        Self {
            bus: OnceCell::new(),
        }
    }

    /// The bus, when KWin is on it and answers.
    async fn bus(&self) -> Result<&ZbusPlayerBus, DeskError> {
        let bus = self
            .bus
            .get_or_try_init(|| async {
                ZbusPlayerBus::session()
                    .await
                    .map_err(|_| DeskError::Unsupported)
            })
            .await?;
        bus.service_pid()
            .await
            .map_err(|_| DeskError::Unsupported)?;
        Ok(bus)
    }
}

impl Default for KWinDesk {
    fn default() -> Self {
        Self::new()
    }
}

fn window(window: KWinWindow) -> Window {
    Window {
        id: window.id,
        pid: window.pid,
        minimized: window.minimized,
    }
}

#[async_trait]
impl Desk for KWinDesk {
    async fn windows(&self) -> Result<Vec<Window>, DeskError> {
        let bus = self.bus().await?;
        let stacked = bus.stacking().await.map_err(|_| DeskError::Failed)?;
        Ok(stacked.into_iter().map(window).collect())
    }

    async fn front(&self) -> Result<Option<Window>, DeskError> {
        let bus = self.bus().await?;
        let front = bus.front().await.map_err(|_| DeskError::Failed)?;
        Ok(front.map(window))
    }

    async fn raise(&self, target: &Window) -> Result<(), DeskError> {
        let bus = self.bus().await?;
        // The window runner brings a window forward by its runner id.
        bus.run_window(&format!("0_{}", target.id))
            .await
            .map_err(|_| DeskError::Failed)
    }

    async fn back(
        &self,
        before: Option<&Window>,
        program: &Window,
        minimise: bool,
    ) -> Result<(), DeskError> {
        let bus = self.bus().await?;
        let before = before.map_or("", |window| window.id.as_str());
        bus.put_back(before, &program.id, minimise)
            .await
            .map_err(|_| DeskError::Failed)
    }
}
