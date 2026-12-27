//! The window's wishes: a device asks the PC's window to open at a place (`ShowOnPc`). A wish
//! is a message to the window and changes nothing. Each device may send one each `WISH_GAP`;
//! a wish that comes sooner is kept back. The window reads the wishes from one channel.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use deck_protocol::{ChatState, PcPlace};

use crate::chats::claude::PROGRAM as CLAUDE_CODE;
use crate::chats::opencode::PROGRAM as OPENCODE;
use crate::chats::{ChatService, ChatView};

/// The least time between two wishes of one device.
pub const WISH_GAP: Duration = Duration::from_secs(3);
/// The program a window opens at when no chat that needs the person is shown.
pub const DEFAULT_PROGRAM: &str = CLAUDE_CODE;
/// The longest a wish waits for the chats to be read: a read takes up to 2 s between two.
const READ_WAIT: Duration = Duration::from_secs(3);

/// One wish as the window gets it: the device that asked, the place, and the AI program to open at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowOnPc {
    pub device_id: String,
    pub place: PcPlace,
    pub program: &'static str,
}

/// What became of a wish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WishOutcome {
    /// The window was told.
    Sent,
    /// The same device asked less than `WISH_GAP` ago: nothing is sent.
    TooSoon,
    /// This PC has no window to tell, or the window is gone.
    NoWindow,
}

/// The window's end of the wishes, shared by every connection of this PC.
#[derive(Clone, Default)]
pub struct WindowWishes {
    sender: Option<Sender<ShowOnPc>>,
    /// When each device last had a wish sent.
    last: Arc<Mutex<HashMap<String, Instant>>>,
}

impl WindowWishes {
    /// `sender` is None on a PC without a window (the command-line host).
    pub fn new(sender: Option<Sender<ShowOnPc>>) -> Self {
        Self {
            sender,
            last: Arc::default(),
        }
    }

    /// Whether this PC has a window to tell at all.
    pub fn has_window(&self) -> bool {
        self.sender.is_some()
    }

    /// Whether the device asked less than `WISH_GAP` ago, so that its next wish is kept back.
    pub fn too_soon(&self, device_id: &str, now: Instant) -> bool {
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        last.get(device_id)
            .is_some_and(|at| now.saturating_duration_since(*at) < WISH_GAP)
    }

    /// Sends the wish to the window unless the window is missing or the device asked too soon.
    pub fn ask(&self, wish: ShowOnPc, now: Instant) -> WishOutcome {
        let Some(sender) = &self.sender else {
            return WishOutcome::NoWindow;
        };
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let too_soon = last
            .get(&wish.device_id)
            .is_some_and(|at| now.saturating_duration_since(*at) < WISH_GAP);
        if too_soon {
            return WishOutcome::TooSoon;
        }
        let device = wish.device_id.clone();
        if sender.send(wish).is_err() {
            return WishOutcome::NoWindow;
        }
        last.insert(device, now);
        WishOutcome::Sent
    }
}

/// The chats the device is shown, as the reader holds them. A list that is kept already (the
/// page watches the chats) is used at once. Otherwise the chats are watched, and the first list
/// the reader publishes is waited for, up to `READ_WAIT`; the watch ends with this call.
pub async fn shown_chats(chats: &ChatService) -> Vec<ChatView> {
    let kept = chats.latest();
    if !kept.is_empty() {
        return kept;
    }
    let mut watch = chats.watch();
    // A new receiver counts the present list as seen, so only a list read from now on ends the wait.
    let _ = tokio::time::timeout(READ_WAIT, watch.views.changed()).await;
    watch.views.borrow().clone()
}

/// The program of the chat that has waited longest for the person: a chat whose state is
/// needs you, of Claude Code or OpenCode. Antigravity, working or done chats do not count.
/// `DEFAULT_PROGRAM` when there is none.
pub fn program_for(chats: &[ChatView]) -> &'static str {
    chats
        .iter()
        .filter(|chat| chat.state == ChatState::NeedsYou)
        .filter(|chat| chat.program == CLAUDE_CODE || chat.program == OPENCODE)
        .min_by_key(|chat| chat.since_ms)
        .map_or(DEFAULT_PROGRAM, |chat| {
            if chat.program == OPENCODE {
                OPENCODE
            } else {
                CLAUDE_CODE
            }
        })
}

#[cfg(test)]
#[path = "show_on_pc_tests.rs"]
mod tests;
