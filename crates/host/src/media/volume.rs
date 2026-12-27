//! System output volume through `wpctl` (PipeWire) or `pactl` (PulseAudio),
//! with the media keys as the fallback when neither tool can answer.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::AsyncReadExt;
use tokio::time::Instant;

use super::MediaError;
use crate::input::{InputController, InputError};

/// Bound for each external command and each media key batch.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(2);
/// Volume and mute reads are reused for this long, so snapshots do not spawn
/// a process twice a second.
pub const READ_CACHE_TTL: Duration = Duration::from_millis(500);
const MAX_OUTPUT_BYTES: usize = 4096;
const MAX_LIST_BYTES: usize = 256 * 1024;
/// One media key press changes the level by about 5 percent on the desktops we
/// target. This is an assumption, and the fallback is approximate.
const KEY_VOLUME_STEP: f64 = 0.05;
const KEY_STEPS_TO_ZERO: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandError {
    NotFound,
    Failed,
    TimedOut,
}

/// Runs an external program with an argv array. Never through a shell.
#[async_trait]
pub trait CommandRunner: Send + Sync {
    async fn run(&self, program: &str, args: &[&str]) -> Result<String, CommandError>;
}

/// Runs real programs: `LC_ALL=C`, no stdin, bounded stdout, stderr dropped,
/// killed when the timeout or the caller drops it.
pub struct ProcessRunner;

#[async_trait]
impl CommandRunner for ProcessRunner {
    async fn run(&self, program: &str, args: &[&str]) -> Result<String, CommandError> {
        run_bounded(program, args, MAX_OUTPUT_BYTES).await
    }
}

/// [`ProcessRunner`] for a list, which is longer than one value.
pub struct ListRunner;

#[async_trait]
impl CommandRunner for ListRunner {
    async fn run(&self, program: &str, args: &[&str]) -> Result<String, CommandError> {
        run_bounded(program, args, MAX_LIST_BYTES).await
    }
}

async fn run_bounded(program: &str, args: &[&str], limit: usize) -> Result<String, CommandError> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    crate::process_tree::quiet(command.as_std_mut());
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            CommandError::NotFound
        } else {
            CommandError::Failed
        }
    })?;
    let work = async {
        let mut stdout = child.stdout.take().ok_or(CommandError::Failed)?;
        let mut output = Vec::new();
        (&mut stdout)
            .take(limit as u64)
            .read_to_end(&mut output)
            .await
            .map_err(|_| CommandError::Failed)?;
        // Closing the pipe stops a child that is still writing.
        drop(stdout);
        let status = child.wait().await.map_err(|_| CommandError::Failed)?;
        if !status.success() {
            return Err(CommandError::Failed);
        }
        Ok(String::from_utf8_lossy(&output).into_owned())
    };
    match tokio::time::timeout(COMMAND_TIMEOUT, work).await {
        Ok(result) => result,
        Err(_) => Err(CommandError::TimedOut),
    }
}

/// Sends one media key press, such as `volume_up`, `volume_down` or `mute`.
pub trait InputPress: Send + Sync {
    fn press(&self, key: &str) -> Result<(), InputError>;
}

/// Presses keys through the host's `InputController`, with no modifiers.
pub struct ControllerKeys(pub InputController);

impl InputPress for ControllerKeys {
    fn press(&self, key: &str) -> Result<(), InputError> {
        self.0.press_chord(&[], key)
    }
}

/// What the system reports. `None` means the tool could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioState {
    pub volume: Option<f64>,
    pub muted: Option<bool>,
}

/// `wpctl get-volume` prints `Volume: 0.45` and `Volume: 0.45 [MUTED]`.
pub fn parse_wpctl_volume(output: &str) -> Option<AudioState> {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Volume:"))?;
    let rest = line.trim_start_matches("Volume:").trim();
    let level: f64 = rest.split_whitespace().next()?.parse().ok()?;
    if !level.is_finite() {
        return None;
    }
    Some(AudioState {
        volume: Some(level.clamp(0.0, 1.0)),
        muted: Some(rest.contains("[MUTED]")),
    })
}

/// `pactl get-sink-volume` prints one percentage per channel, for example
/// `Volume: front-left: 29490 /  45% / -20.00 dB, ...`. The channels are averaged.
pub fn parse_pactl_volume(output: &str) -> Option<f64> {
    let percentages: Vec<f64> = output
        .split_whitespace()
        .filter_map(|token| token.strip_suffix('%')?.parse::<f64>().ok())
        .collect();
    if percentages.is_empty() {
        return None;
    }
    let average = percentages.iter().sum::<f64>() / percentages.len() as f64;
    Some((average / 100.0).clamp(0.0, 1.0))
}

