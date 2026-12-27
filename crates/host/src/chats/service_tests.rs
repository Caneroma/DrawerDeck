//! The reader: each program is read on its own, and the list is published as each read lands.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::ChatState;
use tokio::time::Instant;

use super::*;
use crate::chats::source::{ChatSource, Locations, Seen};

/// A made-up program whose reads are given in order; the last one repeats. `None` is a read that fails.
struct Scripted {
    program: &'static str,
    reads: Mutex<Vec<Option<Vec<Seen>>>>,
    delay: Duration,
}

#[async_trait]
impl ChatSource for Scripted {
    fn program(&self) -> &'static str {
        self.program
    }
    fn installed(&self) -> bool {
        true
    }
    async fn read(&self) -> Option<Vec<Seen>> {
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        let mut reads = self.reads.lock().expect("reads");
        if reads.len() > 1 {
            reads.remove(0)
        } else {
            reads.first().cloned().flatten()
        }
    }
    fn reads_this_pc(&self) -> bool {
        false
    }
}

fn scripted(
    program: &'static str,
    reads: Vec<Option<Vec<Seen>>>,
    delay: Duration,
) -> Arc<dyn ChatSource> {
    Arc::new(Scripted {
        program,
        reads: Mutex::new(reads),
        delay,
    })
}

fn chat(key: &str, title: &str, state: ChatState) -> Seen {
    Seen {
        key: key.into(),
        title: title.into(),
        state: Some(state),
    }
}

/// Waits until the published list has a chat titled `title`, within `limit`.
async fn until_shown(watch: &mut ChatWatch, title: &str, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if watch.views.borrow().iter().any(|view| view.title == title) {
            return true;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return false;
        }
        if tokio::time::timeout(remaining, watch.views.changed())
            .await
            .ok()
            .and_then(Result::ok)
            .is_none()
        {
            return false;
        }
    }
}

#[tokio::test]
async fn a_program_that_hangs_does_not_hold_up_the_others() {
    let service = ChatService::new(vec![
        scripted(
            "Hangs",
            vec![Some(vec![chat("h", "Never", ChatState::Working)])],
            Duration::from_secs(60),
        ),
        scripted(
            "Quick",
            vec![Some(vec![chat("q", "Quick chat", ChatState::NeedsYou)])],
            Duration::ZERO,
        ),
    ]);
    let mut watch = service.watch();
    let began = std::time::Instant::now();
    assert!(until_shown(&mut watch, "Quick chat", Duration::from_secs(3)).await);
    assert!(
        began.elapsed() < Duration::from_millis(100),
        "shown {:?} after the start, while the other program still hangs",
        began.elapsed()
    );
    assert!(
        !watch
            .views
            .borrow()
            .iter()
            .any(|view| view.title == "Never")
    );
}

#[tokio::test]
async fn a_program_that_fails_from_the_start_shows_nothing_and_the_others_still_show() {
    let service = ChatService::new(vec![
        scripted("Broken", vec![None], Duration::ZERO),
        scripted(
            "Fine",
            vec![Some(vec![chat("x", "Fine chat", ChatState::Working)])],
            Duration::ZERO,
        ),
    ]);
    let mut watch = service.watch();
    assert!(until_shown(&mut watch, "Fine chat", Duration::from_secs(3)).await);
    let views = watch.views.borrow().clone();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].program, "Fine");
}

#[tokio::test]
async fn the_list_puts_asks_you_first_across_programs() {
    let service = ChatService::new(vec![
        scripted(
            "A",
            vec![Some(vec![chat("1", "Working A", ChatState::Working)])],
            Duration::ZERO,
        ),
        scripted(
            "B",
            vec![Some(vec![chat("2", "Asks B", ChatState::NeedsYou)])],
            Duration::ZERO,
        ),
    ]);
    let mut watch = service.watch();
    assert!(until_shown(&mut watch, "Working A", Duration::from_secs(3)).await);
    let titles: Vec<String> = watch
        .views
        .borrow()
        .iter()
        .map(|view| view.title.clone())
        .collect();
    assert_eq!(titles, ["Asks B", "Working A"]);
}

