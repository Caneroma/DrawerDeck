//! The microphone of one program (`[macros.of]` on a mic button). A press mutes
//! and unmutes only the recordings that this program makes, at the sound server,
//! never the microphone itself and never another program's recording. While a
//! program is held muted, a recording it opens later is muted as soon as it is
//! seen.
//!
//! The sound server remembers a muted recording's mute by its properties, so the
//! next recording of the program would start muted too. That memory is undone
//! when it is no longer wanted: at quitting, when a press unmutes while the
//! program is not recording, and at the start, for what an earlier run left
//! behind. The memory DrawerDeck made is kept in a small owner-only file in the
//! data folder, so that a crash does not leave it for good. Nothing here is
//! logged or sent to a phone.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;

use super::state::Command;
use crate::programs::RunsAs;
use crate::programs::records::captures::{Capture, Memory};

/// The most time quitting may take for the programs' microphones together.
const RELEASE_WITHIN: Duration = Duration::from_secs(2);

/// What a program's microphone is now, as its recordings are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfMic {
    /// The recordings cannot be read: nothing is claimed.
    Unreadable,
    /// The program is not recording now: nothing is claimed about a call.
    Not,
    /// It records and its recordings are not muted.
    Live,
    /// It records and its recordings are muted.
    Muted,
    /// Some of its recordings are muted and some are not.
    Mixed,
}

/// The sound server, as a program's microphone needs it.
#[async_trait]
pub trait Captures: Send + Sync {
    /// The microphone recordings of the program now; None when they cannot be read.
    async fn captures(&self, runs_as: &RunsAs) -> Option<Vec<Capture>>;
    /// Mutes or unmutes one recording. False when it did not work.
    async fn set_muted(&self, id: u64, muted: bool) -> bool;
    /// Undoes what the sound server remembers of a mute with these properties.
    /// False when it could not be undone; nothing is then claimed as undone.
    async fn clear_memory(&self, memory: &Memory) -> bool;
}

/// What is kept of one program between two looks.
struct Own {
    runs_as: RunsAs,
    /// Whether the program's microphone is held muted: by a press, or by what was
    /// last seen while it recorded. A recording that begins while it is held is
    /// muted at once.
    muted: bool,
    /// The recordings that were seen at the last look, and whose mute did not fail.
    seen: Vec<u64>,
    /// The recordings that DrawerDeck muted, and that are still muted.
    ours: Vec<u64>,
    /// The properties of the mutes that DrawerDeck made, which the sound server remembers.
    memories: Vec<Memory>,
}

impl Own {
    fn new(runs_as: RunsAs) -> Self {
        Self {
            runs_as,
            muted: false,
            seen: Vec::new(),
            ours: Vec::new(),
            memories: Vec::new(),
        }
    }
}

/// One program's memory as the file keeps it: how to find the program again, and
/// what the sound server remembers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    command: String,
    args: Vec<String>,
    names: Vec<String>,
    needs: Vec<String>,
    sandbox: Option<String>,
    memories: Vec<Memory>,
}

impl Stored {
    fn of(command: &Command, own: &Own) -> Self {
        Self {
            command: command.0.clone(),
            args: command.1.clone(),
            names: own.runs_as.names.clone(),
            needs: own.runs_as.needs.clone(),
            sandbox: own.runs_as.sandbox.clone(),
            memories: own.memories.clone(),
        }
    }

    fn command(&self) -> Command {
        (self.command.clone(), self.args.clone())
    }

    fn runs_as(&self) -> RunsAs {
        RunsAs {
            names: self.names.clone(),
            needs: self.needs.clone(),
            sandbox: self.sandbox.clone(),
        }
    }
}

/// Records that DrawerDeck muted (`muted`) or unmuted the recording `id`.
fn track(own: &mut Own, id: u64, muted: bool) {
    if muted {
        if !own.ours.contains(&id) {
            own.ours.push(id);
        }
    } else {
        own.ours.retain(|ours| *ours != id);
    }
}

