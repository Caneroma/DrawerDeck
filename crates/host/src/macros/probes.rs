//! How this PC is read for the buttons that show a state: the mute of the mic
//! and the sound, and which programs are open. Nothing read here is logged.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;

use std::path::PathBuf;

use super::program_mic::{Captures, OfMic, ProgramMics};
use super::state::{Started, StateProbes};
use crate::media::mock::MockMediaBackend;
use crate::media::mute::Side;
use crate::media::{MediaBackend, MediaCommand};
use crate::programs::records::captures::{Capture, Memory};
use crate::programs::shown_windows::{self, Look};
use crate::programs::{self, Open, ProcessWatch, Program, RunsAs, known_as, webapp};

/// A program: its command and its arguments.
type Command = (String, Vec<String>);

/// Which of some programs are open, with what is kept between two looks.
#[derive(Default)]
struct Programs {
    watch: Option<ProcessWatch>,
    /// How the processes of each command are known.
    known: HashMap<Command, RunsAs>,
    /// The ids of the open processes of each command at the last look.
    pids: HashMap<Command, Vec<u32>>,
    list: Vec<Program>,
}

impl Programs {
    /// How the processes of each of `wanted` are known. A command that is new is
    /// looked up in the programs as they are now.
    fn runs_as(&mut self, wanted: &[Command]) -> Vec<RunsAs> {
        if wanted
            .iter()
            .any(|command| !self.known.contains_key(command))
        {
            self.list = programs::without_icons();
            self.known.clear();
        }
        wanted
            .iter()
            .map(|(command, args)| {
                self.known
                    .entry((command.clone(), args.clone()))
                    .or_insert_with(|| known_as(&self.list, command, args))
                    .clone()
            })
            .collect()
    }

    fn open(&mut self, wanted: &[Command]) -> Option<Vec<Option<Open>>> {
        let runs_as = self.runs_as(wanted);
        let Some(open) = self
            .watch
            .get_or_insert_with(ProcessWatch::new)
            .open(&runs_as)
        else {
            self.pids.clear();
            return None;
        };
        for (command, found) in wanted.iter().zip(&open) {
            match found {
                Some(found) => self.pids.insert(command.clone(), found.pids.clone()),
                None => self.pids.remove(command),
            };
        }
        Some(open)
    }

    /// What is needed to look for the windows of these programs: the processes
    /// the last look found, and those that the runs started, without doubles.
    fn looks(&self, wanted: &[Started]) -> Vec<Look> {
        wanted
            .iter()
            .map(|(command, started)| {
                let mut pids = self.pids.get(command).cloned().unwrap_or_default();
                for pid in started {
                    if !pids.contains(pid) {
                        pids.push(*pid);
                    }
                }
                Look { pids }
            })
            .collect()
    }
}

async fn open_since(
    programs: &Arc<Mutex<Programs>>,
    wanted: Vec<Command>,
) -> Option<Vec<Option<u64>>> {
    let programs = Arc::clone(programs);
    // Reading files: off the threads that serve the devices.
    let open = tokio::task::spawn_blocking(move || {
        programs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .open(&wanted)
    })
    .await
    .ok()
    .flatten()?;
    Some(
        open.into_iter()
            .map(|open| open.map(|open| open.since_ms))
            .collect(),
    )
}

/// Whether a window of each program is shown, as the last look found its processes.
async fn windowed(programs: &Arc<Mutex<Programs>>, wanted: Vec<Started>) -> Option<Vec<bool>> {
    let looks = programs
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .looks(&wanted);
    shown_windows::shown(&looks).await
}

/// The recordings of this PC's sound server, as a program's microphone reads and
/// mutes them.
#[cfg(target_os = "linux")]
struct SoundServer;

#[cfg(target_os = "linux")]
#[async_trait]
impl Captures for SoundServer {
    async fn captures(&self, runs_as: &RunsAs) -> Option<Vec<Capture>> {
        crate::programs::records::captures::captures(runs_as).await
    }

