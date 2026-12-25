//! Tests of a microphone that belongs to one program, with a pretended sound
//! server that remembers the mute of each program's recording by name, as the
//! real one does. Covered: what a press and a look do, what a quit undoes, what a
//! start finds from the last run, and how each clearing can fail.

use std::collections::HashSet;
use std::sync::Mutex;

use async_trait::async_trait;
use tempfile::TempDir;

use super::*;
use crate::programs::records::captures::Memory;

/// A recording of the sound server: its id, the program it is made by, and
/// whether it is muted.
#[derive(Clone)]
struct Stream {
    id: u64,
    program: &'static str,
    muted: bool,
}

/// How clearing a memory goes on this pretended PC.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clearing {
    Works,
    /// `parec` is not installed.
    Missing,
    /// There is no monitor to record from.
    NoMonitor,
    /// The clearing is cut short before the mute is set.
    CutShort,
}

/// The pretended sound server. It remembers the mute of each program's name,
/// and a recording that starts later with that name starts muted.
struct Server {
    streams: Mutex<Vec<Stream>>,
    remembers: Mutex<HashSet<String>>,
    clearing: Mutex<Clearing>,
    hang: Mutex<bool>,
    down: Mutex<bool>,
    refuse: Mutex<bool>,
    asked: Mutex<Vec<(u64, bool)>>,
    cleared: Mutex<Vec<String>>,
    reads: Mutex<usize>,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            streams: Mutex::default(),
            remembers: Mutex::default(),
            clearing: Mutex::new(Clearing::Works),
            hang: Mutex::new(false),
            down: Mutex::default(),
            refuse: Mutex::default(),
            asked: Mutex::default(),
            cleared: Mutex::default(),
            reads: Mutex::default(),
        }
    }
}

impl Server {
    /// A new recording of `program`: it starts muted when the sound server remembers that.
    fn add(&self, id: u64, program: &'static str, muted: bool) {
        let muted = muted || self.remembers.lock().unwrap().contains(program);
        self.streams
            .lock()
            .unwrap()
            .push(Stream { id, program, muted });
    }

    fn remove(&self, id: u64) {
        self.streams
            .lock()
            .unwrap()
            .retain(|stream| stream.id != id);
    }

    /// A mute changed by someone else: the sound server remembers it as it does any change.
    fn by_hand(&self, id: u64, muted: bool) {
        let program = self.program_of(id);
        for stream in self.streams.lock().unwrap().iter_mut() {
            if stream.id == id {
                stream.muted = muted;
            }
        }
        if let Some(program) = program {
            self.remember(program, muted);
        }
    }

    /// A memory that nothing of DrawerDeck's changed, as the sound server might keep it.
    fn keep_memory(&self, program: &str) {
        self.remembers.lock().unwrap().insert(program.to_string());
    }

    fn program_of(&self, id: u64) -> Option<&'static str> {
        self.streams
            .lock()
            .unwrap()
            .iter()
            .find(|stream| stream.id == id)
            .map(|stream| stream.program)
    }

    fn remember(&self, program: &str, muted: bool) {
        let mut remembers = self.remembers.lock().unwrap();
        match muted {
            true => remembers.insert(program.to_string()),
            false => remembers.remove(program),
        };
    }

    fn remembers(&self, program: &str) -> bool {
        self.remembers.lock().unwrap().contains(program)
    }

    fn muted(&self, id: u64) -> bool {
        self.streams
            .lock()
            .unwrap()
            .iter()
            .find(|stream| stream.id == id)
            .is_some_and(|stream| stream.muted)
    }

    fn asked(&self) -> Vec<(u64, bool)> {
        self.asked.lock().unwrap().clone()
    }

    fn cleared(&self) -> Vec<String> {
        self.cleared.lock().unwrap().clone()
    }

    fn reads(&self) -> usize {
        *self.reads.lock().unwrap()
    }

    fn set_clearing(&self, clearing: Clearing) {
        *self.clearing.lock().unwrap() = clearing;
    }
}