/// `pactl get-sink-mute` prints `Mute: yes` or `Mute: no`.
pub fn parse_pactl_mute(output: &str) -> Option<bool> {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Mute:"))?;
    match line.trim_start_matches("Mute:").trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// Key presses that move the level from `level` to `target`. With an unknown
/// level the plan first presses volume down enough times to reach zero.
/// Returns the presses and the level they should leave behind.
pub fn volume_key_plan(level: Option<f64>, target: f64) -> (Vec<&'static str>, f64) {
    let mut keys: Vec<&'static str> = Vec::new();
    let start = match level {
        Some(level) => level,
        None => {
            keys.extend(std::iter::repeat_n("volume_down", KEY_STEPS_TO_ZERO));
            0.0
        }
    };
    let target = target.clamp(0.0, 1.0);
    let steps = ((target - start).abs() / KEY_VOLUME_STEP).round() as usize;
    let (key, direction) = if target >= start {
        ("volume_up", 1.0)
    } else {
        ("volume_down", -1.0)
    };
    keys.extend(std::iter::repeat_n(key, steps));
    let end = (start + direction * steps as f64 * KEY_VOLUME_STEP).clamp(0.0, 1.0);
    (keys, end)
}

#[derive(Default)]
struct AudioMemory {
    cached: Option<(Instant, AudioState)>,
    /// Estimated level after media key presses. `None` until a key was used.
    key_level: Option<f64>,
    /// Mute state we last set with the media key. Keys are toggles, so this
    /// decides whether a press is needed.
    key_muted: Option<bool>,
}

/// Reads and sets the system output. Each external call is bounded by
/// `COMMAND_TIMEOUT`.
pub struct AudioControl {
    runner: Arc<dyn CommandRunner>,
    keys: Arc<dyn InputPress>,
    memory: Mutex<AudioMemory>,
}

const WPCTL: &str = "wpctl";
const PACTL: &str = "pactl";
const WPCTL_SINK: &str = "@DEFAULT_AUDIO_SINK@";
const PACTL_SINK: &str = "@DEFAULT_SINK@";

impl AudioControl {
    pub fn new(runner: Arc<dyn CommandRunner>, keys: Arc<dyn InputPress>) -> Self {
        Self {
            runner,
            keys,
            memory: Mutex::new(AudioMemory::default()),
        }
    }

    /// Current volume and mute. Reused for `READ_CACHE_TTL`.
    pub async fn read(&self) -> AudioState {
        {
            let memory = lock(&self.memory);
            if let Some((at, state)) = memory.cached
                && at.elapsed() < READ_CACHE_TTL
            {
                return state;
            }
        }
        let state = self.read_uncached().await;
        lock(&self.memory).cached = Some((Instant::now(), state));
        state
    }

    /// Current volume and mute, read now: the short cache is not used. The result is kept for the
    /// next `read`, so that the cache holds what was read last.
    pub async fn read_fresh(&self) -> AudioState {
        let state = self.read_uncached().await;
        lock(&self.memory).cached = Some((Instant::now(), state));
        state
    }

    async fn read_uncached(&self) -> AudioState {
        match self.run(WPCTL, &["get-volume", WPCTL_SINK]).await {
            Ok(output) => {
                if let Some(state) = parse_wpctl_volume(&output) {
                    return state;
                }
            }
            Err(CommandError::TimedOut) => return AudioState::default(),
            Err(_) => {}
        }
        let volume = match self.run(PACTL, &["get-sink-volume", PACTL_SINK]).await {
            Ok(output) => parse_pactl_volume(&output),
            Err(CommandError::TimedOut) => return AudioState::default(),
            Err(_) => None,
        };
        let muted = match self.run(PACTL, &["get-sink-mute", PACTL_SINK]).await {
            Ok(output) => parse_pactl_mute(&output),
            Err(_) => None,
        };
        AudioState { volume, muted }
    }

    /// Set the output volume (0.0 to 1.0). Without a working tool, media keys
    /// are pressed in steps from an estimated level.
    pub async fn set_volume(&self, volume: f64) -> Result<(), MediaError> {
        let volume = volume.clamp(0.0, 1.0);
        let wpctl_value = format!("{volume:.2}");
        match self
            .run(WPCTL, &["set-volume", WPCTL_SINK, &wpctl_value])
            .await
        {
            Ok(_) => {
                self.changed();
                return Ok(());
            }
            Err(CommandError::TimedOut) => return Err(volume_unavailable()),
            Err(_) => {}
        }
        let percent = format!("{}%", (volume * 100.0).round() as u32);
        match self
            .run(PACTL, &["set-sink-volume", PACTL_SINK, &percent])
            .await
        {
            Ok(_) => {
                self.changed();
                return Ok(());
            }
            Err(CommandError::TimedOut) => return Err(volume_unavailable()),
            Err(_) => {}
        }
        let (keys, level) = volume_key_plan(lock(&self.memory).key_level, volume);
        let result = self.press_all(keys).await;
        let mut memory = lock(&self.memory);
        memory.key_level = result.is_ok().then_some(level);
        memory.cached = None;
        result
    }

    /// Set mute. Without a working tool, the mute key toggles only when the
    /// last state we set differs from the request.
    pub async fn set_mute(&self, muted: bool) -> Result<(), MediaError> {
        let flag = if muted { "1" } else { "0" };
        match self.run(WPCTL, &["set-mute", WPCTL_SINK, flag]).await {
            Ok(_) => {
                self.changed();
                return Ok(());
            }
            Err(CommandError::TimedOut) => return Err(volume_unavailable()),
            Err(_) => {}
        }
        match self.run(PACTL, &["set-sink-mute", PACTL_SINK, flag]).await {
            Ok(_) => {
                self.changed();
                return Ok(());
            }
            Err(CommandError::TimedOut) => return Err(volume_unavailable()),
            Err(_) => {}
        }
        if lock(&self.memory).key_muted == Some(muted) {
            return Ok(());
        }
        let result = self.press_all(vec!["mute"]).await;
        let mut memory = lock(&self.memory);
        memory.key_muted = result.is_ok().then_some(muted);
        memory.cached = None;
        result
    }

    /// Every runner call is bounded here as well, so a runner without its own timeout still cannot stall a caller.
    async fn run(&self, program: &str, args: &[&str]) -> Result<String, CommandError> {
        match tokio::time::timeout(COMMAND_TIMEOUT, self.runner.run(program, args)).await {
            Ok(result) => result,
            Err(_) => Err(CommandError::TimedOut),
        }
    }

    fn changed(&self) {
        lock(&self.memory).cached = None;
    }

    async fn press_all(&self, keys: Vec<&'static str>) -> Result<(), MediaError> {
        if keys.is_empty() {
            return Ok(());
        }
        let keys_handle = Arc::clone(&self.keys);
        let batch = tokio::task::spawn_blocking(move || {
            keys.iter().try_for_each(|key| keys_handle.press(key))
        });
        match tokio::time::timeout(COMMAND_TIMEOUT, batch).await {
            Ok(Ok(Ok(()))) => Ok(()),
            Ok(_) => Err(volume_unavailable()),
            Err(_) => Err(volume_unavailable()),
        }
    }
}

fn volume_unavailable() -> MediaError {
    MediaError::Unavailable("system volume is not available".into())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::{CommandError, CommandRunner, InputPress};
    use crate::input::InputError;

    /// Scripted answers keyed by `program arg0 arg1`. Unknown commands are `NotFound`.
    #[derive(Default)]
    pub struct FakeRunner {
        pub answers: Mutex<HashMap<String, Result<String, CommandError>>>,
        pub calls: Mutex<Vec<String>>,
        /// When set, every command hangs until the caller's timeout fires.
        pub hang: bool,
    }

    impl FakeRunner {
        pub fn answer(&self, key: &str, reply: Result<&str, CommandError>) {
            self.answers
                .lock()
                .unwrap()
                .insert(key.to_string(), reply.map(str::to_string));
        }

        pub fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl CommandRunner for FakeRunner {
        async fn run(&self, program: &str, args: &[&str]) -> Result<String, CommandError> {
            let line = std::iter::once(program)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            self.calls.lock().unwrap().push(line.clone());
            if self.hang {
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            }
            let answers = self.answers.lock().unwrap();
            let key = std::iter::once(program)
                .chain(args.iter().copied().take(1))
                .collect::<Vec<_>>()
                .join(" ");
            match answers.get(&key) {
                Some(reply) => reply.clone(),
                None => Err(CommandError::NotFound),
            }
        }
    }

    /// Records key presses instead of sending them.
    #[derive(Default)]
    pub struct RecordingKeys {
        pub pressed: Mutex<Vec<String>>,
    }

    impl InputPress for RecordingKeys {
        fn press(&self, key: &str) -> Result<(), InputError> {
            self.pressed.lock().unwrap().push(key.to_string());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{FakeRunner, RecordingKeys};
    use super::*;

    #[test]
    fn wpctl_volume_with_and_without_mute_marker() {
        assert_eq!(
            parse_wpctl_volume("Volume: 0.45\n"),
            Some(AudioState {
                volume: Some(0.45),
                muted: Some(false)
            })
        );
        assert_eq!(
            parse_wpctl_volume("Volume: 0.45 [MUTED]\n"),
            Some(AudioState {
                volume: Some(0.45),
                muted: Some(true)
            })
        );
    }

    #[test]
    fn wpctl_volume_is_clamped_and_garbage_is_rejected() {
        assert_eq!(
            parse_wpctl_volume("Volume: 1.30").unwrap().volume,
            Some(1.0)
        );
        assert_eq!(parse_wpctl_volume("Volume: nan"), None);
        assert_eq!(parse_wpctl_volume("Something else"), None);
        assert_eq!(parse_wpctl_volume(""), None);
    }

    #[test]
    fn pactl_volume_reads_the_channel_percentages() {
        let output = "Volume: front-left: 29490 /  45% / -20.00 dB,   front-right: 29490 /  45% / -20.00 dB\n        balance 0.00\n";
        let volume = parse_pactl_volume(output).expect("parsed");
        assert!((volume - 0.45).abs() < 1e-9);
    }

    #[test]
    fn pactl_volume_averages_unequal_channels_and_clamps() {
        let output = "Volume: front-left: 0 / 30% / -30 dB, front-right: 0 / 50% / -18 dB";
        assert!((parse_pactl_volume(output).unwrap() - 0.40).abs() < 1e-9);
        assert_eq!(
            parse_pactl_volume("Volume: front-left: 1 / 150% / 0 dB"),
            Some(1.0)
        );
        assert_eq!(parse_pactl_volume("no numbers here"), None);
    }

    #[test]
    fn pactl_mute_yes_and_no() {
        assert_eq!(parse_pactl_mute("Mute: yes\n"), Some(true));
        assert_eq!(parse_pactl_mute("Mute: no\n"), Some(false));
        assert_eq!(parse_pactl_mute("Mute: maybe\n"), None);
        assert_eq!(parse_pactl_mute(""), None);
    }

    #[test]
    fn key_plan_from_a_known_level_steps_the_difference() {
        let (keys, end) = volume_key_plan(Some(0.5), 0.7);
        assert_eq!(keys, vec!["volume_up"; 4]);
        assert!((end - 0.7).abs() < 1e-9);
        let (keys, end) = volume_key_plan(Some(0.5), 0.2);
        assert_eq!(keys, vec!["volume_down"; 6]);
        assert!((end - 0.2).abs() < 1e-9);
    }

    #[test]
    fn key_plan_from_an_unknown_level_resets_to_zero_first() {
        let (keys, end) = volume_key_plan(None, 0.5);
        assert_eq!(keys.iter().filter(|k| **k == "volume_down").count(), 20);
        assert_eq!(keys.iter().filter(|k| **k == "volume_up").count(), 10);
        assert!((end - 0.5).abs() < 1e-9);
    }

    #[test]
    fn key_plan_clamps_the_target() {
        let (keys, end) = volume_key_plan(Some(0.9), 4.0);
        assert_eq!(keys, vec!["volume_up"; 2]);
        assert!((end - 1.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn read_prefers_wpctl_and_caches_for_half_a_second() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer("wpctl get-volume", Ok("Volume: 0.30 [MUTED]\n"));
        let audio = AudioControl::new(runner.clone(), Arc::new(RecordingKeys::default()));
        let first = audio.read().await;
        assert_eq!(first.volume, Some(0.30));
        assert_eq!(first.muted, Some(true));
        audio.read().await;
        assert_eq!(runner.calls().len(), 1, "second read is served from cache");
    }

    #[tokio::test(start_paused = true)]
    async fn cache_expires_after_the_ttl() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer("wpctl get-volume", Ok("Volume: 0.30\n"));
        let audio = AudioControl::new(runner.clone(), Arc::new(RecordingKeys::default()));
        audio.read().await;
        tokio::time::advance(READ_CACHE_TTL + Duration::from_millis(1)).await;
        audio.read().await;
        assert_eq!(runner.calls().len(), 2);
    }

    #[tokio::test]
    async fn read_falls_back_to_pactl_when_wpctl_is_missing() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer(
            "pactl get-sink-volume",
            Ok("Volume: front-left: 1 /  45% / -20.00 dB\n"),
        );
        runner.answer("pactl get-sink-mute", Ok("Mute: yes\n"));
        let audio = AudioControl::new(runner, Arc::new(RecordingKeys::default()));
        let state = audio.read().await;
        assert_eq!(state.volume.map(|v| (v * 100.0).round()), Some(45.0));
        assert_eq!(state.muted, Some(true));
    }

    #[tokio::test]
    async fn read_reports_unknown_when_no_tool_answers() {
        let audio = AudioControl::new(
            Arc::new(FakeRunner::default()),
            Arc::new(RecordingKeys::default()),
        );
        assert_eq!(audio.read().await, AudioState::default());
    }

    #[tokio::test(start_paused = true)]
    async fn a_hanging_tool_times_out_and_reports_unknown() {
        let runner = Arc::new(FakeRunner {
            hang: true,
            ..FakeRunner::default()
        });
        let audio = AudioControl::new(runner, Arc::new(RecordingKeys::default()));
        let started = Instant::now();
        assert_eq!(audio.read().await, AudioState::default());
        assert!(started.elapsed() <= COMMAND_TIMEOUT * 2 + Duration::from_millis(10));
    }

    #[tokio::test]
    async fn set_volume_uses_wpctl_with_two_decimals_and_clamps() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer("wpctl set-volume", Ok(""));
        let audio = AudioControl::new(runner.clone(), Arc::new(RecordingKeys::default()));
        audio.set_volume(1.7).await.unwrap();
        audio.set_volume(0.455).await.unwrap();
        assert_eq!(
            runner.calls(),
            vec![
                "wpctl set-volume @DEFAULT_AUDIO_SINK@ 1.00".to_string(),
                "wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.46".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn set_volume_uses_pactl_percent_when_wpctl_is_missing() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer("pactl set-sink-volume", Ok(""));
        let audio = AudioControl::new(runner.clone(), Arc::new(RecordingKeys::default()));
        audio.set_volume(0.45).await.unwrap();
        assert_eq!(
            runner.calls().last().map(String::as_str),
            Some("pactl set-sink-volume @DEFAULT_SINK@ 45%")
        );
    }

    #[tokio::test]
    async fn set_volume_falls_back_to_media_keys_without_tools() {
        let keys = Arc::new(RecordingKeys::default());
        let audio = AudioControl::new(Arc::new(FakeRunner::default()), keys.clone());
        audio.set_volume(0.5).await.unwrap();
        let pressed = keys.pressed.lock().unwrap().clone();
        assert_eq!(pressed.iter().filter(|k| *k == "volume_down").count(), 20);
        assert_eq!(pressed.iter().filter(|k| *k == "volume_up").count(), 10);

        audio.set_volume(0.7).await.unwrap();
        let pressed = keys.pressed.lock().unwrap().clone();
        assert_eq!(
            pressed[30..].to_vec(),
            vec!["volume_up".to_string(); 4],
            "the second call steps from the estimated level"
        );
    }

    #[tokio::test]
    async fn set_mute_toggles_with_the_key_only_when_the_state_differs() {
        let keys = Arc::new(RecordingKeys::default());
        let audio = AudioControl::new(Arc::new(FakeRunner::default()), keys.clone());
        audio.set_mute(true).await.unwrap();
        audio.set_mute(true).await.unwrap();
        audio.set_mute(false).await.unwrap();
        assert_eq!(
            keys.pressed.lock().unwrap().clone(),
            vec!["mute".to_string(), "mute".to_string()]
        );
    }

    #[tokio::test]
    async fn set_mute_uses_the_tool_when_present() {
        let runner = Arc::new(FakeRunner::default());
        runner.answer("wpctl set-mute", Ok(""));
        let keys = Arc::new(RecordingKeys::default());
        let audio = AudioControl::new(runner.clone(), keys.clone());
        audio.set_mute(true).await.unwrap();
        assert_eq!(
            runner.calls().last().map(String::as_str),
            Some("wpctl set-mute @DEFAULT_AUDIO_SINK@ 1")
        );
        assert!(keys.pressed.lock().unwrap().is_empty());
    }
}