    async fn set_muted(&self, id: u64, muted: bool) -> bool {
        crate::programs::records::captures::set_muted(id, muted).await
    }

    async fn clear_memory(&self, memory: &Memory) -> bool {
        crate::programs::records::captures::clear_memory(memory).await
    }
}

/// The capture sessions of the microphones on Windows, as a program's microphone reads and mutes them.
#[cfg(windows)]
struct SoundServer(crate::media::windows::Mutes);

#[cfg(windows)]
#[async_trait]
impl Captures for SoundServer {
    async fn captures(&self, runs_as: &RunsAs) -> Option<Vec<Capture>> {
        let sessions = self.0.capture_sessions().await?;
        Some(crate::programs::records::captures::captures_of_sessions(
            &sessions, runs_as,
        ))
    }

    async fn set_muted(&self, id: u64, muted: bool) -> bool {
        self.0.set_capture_muted(id, muted).await
    }

    /// Windows keeps no memory of a session's mute, so there is nothing to undo.
    async fn clear_memory(&self, _memory: &Memory) -> bool {
        true
    }
}

/// This PC: its sound system and its processes.
struct ThisPc {
    #[cfg(windows)]
    audio: Option<crate::media::windows::Mutes>,
    programs: Arc<Mutex<Programs>>,
    mics: ProgramMics,
}

/// The file, in the data folder, that keeps what the sound server is owed for
/// the microphones of programs.
pub const PROGRAM_MICS_FILE: &str = "program-mics.json";

/// This PC's probes. `memory_file` keeps what the sound server is owed for the
/// microphones of programs, so that a crash does not leave it behind.
pub fn this_pc(memory_file: PathBuf) -> Arc<dyn StateProbes> {
    Arc::new(ThisPc {
        #[cfg(windows)]
        audio: crate::media::windows::Mutes::start(),
        programs: Arc::default(),
        mics: ProgramMics::new(sound_server(), Some(memory_file)),
    })
}

