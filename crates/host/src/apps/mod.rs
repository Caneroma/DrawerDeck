//! Buttons for other programs (OBS, Docker, Steam games): what a button of such a program
//! does, the link to each program, and the checks a tap passes before a link runs.
//! `pretend` is the link for `--dev` and tests; the real links come with their programs.

pub mod discord;
pub mod docker;
pub mod obs;
pub mod pretend;
pub mod steam;
pub mod tap;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use deck_protocol::InfoValue;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::alerts::service::AlertService;
use crate::watchers::WatcherGuard;

/// The most characters a button's target may hold.
pub const MAX_TARGET_CHARS: usize = 200;

/// The programs a button can belong to. The connection of a program has the same id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppName {
    Obs,
    Docker,
    Steam,
    Discord,
}

impl AppName {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "obs" => Some(Self::Obs),
            "docker" => Some(Self::Docker),
            "steam" => Some(Self::Steam),
            "discord" => Some(Self::Discord),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Obs => "obs",
            Self::Docker => "docker",
            Self::Steam => "steam",
            Self::Discord => "discord",
        }
    }

    /// The id of this program's connection in `Connections`: off until the person switches it on.
    pub fn connection(self) -> &'static str {
        self.as_str()
    }
}

/// What a button does for its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Does {
    Record,
    Live,
    Replay,
    Source,
    Scenes,
    Sound,
    SourceMute,
    Container,
    Project,
    Play,
    Mute,
    Deafen,
    Leave,
    Join,
    Voice,
    /// The mic's level (a wheel; its press mutes the mic), and the sound's (a wheel; its press deafens).
    MicLevel,
    SoundLevel,
    /// One of a few mic or sound devices, by the names in `targets`.
    MicDevice,
    SoundDevice,
    /// Push to talk: on and off.
    PushToTalk,
}

impl Does {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "record" => Some(Self::Record),
            "live" => Some(Self::Live),
            "replay" => Some(Self::Replay),
            "source" => Some(Self::Source),
            "scenes" => Some(Self::Scenes),
            "sound" => Some(Self::Sound),
            "source_mute" => Some(Self::SourceMute),
            "container" => Some(Self::Container),
            "project" => Some(Self::Project),
            "play" => Some(Self::Play),
            "mute" => Some(Self::Mute),
            "deafen" => Some(Self::Deafen),
            "leave" => Some(Self::Leave),
            "join" => Some(Self::Join),
            "voice" => Some(Self::Voice),
            "mic_level" => Some(Self::MicLevel),
            "sound_level" => Some(Self::SoundLevel),
            "mic_device" => Some(Self::MicDevice),
            "sound_device" => Some(Self::SoundDevice),
            "push_to_talk" => Some(Self::PushToTalk),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Live => "live",
            Self::Replay => "replay",
            Self::Source => "source",
            Self::Scenes => "scenes",
            Self::Sound => "sound",
            Self::SourceMute => "source_mute",
            Self::Container => "container",
            Self::Project => "project",
            Self::Play => "play",
            Self::Mute => "mute",
            Self::Deafen => "deafen",
            Self::Leave => "leave",
            Self::Join => "join",
            Self::Voice => "voice",
            Self::MicLevel => "mic_level",
            Self::SoundLevel => "sound_level",
            Self::MicDevice => "mic_device",
            Self::SoundDevice => "sound_device",
            Self::PushToTalk => "push_to_talk",
        }
    }

    /// The program this action belongs to.
    pub fn app(self) -> AppName {
        match self {
            Self::Record
            | Self::Live
            | Self::Replay
            | Self::Source
            | Self::Scenes
            | Self::Sound
            | Self::SourceMute => AppName::Obs,
            Self::Container | Self::Project => AppName::Docker,
            Self::Play => AppName::Steam,
            Self::Mute
            | Self::Deafen
            | Self::Leave
            | Self::Join
            | Self::Voice
            | Self::MicLevel
            | Self::SoundLevel
            | Self::MicDevice
            | Self::SoundDevice
            | Self::PushToTalk => AppName::Discord,
        }
    }
}