/// Notes the memory of a mute that DrawerDeck made, if the recording has one.
fn remember(own: &mut Own, memory: Option<&Memory>) {
    if let Some(memory) = memory
        && !own.memories.contains(memory)
    {
        own.memories.push(memory.clone());
    }
}

/// The state of the programs' microphones: what is kept, and the file it is
/// written to. Nothing else is kept.
#[derive(Default)]
struct Held {
    owns: HashMap<Command, Own>,
    /// What the file says and this run has not yet dealt with.
    pending: Vec<Stored>,
    /// The file, when there is one.
    store: Option<PathBuf>,
    /// The text last written, so that the file is written only when it changes.
    saved: Option<String>,
}

impl Held {
    /// Writes the file of what is owed to the sound server: the memories that
    /// DrawerDeck made, and those still pending from an earlier run. Removes the
    /// file when nothing is owed.
    fn save(&mut self) {
        let Some(path) = self.store.clone() else {
            return;
        };
        let mut entries: Vec<Stored> = self.pending.clone();
        for (command, own) in &self.owns {
            if !own.memories.is_empty() {
                entries.push(Stored::of(command, own));
            }
        }
        if entries.is_empty() {
            // Nothing is owed: a file that an earlier run left goes as well.
            self.saved = None;
            let _ = std::fs::remove_file(&path);
            return;
        }
        let Ok(text) = serde_json::to_string(&entries) else {
            return;
        };
        if self.saved.as_deref() == Some(text.as_str()) {
            return;
        }
        if write_owner_only(&path, text.as_bytes()).is_ok() {
            self.saved = Some(text);
        }
    }
}

