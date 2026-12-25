//! The Linux side of the level buttons: the microphone through `wpctl` or `pactl`,
//! the screen brightness through sysfs (read) and logind (set), and one program's
//! playing streams through `pactl`. Only levels are ever set here; nothing is
//! muted, and nothing is read from a recording.

use std::future::Future;
use std::time::Duration;

use async_trait::async_trait;

use super::outputs::{Outputs, parse_default_sink, parse_sinks};
use super::screen::{Backlight, Display, FLOOR, KdeScreens, valid_name};
use crate::macros::few::plain_name;
use crate::media::volume::{
    COMMAND_TIMEOUT, CommandRunner, ListRunner, ProcessRunner, parse_pactl_volume,
    parse_wpctl_volume,
};

const WPCTL: &str = "wpctl";
const PACTL: &str = "pactl";
const SOURCE_WPCTL: &str = "@DEFAULT_AUDIO_SOURCE@";
const SOURCE_PACTL: &str = "@DEFAULT_SOURCE@";
const BACKLIGHT_DIR: &str = "/sys/class/backlight";
const LOGIND: &str = "org.freedesktop.login1";
/// The bus time limit of one call.
const BUS_TIMEOUT: Duration = Duration::from_secs(2);

/// Runs a program with an argv array, bounded by the command timeout.
async fn run(program: &str, args: &[&str]) -> Option<String> {
    run_with(&ProcessRunner, program, args).await
}

/// `run` with the runner given: the same argv array, the same timeout.
async fn run_with(runner: &dyn CommandRunner, program: &str, args: &[&str]) -> Option<String> {
    tokio::time::timeout(COMMAND_TIMEOUT, runner.run(program, args))
        .await
        .ok()?
        .ok()
}

/// The sound server's outputs now: `pactl list sinks`, and the default from
/// `pactl info`. None when the listing cannot be read.
pub async fn outputs() -> Option<Outputs> {
    let listing = tokio::time::timeout(COMMAND_TIMEOUT, ListRunner.run(PACTL, &["list", "sinks"]))
        .await
        .ok()?
        .ok()?;
    let info = tokio::time::timeout(COMMAND_TIMEOUT, ListRunner.run(PACTL, &["info"]))
        .await
        .ok()
        .and_then(Result::ok);
    Some(Outputs {
        default: info.as_deref().and_then(parse_default_sink),
        sinks: parse_sinks(&listing),
    })
}

/// Makes `name` the default output. Only the default changes: no stream is moved.
/// The name is one argument of the tool, and a name that is not plain is refused.
pub async fn set_default_output(name: &str) -> bool {
    set_default_output_with(&ProcessRunner, name).await
}

pub async fn set_default_output_with(runner: &dyn CommandRunner, name: &str) -> bool {
    plain_name(name)
        && run_with(runner, PACTL, &["set-default-sink", name])
            .await
            .is_some()
}

/// Makes `port` the active port of the output `name`.
pub async fn set_output_port(name: &str, port: &str) -> bool {
    set_output_port_with(&ProcessRunner, name, port).await
}

pub async fn set_output_port_with(runner: &dyn CommandRunner, name: &str, port: &str) -> bool {
    plain_name(name)
        && plain_name(port)
        && run_with(runner, PACTL, &["set-sink-port", name, port])
            .await
            .is_some()
}

/// The microphone's level, from `wpctl` or else `pactl`.
pub async fn mic_level() -> Option<f64> {
    if let Some(output) = run(WPCTL, &["get-volume", SOURCE_WPCTL]).await
        && let Some(state) = parse_wpctl_volume(&output)
    {
        return state.volume;
    }
    let output = run(PACTL, &["get-source-volume", SOURCE_PACTL]).await?;
    parse_pactl_volume(&output)
}

/// Sets the microphone's level; never its mute.
pub async fn set_mic_level(value: f64) -> bool {
    let volume = format!("{value:.2}");
    if run(WPCTL, &["set-volume", SOURCE_WPCTL, &volume])
        .await
        .is_some()
    {
        return true;
    }
    let percent = format!("{}%", (value * 100.0).round() as u32);
    run(PACTL, &["set-source-volume", SOURCE_PACTL, &percent])
        .await
        .is_some()
}

/// The first backlight with a readable level, by name.
fn backlight() -> Option<(String, u64)> {
    let mut names: Vec<String> = std::fs::read_dir(BACKLIGHT_DIR)
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    names.into_iter().find_map(|name| {
        let max = read_number(&format!("{BACKLIGHT_DIR}/{name}/max_brightness"))?;
        (max > 0).then_some((name, max))
    })
}

fn read_number(path: &str) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The backlight of this PC: read from sysfs, set through logind.
pub struct SysBacklight;

#[async_trait]
impl Backlight for SysBacklight {
    fn read(&self) -> Option<f64> {
        let (name, max) = backlight()?;
        let now = read_number(&format!("{BACKLIGHT_DIR}/{name}/brightness"))?;
        Some((now as f64 / max as f64).clamp(0.0, 1.0))
    }