/// One app button as `macros.toml` states it: the program, the action and the target (a
/// scene and source as `scene/source`, an input, a container's name, a game's number; empty:
/// none). Nothing here reaches a device; the link reads the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSpec {
    pub app: AppName,
    pub does: Does,
    pub target: String,
    /// The scenes a `scenes` button chooses from, 1 to 4 names, in the order shown.
    #[serde(default)]
    pub targets: Vec<String>,
    /// The one OBS tile that opens OBS while OBS is closed: the first OBS tile in reading order.
    /// Set by the registry when it loads the buttons, never by the file.
    #[serde(skip)]
    pub opener: bool,
}

impl AppSpec {
    /// Checks that the action belongs to the program and that the target is short and plain.
    pub fn new(app: AppName, does: Does, target: &str) -> Result<Self, String> {
        if does.app() != app {
            return Err(format!(
                "field 'does' = '{}' is not an action of app '{}'",
                does.as_str(),
                app.as_str()
            ));
        }
        if target.chars().count() > MAX_TARGET_CHARS {
            return Err(format!(
                "field 'target' is longer than {MAX_TARGET_CHARS} characters"
            ));
        }
        if target.chars().any(char::is_control) {
            return Err("field 'target' has a control character".to_string());
        }
        Ok(Self {
            app,
            does,
            target: target.to_string(),
            targets: Vec::new(),
            opener: false,
        })
    }

    /// Sets the names of a `scenes` button (1 to 4) or a device button (2 to 4): each checked as a
    /// target. Only those actions have them.
    pub fn with_targets(mut self, names: Vec<String>) -> Result<Self, String> {
        let least = match self.does {
            Does::Scenes => 1,
            Does::MicDevice | Does::SoundDevice => 2,
            _ => {
                if names.is_empty() {
                    return Ok(self);
                }
                return Err(
                    "field 'targets' is only for does = 'scenes', 'mic_device' and 'sound_device'"
                        .to_string(),
                );
            }
        };
        if names.len() < least || names.len() > 4 {
            return Err(format!("field 'targets' needs {least} to 4 names"));
        }
        for name in &names {
            if name.is_empty() {
                return Err("field 'targets' has an empty name".to_string());
            }
            AppSpec::new(self.app, self.does, name)?;
        }
        self.targets = names;
        Ok(self)
    }
}

/// One app button as the info reader reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppTile {
    pub id: String,
    pub spec: AppSpec,
}

/// One thing a button can choose or open in the window's lists: a scene, an input, a
/// container, a game. `picture` is PNG or JPEG bytes, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub line: String,
    pub picture: Option<Vec<u8>>,
}

/// Why a link could not answer: one plain sentence, with nothing of the program's own text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problem(pub &'static str);

/// The link to one program. A link reads and acts only while a device or the window asks.
#[async_trait]
pub trait AppLink: Send + Sync {
    /// Holds the program's reader while the guard lives: nothing is asked while none is held.
    fn watch(&self) -> WatcherGuard;
    /// Counts up each time a value may have changed.
    fn changed(&self) -> watch::Receiver<u64>;
    /// What a tile of this spec shows now; `dimmed` and `opens` say how it looks.
    fn value(&self, spec: &AppSpec) -> InfoValue;
    /// Runs the button, or one row of its list when `row` names one (a scene's name for `scenes`).
    async fn run(&self, spec: &AppSpec, row: Option<&str>) -> Result<(), &'static str>;
    /// The scene that is on now, for a `scenes` button; none while it is not known.
    fn chosen(&self, _spec: &AppSpec) -> Option<String> {
        None
    }
    /// The level from 0 to 1 of a `sound` button, when it can be read.
    fn level(&self, _spec: &AppSpec) -> Option<f64> {
        None
    }
    /// Sets the level of a `sound` button (0 to 1).
    async fn set_level(&self, _spec: &AppSpec, _value: f64) -> Result<(), &'static str> {
        Err("This button is not a level.")
    }
    /// What the action can choose or open, for the window's lists. Pictures are not in them: see `picture`.
    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem>;
    /// The one sentence why the program cannot be used now (not installed, not running, no right),
    /// as far as the link knows; none when it can be used or nothing is known yet.
    fn problem(&self) -> Option<&'static str> {
        None
    }
    /// The picture (PNG or JPEG) of one target, read and scaled by the caller on its own thread;
    /// none when there is none or it cannot be read.
    fn picture(&self, _id: &str) -> Option<Vec<u8>> {
        None
    }
}

