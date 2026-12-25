//! Movement for the PC window.
//!
//! Two kinds: a spring (position and speed, a damping and a response in
//! seconds) that is solved exactly, so it lands in the same place at 30 and at
//! 144 frames a second; and a timed transition that runs a cubic-bezier curve
//! over a fixed time. Both ask for the next frame only while they move.
//! Reduced motion jumps everything to its end at once.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Id};

/// Reduced motion. Read once from the system at the start (see `read_system_setting`).
static REDUCED: AtomicBool = AtomicBool::new(false);

/// Whether transitions jump to their end at once.
pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Turns reduced motion on or off for the whole window.
pub fn set_reduced(on: bool) {
    REDUCED.store(on, Ordering::Relaxed);
}

/// Reads the system's reduced-motion setting once, at the start. KDE keeps it as
/// `AnimationDurationFactor=0` in the `[KDE]` group of `kdeglobals`. Other systems
/// are not read here, so motion stays on for them.
pub fn read_system_setting() {
    let text =
        dirs::config_dir().and_then(|dir| std::fs::read_to_string(dir.join("kdeglobals")).ok());
    set_reduced(text.is_some_and(|text| reduced_from_kdeglobals(&text)));
}

/// Whether the text of a `kdeglobals` file turns animations off.
pub fn reduced_from_kdeglobals(text: &str) -> bool {
    let mut in_kde_group = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(group) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            in_kde_group = group == "KDE";
        } else if in_kde_group
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "AnimationDurationFactor"
        {
            return value
                .trim()
                .parse::<f32>()
                .is_ok_and(|factor| factor == 0.0);
        }
    }
    false
}

/// A spring settles within this distance of its end...
const REST_POSITION: f32 = 0.01;
/// ...and this slow, in units per second.
const REST_SPEED: f32 = 0.01;

/// A CSS cubic bezier `(x1, y1, x2, y2)` with the ends at (0, 0) and (1, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve(pub [f32; 4]);

/// `ease`-like curve of the swipes and the second lines: `cubic-bezier(.2, .8, .2, 1)`.
pub const EASE: Curve = Curve([0.2, 0.8, 0.2, 1.0]);
/// The overshoot of a button coming back up: `cubic-bezier(.3, 1.5, .5, 1)`.
pub const POP: Curve = Curve([0.3, 1.5, 0.5, 1.0]);
/// Ease in and out, for the running lamp.
pub const EASE_IN_OUT: Curve = Curve([0.42, 0.0, 0.58, 1.0]);

impl Curve {
    /// The progress (may overshoot 1) at time fraction `t` of the curve.
    pub fn at(self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let [x1, y1, x2, y2] = self.0;
        let on_axis = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
        };
        // x(s) rises with s, so bisection finds the s where x(s) = t.
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..48 {
            let mid = (low + high) / 2.0;
            if on_axis(x1, x2, mid) < t {
                low = mid;
            } else {
                high = mid;
            }
        }
        on_axis(y1, y2, (low + high) / 2.0)
    }
}

/// The position and speed of a spring. `advance` moves it on to a time with
/// the exact solution of `y'' + 2 z w y' + w^2 y = 0`, where `y` is the
/// distance to the target, `z` the damping and `w = 2 pi / response`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    at: f64,
}

impl Spring {
    /// A spring resting at `x` at time `now`.
    pub fn resting(x: f32, now: f64) -> Self {
        Self { x, v: 0.0, at: now }
    }

    /// Moves to time `now` towards `to`. Starts from where it is and at the speed
    /// it has, so a new target in the middle of a move is simply a new `advance`.
    pub fn advance(&mut self, to: f32, damping: f32, response: f32, now: f64) {
        let dt = (now - self.at).max(0.0) as f32;
        self.at = now.max(self.at);
        if reduced() {
            self.x = to;
            self.v = 0.0;
            return;
        }
        let w = TAU / response;
        let (y, v) = oscillate(self.x - to, self.v, damping, w, dt);
        self.x = to + y;
        self.v = v;
        if (self.x - to).abs() < REST_POSITION && self.v.abs() < REST_SPEED {
            self.x = to;
            self.v = 0.0;
        }
    }

    /// True when the spring is at `to` and does not move.
    pub fn at_rest(&self, to: f32) -> bool {
        self.x == to && self.v == 0.0
    }
}