#[async_trait]
impl Captures for Server {
    async fn captures(&self, runs_as: &RunsAs) -> Option<Vec<Capture>> {
        *self.reads.lock().unwrap() += 1;
        if *self.down.lock().unwrap() {
            return None;
        }
        let name = runs_as.names.first()?;
        Some(
            self.streams
                .lock()
                .unwrap()
                .iter()
                .filter(|stream| stream.program == name)
                .map(|stream| Capture {
                    id: stream.id,
                    muted: stream.muted,
                    memory: Some(Memory {
                        client: stream.program.to_string(),
                        id: None,
                        role: None,
                        media: None,
                    }),
                })
                .collect(),
        )
    }

    async fn set_muted(&self, id: u64, muted: bool) -> bool {
        self.asked.lock().unwrap().push((id, muted));
        if *self.down.lock().unwrap() || *self.refuse.lock().unwrap() {
            return false;
        }
        let program = self.program_of(id);
        for stream in self.streams.lock().unwrap().iter_mut() {
            if stream.id == id {
                stream.muted = muted;
            }
        }
        if let Some(program) = program {
            self.remember(program, muted);
        }
        true
    }

    async fn clear_memory(&self, memory: &Memory) -> bool {
        if *self.hang.lock().unwrap() {
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        }
        let clearing = *self.clearing.lock().unwrap();
        self.cleared.lock().unwrap().push(memory.client.clone());
        match clearing {
            Clearing::Works => {
                self.remembers.lock().unwrap().remove(&memory.client);
                true
            }
            Clearing::Missing | Clearing::NoMonitor | Clearing::CutShort => false,
        }
    }
}

/// A program as a button names it, and what the sound server needs to find it.
fn program(name: &'static str) -> (Command, RunsAs) {
    (
        (name.to_string(), Vec::new()),
        RunsAs {
            names: vec![name.to_string()],
            ..RunsAs::default()
        },
    )
}

fn mics(server: &Arc<Server>) -> ProgramMics {
    ProgramMics::new(Some(Arc::clone(server) as Arc<dyn Captures>), None)
}

/// Mics that keep what they remember in a file of `dir`.
fn mics_in(server: &Arc<Server>, dir: &TempDir) -> ProgramMics {
    ProgramMics::new(
        Some(Arc::clone(server) as Arc<dyn Captures>),
        Some(dir.path().join("program-mics.json")),
    )
}

async fn look(mics: &ProgramMics, name: &'static str) -> OfMic {
    mics.look(vec![program(name)]).await[0]
}

async fn press(mics: &ProgramMics, name: &'static str) -> bool {
    let (command, runs_as) = program(name);
    mics.press(command, runs_as).await
}

#[tokio::test]
async fn a_press_mutes_only_the_recordings_of_its_own_program() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    server.add(2, "other-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    assert_eq!(server.asked(), [(1, true)]);
    assert!(
        !server.muted(2),
        "another program's recording is not touched"
    );
    assert_eq!(look(&mics, "call-tool").await, OfMic::Muted);
}

#[tokio::test]
async fn a_press_on_muted_recordings_unmutes_them_and_never_another_program() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    server.add(2, "other-tool", true);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    assert!(press(&mics, "call-tool").await);
    assert_eq!(server.asked(), [(1, true), (1, false)]);
    assert!(
        server.muted(2),
        "the other program's own mute is left as it was"
    );
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
}

#[tokio::test]
async fn a_program_that_is_not_recording_claims_nothing_and_its_press_holds_for_the_next_recording()
{
    let server = Arc::new(Server::default());
    let mics = mics(&server);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Not);
    assert!(
        press(&mics, "call-tool").await,
        "a press with nothing recording is remembered"
    );
    assert!(
        server.asked().is_empty(),
        "nothing is muted when nothing records"
    );
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Not,
        "still no claim about a call"
    );
    server.add(5, "call-tool", false);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Muted);
    assert_eq!(server.asked(), [(5, true)]);
}

#[tokio::test]
async fn a_recording_that_begins_while_the_button_says_muted_is_muted_as_soon_as_it_is_seen() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    // The program closes its recording and opens a new one: the sound server has remembered the mute.
    server.remove(1);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Not);
    server.add(2, "call-tool", false);
    assert!(
        server.muted(2),
        "the sound server starts the new recording muted"
    );
    assert_eq!(look(&mics, "call-tool").await, OfMic::Muted);
    assert_eq!(
        server.asked(),
        [(1, true)],
        "the memory did the muting, not a new ask"
    );
}

