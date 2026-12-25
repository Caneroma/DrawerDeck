//! The reader over time: watchers that come and go, chats that expire and programs
//! that fail, hang or panic. The clock is paused, so ten minutes pass at once.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::ChatState;
use tokio::time::{Instant, sleep};

use super::*;
use crate::chats::source::Seen;

/// What a made-up program answers until the test says otherwise.
#[derive(Clone)]
enum Answer {
    Chat(&'static str, ChatState),
    Fails,
    Hangs,
    Panics,
}

struct Made {
    program: &'static str,
    takes: Duration,
    answer: Mutex<Answer>,
    reads: AtomicUsize,
    under_way: AtomicUsize,
    most_at_once: AtomicUsize,
}

/// Counts a read as under way until it returns, is cancelled or panics.
struct UnderWay<'a>(&'a AtomicUsize);

impl Drop for UnderWay<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Made {
    fn says(&self, answer: Answer) {
        *self.answer.lock().expect("answer") = answer;
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

struct Source(Arc<Made>);

#[async_trait]
impl ChatSource for Source {
    fn program(&self) -> &'static str {
        self.0.program
    }
    fn installed(&self) -> bool {
        true
    }
    async fn read(&self) -> Option<Vec<Seen>> {
        let made = &self.0;
        made.reads.fetch_add(1, Ordering::SeqCst);
        let now = made.under_way.fetch_add(1, Ordering::SeqCst) + 1;
        made.most_at_once.fetch_max(now, Ordering::SeqCst);
        let _under_way = UnderWay(&made.under_way);
        if !made.takes.is_zero() {
            sleep(made.takes).await;
        }
        let answer = made.answer.lock().expect("answer").clone();
        match answer {
            Answer::Chat(title, state) => Some(vec![Seen {
                key: "one".into(),
                title: title.into(),
                state: Some(state),
            }]),
            Answer::Fails => None,
            Answer::Hangs => std::future::pending().await,
            Answer::Panics => panic!("a made-up program panics"),
        }
    }
    fn reads_this_pc(&self) -> bool {
        false
    }
}

fn made(program: &'static str, millis: u64, answer: Answer) -> Arc<Made> {
    Arc::new(Made {
        program,
        takes: Duration::from_millis(millis),
        answer: Mutex::new(answer),
        reads: AtomicUsize::new(0),
        under_way: AtomicUsize::new(0),
        most_at_once: AtomicUsize::new(0),
    })
}

fn service(programs: &[&Arc<Made>]) -> ChatService {
    ChatService::new(
        programs
            .iter()
            .map(|made| Arc::new(Source(Arc::clone(made))) as Arc<dyn ChatSource>)
            .collect(),
    )
}

fn secs(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

fn shown(watch: &ChatWatch, title: &str) -> Option<ChatView> {
    watch
        .views
        .borrow()
        .iter()
        .find(|view| view.title == title)
        .cloned()
}

/// Every list the watcher is told within `time`, starting with the one it has.
async fn lists(watch: &mut ChatWatch, time: Duration) -> Vec<Vec<ChatView>> {
    let deadline = Instant::now() + time;
    let mut all = vec![watch.views.borrow_and_update().clone()];
    while let Ok(Ok(())) = tokio::time::timeout_at(deadline, watch.views.changed()).await {
        all.push(watch.views.borrow_and_update().clone());
    }
    all
}

/// A chat that worked and then finished, watched until it shows as done.
async fn finished(program: &Arc<Made>, watch: &mut ChatWatch) {
    sleep(secs(1)).await;
    program.says(Answer::Chat("Finished", ChatState::Done));
    sleep(secs(6)).await;
    let view = shown(watch, "Finished").expect("shown");
    assert_eq!(view.state, ChatState::Done);
    watch.views.borrow_and_update();
}

async fn leaves_after_ten_minutes(then: Answer) {
    let program = made("A", 0, Answer::Chat("Finished", ChatState::Working));
    let service = service(&[&program]);
    let mut watch = service.watch();
    finished(&program, &mut watch).await;
    program.says(then);
    sleep(secs(590)).await;
    assert!(shown(&watch, "Finished").is_some(), "still within its time");
    let told = tokio::time::timeout(secs(20), watch.views.wait_for(Vec::is_empty)).await;
    assert!(told.is_ok(), "the watcher is not told that it left");
}

#[tokio::test(start_paused = true)]
async fn a_done_chat_leaves_after_ten_minutes_though_nothing_else_changes() {
    leaves_after_ten_minutes(Answer::Chat("Finished", ChatState::Done)).await;
}

#[tokio::test(start_paused = true)]
async fn a_done_chat_leaves_after_ten_minutes_while_its_program_cannot_be_read() {
    leaves_after_ten_minutes(Answer::Fails).await;
}

#[tokio::test(start_paused = true)]
async fn a_done_chat_leaves_after_ten_minutes_while_its_program_hangs() {
    leaves_after_ten_minutes(Answer::Hangs).await;
}

#[tokio::test(start_paused = true)]
async fn a_watcher_that_comes_back_at_once_has_every_program_read_again() {
    let quick = made("Quick", 0, Answer::Chat("First", ChatState::Working));
    let slow = made("Slow", 1_500, Answer::Chat("Other", ChatState::Working));
    let service = service(&[&quick, &slow]);
    let watch = service.watch();
    // The slow program is in the middle of a read, the quick one waits for its next.
    sleep(secs(1)).await;
    drop(watch);
    sleep(Duration::from_millis(100)).await;
    let mut watch = service.watch();
    sleep(secs(1)).await;
    quick.says(Answer::Chat("Second", ChatState::Working));
    let told = tokio::time::timeout(
        secs(10),
        watch
            .views
            .wait_for(|views| views.iter().any(|view| view.title == "Second")),
    )
    .await;
    assert!(told.is_ok(), "the quick program is not read any more");
}

#[tokio::test(start_paused = true)]
async fn whenever_the_watcher_goes_and_comes_back_each_program_has_exactly_one_reader() {
    for drop_after in (0..=8_000).step_by(250) {
        for gap in [0, 1, 100, 1_000, 1_999, 2_000, 2_001, 6_000, 12_000] {
            let programs = [
                made("Quick", 0, Answer::Chat("a", ChatState::Working)),
                made("Slow", 700, Answer::Chat("b", ChatState::Working)),
                made("Stuck", 0, Answer::Hangs),
            ];
            let service = service(&[&programs[0], &programs[1], &programs[2]]);
            let watch = service.watch();
            sleep(Duration::from_millis(drop_after)).await;
            drop(watch);
            sleep(Duration::from_millis(gap)).await;
            let _watch = service.watch();
            sleep(secs(10)).await;
            let before: Vec<usize> = programs.iter().map(|made| made.reads()).collect();
            sleep(secs(20)).await;
            for (made, before) in programs.iter().zip(before) {
                let name = made.program;
                assert!(
                    made.reads() >= before + 2,
                    "{name} is not read: dropped after {drop_after} ms, back after {gap} ms"
                );
                assert_eq!(
                    made.most_at_once.load(Ordering::SeqCst),
                    1,
                    "{name} is read twice at once: {drop_after} ms, {gap} ms"
                );
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn one_of_two_watchers_going_changes_nothing_in_the_reading() {
    let program = made("A", 0, Answer::Chat("a", ChatState::Working));
    let service = service(&[&program]);
    let first = service.watch();
    let _second = service.watch();
    sleep(Duration::from_millis(500)).await;
    let before = program.reads();
    drop(first);
    sleep(Duration::from_millis(100)).await;
    assert_eq!(program.reads(), before, "read out of turn");
    sleep(secs(10)).await;
    assert!(program.reads() >= before + 4, "and still read");
}

/// Two working chats are watched, then nobody looks for an hour. The second
/// program takes a second to read; `after` is what it answers from then on.
async fn back_after_an_hour(after: Answer) -> (Vec<Vec<ChatView>>, ChatView) {
    let quick = made("Quick", 0, Answer::Chat("Quick chat", ChatState::Working));
    let slow = made("Slow", 1_000, Answer::Chat("Slow chat", ChatState::Working));
    let service = service(&[&quick, &slow]);
    let watch = service.watch();
    sleep(secs(5)).await;
    let before = shown(&watch, "Slow chat").expect("shown");
    drop(watch);
    sleep(secs(3_600)).await;
    slow.says(after);
    let mut watch = service.watch();
    (lists(&mut watch, secs(30)).await, before)
}

fn of<'a>(list: &'a [ChatView], title: &str) -> Option<&'a ChatView> {
    list.iter().find(|view| view.title == title)
}

#[tokio::test(start_paused = true)]
async fn a_chat_that_finished_during_a_pause_is_never_shown_as_still_working() {
    let (lists, _) = back_after_an_hour(Answer::Chat("Slow chat", ChatState::Done)).await;
    for list in &lists {
        assert!(
            of(list, "Slow chat").is_none_or(|view| view.state == ChatState::Done),
            "{list:?}"
        );
    }
    let last = lists.last().expect("lists");
    assert!(of(last, "Slow chat").is_some(), "it was seen: it is done");
}

#[tokio::test(start_paused = true)]
async fn a_program_that_cannot_be_read_after_a_pause_shows_nothing_from_before() {
    let (lists, _) = back_after_an_hour(Answer::Fails).await;
    assert!(
        lists.iter().all(|list| of(list, "Slow chat").is_none()),
        "{lists:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_chat_still_working_after_a_pause_shows_with_its_id_once_it_is_read() {
    let (lists, before) = back_after_an_hour(Answer::Chat("Slow chat", ChatState::Working)).await;
    let first = lists
        .iter()
        .find(|list| of(list, "Quick chat").is_some())
        .expect("the quick chat");
    assert!(
        of(first, "Slow chat").is_none(),
        "shown before it was read again"
    );
    let last = lists.last().expect("lists");
    assert_eq!(of(last, "Slow chat"), Some(&before));
}

#[tokio::test(start_paused = true)]
async fn a_done_chat_whose_time_ran_out_during_a_pause_does_not_come_back() {
    let program = made("A", 0, Answer::Chat("Finished", ChatState::Working));
    let service = service(&[&program]);
    let mut watch = service.watch();
    finished(&program, &mut watch).await;
    drop(watch);
    sleep(secs(3_600)).await;
    let mut watch = service.watch();
    let lists = lists(&mut watch, secs(30)).await;
    assert!(lists.iter().all(Vec::is_empty), "{lists:?}");
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_from_before_a_pause_does_not_count_afterwards() {
    let program = made("A", 0, Answer::Chat("a", ChatState::NeedsYou));
    let service = service(&[&program]);
    let watch = service.watch();
    sleep(secs(1)).await;
    let id = shown(&watch, "a").expect("shown").id;
    program.says(Answer::Fails);
    sleep(secs(3)).await;
    drop(watch);
    sleep(secs(3_600)).await;
    let watch = service.watch();
    // One or two more failed reads, then it works again.
    sleep(secs(3)).await;
    program.says(Answer::Chat("a", ChatState::NeedsYou));
    sleep(secs(3)).await;
    assert_eq!(shown(&watch, "a").expect("shown").id, id, "a new chat");
}

#[tokio::test(start_paused = true)]
async fn a_chat_keeps_its_id_and_time_across_a_short_pause() {
    let program = made("A", 0, Answer::Chat("a", ChatState::NeedsYou));
    let service = service(&[&program]);
    let watch = service.watch();
    sleep(secs(1)).await;
    let before = shown(&watch, "a").expect("shown");
    for gap in [0, 100, 3_000, 9_000] {
        let watch = service.watch();
        drop(watch);
        sleep(Duration::from_millis(gap)).await;
    }
    drop(watch);
    sleep(secs(3)).await;
    let watch = service.watch();
    sleep(Duration::from_millis(1)).await;
    assert_eq!(shown(&watch, "a"), Some(before));
}

#[tokio::test(start_paused = true)]
async fn a_program_that_panics_once_is_read_again() {
    let program = made("A", 0, Answer::Chat("First", ChatState::Working));
    let service = service(&[&program]);
    let watch = service.watch();
    sleep(secs(1)).await;
    program.says(Answer::Panics);
    sleep(secs(3)).await;
    program.says(Answer::Chat("Second", ChatState::Working));
    sleep(secs(5)).await;
    assert!(shown(&watch, "Second").is_some(), "its reader has ended");
}

#[tokio::test(start_paused = true)]
async fn the_chats_of_a_program_that_keeps_panicking_leave_as_if_it_could_not_be_read() {
    let program = made("A", 0, Answer::Chat("First", ChatState::Working));
    let service = service(&[&program]);
    let watch = service.watch();
    sleep(secs(1)).await;
    program.says(Answer::Panics);
    sleep(secs(20)).await;
    assert!(
        shown(&watch, "First").is_none(),
        "shown as working for ever"
    );
}

/// Loops on several threads finish their reads at the same moment. The list built
/// last must be the one that stays: an older one would hide a chat until the next read.
#[test]
fn a_list_built_earlier_never_replaces_one_built_later() {
    const NAMES: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(8)
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        for round in 0..400 {
            let programs = NAMES.map(|name| made(name, 0, Answer::Chat(name, ChatState::Working)));
            let service = service(&programs.each_ref());
            let mut watch = service.watch();
            sleep(Duration::from_millis(5)).await;
            // A busy machine may need longer. An older list published last stays
            // for the 2 s until the next read, so this wait does not hide it.
            let whole = tokio::time::timeout(
                secs(1),
                watch.views.wait_for(|views| views.len() == NAMES.len()),
            )
            .await;
            assert!(
                whole.is_ok(),
                "round {round}: an older list was published last"
            );
        }
    });
}
