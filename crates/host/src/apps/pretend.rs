//! The pretended link of a program for `--dev` and tests: it holds what it is told, acts on
//! nothing real and records each run. Its names are invented drawings (Game, Moss Keep, ...).

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;
use deck_protocol::{InfoKind, InfoRow, InfoTone, InfoValue};
use tokio::sync::watch;

use super::discord::DiscordState;
use super::docker;
use super::obs::ObsState;
use super::steam::{self, PICTURE_HEIGHT, PICTURE_WIDTH};
use super::{AppLink, AppName, AppSpec, Does, Problem, Target};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// The invented games of the pretended Steam: number and name.
const GAMES: [(&str, &str); 6] = [
    ("1001", "Moss Keep"),
    ("1002", "Tide Runner"),
    ("1003", "Lantern Row"),
    ("1004", "Cinder Ash"),
    ("1005", "Glass Orbit"),
    ("1006", "Paper Fox"),
];

/// A picture of the game's size, drawn here as a gradient in its own colour, as PNG.
fn drawn(index: usize) -> Option<Vec<u8>> {
    let (width, height) = (PICTURE_WIDTH, PICTURE_HEIGHT);
    let hue = (index as u32 * 45) % 256;
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x * 255 / width) as u8, (y * 255 / height) as u8, hue as u8])
    });
    let mut out = Vec::new();
    picture
        .write_with_encoder(image::codecs::png::PngEncoder::new(&mut out))
        .ok()?;
    Some(out)
}

#[derive(Default)]
struct Held {
    closed: bool,
    /// What the tiles show when a test sets it: value, line, question, rows.
    reading: Option<(String, String, String, Vec<InfoRow>)>,
    /// The on or off state of each action, by `does/target`.
    on: BTreeMap<String, bool>,
    scene: Option<String>,
    level: f64,
    runs: Vec<String>,
}

/// The state OBS is shown in on a dev host: `DRAWERDECK_PRETEND_OBS` is closed, looking, wrong
/// or connected. Any other value, or none, shows the real state of nothing (no link).
pub fn obs_from_env() -> Option<ObsState> {
    obs_in(&std::env::var("DRAWERDECK_PRETEND_OBS").ok()?)
}

/// The state Discord is shown in on a dev host: `DRAWERDECK_PRETEND_DISCORD` is one of `off`,
/// `not-connected`, `asking`, `closed`, `looking`, `refused`, `said-no`, `wrong-secret`,
/// `no-internet` or `connected`. Any other value, or none, shows no link.
pub fn discord_from_env() -> Option<DiscordState> {
    discord_in(&std::env::var("DRAWERDECK_PRETEND_DISCORD").ok()?)
}

fn discord_in(word: &str) -> Option<DiscordState> {
    match word {
        "off" => Some(DiscordState::Off),
        "not-connected" => Some(DiscordState::NotConnected),
        "asking" => Some(DiscordState::Asking),
        "closed" => Some(DiscordState::Closed),
        "looking" => Some(DiscordState::LookingForIt),
        "refused" => Some(DiscordState::Refused),
        "said-no" => Some(DiscordState::SaidNo),
        "wrong-secret" => Some(DiscordState::WrongSecret),
        "no-internet" => Some(DiscordState::NoInternet),
        "connected" => Some(DiscordState::Connected),
        _ => None,
    }
}

fn obs_in(word: &str) -> Option<ObsState> {
    match word {
        "closed" => Some(ObsState::Closed),
        "looking" => Some(ObsState::LookingForIt),
        "wrong" => Some(ObsState::WrongPassword),
        "connected" => Some(ObsState::Connected),
        _ => None,
    }
}

/// `busy` in `DRAWERDECK_PRETEND_APPS` shows the tiles mid-use on a dev host: recording, live,
/// an update, a container that stopped by itself. For looking at the window.
fn busy_in(list: &str) -> bool {
    list.split(',').any(|word| word.trim() == "busy")
}

