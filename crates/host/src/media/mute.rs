//! Whether a microphone or a sound output is muted, and muting it, through
//! `wpctl` (PipeWire), else `pactl` (PulseAudio). A named device is addressed by
//! its name, which only `pactl` can do. Nothing here is logged, and names of
//! devices never leave this PC.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use super::MediaError;
use super::volume::{
    COMMAND_TIMEOUT, CommandError, CommandRunner, ListRunner, parse_pactl_mute, parse_wpctl_volume,
};

/// Which side of the sound system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Mic,
    Sound,
}

/// One device that can be chosen: its name for the sound tools, and the words
/// a person knows it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub label: String,
}

const WPCTL: &str = "wpctl";
const PACTL: &str = "pactl";

impl Side {
    fn wpctl_default(self) -> &'static str {
        match self {
            Self::Mic => "@DEFAULT_AUDIO_SOURCE@",
            Self::Sound => "@DEFAULT_AUDIO_SINK@",
        }
    }

    /// `source` or `sink`, as `pactl` calls them.
    fn kind(self) -> &'static str {
        match self {
            Self::Mic => "source",
            Self::Sound => "sink",
        }
    }
}

/// Where a device is and how it is muted now.
enum Found {
    Wpctl { muted: bool },
    Pactl { name: String, muted: bool },
}

async fn run(
    runner: &dyn CommandRunner,
    program: &str,
    args: &[&str],
) -> Result<String, CommandError> {
    match tokio::time::timeout(COMMAND_TIMEOUT, runner.run(program, args)).await {
        Ok(result) => result,
        Err(_) => Err(CommandError::TimedOut),
    }
}

/// The name of the device `pactl` uses when none is named. The monitor of an
/// output stands there when there is no microphone: that is no microphone.
pub(crate) async fn pactl_default(runner: &dyn CommandRunner, side: Side) -> Option<String> {
    let info = run(runner, PACTL, &["info"]).await.ok()?;
    let line = match side {
        Side::Mic => "Default Source:",
        Side::Sound => "Default Sink:",
    };
    let name = info.lines().find_map(|l| l.strip_prefix(line))?.trim();
    let usable = usable_name(name) && !(side == Side::Mic && name.ends_with(".monitor"));
    usable.then(|| name.to_string())
}

/// A name `pactl` cannot read as an option or as one of its own words.
fn usable_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['-', '@']) && !name.chars().any(char::is_control)
}

async fn find(runner: &dyn CommandRunner, side: Side, device: Option<&str>) -> Option<Found> {
    let name = match device {
        Some(name) if usable_name(name) => name.to_string(),
        Some(_) => return None,
        None => {
            match run(runner, WPCTL, &["get-volume", side.wpctl_default()]).await {
                Ok(output) => {
                    if let Some(muted) = parse_wpctl_volume(&output).and_then(|state| state.muted) {
                        return Some(Found::Wpctl { muted });
                    }
                }
                // A sound server that does not answer is not asked twice.
                Err(CommandError::TimedOut) => return None,
                Err(_) => {}
            }
            pactl_default(runner, side).await?
        }
    };
    let get = format!("get-{}-mute", side.kind());
    let output = run(runner, PACTL, &[&get, &name]).await.ok()?;
    let muted = parse_pactl_mute(&output)?;
    Some(Found::Pactl { name, muted })
}

/// Whether the device is muted; none when it cannot be told.
pub async fn muted(runner: &dyn CommandRunner, side: Side, device: Option<&str>) -> Option<bool> {
    match find(runner, side, device).await? {
        Found::Wpctl { muted } | Found::Pactl { muted, .. } => Some(muted),
    }
}

/// Mutes what is not muted, and the other way round. An error when the device
/// cannot be found or the tool refuses.
pub async fn toggle(
    runner: &dyn CommandRunner,
    side: Side,
    device: Option<&str>,
) -> Result<(), MediaError> {
    let failed = || MediaError::Unavailable("sound is not available".into());
    let changed = match find(runner, side, device).await.ok_or_else(failed)? {
        Found::Wpctl { .. } => {
            let args = ["set-mute", side.wpctl_default(), "toggle"];
            run(runner, WPCTL, &args).await
        }
        Found::Pactl { name, .. } => {
            let set = format!("set-{}-mute", side.kind());
            run(runner, PACTL, &[&set, &name, "toggle"]).await
        }
    };
    changed.map(|_| ()).map_err(|_| failed())
}

