//! Pacing of the key presses of a blind wheel: at most one press every 25 ms, which
//! is 40 in any second, and the steps still waiting are dropped when the wheel
//! has had no request for 300 ms. Pure, so that it is tested with a clock.

use std::time::Duration;

use tokio::time::Instant;

/// The least time between two presses: 40 a second.
pub const PRESS_GAP: Duration = Duration::from_millis(25);
/// The most steps that wait for a press, in either direction.
pub const MAX_PENDING: i32 = 40;
/// The most steps one request may ask for.
pub const MAX_STEPS: i32 = 20;
/// Without a request for this long, the steps still waiting are dropped.
pub const LIFTED_AFTER: Duration = Duration::from_millis(300);

/// The steps of one blind wheel that still wait for a press, and when it was last turned.
#[derive(Debug, Default)]
pub struct Turns {
    /// Net steps waiting: positive presses the right chord, negative the left.
    pub pending: i32,
    pub last_request: Option<Instant>,
    pub last_press: Option<Instant>,
    pub running: bool,
}

impl Turns {
    /// Records a request of `steps` (clamped to 20 either way) at `now`.
    pub fn request(&mut self, steps: i32, now: Instant) {
        self.last_request = Some(now);
        let steps = steps.clamp(-MAX_STEPS, MAX_STEPS);
        self.pending = (self.pending + steps).clamp(-MAX_PENDING, MAX_PENDING);
    }

    /// Drops the waiting steps when the wheel has been let go for too long.
    pub fn drop_if_lifted(&mut self, now: Instant) {
        let lifted = self
            .last_request
            .is_none_or(|at| now.saturating_duration_since(at) > LIFTED_AFTER);
        if lifted {
            self.pending = 0;
        }
    }

    /// When the next press may happen: at once, or one gap after the last one.
    pub fn next_press_at(&self, now: Instant) -> Instant {
        match self.last_press {
            Some(last) => (last + PRESS_GAP).max(now),
            None => now,
        }
    }

    /// Takes one step: returns true for right, false for left, and records the press.
    pub fn take_step(&mut self, at: Instant) -> bool {
        let right = self.pending > 0;
        self.pending -= if right { 1 } else { -1 };
        self.last_press = Some(at);
        right
    }
}