/// The voice channels of the pretended server list: the id, the name, the server and how many
/// are inside.
const CHANNELS: [(&str, &str, &str, u32); 3] = [
    ("gaming", "Gaming", "Night Owls", 3),
    ("work", "Work", "Studio Crew", 2),
    ("lounge", "Lounge", "Night Owls", 4),
];

/// The Voice a `--dev` host shows while `busy` is in `DRAWERDECK_PRETEND_APPS`: the person is in
/// "Gaming" of "Night Owls" for 12 minutes, with four people, one talking and one muted.
pub fn voice_from_env() -> Option<deck_protocol::Voice> {
    if !std::env::var("DRAWERDECK_PRETEND_APPS").is_ok_and(|list| busy_in(&list)) {
        return None;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let person = |name: &str, talks: bool, muted: bool, me: bool| deck_protocol::voice::Person {
        name: name.into(),
        talks,
        muted,
        me,
        picture: String::new(),
        ..Default::default()
    };
    Some(deck_protocol::Voice {
        people_hidden: false,
        mute_off: false,
        join_off: false,
        state: deck_protocol::VoiceState::InChannel as i32,
        channel: "Gaming".into(),
        server: "Night Owls".into(),
        since_ms: now.saturating_sub(12 * 60 * 1000),
        people: vec![
            person("Sam", true, false, false),
            person("Alex", false, false, false),
            person("Mia", false, true, false),
            person("You", false, false, true),
        ],
        muted: false,
        deafened: false,
        channels: Vec::new(),
        sound: Some(deck_protocol::VoiceSound {
            mic_level: 62,
            sound_level: 120,
            push_to_talk: false,
        }),
    })
}

/// What the busy drawing shows for `spec`, when it shows something of its own.
fn busy(spec: &AppSpec, now: u64) -> Option<InfoValue> {
    let shown = |value: &str| InfoValue {
        value: value.into(),
        line: spec.target.clone(),
        kind: InfoKind::Ok as i32,
        ..Default::default()
    };
    let since = |seconds: u64, value: &str| InfoValue {
        lit: true,
        started_ms: now.saturating_sub(seconds * 1000),
        ..shown(value)
    };
    Some(match (spec.does, spec.target.as_str()) {
        (Does::Record, _) => since(761, ""),
        (Does::Live, _) => InfoValue {
            label: "Live".into(),
            ..since(5048, "")
        },
        (Does::Container, "web-shop-db") => InfoValue {
            lit: true,
            ..shown("Running, 3 h")
        },
        (Does::Container, "web-shop-api") => InfoValue {
            tone: InfoTone::Waits as i32,
            ..shown("Stopped by itself")
        },
        (Does::Project, "web-shop") => InfoValue {
            lit: true,
            rows: vec![InfoRow::default()],
            ..shown("3 of 4 running")
        },
        (Does::Play, "1002") => since(72, "Playing"),
        (Does::Play, "1004") => InfoValue {
            meter: Some(0.62),
            ..shown("Update, 62%")
        },
        (Does::Play, "1005") => InfoValue {
            tone: InfoTone::Running as i32,
            ..shown("Starting")
        },
        (Does::Play, "1006") => InfoValue {
            dimmed: true,
            ..shown("Not installed")
        },
        _ => return None,
    })
}

/// What a program cannot do on a dev host, from `DRAWERDECK_PRETEND_APPS` (a comma list of
/// `no-docker`, `docker-off`, `no-right`, `no-steam`): the sentence for this program, if any.
fn problem_from_env(app: AppName) -> Option<&'static str> {
    problem_in(app, &std::env::var("DRAWERDECK_PRETEND_APPS").ok()?)
}

fn problem_in(app: AppName, list: &str) -> Option<&'static str> {
    list.split(',').find_map(|word| match (app, word.trim()) {
        (AppName::Docker, "no-docker") => Some(docker::NOT_INSTALLED),
        (AppName::Docker, "docker-off") => Some(docker::NOT_RUNNING),
        (AppName::Docker, "no-right") => Some(docker::NO_RIGHT),
        (AppName::Steam, "no-steam") => Some(steam::NOT_INSTALLED),
        _ => None,
    })
}

