//! Scrolling feel for the window: how far one mouse-wheel notch moves and how
//! quickly programmatic scrolls glide. egui reads both from its context, so
//! `apply` runs once at start-up. There is no setting for these values.

use eframe::egui::{self, Rangef, style::ScrollAnimation};

/// Points one wheel notch moves. egui multiplies a notch (one "line") by this.
/// egui's default is 40, which made a notch feel like a nudge.
pub const LINE_SCROLL_SPEED: f32 = 120.0;
/// Speed of animated scrolls, such as jumping to a focused row.
pub const SCROLL_POINTS_PER_SECOND: f32 = 2400.0;
/// Shortest and longest time an animated scroll may take, in seconds.
pub const SCROLL_DURATION_SECS: (f32, f32) = (0.06, 0.22);

/// Scroll animation used by every scroll area in the window.
pub fn scroll_animation() -> ScrollAnimation {
    ScrollAnimation::new(
        SCROLL_POINTS_PER_SECOND,
        Rangef::new(SCROLL_DURATION_SECS.0, SCROLL_DURATION_SECS.1),
    )
}

/// Writes the wheel speed and scroll animation into the context.
pub fn apply(ctx: &egui::Context) {
    ctx.options_mut(|options| options.input_options.line_scroll_speed = LINE_SCROLL_SPEED);
    ctx.all_styles_mut(|style| style.scroll_animation = scroll_animation());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wheel_notch_moves_about_120_points() {
        // A notch arrives as one line, so the line speed is the distance per notch.
        assert_eq!(LINE_SCROLL_SPEED, 120.0);
        let egui_default = egui::InputOptions::default().line_scroll_speed;
        assert!(LINE_SCROLL_SPEED > egui_default * 2.5);
    }

    #[test]
    fn animated_scrolls_are_faster_than_egui_defaults() {
        let default = egui::style::ScrollAnimation::default();
        assert!(SCROLL_POINTS_PER_SECOND > default.points_per_second);
        let animation = scroll_animation();
        assert_eq!(animation.points_per_second, SCROLL_POINTS_PER_SECOND);
        assert_eq!(animation.duration.min, SCROLL_DURATION_SECS.0);
        assert_eq!(animation.duration.max, SCROLL_DURATION_SECS.1);
        assert!(animation.duration.min < animation.duration.max);
    }

    #[test]
    fn apply_writes_the_values_into_a_context() {
        let ctx = egui::Context::default();
        apply(&ctx);
        assert_eq!(
            ctx.options(|options| options.input_options.line_scroll_speed),
            LINE_SCROLL_SPEED
        );
        assert_eq!(
            ctx.global_style().scroll_animation.points_per_second,
            SCROLL_POINTS_PER_SECOND
        );
    }
}