#[tokio::test]
async fn a_recording_that_begins_while_the_button_says_live_is_left_alone() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
    server.add(2, "call-tool", false);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
    assert!(server.asked().is_empty());
}

#[tokio::test]
async fn a_mute_or_unmute_from_elsewhere_is_seen_and_nothing_is_changed_back() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.by_hand(1, false);
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Live,
        "unmuted elsewhere is shown"
    );
    server.by_hand(1, true);
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Muted,
        "muted elsewhere is shown"
    );
    assert_eq!(
        server.asked(),
        [(1, true)],
        "no change was asked for the seen states"
    );
}

#[tokio::test]
async fn a_sound_server_that_cannot_be_read_claims_nothing_and_a_press_fails() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    *server.down.lock().unwrap() = true;
    let mics = mics(&server);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Unreadable);
    assert!(!press(&mics, "call-tool").await);
    assert!(server.asked().is_empty());
}

#[tokio::test]
async fn a_mic_without_a_backend_claims_nothing_and_a_press_fails() {
    let mics = ProgramMics::new(None, None);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Unreadable);
    assert!(!press(&mics, "call-tool").await);
}

#[tokio::test]
async fn after_a_restart_a_recording_id_of_another_program_is_never_unmuted() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    // The sound server restarts: the id 1 is now another program's recording.
    server.remove(1);
    server.add(1, "other-tool", true);
    server.add(9, "call-tool", true);
    mics.release().await;
    assert!(
        server.asked().iter().all(|asked| *asked != (1, false)),
        "{:?}",
        server.asked()
    );
    assert!(server.muted(1), "the other program's mute is left alone");
}

#[tokio::test]
async fn quitting_unmutes_what_was_muted_by_drawerdeck_and_not_what_was_muted_by_hand() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    server.add(3, "call-tool", true);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    assert_eq!(server.asked(), [(1, true)]);
    mics.release().await;
    assert!(!server.muted(1), "what DrawerDeck muted is unmuted again");
    assert!(server.muted(3), "what was muted by hand stays muted");
    assert_eq!(server.asked(), [(1, true), (1, false)]);
}

#[tokio::test]
async fn quitting_with_nothing_muted_asks_for_nothing() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    mics.release().await;
    assert!(server.asked().is_empty());
    assert!(server.cleared().is_empty());
}

#[tokio::test]
async fn a_mixed_state_claims_nothing_and_a_press_mutes_them_all() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", true);
    server.add(2, "call-tool", false);
    let mics = mics(&server);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Mixed);
    assert!(press(&mics, "call-tool").await);
    assert_eq!(
        server.asked(),
        [(2, true)],
        "only the one that was not muted is asked"
    );
    assert_eq!(look(&mics, "call-tool").await, OfMic::Muted);
}

#[tokio::test]
async fn while_nobody_looks_only_a_program_held_muted_is_read_and_at_most_when_asked() {
    let server = Arc::new(Server::default());
    let mics = mics(&server);
    mics.hold().await;
    assert_eq!(server.reads(), 0, "nothing is held: nothing is read");
    assert!(press(&mics, "call-tool").await);
    let before = server.reads();
    mics.hold().await;
    assert_eq!(
        server.reads(),
        before + 1,
        "a held program is read once per call"
    );
    assert!(press(&mics, "call-tool").await, "the press is taken back");
    let before = server.reads();
    mics.hold().await;
    assert_eq!(
        server.reads(),
        before,
        "a program that is no longer held is not read"
    );
}

#[tokio::test]
async fn a_new_recording_whose_mute_fails_is_muted_at_the_next_look() {
    let server = Arc::new(Server::default());
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.add(4, "call-tool", false);
    *server.refuse.lock().unwrap() = true;
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
    *server.refuse.lock().unwrap() = false;
    assert_eq!(look(&mics, "call-tool").await, OfMic::Muted);
    assert_eq!(server.asked(), [(4, true), (4, true)]);
}