pub struct PretendApp {
    app: AppName,
    /// The sentence why this program cannot be used, as the environment pretends it.
    problem: Option<&'static str>,
    busy: bool,
    held: Mutex<Held>,
    changed: watch::Sender<u64>,
    watchers: WatcherCount,
}

impl PretendApp {
    pub fn new(app: AppName) -> Self {
        Self {
            app,
            problem: problem_from_env(app),
            busy: std::env::var("DRAWERDECK_PRETEND_APPS").is_ok_and(|list| busy_in(&list)),
            held: Mutex::new(Held {
                scene: Some("Game".to_string()),
                level: 0.5,
                ..Held::default()
            }),
            changed: watch::channel(0).0,
            watchers: new_watcher_count(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn update(&self, change: impl FnOnce(&mut Held)) {
        change(&mut self.lock());
        self.changed.send_modify(|version| *version += 1);
    }

    /// Sets the program closed or open; closed, its tiles are dimmed and the first one offers to open it.
    pub fn set_closed(&self, closed: bool) {
        self.update(|held| held.closed = closed);
    }

    /// Sets what the tiles show, and the question a tap asks first ("" for none).
    pub fn set_reading(&self, value: &str, line: &str, ask: &str, rows: Vec<InfoRow>) {
        self.update(|held| {
            held.reading = Some((value.into(), line.into(), ask.into(), rows));
        });
    }

    /// How many watchers hold this link now (a device or the window that reads it).
    pub fn watchers(&self) -> usize {
        *self.watchers.borrow()
    }

    /// The runs the link has taken: the button's target, or the row or scene it was given.
    pub fn runs(&self) -> Vec<String> {
        self.lock().runs.clone()
    }

    fn closed_words(&self) -> &'static str {
        match self.app {
            AppName::Obs => "OBS is closed",
            AppName::Docker => "Docker is not running",
            AppName::Steam => "Steam is closed",
            AppName::Discord => "Discord is closed",
        }
    }

    /// The drawing of what the action shows now, for the given state.
    fn shown(spec: &AppSpec, held: &Held) -> (String, String) {
        let key = format!("{}/{}", spec.does.as_str(), spec.target);
        let on = held.on.get(&key).copied().unwrap_or(false);
        match spec.does {
            Does::Record => (
                if on { "Recording" } else { "Off" }.to_string(),
                String::new(),
            ),
            Does::Live => (if on { "Live" } else { "Off" }.to_string(), String::new()),
            Does::Replay => (
                if on { "Saved" } else { "Ready" }.to_string(),
                String::new(),
            ),
            Does::Source => (
                if on { "On" } else { "Off" }.to_string(),
                spec.target.clone(),
            ),
            Does::Scenes => (held.scene.clone().unwrap_or_default(), "Scene".into()),
            Does::Sound => (
                if on {
                    "Muted".to_string()
                } else {
                    format!("{}%", (held.level * 100.0).round())
                },
                spec.target.clone(),
            ),
            Does::SourceMute => (
                if on { "Muted" } else { "On" }.to_string(),
                spec.target.clone(),
            ),
            Does::Container => (
                if on { "Running" } else { "Stopped" }.to_string(),
                spec.target.clone(),
            ),
            Does::Project => (
                if on {
                    "3 of 4 running"
                } else {
                    "0 of 4 running"
                }
                .to_string(),
                spec.target.clone(),
            ),
            Does::Play => (
                if on { "Playing" } else { "Play" }.to_string(),
                spec.target.clone(),
            ),
            Does::Join => (
                CHANNELS
                    .iter()
                    .find(|channel| channel.0 == spec.target)
                    .map_or(String::new(), |channel| format!("{} inside", channel.3)),
                String::new(),
            ),
            Does::MicLevel => ("62%".into(), "Input Volume".into()),
            Does::SoundLevel => ("120%".into(), "Output Volume".into()),
            Does::MicDevice => ("Headset".into(), "Input Device".into()),
            Does::SoundDevice => ("Speakers".into(), "Output Device".into()),
            Does::PushToTalk => ("Voice Activity".into(), "Push to Talk".into()),
            Does::Mute => ("Mic on".into(), "Mute".into()),
            Does::Deafen => ("Sound on".into(), "Deafen".into()),
            Does::Leave | Does::Voice => (String::new(), spec.target.clone()),
        }
    }
}

#[async_trait]
impl AppLink for PretendApp {
    fn watch(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.watchers)
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn problem(&self) -> Option<&'static str> {
        self.problem
    }

    fn value(&self, spec: &AppSpec) -> InfoValue {
        let held = self.lock();
        if let Some(words) = self.problem {
            return InfoValue {
                line: words.to_string(),
                kind: InfoKind::Old as i32,
                dimmed: true,
                ..Default::default()
            };
        }
        if held.closed && self.app == AppName::Obs {
            // The opener shows "Open OBS" and its tap opens OBS; the other OBS tiles are dimmed and empty.
            return if spec.opener {
                InfoValue {
                    value: "OBS is closed".to_string(),
                    label: "Open OBS".to_string(),
                    kind: InfoKind::Ok as i32,
                    opens: true,
                    ..Default::default()
                }
            } else {
                InfoValue {
                    kind: InfoKind::Old as i32,
                    dimmed: true,
                    ..Default::default()
                }
            };
        }
        if held.closed {
            return InfoValue {
                value: String::new(),
                line: self.closed_words().to_string(),
                kind: InfoKind::Old as i32,
                dimmed: true,
                ..Default::default()
            };
        }
        if matches!(spec.does, Does::Container | Does::Project | Does::Join)
            && spec.target.is_empty()
        {
            return InfoValue {
                line: docker::CHOOSE_ON_PC.to_string(),
                kind: InfoKind::Old as i32,
                dimmed: true,
                ..Default::default()
            };
        }
        if self.busy {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64);
            if let Some(mut tile) = busy(spec, now) {
                tile.meter = tile
                    .meter
                    .or((spec.does == Does::Sound).then_some(held.level));
                return tile;
            }
        }
        if let Some((value, line, ask, rows)) = &held.reading {
            return InfoValue {
                value: value.clone(),
                line: line.clone(),
                kind: InfoKind::Ok as i32,
                ask: ask.clone(),
                rows: rows.clone(),
                ..Default::default()
            };
        }
        let (value, line) = Self::shown(spec, &held);
        let key = format!("{}/{}", spec.does.as_str(), spec.target);
        let muted = held.on.get(&key).copied().unwrap_or(false);
        let mut tile = InfoValue {
            value,
            line,
            kind: InfoKind::Ok as i32,
            meter: (spec.does == Does::Sound).then_some(held.level),
            ..Default::default()
        };
        match spec.does {
            Does::Sound => tile.lit = !muted,
            Does::SourceMute if muted => tile.tone = InfoTone::Failed as i32,
            Does::SourceMute => tile.lit = true,
            // As the real link tells them.
            Does::Mute | Does::Deafen if muted => {
                tile.value = if spec.does == Does::Mute {
                    "Muted".into()
                } else {
                    "Deafened".into()
                };
                tile.tone = InfoTone::Failed as i32;
            }
            Does::Mute | Does::Deafen => {
                tile.lit = true;
                tile.tone = InfoTone::Good as i32;
            }
            _ => {}
        }
        tile
    }