#[tokio::test]
async fn the_reader_publishes_while_watched_and_empties_the_list_when_nobody_looks() {
    let service = ChatService::new(vec![scripted(
        "Steady",
        vec![Some(vec![chat("k", "Steady chat", ChatState::Working)])],
        Duration::ZERO,
    )]);
    let mut watch = service.watch();
    assert!(until_shown(&mut watch, "Steady chat", Duration::from_secs(3)).await);
    drop(watch);
    for _ in 0..100 {
        if service.inner.views.borrow().is_empty()
            && !lock(&service.inner.reader).running.contains(&true)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(service.inner.views.borrow().is_empty());
    assert!(!lock(&service.inner.reader).running.contains(&true));
}

#[tokio::test]
async fn a_dev_host_never_reads_this_pc() {
    assert!(!ChatService::pretend().reads_this_pc());
    let real = ChatService::new(vec![Arc::new(crate::chats::claude::ClaudeSource::new(
        Locations::default(),
    ))]);
    assert!(real.reads_this_pc());
}

#[test]
fn the_window_lists_the_programs_on_this_pc_by_command_or_folder_only() {
    let dir = tempfile::tempdir().expect("temp folder");
    let bin = dir.path().join("bin");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&bin).expect("bin");
    std::fs::create_dir_all(home.join(".gemini").join("antigravity-cli")).expect("folder");
    std::fs::write(bin.join("claude"), b"").expect("command");
    let locations = Locations {
        command_dirs: vec![bin],
        home: Some(home),
        opencode_db: None,
        xdg_data_home: None,
    };
    let service = ChatService::new(vec![
        Arc::new(crate::chats::claude::ClaudeSource::new(locations.clone())),
        Arc::new(crate::chats::opencode::OpenCodeSource::new(
            locations.clone(),
        )),
        Arc::new(crate::chats::antigravity::AntigravitySource::new(locations)),
    ]);
    assert_eq!(service.installed_programs(), ["Claude Code", "Antigravity"]);
}

/// A made-up program that counts its reads and always has one chat asking.
struct Counting {
    program: &'static str,
    reads: Arc<std::sync::atomic::AtomicUsize>,
}

#[async_trait]
impl ChatSource for Counting {
    fn program(&self) -> &'static str {
        self.program
    }
    fn installed(&self) -> bool {
        true
    }
    async fn read(&self) -> Option<Vec<Seen>> {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Some(vec![chat("q", "Quick chat", ChatState::NeedsYou)])
    }
    fn reads_this_pc(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_program_that_is_off_is_not_read_and_its_chats_leave_at_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let reads = Arc::new(AtomicUsize::new(0));
    let service = ChatService::new(vec![Arc::new(Counting {
        program: "Quick",
        reads: Arc::clone(&reads),
    })]);
    let mut watch = service.watch();
    assert!(until_shown(&mut watch, "Quick chat", Duration::from_secs(3)).await);

    service.set_off(vec!["Quick"]);
    let deadline = Instant::now() + Duration::from_secs(2);
    while watch
        .views
        .borrow()
        .iter()
        .any(|view| view.title == "Quick chat")
    {
        assert!(Instant::now() < deadline, "the chat did not leave");
        let _ = tokio::time::timeout(Duration::from_millis(100), watch.views.changed()).await;
    }
    assert!(service.latest().is_empty());
    let before = reads.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        before,
        "an off program is not read"
    );

    service.set_off(Vec::new());
    assert!(until_shown(&mut watch, "Quick chat", Duration::from_secs(3)).await);
    assert!(
        reads.load(Ordering::SeqCst) > before,
        "on again, it is read again"
    );
}