#[tokio::test]
async fn two_buttons_for_one_program_read_and_change_one_state() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    let both = mics
        .look(vec![program("call-tool"), program("call-tool")])
        .await;
    assert_eq!(both, [OfMic::Live, OfMic::Live]);
    assert!(press(&mics, "call-tool").await);
    assert_eq!(
        mics.look(vec![program("call-tool"), program("call-tool")])
            .await,
        [OfMic::Muted, OfMic::Muted]
    );
    assert_eq!(server.asked(), [(1, true)], "one press, one change");
}

// --- The memory of the sound server: what is cleared, when, and how a clearing can fail.

#[tokio::test]
async fn quitting_clears_the_memory_of_a_muted_recording_that_ended() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    mics.release().await;
    assert_eq!(server.cleared(), ["call-tool"]);
    assert!(!server.remembers("call-tool"));
    server.add(2, "call-tool", false);
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Live,
        "the next call begins unmuted"
    );
}

#[tokio::test]
async fn quitting_unmutes_a_live_recording_and_clears_nothing_more() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    mics.release().await;
    assert_eq!(server.asked(), [(1, true), (1, false)]);
    assert!(
        server.cleared().is_empty(),
        "the live unmute updated the memory itself"
    );
    assert!(!server.remembers("call-tool"));
}

#[tokio::test]
async fn a_press_that_unmutes_while_not_recording_clears_the_memory_at_once() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    assert!(
        press(&mics, "call-tool").await,
        "the press unmutes the next call"
    );
    assert_eq!(server.cleared(), ["call-tool"]);
    server.add(2, "call-tool", false);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
}

#[tokio::test]
async fn when_the_clearing_fails_the_press_fails_and_the_next_recording_stays_muted() {
    let server = Arc::new(Server::default());
    server.set_clearing(Clearing::Missing);
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    assert!(
        !press(&mics, "call-tool").await,
        "the unmute did not happen, so the press fails"
    );
    server.add(2, "call-tool", false);
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Muted,
        "the memory is still there"
    );
}

#[tokio::test]
async fn no_monitor_fails_the_clearing_like_a_missing_parec_and_the_memory_is_kept_at_quit() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.set_clearing(Clearing::NoMonitor);
    server.add(1, "call-tool", false);
    let mics = mics_in(&server, &dir);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    mics.release().await;
    assert!(
        server.remembers("call-tool"),
        "not cleared, so it is still there"
    );
    assert!(
        dir.path().join("program-mics.json").exists(),
        "and kept for the next start"
    );
}

#[tokio::test]
async fn a_clearing_cut_short_is_a_failure_and_the_next_start_clears_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.set_clearing(Clearing::CutShort);
    server.add(1, "call-tool", false);
    let mics = mics_in(&server, &dir);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    mics.release().await;
    assert!(server.remembers("call-tool"));
    // The next start, with a sound server that clears again.
    server.set_clearing(Clearing::Works);
    let later = mics_in(&server, &dir);
    later.recover().await;
    assert!(
        !server.remembers("call-tool"),
        "the leftover is cleared at the start"
    );
    assert!(!dir.path().join("program-mics.json").exists());
}

#[tokio::test]
async fn two_programs_are_each_cleared_when_their_recordings_ended() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    server.add(2, "other-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    assert!(press(&mics, "other-tool").await);
    server.remove(1);
    server.remove(2);
    mics.release().await;
    let mut cleared = server.cleared();
    cleared.sort();
    assert_eq!(cleared, ["call-tool", "other-tool"]);
    assert!(!server.remembers("call-tool") && !server.remembers("other-tool"));
}

#[tokio::test]
async fn a_program_that_is_still_recording_is_unmuted_and_only_the_ended_one_is_cleared() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    server.add(2, "other-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    assert!(press(&mics, "other-tool").await);
    server.remove(1);
    mics.release().await;
    assert_eq!(server.cleared(), ["call-tool"]);
    assert!(
        server.asked().contains(&(2, false)),
        "the live one is unmuted"
    );
}

#[tokio::test]
async fn while_a_program_is_held_its_memory_is_kept_and_nothing_is_cleared() {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    assert_eq!(look(&mics, "call-tool").await, OfMic::Not);
    mics.hold().await;
    assert!(
        server.cleared().is_empty(),
        "the memory is useful while the program is held"
    );
    assert!(server.remembers("call-tool"));
}