/// The sound server of this PC, where a program's microphone can be read and muted.
fn sound_server() -> Option<Arc<dyn Captures>> {
    #[cfg(target_os = "linux")]
    {
        Some(Arc::new(SoundServer))
    }
    #[cfg(windows)]
    {
        let mutes = crate::media::windows::Mutes::start()?;
        Some(Arc::new(SoundServer(mutes)))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

impl ThisPc {
    /// How the processes of each of `wanted` are known, read off the threads that serve the devices.
    async fn runs_as(&self, wanted: Vec<Command>) -> Option<Vec<RunsAs>> {
        let programs = Arc::clone(&self.programs);
        tokio::task::spawn_blocking(move || {
            programs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .runs_as(&wanted)
        })
        .await
        .ok()
    }

    /// `runs_as` for the recordings of each: a web app's are its browser's.
    async fn mic_runs_as(&self, wanted: Vec<Command>) -> Option<Vec<RunsAs>> {
        let known = self.runs_as(wanted.clone()).await?;
        Some(
            wanted
                .iter()
                .zip(known)
                .map(|((command, args), known)| webapp::known_for_sound(command, args, known))
                .collect(),
        )
    }
}

#[async_trait]
impl StateProbes for ThisPc {
    async fn muted(&self, side: Side, device: Option<String>) -> Option<bool> {
        #[cfg(target_os = "linux")]
        {
            use crate::media::{mute, volume::ProcessRunner};
            mute::muted(&ProcessRunner, side, device.as_deref()).await
        }
        #[cfg(windows)]
        {
            self.audio.as_ref()?.muted(side, device).await
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = (side, device);
            None
        }
    }

    async fn toggle_mute(&self, side: Side, device: Option<String>) -> bool {
        #[cfg(target_os = "linux")]
        {
            use crate::media::{mute, volume::ProcessRunner};
            mute::toggle(&ProcessRunner, side, device.as_deref())
                .await
                .is_ok()
        }
        #[cfg(windows)]
        {
            match self.audio.as_ref() {
                Some(audio) => audio.toggle(side, device).await,
                None => false,
            }
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = (side, device);
            false
        }
    }

    async fn open_since(&self, wanted: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        open_since(&self.programs, wanted).await
    }

    async fn windowed(&self, wanted: Vec<Started>) -> Option<Vec<bool>> {
        windowed(&self.programs, wanted).await
    }

    async fn program_mics(&self, wanted: Vec<Command>) -> Vec<OfMic> {
        match self.mic_runs_as(wanted.clone()).await {
            Some(runs) => self.mics.look(wanted.into_iter().zip(runs).collect()).await,
            None => vec![OfMic::Unreadable; wanted.len()],
        }
    }

    async fn toggle_program_mic(&self, program: Command) -> bool {
        match self.mic_runs_as(vec![program.clone()]).await {
            Some(mut runs) => match runs.pop() {
                Some(runs_as) => self.mics.press(program, runs_as).await,
                None => false,
            },
            None => false,
        }
    }

    async fn hold_program_mics(&self) {
        self.mics.hold().await;
    }

    async fn release_program_mics(&self) {
        self.mics.release().await;
    }

    async fn recover_program_mics(&self) {
        self.mics.recover().await;
    }

    async fn cameras(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        #[cfg(target_os = "linux")]
        {
            crate::programs::look::cameras_in_use(&programs).await
        }
        #[cfg(not(target_os = "linux"))]
        {
            programs.iter().map(|_| None).collect()
        }
    }

    async fn plays(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        #[cfg(target_os = "linux")]
        {
            crate::programs::look::plays_in_use(&programs).await
        }
        #[cfg(not(target_os = "linux"))]
        {
            programs.iter().map(|_| None).collect()
        }
    }

    async fn records(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        #[cfg(target_os = "linux")]
        {
            crate::programs::records::recordings(&programs).await
        }
        #[cfg(windows)]
        {
            let count = programs.len();
            match self.audio.as_ref() {
                Some(audio) => audio.recording(programs).await.map_or_else(
                    || vec![None; count],
                    |found| found.into_iter().map(Some).collect(),
                ),
                None => vec![None; count],
            }
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            programs.iter().map(|_| None).collect()
        }
    }
}

/// `--dev`: a pretended mic, the sound of the pretended player, and the PC's
/// processes, which are only read.
struct Pretended {
    mic_muted: Mutex<bool>,
    media: Arc<MockMediaBackend>,
    programs: Arc<Mutex<Programs>>,
}

pub fn pretended(media: Arc<MockMediaBackend>) -> Arc<dyn StateProbes> {
    Arc::new(Pretended {
        mic_muted: Mutex::new(false),
        media,
        programs: Arc::default(),
    })
}

#[async_trait]
impl StateProbes for Pretended {
    async fn muted(&self, side: Side, _device: Option<String>) -> Option<bool> {
        match side {
            Side::Mic => Some(
                *self
                    .mic_muted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            ),
            Side::Sound => self.media.snapshot().await.muted,
        }
    }

    async fn toggle_mute(&self, side: Side, device: Option<String>) -> bool {
        match side {
            Side::Mic => {
                let mut muted = self
                    .mic_muted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                *muted = !*muted;
                true
            }
            Side::Sound => match self.muted(side, device).await {
                Some(muted) => self
                    .media
                    .control(MediaCommand::SetMute(!muted))
                    .await
                    .is_ok(),
                None => false,
            },
        }
    }

    async fn open_since(&self, wanted: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        open_since(&self.programs, wanted).await
    }

    async fn windowed(&self, wanted: Vec<Started>) -> Option<Vec<bool>> {
        windowed(&self.programs, wanted).await
    }
}