/// The link of each program, as the host runs it. Empty until a program's link is put in;
/// a button of a program with no link shows nothing and runs nothing.
#[derive(Clone, Default)]
pub struct AppLinks {
    links: Arc<BTreeMap<AppName, Arc<dyn AppLink>>>,
    /// The OBS link itself, for the window's row of its state; none on a dev host.
    obs: Option<Arc<obs::ObsLink>>,
    /// The Discord link itself, for the window's row and the voice; none on a dev host.
    discord: Option<Arc<discord::DiscordLink>>,
    /// The state OBS is shown in on a dev host, from `DRAWERDECK_PRETEND_OBS`; none otherwise.
    pretend_obs: Option<obs::ObsState>,
    /// The state Discord is shown in on a dev host, from `DRAWERDECK_PRETEND_DISCORD`.
    pretend_discord: Option<discord::DiscordState>,
}

impl AppLinks {
    /// Puts the link of a program in place of any it had. Called once, before the host serves.
    pub fn register(&mut self, app: AppName, link: Arc<dyn AppLink>) {
        Arc::make_mut(&mut self.links).insert(app, link);
    }

    pub fn get(&self, app: AppName) -> Option<Arc<dyn AppLink>> {
        self.links.get(&app).cloned()
    }

    /// The OBS link, when this host runs the real one.
    pub fn obs(&self) -> Option<Arc<obs::ObsLink>> {
        self.obs.clone()
    }

    /// The state the window shows OBS in: the real link's, or the pretended one on a dev host.
    /// None when there is nothing to show.
    pub fn obs_state(&self) -> Option<obs::ObsState> {
        match &self.obs {
            Some(obs) => Some(obs.state()),
            None => self.pretend_obs,
        }
    }

    /// The links a host runs with: a `--dev` host pretends each program and reaches no
    /// program of this PC; any other host runs the real links of OBS, Docker, Steam and
    /// Discord.
    pub fn for_host(
        dev: bool,
        alerts: AlertService,
        data_dir: PathBuf,
        actions: Arc<dyn crate::macros::MacroActions>,
    ) -> Self {
        let mut links = Self::default();
        let connections = alerts.connections_store();
        if dev {
            for app in [
                AppName::Obs,
                AppName::Docker,
                AppName::Steam,
                AppName::Discord,
            ] {
                links.register(app, Arc::new(pretend::PretendApp::new(app)));
            }
            links.pretend_obs = pretend::obs_from_env();
            links.pretend_discord = pretend::discord_from_env();
        } else {
            let obs = Arc::new(obs::ObsLink::new(connections.clone(), data_dir.clone()));
            links.register(AppName::Obs, obs.clone());
            links.obs = Some(obs);
            let discord = Arc::new(discord::DiscordLink::new(
                connections.clone(),
                data_dir,
                alerts,
            ));
            links.register(AppName::Discord, discord.clone());
            links.discord = Some(discord);
            links.register(
                AppName::Docker,
                Arc::new(docker::DockerLink::new(connections.clone())),
            );
            links.register(
                AppName::Steam,
                Arc::new(steam::SteamLink::new(connections, actions)),
            );
        }
        links
    }

    /// The Discord link, when this host runs the real one.
    pub fn discord(&self) -> Option<Arc<discord::DiscordLink>> {
        self.discord.clone()
    }

    /// The state the window shows Discord in: the real link's, or the pretended one on a dev
    /// host. None when there is nothing to show.
    pub fn discord_state(&self) -> Option<discord::DiscordState> {
        match &self.discord {
            Some(discord) => Some(discord.state()),
            None => self.pretend_discord,
        }
    }

    /// Whether a Discord sign-in is kept: the real one's tokens, or on a dev host the pretended
    /// state being one where Discord was signed in.
    pub fn discord_linked(&self) -> bool {
        match &self.discord {
            Some(discord) => discord.is_linked(),
            None => matches!(
                self.pretend_discord,
                Some(
                    discord::DiscordState::Connected
                        | discord::DiscordState::Closed
                        | discord::DiscordState::LookingForIt
                )
            ),
        }
    }
}