/// Distance and speed after `t` seconds of `y'' + 2 z w y' + w^2 y = 0`,
/// from distance `y0` and speed `v0`.
fn oscillate(y0: f32, v0: f32, zeta: f32, w: f32, t: f32) -> (f32, f32) {
    if zeta < 1.0 {
        let decay = (-zeta * w * t).exp();
        let damped = w * (1.0 - zeta * zeta).sqrt();
        let a = y0;
        let b = (v0 + zeta * w * y0) / damped;
        let (sin, cos) = (damped * t).sin_cos();
        let y = decay * (a * cos + b * sin);
        let v = decay * ((-zeta * w * a + damped * b) * cos + (-zeta * w * b - damped * a) * sin);
        (y, v)
    } else if zeta == 1.0 {
        let decay = (-w * t).exp();
        let b = v0 + w * y0;
        let y = decay * (y0 + b * t);
        let v = decay * (b - w * (y0 + b * t));
        (y, v)
    } else {
        let s = (zeta * zeta - 1.0).sqrt();
        let r1 = w * (-zeta + s);
        let r2 = w * (-zeta - s);
        let c1 = (v0 - r2 * y0) / (r1 - r2);
        let c2 = y0 - c1;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

/// A timed transition from one value to another along a curve. Changing the
/// target in the middle starts again from where the value is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    start: f64,
    secs: f32,
    curve: Curve,
}

impl Tween {
    /// A transition that is already at `value`.
    pub fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: 0.0,
            secs: 0.0,
            curve: EASE,
        }
    }

    /// The value at time `now`.
    pub fn value(&self, now: f64) -> f32 {
        if self.done(now) {
            return self.to;
        }
        let t = ((now - self.start) / self.secs as f64).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * self.curve.at(t)
    }

    /// Heads for `to` over `secs` seconds from the value at `now`. Asking for the
    /// target it already has changes nothing.
    pub fn aim(&mut self, to: f32, secs: f32, curve: Curve, now: f64) {
        if to == self.to {
            return;
        }
        *self = Self {
            from: self.value(now),
            to,
            start: now,
            secs,
            curve,
        };
    }

    /// True once the value has arrived (or at once in reduced motion).
    pub fn done(&self, now: f64) -> bool {
        reduced() || self.secs <= 0.0 || now >= self.start + self.secs as f64
    }
}

/// The current time of `ui`, in seconds.
fn clock(ui: &egui::Ui) -> f64 {
    ui.input(|i| i.time)
}

/// Eases a value kept under `id` towards `to`. `timing` gives the seconds and
/// the curve, from whether the value goes up (`true`) or down.
pub fn tween(ui: &egui::Ui, id: Id, to: f32, timing: impl FnOnce(bool) -> (f32, Curve)) -> f32 {
    let now = clock(ui);
    let ctx = ui.ctx();
    let mut state = ctx
        .data(|d| d.get_temp::<Tween>(id))
        .unwrap_or_else(|| Tween::at(to));
    let rising = to > state.value(now);
    let (secs, curve) = timing(rising);
    state.aim(to, secs, curve, now);
    let value = state.value(now);
    ctx.data_mut(|d| d.insert_temp(id, state));
    if !state.done(now) {
        ctx.request_repaint();
    }
    value
}

