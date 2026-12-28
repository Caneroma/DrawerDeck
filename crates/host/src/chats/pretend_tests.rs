//! The dev host's pretended chats: what they show, and that nothing of this PC is read.

use std::time::Duration;
use tokio::time::Instant;

use deck_protocol::ChatState;

use super::*;
use crate::chats::ChatService;
use crate::chats::tracker::Tracker;

#[tokio::test]
async fn the_pretended_programs_never_read_this_pc() {
    let sources = pretend_sources();
    assert!(!sources.is_empty());
    assert!(sources.iter().all(|source| !source.reads_this_pc()));
    assert!(sources.iter().all(|source| source.installed()));
    assert!(!ChatService::pretend().reads_this_pc());
}

#[tokio::test]
async fn the_dev_chats_are_claude_working_and_asking_and_opencode_done_after_a_while() {
    let sources = pretend_sources();
    let start = Instant::now();
    let mut tracker = Tracker::default();
    for round in 0..6u64 {
        let at = start + Duration::from_secs(2 * round);
        for source in &sources {
            if let Some(seen) = source.read().await {
                tracker.apply(source.program(), &seen, at, 1_000 * round);
            }
        }
    }
    let shown: Vec<(String, ChatState)> = tracker
        .views()
        .into_iter()
        .map(|view| (view.title, view.state))
        .collect();
    assert_eq!(
        shown,
        [
            ("Write the setup notes".to_string(), ChatState::NeedsYou),
            ("Plan the trip".to_string(), ChatState::NeedsYou),
            ("Rename the config keys".to_string(), ChatState::Working),
            ("Tidy the photo folder".to_string(), ChatState::Working),
            ("Fix the login page".to_string(), ChatState::Done),
        ]
    );
}