    async fn set(&self, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let Some((name, max)) = backlight() else {
            return false;
        };
        let value = value.clamp(FLOOR, 1.0);
        let brightness = ((value * max as f64).round() as u64).clamp(1, max) as u32;
        let work = async {
            let connection = zbus::Connection::system().await.ok()?;
            // The caller's own session: a program started from a menu is in no
            // session by its process id.
            connection
                .call_method(
                    Some(LOGIND),
                    "/org/freedesktop/login1/session/auto",
                    Some("org.freedesktop.login1.Session"),
                    "SetBrightness",
                    &("backlight", name.as_str(), brightness),
                )
                .await
                .ok()
                .map(|_| ())
        };
        bounded(work).await.is_some()
    }
}

/// KDE's brightness service on the session bus. The bus connection is made once
/// and kept, so that reading each second does not open a connection each time;
/// one that fails is thrown away and made again.
#[derive(Default)]
pub struct SessionKde {
    connection: tokio::sync::Mutex<Option<zbus::Connection>>,
}

impl SessionKde {
    async fn connection(&self) -> Option<zbus::Connection> {
        let mut kept = self.connection.lock().await;
        if kept.is_none() {
            *kept = zbus::Connection::session().await.ok();
        }
        kept.clone()
    }

    /// One call on the kept connection. When the connection itself fails (not
    /// when the service answers with an error), the call is made once more on a
    /// new one.
    async fn call<B>(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        body: &B,
    ) -> Option<zbus::Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        for _ in 0..2 {
            let connection = self.connection().await?;
            match connection
                .call_method(Some(destination), path, Some(interface), method, body)
                .await
            {
                Ok(reply) => return Some(reply),
                Err(zbus::Error::MethodError(..)) => return None,
                Err(_) => *self.connection.lock().await = None,
            }
        }
        None
    }
}

const KDE_SERVICE: &str = "org.kde.ScreenBrightness";
const KDE_ROOT: &str = "/org/kde/ScreenBrightness";
const KDE_IFACE: &str = "org.kde.ScreenBrightness";
const KDE_DISPLAY: &str = "org.kde.ScreenBrightness.Display";

/// Runs one bus call with the bus time limit; None when it fails or is too slow.
async fn bounded<T>(work: impl Future<Output = Option<T>>) -> Option<T> {
    tokio::time::timeout(BUS_TIMEOUT, work).await.ok().flatten()
}

impl SessionKde {
    /// A property of a KDE object, as the bus gives it.
    async fn property(
        &self,
        path: &str,
        interface: &str,
        name: &str,
    ) -> Option<zbus::OwnedVariant> {
        let reply = self
            .call(
                KDE_SERVICE,
                path,
                "org.freedesktop.DBus.Properties",
                "Get",
                &(interface, name),
            )
            .await?;
        reply.body().deserialize::<zbus::OwnedVariant>().ok()
    }
}

#[async_trait]
impl KdeScreens for SessionKde {
    async fn present(&self) -> bool {
        bounded(async {
            let reply = self
                .call(
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "NameHasOwner",
                    &(KDE_SERVICE,),
                )
                .await?;
            reply.body().deserialize::<bool>().ok()
        })
        .await
        .unwrap_or(false)
    }

    async fn displays(&self) -> Option<Vec<Display>> {
        bounded(async {
            let names: Vec<String> = self
                .property(KDE_ROOT, KDE_IFACE, "DisplaysDBusNames")
                .await?
                .try_into()
                .ok()?;
            let mut displays = Vec::with_capacity(names.len());
            for name in names {
                // A name becomes part of an object path: only plain names are used.
                if !valid_name(&name) {
                    continue;
                }
                let path = format!("{KDE_ROOT}/{name}");
                let brightness: i32 = self
                    .property(&path, KDE_DISPLAY, "Brightness")
                    .await?
                    .try_into()
                    .ok()?;
                let max: i32 = self
                    .property(&path, KDE_DISPLAY, "MaxBrightness")
                    .await?
                    .try_into()
                    .ok()?;
                let internal: bool = self
                    .property(&path, KDE_DISPLAY, "IsInternal")
                    .await?
                    .try_into()
                    .ok()?;
                displays.push(Display {
                    name,
                    internal,
                    brightness: i64::from(brightness),
                    max: i64::from(max),
                });
            }
            Some(displays)
        })
        .await
    }

    async fn set(&self, name: &str, brightness: i32, flags: u32) -> bool {
        if !valid_name(name) {
            return false;
        }
        let path = format!("{KDE_ROOT}/{name}");
        bounded(async {
            self.call(
                KDE_SERVICE,
                &path,
                KDE_DISPLAY,
                "SetBrightness",
                &(brightness, flags),
            )
            .await
            .map(|_| ())
        })
        .await
        .is_some()
    }
}

/// Sets one playing stream of a program to `value`; never its mute.
pub async fn set_stream_level(id: u64, value: f64) -> bool {
    let index = id.to_string();
    let percent = format!("{}%", (value * 100.0).round() as u32);
    run(PACTL, &["set-sink-input-volume", &index, &percent])
        .await
        .is_some()
}

#[cfg(test)]
#[path = "linux_bus_tests.rs"]
mod bus_tests;
