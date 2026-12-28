//! The desk of KDE on Linux: the windows KWin stacks, the one in front, and the
//! calls that bring a window forward and put the focus back. Only KWin answers
//! these; on any other desktop the desk is unsupported.

use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::OnceCell;

use super::{Desk, DeskError, Window};
use crate::follow::{FRONT_EVERY, FrontFeed, FrontSource, Look};
use crate::media::kwin::{KWinBus, KWinWindow};
use crate::media::linux::{FrontLink, ZbusPlayerBus};

/// How long KWin may take to give its first answer to the lasting script.
const FIRST_WITHIN: Duration = Duration::from_secs(3);

/// The program in front on KDE: KWin's lasting script tells it at once and on each change.
pub struct KWinFront;

/// The lasting script's feed. Its bus is kept while the feed runs.
struct KWinFeed {
    bus: ZbusPlayerBus,
    link: FrontLink,
    first: Option<Option<u32>>,
}

#[async_trait]
impl FrontSource for KWinFront {
    async fn start(&self) -> Option<Box<dyn FrontFeed>> {
        let bus = ZbusPlayerBus::session().await.ok()?;
        let mut link = bus.follow_front().await.ok()?;
        let first = match tokio::time::timeout(FIRST_WITHIN, link.answers.wait_for(Option::is_some))
            .await
        {
            Ok(Ok(answer)) => *answer,
            _ => None,
        };
        if first.is_none() {
            bus.unfollow_front(link).await;
            return None;
        }
        Some(Box::new(KWinFeed { bus, link, first }))
    }
}

#[async_trait]
impl FrontFeed for KWinFeed {
    async fn next(&mut self) -> Look {
        if let Some(first) = self.first.take() {
            return Look::Pid(first);
        }
        tokio::select! {
            changed = self.link.answers.changed() => match changed {
                Err(_) => Look::Lost,
                Ok(()) => match *self.link.answers.borrow_and_update() {
                    Some(pid) => Look::Pid(pid),
                    None => Look::Same,
                },
            },
            // KWin restarted: its connection has another owner, and the script went with it.
            () = tokio::time::sleep(FRONT_EVERY) => match self.bus.kwin_owner().await {
                Ok(kwin) if kwin == self.link.kwin => Look::Same,
                _ => Look::Lost,
            },
        }
    }

    async fn stop(self: Box<Self>) {
        let KWinFeed { bus, link, .. } = *self;
        bus.unfollow_front(link).await;
    }
}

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