    fn chosen(&self, spec: &AppSpec) -> Option<String> {
        (spec.does == Does::Scenes)
            .then(|| self.lock().scene.clone())
            .flatten()
    }

    fn level(&self, spec: &AppSpec) -> Option<f64> {
        (spec.does == Does::Sound).then(|| self.lock().level)
    }

    async fn set_level(&self, spec: &AppSpec, value: f64) -> Result<(), &'static str> {
        if spec.does != Does::Sound {
            return Err("This button is not a level.");
        }
        if self.lock().closed {
            return Err(self.closed_words());
        }
        self.update(|held| held.level = value.clamp(0.0, 1.0));
        Ok(())
    }

    async fn run(&self, spec: &AppSpec, row: Option<&str>) -> Result<(), &'static str> {
        if let Some(words) = self.problem {
            return Err(words);
        }
        if self.lock().closed {
            if spec.opener && self.app == AppName::Obs {
                self.update(|held| held.runs.push("open".to_string()));
                return Ok(());
            }
            return Err(self.closed_words());
        }
        let key = format!("{}/{}", spec.does.as_str(), spec.target);
        let what = row.unwrap_or(&spec.target).to_string();
        self.update(|held| {
            if spec.does == Does::Scenes {
                held.scene = row.map(str::to_string);
            } else if row.is_none() {
                let on = held.on.get(&key).copied().unwrap_or(false);
                held.on.insert(key, !on);
            }
            held.runs.push(what);
        });
        Ok(())
    }

    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem> {
        if self.lock().closed {
            return Err(Problem(self.closed_words()));
        }
        if does == Does::Play {
            return Ok(GAMES
                .iter()
                .map(|(id, name)| Target {
                    id: (*id).to_string(),
                    name: (*name).to_string(),
                    line: String::new(),
                    picture: None,
                })
                .collect());
        }
        if does == Does::Source {
            // A source's name is its scene and its own name, as OBS lists it.
            return Ok(["Overlay", "Camera"]
                .iter()
                .map(|name| Target {
                    id: format!("Game/{name}"),
                    name: (*name).to_string(),
                    line: "In Game".to_string(),
                    picture: None,
                })
                .collect());
        }
        if does == Does::Join && self.app == AppName::Discord {
            return Ok(CHANNELS
                .iter()
                .map(|(id, name, server, _)| Target {
                    id: (*id).to_string(),
                    name: (*name).to_string(),
                    line: (*server).to_string(),
                    picture: None,
                })
                .collect());
        }
        let names: &[&str] = match does {
            Does::Scenes => &["Game", "Break", "Blog"],
            Does::MicDevice => &["Headset", "Built-in Microphone", "Default"],
            Does::SoundDevice => &["Speakers", "Headphones", "Default"],
            Does::Sound | Does::SourceMute => &["Mic in OBS"],
            Does::Container => &[
                "web-shop-db",
                "web-shop-api",
                "web-shop-cache",
                "web-shop-web",
            ],
            Does::Project => &["web-shop"],
            _ => &[],
        };
        Ok(names
            .iter()
            .map(|name| Target {
                id: (*name).to_string(),
                name: (*name).to_string(),
                line: String::new(),
                picture: None,
            })
            .collect())
    }

    fn picture(&self, id: &str) -> Option<Vec<u8>> {
        if self.app != AppName::Steam {
            return None;
        }
        let index = GAMES.iter().position(|(game, _)| *game == id)?;
        drawn(index)
    }
}

