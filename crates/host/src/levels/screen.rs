//! The screen brightness of this PC. KDE's brightness service on the session bus
//! is used when it is there; the backlight through logind otherwise. Reading and
//! setting always use the same way: when KDE is there and refuses, a set fails
//! and nothing else is tried. Display names never leave this PC.

use async_trait::async_trait;

/// The dimmest a set may make the screen, as a share of its largest level.
pub const FLOOR: f64 = 0.05;

/// One display of KDE's brightness service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// Its name on the bus, which becomes part of its object path.
    pub name: String,
    /// Whether it is the screen built into the PC.
    pub internal: bool,
    /// Its level, from 0 (the lowest that can still be seen) up to `max`.
    pub brightness: i64,
    pub max: i64,
}

/// KDE's brightness service, as far as this PC needs it.
#[async_trait]
pub trait KdeScreens: Send + Sync {
    /// Whether the service has an owner on the session bus now.
    async fn present(&self) -> bool;
    /// Every display the service lists now; None when they cannot be read.
    async fn displays(&self) -> Option<Vec<Display>>;
    /// Sets one display's level, with KDE's flags. False when KDE refused or did not answer.
    async fn set(&self, name: &str, brightness: i32, flags: u32) -> bool;
}

/// The backlight of the PC, read from the system and set through logind.
#[async_trait]
pub trait Backlight: Send + Sync {
    /// The level from 0 to 1; None when it cannot be read.
    fn read(&self) -> Option<f64>;
    /// Sets the level (already at least the floor). False when it did not work.
    async fn set(&self, value: f64) -> bool;
}

/// KDE's flag that keeps the desktop from showing its own brightness indicator.
const HIDE_INDICATOR: u32 = 1;

/// The level of the screen, from KDE when it is there, else the backlight.
pub async fn read_light(kde: &dyn KdeScreens, backlight: &dyn Backlight) -> Option<f64> {
    if kde.present().await {
        let displays = kde.displays().await?;
        let display = chosen(&displays)?;
        return Some(level(display.brightness, display.max));
    }
    backlight.read()
}

/// Sets the level of the screen, never below the floor. A value that is not
/// finite is refused.
pub async fn set_light(kde: &dyn KdeScreens, backlight: &dyn Backlight, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    let value = value.clamp(FLOOR, 1.0);
    if kde.present().await {
        let Some(displays) = kde.displays().await else {
            return false;
        };
        let Some(display) = chosen(&displays) else {
            return false;
        };
        let target = target(value, display);
        return kde.set(&display.name, target, HIDE_INDICATOR).await;
    }
    backlight.set(value).await
}

/// The display the screen is read and set on: the built-in one, else the first.
/// A display whose name is not plain letters, digits and `_` is never chosen.
pub fn chosen(displays: &[Display]) -> Option<&Display> {
    let usable = |display: &&Display| valid_name(&display.name) && display.max > 0;
    displays
        .iter()
        .filter(usable)
        .find(|display| display.internal)
        .or_else(|| displays.iter().find(usable))
}

/// Whether a display name is safe to put in a bus object path.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn level(brightness: i64, max: i64) -> f64 {
    (brightness as f64 / max as f64).clamp(0.0, 1.0)
}

/// The level KDE is asked for: the share of the largest level, never under the floor.
fn target(value: f64, display: &Display) -> i32 {
    let floor = (FLOOR * display.max as f64).ceil() as i64;
    let wanted = (value * display.max as f64).round() as i64;
    wanted.clamp(floor, display.max) as i32
}

#[cfg(test)]
#[path = "screen_tests.rs"]
mod tests;