#[tokio::test]
async fn a_recording_that_starts_muted_by_an_old_memory_after_the_person_unmuted_last_is_unmuted_once()
 {
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics(&server);
    assert!(press(&mics, "call-tool").await);
    // The person unmutes the recording elsewhere, but the memory is still there.
    server.by_hand(1, false);
    server.keep_memory("call-tool");
    assert_eq!(look(&mics, "call-tool").await, OfMic::Live);
    server.remove(1);
    server.add(2, "call-tool", false);
    assert!(
        server.muted(2),
        "the stale memory starts the new recording muted"
    );
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Live,
        "and it is unmuted once"
    );
    assert!(server.asked().contains(&(2, false)));
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Live,
        "it stays unmuted"
    );
    assert_eq!(
        server
            .asked()
            .iter()
            .filter(|asked| **asked == (2, false))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_recording_muted_from_elsewhere_stays_shown_and_untouched() {
    let server = Arc::new(Server::default());
    server.add(3, "call-tool", false);
    let mics = mics(&server);
    server.by_hand(3, true);
    assert_eq!(
        look(&mics, "call-tool").await,
        OfMic::Muted,
        "muted elsewhere is shown"
    );
    assert!(server.asked().is_empty(), "and not undone");
}

#[tokio::test]
async fn at_the_start_a_recording_muted_by_the_memory_is_ours_and_is_unmuted_at_quitting() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let before = mics_in(&server, &dir);
    assert!(press(&before, "call-tool").await);
    drop(before);
    // The program is still recording and muted when DrawerDeck starts again.
    let after = mics_in(&server, &dir);
    after.recover().await;
    assert_eq!(
        look(&after, "call-tool").await,
        OfMic::Muted,
        "shown as muted"
    );
    after.release().await;
    assert!(!server.muted(1), "ours, so unmuted at quitting");
    assert!(!server.remembers("call-tool"));
}

#[tokio::test]
async fn at_the_start_a_memory_of_a_program_not_recording_is_cleared_and_its_entry_removed() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let before = mics_in(&server, &dir);
    assert!(press(&before, "call-tool").await);
    drop(before);
    server.remove(1);
    let after = mics_in(&server, &dir);
    after.recover().await;
    assert_eq!(server.cleared(), ["call-tool"]);
    assert!(!server.remembers("call-tool"));
    assert!(!dir.path().join("program-mics.json").exists());
}

#[tokio::test]
async fn at_the_start_a_memory_whose_clearing_fails_is_kept_for_the_next_start() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let before = mics_in(&server, &dir);
    assert!(press(&before, "call-tool").await);
    drop(before);
    server.remove(1);
    server.set_clearing(Clearing::Missing);
    let after = mics_in(&server, &dir);
    after.recover().await;
    assert!(dir.path().join("program-mics.json").exists(), "still owed");
    server.set_clearing(Clearing::Works);
    after.recover().await;
    assert!(!server.remembers("call-tool"));
    assert!(!dir.path().join("program-mics.json").exists());
}

#[tokio::test]
async fn the_memory_file_is_owner_only_and_gone_when_nothing_is_remembered() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("program-mics.json");
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics_in(&server, &dir);
    assert!(press(&mics, "call-tool").await);
    assert!(path.exists(), "written when something is muted");
    let text = std::fs::read_to_string(&path).expect("readable");
    assert!(text.contains("call-tool"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("exists")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "owner only");
    }
    // Unmuted while recording: the memory is undone, and the file with it.
    assert!(press(&mics, "call-tool").await);
    assert!(!path.exists(), "emptied when undone");
}

#[tokio::test(start_paused = true)]
async fn quitting_takes_at_most_two_seconds_even_when_a_clearing_hangs() {
    let dir = tempfile::tempdir().expect("a folder");
    let server = Arc::new(Server::default());
    server.add(1, "call-tool", false);
    let mics = mics_in(&server, &dir);
    assert!(press(&mics, "call-tool").await);
    server.remove(1);
    *server.hang.lock().unwrap() = true;
    let started = tokio::time::Instant::now();
    mics.release().await;
    assert!(started.elapsed() <= std::time::Duration::from_secs(2));
    assert!(
        dir.path().join("program-mics.json").exists(),
        "the owed clearing is kept"
    );
}