/// The devices of `pactl list sources` or `pactl list sinks`. What a device
/// says about itself is cleaned as a program's name is.
pub fn parse_devices(listed: &str, side: Side) -> Vec<Device> {
    let mut devices: Vec<Device> = Vec::new();
    let mut open: Option<(String, String)> = None;
    let mut push = |found: Option<(String, String)>| {
        let Some((name, label)) = found else {
            return;
        };
        let monitor = side == Side::Mic && name.ends_with(".monitor");
        if usable_name(&name) && !monitor {
            let label = crate::programs::clean_name(&label);
            let label = if label.is_empty() {
                name.clone()
            } else {
                label
            };
            devices.push(Device { name, label });
        }
    };
    for line in listed.lines() {
        if line.starts_with("Source #") || line.starts_with("Sink #") {
            push(open.take());
            open = Some(Default::default());
        } else if let Some((name, label)) = open.as_mut() {
            // Only the fields of the device itself, one tab in: not its properties.
            if let Some(value) = line.strip_prefix("\tName: ") {
                *name = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("\tDescription: ") {
                *label = value.to_string();
            }
        }
    }
    push(open.take());
    devices
}

/// Every device of `side` that can be named, as `pactl` lists them. Empty
/// where `pactl` is not there: then only the PC's own device can be chosen.
pub async fn devices(runner: &dyn CommandRunner, side: Side) -> Vec<Device> {
    let what = format!("{}s", side.kind());
    match run(runner, PACTL, &["list", &what]).await {
        Ok(listed) => parse_devices(&listed, side),
        Err(_) => Vec::new(),
    }
}

/// [`devices`] for a thread that has no runtime, such as the window's. It
/// blocks while `pactl` answers, at most for its time limit. Empty on Windows.
pub fn devices_now(side: Side) -> Vec<Device> {
    if !cfg!(target_os = "linux") {
        return Vec::new();
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return Vec::new();
    };
    runtime.block_on(devices(&ListRunner, side))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::volume::CommandError;
    use super::super::volume::test_support::FakeRunner;
    use super::*;

    fn runner(answers: &[(&str, Result<&str, CommandError>)]) -> Arc<FakeRunner> {
        let runner = Arc::new(FakeRunner::default());
        for (command, reply) in answers {
            runner.answer(command, *reply);
        }
        runner
    }

    #[tokio::test]
    async fn wpctl_says_whether_the_mic_or_the_sound_is_muted() {
        let muted_mic = runner(&[("wpctl get-volume", Ok("Volume: 1.00 [MUTED]\n"))]);
        assert_eq!(muted(&*muted_mic, Side::Mic, None).await, Some(true));
        assert_eq!(
            muted_mic.calls(),
            ["wpctl get-volume @DEFAULT_AUDIO_SOURCE@"]
        );
        let live = runner(&[("wpctl get-volume", Ok("Volume: 0.40\n"))]);
        assert_eq!(muted(&*live, Side::Sound, None).await, Some(false));
        assert_eq!(live.calls(), ["wpctl get-volume @DEFAULT_AUDIO_SINK@"]);
    }

    #[tokio::test]
    async fn without_wpctl_the_default_device_of_pactl_is_read() {
        let pactl = runner(&[
            (
                "pactl info",
                Ok("Server Name: pulseaudio\nDefault Sink: speakers\nDefault Source: desk-mic\n"),
            ),
            ("pactl get-source-mute", Ok("Mute: yes\n")),
        ]);
        assert_eq!(muted(&*pactl, Side::Mic, None).await, Some(true));
        assert_eq!(
            pactl.calls().last().map(String::as_str),
            Some("pactl get-source-mute desk-mic")
        );
    }

    #[tokio::test]
    async fn the_monitor_of_the_speakers_is_not_taken_for_a_microphone() {
        let pactl = runner(&[
            ("wpctl get-volume", Err(CommandError::Failed)),
            ("pactl info", Ok("Default Source: speakers.monitor\n")),
            ("pactl get-source-mute", Ok("Mute: no\n")),
            ("pactl set-source-mute", Ok("")),
        ]);
        assert_eq!(muted(&*pactl, Side::Mic, None).await, None);
        assert!(toggle(&*pactl, Side::Mic, None).await.is_err());
        assert!(!pactl.calls().iter().any(|c| c.contains("mute")));
    }

    #[tokio::test]
    async fn nothing_is_claimed_when_no_tool_can_tell() {
        let gone = runner(&[
            ("wpctl get-volume", Err(CommandError::Failed)),
            ("pactl info", Err(CommandError::Failed)),
        ]);
        assert_eq!(muted(&*gone, Side::Mic, None).await, None);
        assert_eq!(muted(&*gone, Side::Sound, None).await, None);
        assert!(toggle(&*gone, Side::Sound, None).await.is_err());
        assert_eq!(muted(&*runner(&[]), Side::Mic, None).await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_tool_that_hangs_ends_in_nothing_claimed() {
        let hanging = Arc::new(FakeRunner {
            hang: true,
            ..FakeRunner::default()
        });
        assert_eq!(muted(&*hanging, Side::Mic, None).await, None);
        assert!(toggle(&*hanging, Side::Mic, None).await.is_err());
    }

    #[tokio::test]
    async fn a_press_turns_the_mute_of_the_default_device_round() {
        let wpctl = runner(&[
            ("wpctl get-volume", Ok("Volume: 1.00\n")),
            ("wpctl set-mute", Ok("")),
        ]);
        toggle(&*wpctl, Side::Mic, None).await.unwrap();
        assert_eq!(
            wpctl.calls().last().map(String::as_str),
            Some("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle")
        );
        let pactl = runner(&[
            ("pactl info", Ok("Default Sink: speakers\n")),
            ("pactl get-sink-mute", Ok("Mute: no\n")),
            ("pactl set-sink-mute", Ok("")),
        ]);
        toggle(&*pactl, Side::Sound, None).await.unwrap();
        assert_eq!(
            pactl.calls().last().map(String::as_str),
            Some("pactl set-sink-mute speakers toggle")
        );
        let refused = runner(&[
            ("wpctl get-volume", Ok("Volume: 1.00\n")),
            ("wpctl set-mute", Err(CommandError::Failed)),
        ]);
        assert!(toggle(&*refused, Side::Mic, None).await.is_err());
    }

    #[tokio::test]
    async fn a_named_device_is_read_and_muted_by_its_name_with_pactl() {
        let pactl = runner(&[
            ("wpctl get-volume", Ok("Volume: 1.00\n")),
            ("pactl get-source-mute", Ok("Mute: no\n")),
            ("pactl set-source-mute", Ok("")),
        ]);
        assert_eq!(
            muted(&*pactl, Side::Mic, Some("usb-mic")).await,
            Some(false)
        );
        toggle(&*pactl, Side::Mic, Some("usb-mic")).await.unwrap();
        assert_eq!(
            pactl.calls(),
            [
                "pactl get-source-mute usb-mic",
                "pactl get-source-mute usb-mic",
                "pactl set-source-mute usb-mic toggle"
            ]
        );
    }

    #[test]
    fn the_list_of_devices_holds_names_with_their_words_and_no_monitor_as_a_mic() {
        let listed = "Source #1\n\tState: IDLE\n\tName: speakers.monitor\n\tDescription: Monitor of Speakers\n\tMonitor of Sink: speakers\n\
Source #2\n\tName: usb-mic\n\tDescription: Desk  microphone\u{202e}\n\tMonitor of Sink: n/a\n\
\tProperties:\n\t\tdevice.description = \"Desk microphone\"\n\
Source #3\n\tName: -odd\n\tDescription: Odd\n\
Source #4\n\tName: plain\n";
        assert_eq!(
            parse_devices(listed, Side::Mic),
            [
                Device {
                    name: "usb-mic".into(),
                    label: "Desk microphone".into()
                },
                Device {
                    name: "plain".into(),
                    label: "plain".into()
                },
            ]
        );
    }
}
