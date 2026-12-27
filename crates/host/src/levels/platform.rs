//! The tools of this PC. The PC's sound follows the Music page's wheel, through
//! the media service. The microphone, the brightness and one program's streams
//! are read and set on Linux (see `linux.rs`); on Windows they are not offered.
//! Key presses go through the same input controller as the rest of the app.

use std::sync::Arc;

use async_trait::async_trait;
use deck_protocol::Modifier;

use super::outputs::Outputs;
use super::screen::{self, Backlight, KdeScreens};
use super::tools::{LevelTools, Stream};
use crate::input::InputController;
use crate::media::{MediaCommand, MediaService};

/// The tools a host uses: the pretended ones on a `--dev` host, so that such a
/// host never reads or sets this PC's sound, microphone, brightness, outputs or
/// keys; this PC's own tools otherwise.
pub fn tools_for(dev: bool, media: MediaService, input: InputController) -> Arc<dyn LevelTools> {
    if dev {
        super::pretend::pretend_tools(media, input)
    } else {
        system_tools(media, input)
    }
}

/// The tools of this PC, for the level buttons.
pub struct SystemLevelTools {
    media: MediaService,
    input: InputController,
    kde: Arc<dyn KdeScreens>,
    backlight: Arc<dyn Backlight>,
}

/// The tools of this PC as the service uses them.
pub fn system_tools(media: MediaService, input: InputController) -> Arc<dyn LevelTools> {
    #[cfg(target_os = "linux")]
    let (kde, backlight): (Arc<dyn KdeScreens>, Arc<dyn Backlight>) = (
        Arc::new(super::linux::SessionKde::default()),
        Arc::new(super::linux::SysBacklight),
    );
    #[cfg(not(target_os = "linux"))]
    let (kde, backlight): (Arc<dyn KdeScreens>, Arc<dyn Backlight>) =
        (Arc::new(NoKde), Arc::new(NoBacklight));
    Arc::new(SystemLevelTools {
        media,
        input,
        kde,
        backlight,
    })
}

/// Off Linux there is no KDE brightness service to ask.
#[cfg(not(target_os = "linux"))]
struct NoKde;

#[cfg(not(target_os = "linux"))]
#[async_trait]
impl KdeScreens for NoKde {
    async fn present(&self) -> bool {
        false
    }
    async fn displays(&self) -> Option<Vec<super::screen::Display>> {
        None
    }
    async fn set(&self, _name: &str, _brightness: i32, _flags: u32) -> bool {
        false
    }
}

/// Off Linux the screen's level is not offered.
#[cfg(not(target_os = "linux"))]
struct NoBacklight;

#[cfg(not(target_os = "linux"))]
#[async_trait]
impl Backlight for NoBacklight {
    fn read(&self) -> Option<f64> {
        None
    }
    async fn set(&self, _value: f64) -> bool {
        false
    }
}

#[async_trait]
impl LevelTools for SystemLevelTools {
    async fn pc(&self) -> Option<f64> {
        self.media.snapshot().await.volume
    }

    async fn pc_now(&self) -> Option<f64> {
        self.media.snapshot_now().await.volume
    }

    async fn set_pc(&self, value: f64) -> bool {
        self.media
            .control(MediaCommand::SetVolume(value))
            .await
            .is_ok()
    }

    async fn mic(&self) -> Option<f64> {
        #[cfg(target_os = "linux")]
        return super::linux::mic_level().await;
        #[cfg(not(target_os = "linux"))]
        None
    }

    async fn set_mic(&self, value: f64) -> bool {
        #[cfg(target_os = "linux")]
        return super::linux::set_mic_level(value).await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = value;
            false
        }
    }

    async fn light(&self) -> Option<f64> {
        screen::read_light(&*self.kde, &*self.backlight).await
    }

    async fn set_light(&self, value: f64) -> bool {
        screen::set_light(&*self.kde, &*self.backlight, value).await
    }

    async fn streams(&self, command: &str, args: &[String]) -> Option<Vec<Stream>> {
        #[cfg(target_os = "linux")]
        {
            let runs_as = crate::programs::webapp::sound_runs_as(command, args);
            let found = crate::programs::records::sinks::sink_inputs(&runs_as).await?;
            return Some(
                found
                    .into_iter()
                    .map(|input| Stream {
                        id: input.id,
                        volume: input.volume,
                    })
                    .collect(),
            );
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (command, args);
            None
        }
    }

    async fn set_stream(&self, id: u64, value: f64) -> bool {
        #[cfg(target_os = "linux")]
        return super::linux::set_stream_level(id, value).await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (id, value);
            false
        }
    }

    /// The outputs are offered on Linux, through `pactl`. Windows has no official
    /// way to change the default output, so no output is offered there and none
    /// is set: `outputs` is None and the two setters are false.
    async fn outputs(&self) -> Option<Outputs> {
        #[cfg(target_os = "linux")]
        return super::linux::outputs().await;
        #[cfg(not(target_os = "linux"))]
        None
    }

    async fn set_default_output(&self, name: &str) -> bool {
        #[cfg(target_os = "linux")]
        return super::linux::set_default_output(name).await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = name;
            false
        }
    }

    async fn set_output_port(&self, name: &str, port: &str) -> bool {
        #[cfg(target_os = "linux")]
        return super::linux::set_output_port(name, port).await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (name, port);
            false
        }
    }

    async fn press(&self, modifiers: &[Modifier], key: &str) -> bool {
        let input = self.input.clone();
        let modifiers = modifiers.to_vec();
        let key = key.to_string();
        tokio::task::spawn_blocking(move || input.press_chord(&modifiers, &key).is_ok())
            .await
            .unwrap_or(false)
    }

    fn keys_available(&self) -> bool {
        true
    }
}