/// Writes `bytes` to `path` so that only its owner can read it.
fn write_owner_only(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.tmp");
    let _ = std::fs::remove_file(&temp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    {
        use std::io::Write;
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&temp, path)
}

/// Undoes each memory of `own` that the sound server still has. A memory that
/// could not be undone stays in `own`. True when all of them were undone.
async fn clear_all(backend: &dyn Captures, own: &mut Own) -> bool {
    let mut left = Vec::new();
    for memory in std::mem::take(&mut own.memories) {
        if !backend.clear_memory(&memory).await {
            left.push(memory);
        }
    }
    let done = left.is_empty();
    own.memories = left;
    done
}

/// The microphones of the programs that are held or looked at, each one state.
/// One lock serves every look, press and quit, so that they never run into each other.
#[derive(Default)]
pub struct ProgramMics {
    backend: Option<Arc<dyn Captures>>,
    held: AsyncMutex<Held>,
}

impl ProgramMics {
    /// The microphones of the programs, as the sound server `backend` lets them be
    /// read. None where no sound server can say: then nothing is claimed. The
    /// memories of an earlier run are read from `store`, when there is one.
    pub fn new(backend: Option<Arc<dyn Captures>>, store: Option<PathBuf>) -> Self {
        let pending = store
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<Stored>>(&bytes).ok())
            .unwrap_or_default();
        Self {
            backend,
            held: AsyncMutex::new(Held {
                pending,
                store,
                ..Held::default()
            }),
        }
    }

    /// Deals with what an earlier run left behind, as the host starts. Each program
    /// that is recording and muted now stays ours; the rest of its memory is undone.
    pub async fn recover(&self) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let mut held = self.held.lock().await;
        recover_pending(backend.as_ref(), &mut held).await;
    }

    /// Reads the microphone of each program, in order. A recording of a program
    /// that is held muted and is new since the last look is muted here.
    pub async fn look(&self, wanted: Vec<(Command, RunsAs)>) -> Vec<OfMic> {
        let Some(backend) = self.backend.clone() else {
            return vec![OfMic::Unreadable; wanted.len()];
        };
        let mut held = self.held.lock().await;
        recover_pending(backend.as_ref(), &mut held).await;
        let mut found = Vec::with_capacity(wanted.len());
        for (command, runs_as) in wanted {
            let own = held
                .owns
                .entry(command)
                .or_insert_with(|| Own::new(runs_as.clone()));
            own.runs_as = runs_as;
            found.push(look_own(backend.as_ref(), own).await);
        }
        held.save();
        found
    }

    /// A press on the program's microphone. With recordings, they are all muted,
    /// or all unmuted when they all are muted already. With none, the press is
    /// remembered for the next recording, and an unmute there undoes the memory
    /// first. False when the sound server did not answer or refused a change, or
    /// when the memory could not be undone.
    pub async fn press(&self, command: Command, runs_as: RunsAs) -> bool {
        let Some(backend) = self.backend.clone() else {
            return false;
        };
        let mut held = self.held.lock().await;
        let own = held
            .owns
            .entry(command)
            .or_insert_with(|| Own::new(runs_as.clone()));
        own.runs_as = runs_as;
        let Some(captures) = backend.captures(&own.runs_as).await else {
            held.save();
            return false;
        };
        let worked = if captures.is_empty() {
            press_while_not_recording(backend.as_ref(), own).await
        } else {
            press_with_recordings(backend.as_ref(), own, &captures).await
        };
        held.save();
        worked
    }

    /// Mutes what the programs that are held muted record now. Only those are
    /// read, so that nothing is read while no button is muted. Asked while nobody
    /// looks, at most every couple of seconds.
    pub async fn hold(&self) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let mut held = self.held.lock().await;
        recover_pending(backend.as_ref(), &mut held).await;
        for own in held.owns.values_mut().filter(|own| own.muted) {
            look_own(backend.as_ref(), own).await;
        }
        held.save();
    }

    /// Undoes what DrawerDeck did, as it quits, within a couple of seconds: the
    /// recordings it muted are unmuted, and the memory of a program whose
    /// recording ended is cleared. What could not be undone stays in the file for
    /// the next start.
    pub async fn release(&self) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let undone = async {
            let mut held = self.held.lock().await;
            recover_pending(backend.as_ref(), &mut held).await;
            let commands: Vec<Command> = held.owns.keys().cloned().collect();
            for command in commands {
                if let Some(own) = held.owns.get_mut(&command) {
                    release_own(backend.as_ref(), own).await;
                }
                held.save();
            }
        };
        let _ = tokio::time::timeout(RELEASE_WITHIN, undone).await;
    }
}

/// A press while the program is not recording: the press is remembered. An
/// unmute undoes the memory first, and the press fails when that cannot be done.
async fn press_while_not_recording(backend: &dyn Captures, own: &mut Own) -> bool {
    let target = !own.muted;
    if !target && !clear_all(backend, own).await {
        return false;
    }
    own.muted = target;
    true
}

/// A press while the program records: its recordings are all muted, or all
/// unmuted when they all are muted already.
async fn press_with_recordings(
    backend: &dyn Captures,
    own: &mut Own,
    captures: &[Capture],
) -> bool {
    let target = !captures.iter().all(|capture| capture.muted);
    for capture in captures.iter().filter(|capture| capture.muted != target) {
        if !backend.set_muted(capture.id, target).await {
            return false;
        }
        track(own, capture.id, target);
        if target {
            remember(own, capture.memory.as_ref());
        }
    }
    if !target {
        // Every recording is unmuted, and the sound server's memory of them with it.
        own.memories.clear();
    }
    own.muted = target;
    own.seen = captures.iter().map(|capture| capture.id).collect();
    true
}