/// Moves a spring kept under `id` towards `to`. A spring that is new starts at `to`.
pub fn spring(ui: &egui::Ui, id: Id, to: f32, damping: f32, response: f32) -> f32 {
    let now = clock(ui);
    let ctx = ui.ctx();
    let mut state = ctx
        .data(|d| d.get_temp::<Spring>(id))
        .unwrap_or_else(|| Spring::resting(to, now));
    state.advance(to, damping, response, now);
    let at_rest = state.at_rest(to);
    ctx.data_mut(|d| d.insert_temp(id, state));
    if !at_rest {
        ctx.request_repaint();
    }
    state.x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a spring from `from` to `to` in steps of `frame` seconds, up to `until`.
    fn run(from: f32, to: f32, damping: f32, frame: f64, until: f64) -> Spring {
        let mut spring = Spring::resting(from, 0.0);
        let mut t = frame;
        while t <= until + 1e-9 {
            spring.advance(to, damping, 0.34, t);
            t += frame;
        }
        spring
    }

    #[test]
    fn kde_turns_motion_off_when_its_animation_factor_is_zero() {
        assert!(reduced_from_kdeglobals(
            "[General]\nColorScheme=Breeze\n\n[KDE]\nAnimationDurationFactor=0\n"
        ));
        assert!(reduced_from_kdeglobals(
            "[KDE]\nAnimationDurationFactor = 0.0\n"
        ));
    }

    #[test]
    fn motion_stays_on_for_any_other_factor_group_or_file() {
        assert!(!reduced_from_kdeglobals(
            "[KDE]\nAnimationDurationFactor=1\n"
        ));
        assert!(!reduced_from_kdeglobals(
            "[KDE]\nAnimationDurationFactor=fast\n"
        ));
        // The same key outside the [KDE] group does not count.
        assert!(!reduced_from_kdeglobals(
            "[General]\nAnimationDurationFactor=0\n"
        ));
        assert!(!reduced_from_kdeglobals("[KDE]\nSingleClick=true\n"));
        assert!(!reduced_from_kdeglobals(""));
    }

    #[test]
    fn spring_arrives_and_rests_exactly_at_its_target() {
        let spring = run(0.0, 100.0, 1.0, 1.0 / 60.0, 3.0);
        assert!(spring.at_rest(100.0), "{spring:?}");
    }

    #[test]
    fn spring_with_bounce_overshoots_then_arrives() {
        let mut spring = Spring::resting(0.0, 0.0);
        let mut most = f32::MIN;
        for step in 1..=300 {
            spring.advance(100.0, 0.6, 0.3, step as f64 / 120.0);
            most = most.max(spring.x);
        }
        assert!(most > 100.0, "no overshoot, most was {most}");
        assert!(spring.at_rest(100.0));
    }

    #[test]
    fn spring_gives_the_same_place_at_30_and_144_frames_a_second() {
        for damping in [1.0, 0.85, 0.6] {
            let slow = run(0.0, 100.0, damping, 1.0 / 30.0, 0.5);
            let fast = run(0.0, 100.0, damping, 1.0 / 144.0, 0.5);
            assert!(
                (slow.x - fast.x).abs() < 1e-3,
                "damping {damping}: {} against {}",
                slow.x,
                fast.x
            );
            assert!((slow.v - fast.v).abs() < 1e-2);
        }
    }

    #[test]
    fn a_new_target_starts_from_the_current_speed() {
        let mut once = Spring::resting(0.0, 0.0);
        once.advance(100.0, 1.0, 0.34, 0.2);
        let mut twice = once;
        // Advancing in two halves to the same time gives the same answer as one step.
        twice.advance(100.0, 1.0, 0.34, 0.1);
        twice.advance(100.0, 1.0, 0.34, 0.2);
        assert!((once.x - twice.x).abs() < 1e-3);
        assert!((once.v - twice.v).abs() < 1e-2);
    }

    #[test]
    fn spring_retargets_in_the_middle_of_a_move() {
        let mut spring = Spring::resting(0.0, 0.0);
        spring.advance(100.0, 1.0, 0.34, 0.1);
        let (x, v) = (spring.x, spring.v);
        // A new target at the same moment changes nothing yet.
        spring.advance(0.0, 1.0, 0.34, 0.1);
        assert_eq!((spring.x, spring.v), (x, v));
        // Later it has come back to the new target and rests there.
        spring.advance(0.0, 1.0, 0.34, 2.0);
        assert!(spring.at_rest(0.0), "{spring:?}");
    }

    #[test]
    fn critically_damped_and_overdamped_springs_also_arrive() {
        for damping in [1.0, 1.4] {
            let spring = run(10.0, -20.0, damping, 1.0 / 60.0, 4.0);
            assert!(spring.at_rest(-20.0), "damping {damping}: {spring:?}");
        }
    }

    #[test]
    fn curve_hits_its_ends_and_follows_css_ease() {
        assert_eq!(EASE.at(0.0), 0.0);
        assert_eq!(EASE.at(1.0), 1.0);
        // cubic-bezier(.2, .8, .2, 1) is nearly there at half the time (about 0.946).
        let half = EASE.at(0.5);
        assert!((half - 0.946).abs() < 0.01, "{half}");
        // The overshoot curve goes past 1 on its way.
        let most = (1..100)
            .map(|i| POP.at(i as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!(most > 1.0, "{most}");
    }

    #[test]
    fn tween_runs_its_time_and_stops() {
        let mut tween = Tween::at(0.0);
        tween.aim(10.0, 0.2, EASE, 1.0);
        assert_eq!(tween.value(1.0), 0.0);
        assert!(!tween.done(1.1));
        assert_eq!(tween.value(1.25), 10.0);
        assert!(tween.done(1.25));
    }

    #[test]
    fn tween_retargeted_mid_way_starts_from_where_it_is() {
        let mut tween = Tween::at(0.0);
        tween.aim(10.0, 1.0, EASE, 0.0);
        let here = tween.value(0.5);
        tween.aim(0.0, 1.0, EASE, 0.5);
        assert!((tween.value(0.5) - here).abs() < 1e-6);
        assert_eq!(tween.value(1.5), 0.0);
    }
}
