use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant};

use deck_protocol::{ChatState, PcPlace};

use std::sync::Arc;

use async_trait::async_trait;

use super::*;
use crate::chats::{ChatService, ChatSource, Seen};

/// A chat program whose one list is the same at every read, after `delay`.
struct Fixed {
    program: &'static str,
    list: Vec<Seen>,
    delay: Duration,
}

#[async_trait]
impl ChatSource for Fixed {
    fn program(&self) -> &'static str {
        self.program
    }

    fn installed(&self) -> bool {
        true
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        tokio::time::sleep(self.delay).await;
        Some(self.list.clone())
    }

    fn reads_this_pc(&self) -> bool {
        false
    }
}

fn fixed(program: &'static str, list: Vec<Seen>, delay: Duration) -> Arc<dyn ChatSource> {
    Arc::new(Fixed {
        program,
        list,
        delay,
    })
}

fn seen(key: &str, state: ChatState) -> Seen {
    Seen {
        key: key.to_string(),
        title: format!("Chat {key}"),
        state: Some(state),
    }
}

fn wish(device: &str) -> ShowOnPc {
    ShowOnPc {
        device_id: device.to_string(),
        place: PcPlace::ChatsAnswer,
        program: DEFAULT_PROGRAM,
    }
}

#[test]
fn a_wish_without_a_window_says_so_and_sends_nothing() {
    let wishes = WindowWishes::new(None);
    assert_eq!(
        wishes.ask(wish("phone"), Instant::now()),
        WishOutcome::NoWindow
    );
}

#[test]
fn a_wish_with_a_closed_window_says_so() {
    let (sender, receiver) = channel();
    drop(receiver);
    let wishes = WindowWishes::new(Some(sender));
    assert_eq!(
        wishes.ask(wish("phone"), Instant::now()),
        WishOutcome::NoWindow
    );
}

#[test]
fn a_wish_reaches_the_window_once() {
    let (sender, receiver) = channel();
    let wishes = WindowWishes::new(Some(sender));
    assert_eq!(wishes.ask(wish("phone"), Instant::now()), WishOutcome::Sent);
    assert_eq!(receiver.try_recv().expect("one wish"), wish("phone"));
}

#[test]
fn a_second_wish_of_one_device_within_three_seconds_is_kept_back() {
    let (sender, receiver) = channel();
    let wishes = WindowWishes::new(Some(sender));
    let first = Instant::now();
    assert_eq!(wishes.ask(wish("phone"), first), WishOutcome::Sent);
    let soon = first + Duration::from_millis(2_999);
    assert_eq!(wishes.ask(wish("phone"), soon), WishOutcome::TooSoon);
    assert!(receiver.try_recv().is_ok());
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn a_wish_three_seconds_later_is_sent_again() {
    let (sender, receiver) = channel();
    let wishes = WindowWishes::new(Some(sender));
    let first = Instant::now();
    assert_eq!(wishes.ask(wish("phone"), first), WishOutcome::Sent);
    let later = first + WISH_GAP;
    assert_eq!(wishes.ask(wish("phone"), later), WishOutcome::Sent);
    assert!(receiver.try_recv().is_ok());
    assert!(receiver.try_recv().is_ok());
}

#[test]
fn each_device_has_its_own_gap() {
    let (sender, receiver) = channel();
    let wishes = WindowWishes::new(Some(sender));
    let now = Instant::now();
    assert_eq!(wishes.ask(wish("phone"), now), WishOutcome::Sent);
    assert_eq!(wishes.ask(wish("tablet"), now), WishOutcome::Sent);
    assert!(receiver.try_recv().is_ok());
    assert!(receiver.try_recv().is_ok());
}

fn chat(program: &'static str, state: ChatState, since_ms: u64) -> ChatView {
    ChatView {
        id: since_ms,
        program,
        title: "Plan".to_string(),
        state,
        since_ms,
    }
}

#[test]
fn no_chat_that_needs_the_person_opens_claude_code() {
    assert_eq!(program_for(&[]), "Claude Code");
    let chats = [
        chat("OpenCode", ChatState::Working, 1),
        chat("Claude Code", ChatState::Done, 2),
    ];
    assert_eq!(program_for(&chats), "Claude Code");
}

#[test]
fn antigravity_chats_do_not_choose_the_program() {
    let chats = [chat("Antigravity", ChatState::NeedsYou, 1)];
    assert_eq!(program_for(&chats), "Claude Code");
}

#[test]
fn the_chat_that_waited_longest_chooses_the_program() {
    let chats = [
        chat("OpenCode", ChatState::NeedsYou, 9),
        chat("Claude Code", ChatState::NeedsYou, 5),
    ];
    assert_eq!(program_for(&chats), "Claude Code");
    let chats = [
        chat("Claude Code", ChatState::NeedsYou, 9),
        chat("OpenCode", ChatState::NeedsYou, 5),
    ];
    assert_eq!(program_for(&chats), "OpenCode");
}

#[test]
fn a_device_gate_can_be_read_before_a_wish_is_made() {
    let (sender, _receiver) = channel();
    let wishes = WindowWishes::new(Some(sender));
    let now = Instant::now();
    assert!(!wishes.too_soon("phone", now));
    assert_eq!(wishes.ask(wish("phone"), now), WishOutcome::Sent);
    assert!(wishes.too_soon("phone", now + Duration::from_secs(1)));
    assert!(wishes.has_window());
    assert!(!WindowWishes::new(None).has_window());
}

#[tokio::test(start_paused = true)]
async fn a_list_already_read_answers_without_any_wait() {
    let chats = ChatService::new(vec![fixed(
        "OpenCode",
        vec![seen("open-1", ChatState::NeedsYou)],
        Duration::ZERO,
    )]);
    // The page watches the chats: their list is read and kept.
    let _page = chats.watch();
    while chats.latest().is_empty() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let started = tokio::time::Instant::now();
    let views = shown_chats(&chats).await;
    assert_eq!(started.elapsed(), Duration::ZERO, "no wait for a kept list");
    assert_eq!(program_for(&views), "OpenCode");
}

#[tokio::test(start_paused = true)]
async fn an_unread_list_waits_for_its_first_read() {
    let chats = ChatService::new(vec![fixed(
        "OpenCode",
        vec![seen("open-1", ChatState::NeedsYou)],
        Duration::from_secs(1),
    )]);
    let started = tokio::time::Instant::now();
    let views = shown_chats(&chats).await;
    assert!(
        started.elapsed() >= Duration::from_secs(1),
        "the first read is waited for"
    );
    assert_eq!(program_for(&views), "OpenCode");
}

#[tokio::test(start_paused = true)]
async fn no_chat_within_the_time_opens_claude_code() {
    let chats = ChatService::new(vec![fixed("OpenCode", Vec::new(), Duration::ZERO)]);
    let started = tokio::time::Instant::now();
    let views = shown_chats(&chats).await;
    assert!(
        started.elapsed() >= READ_WAIT,
        "the wait is up to READ_WAIT"
    );
    assert_eq!(program_for(&views), "Claude Code");
}