/// Quitting: unmutes what DrawerDeck muted, then undoes the memory of the program
/// when no recording of it is left to carry it.
async fn release_own(backend: &dyn Captures, own: &mut Own) {
    // Quitting ends the hold: nothing is muted for the next recording after it.
    own.muted = false;
    let Some(mut captures) = backend.captures(&own.runs_as).await else {
        // Unreadable now: the memory is still undone when it can be.
        clear_all(backend, own).await;
        return;
    };
    for capture in captures.iter_mut() {
        if capture.muted
            && own.ours.contains(&capture.id)
            && backend.set_muted(capture.id, false).await
        {
            capture.muted = false;
            track(own, capture.id, false);
        }
    }
    let all_unmuted = captures.iter().all(|capture| !capture.muted);
    if !captures.is_empty() && all_unmuted {
        // The sound server kept the unmute in its memory as well.
        own.memories.clear();
    } else {
        clear_all(backend, own).await;
    }
}

/// Deals with the programs of the file that an earlier run left: a program that
/// is recording and all muted is kept as ours; any other memory is undone, and kept
/// in the file when that does not work.
async fn recover_pending(backend: &dyn Captures, held: &mut Held) {
    if held.pending.is_empty() {
        return;
    }
    let pending = std::mem::take(&mut held.pending);
    let mut owed = Vec::new();
    for stored in pending {
        let command = stored.command();
        let runs_as = stored.runs_as();
        let Some(captures) = backend.captures(&runs_as).await else {
            // Not readable yet: asked again at the next look.
            owed.push(stored);
            continue;
        };
        let all_muted = !captures.is_empty() && captures.iter().all(|capture| capture.muted);
        if all_muted {
            let mut own = Own::new(runs_as);
            own.muted = true;
            own.seen = captures.iter().map(|capture| capture.id).collect();
            own.ours = own.seen.clone();
            own.memories = stored.memories.clone();
            held.owns.insert(command, own);
            continue;
        }
        let mut own = Own::new(runs_as);
        own.memories = stored.memories.clone();
        if !clear_all(backend, &mut own).await {
            owed.push(Stored {
                memories: own.memories,
                ..stored
            });
        }
    }
    held.pending = owed;
    held.save();
}

/// One look at a program's microphone, with the mute of its new recordings.
async fn look_own(backend: &dyn Captures, own: &mut Own) -> OfMic {
    let Some(mut captures) = backend.captures(&own.runs_as).await else {
        return OfMic::Unreadable;
    };
    // A recording that is new is held to the button: muted while it is held, and
    // unmuted once when the sound server's memory muted it although the person
    // unmuted last. A change that fails is not counted as seen, so the next look tries again.
    let mut failed = false;
    let mut seen = Vec::with_capacity(captures.len());
    let mut undid_memory = false;
    for capture in captures.iter_mut() {
        let new = !own.seen.contains(&capture.id);
        let mut done = true;
        if new && capture.muted && !own.muted && !own.memories.is_empty() {
            if backend.set_muted(capture.id, false).await {
                capture.muted = false;
                undid_memory = true;
            } else {
                done = false;
            }
        } else if new && own.muted && !capture.muted {
            if backend.set_muted(capture.id, true).await {
                capture.muted = true;
                track(own, capture.id, true);
                remember(own, capture.memory.as_ref());
            } else {
                done = false;
            }
        }
        failed |= !done;
        if done {
            seen.push(capture.id);
        }
    }
    if undid_memory {
        own.memories.clear();
    }
    own.seen = seen;
    own.ours.retain(|id| {
        captures
            .iter()
            .any(|capture| capture.id == *id && capture.muted)
    });
    if captures.is_empty() {
        return OfMic::Not;
    }
    let muted = captures.iter().filter(|capture| capture.muted).count();
    if muted == captures.len() {
        own.muted = true;
        OfMic::Muted
    } else if muted == 0 {
        // A held mute that could not be made is not given up for a look that failed.
        own.muted = own.muted && failed;
        OfMic::Live
    } else {
        OfMic::Mixed
    }
}

#[cfg(test)]
#[path = "program_mic_tests.rs"]
mod tests;