#[cfg(test)]
mod env_tests {
    use super::*;

    #[test]
    fn the_pretended_obs_state_is_one_of_four_words_and_nothing_else() {
        assert_eq!(obs_in("closed"), Some(ObsState::Closed));
        assert_eq!(obs_in("looking"), Some(ObsState::LookingForIt));
        assert_eq!(obs_in("wrong"), Some(ObsState::WrongPassword));
        assert_eq!(obs_in("connected"), Some(ObsState::Connected));
        assert_eq!(obs_in("open"), None);
    }

    #[test]
    fn each_program_takes_only_its_own_pretended_problem() {
        let all = "no-docker,docker-off,no-right,no-steam";
        assert_eq!(
            problem_in(AppName::Docker, all),
            Some(docker::NOT_INSTALLED)
        );
        assert_eq!(problem_in(AppName::Steam, all), Some(steam::NOT_INSTALLED));
        assert_eq!(
            problem_in(AppName::Docker, "docker-off"),
            Some(docker::NOT_RUNNING)
        );
        assert_eq!(
            problem_in(AppName::Docker, "no-right"),
            Some(docker::NO_RIGHT)
        );
        assert_eq!(problem_in(AppName::Steam, "no-right, docker-off"), None);
        assert_eq!(problem_in(AppName::Obs, all), None);
    }
}
