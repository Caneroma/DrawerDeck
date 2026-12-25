//! The colours the window's egui style and the older parts of the window take
//! from one palette, the Deck palette. Values are the same as the phone's
//! tokens (`web/public/css/tokens.css`).

use eframe::egui::Color32;

/// WCAG AA minimum for text and labels.
pub const MIN_TEXT_CONTRAST: f32 = 4.5;

const HAIRLINE_ALPHA: f32 = 0.10;
const HAIRLINE_STRONG_ALPHA: f32 = 0.20;

/// The palette. Hairlines and the outline are derived from `text`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub highest: Color32,
    pub well: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub primary_dim: Color32,
    pub on_primary: Color32,
    /// Body text between `text` and `muted`.
    pub secondary: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

/// The Deck palette, the only one the window has.
pub const DECK: Palette = Palette {
    background: Color32::from_rgb(0x0B, 0x0C, 0x0A),
    surface: Color32::from_rgb(0x15, 0x16, 0x13),
    raised: Color32::from_rgb(0x1C, 0x1D, 0x19),
    highest: Color32::from_rgb(0x26, 0x27, 0x21),
    well: Color32::from_rgb(0x0D, 0x0E, 0x0B),
    text: Color32::from_rgb(0xF3, 0xF1, 0xE8),
    muted: Color32::from_rgb(0xA3, 0xA5, 0x99),
    primary: Color32::from_rgb(0xDA, 0xFA, 0x9C),
    primary_dim: Color32::from_rgb(0xB8, 0xD6, 0x7E),
    on_primary: Color32::from_rgb(0x0B, 0x0C, 0x0A),
    secondary: Color32::from_rgb(0xD5, 0xD3, 0xC8),
    warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
    danger: Color32::from_rgb(0xF8, 0x71, 0x71),
};

impl Palette {
    /// Text at 10 percent: hairline separators.
    pub fn hairline(&self) -> Color32 {
        with_alpha(self.text, HAIRLINE_ALPHA)
    }

    /// Text at 20 percent: strong hairlines.
    pub fn hairline_strong(&self) -> Color32 {
        with_alpha(self.text, HAIRLINE_STRONG_ALPHA)
    }

    /// Text and icon colour for the accent. It is `primary` when that passes
    /// 4.5:1 on background, surface and raised. Otherwise it moves toward
    /// `text` in 5 percent steps until it does, and ends at `text`.
    pub fn accent_label(&self) -> Color32 {
        let fills = [self.background, self.surface, self.raised];
        for step in 0..=20 {
            let candidate = if step == 0 {
                self.primary
            } else {
                mix(self.primary, self.text, step as f32 / 20.0)
            };
            if fills
                .iter()
                .all(|fill| contrast_ratio(candidate, *fill) >= MIN_TEXT_CONTRAST)
            {
                return candidate;
            }
        }
        self.text
    }
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0).round() as u8)
}

/// Straight-line blend between two colours in sRGB; `t` is clamped to 0..=1.
pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

/// WCAG contrast ratio between two opaque colours, from 1 to 21.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn relative_luminance(color: Color32) -> f32 {
    fn linear(channel: u8) -> f32 {
        let c = f32::from(channel) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fills(palette: &Palette) -> [Color32; 3] {
        [palette.background, palette.surface, palette.raised]
    }

    fn assert_contrast(minimum: f32, foreground: Color32, background: Color32, label: &str) {
        let ratio = contrast_ratio(foreground, background);
        assert!(
            ratio >= minimum,
            "{label}: ratio {ratio:.2} is below {minimum}"
        );
    }

    #[test]
    fn deck_matches_the_phone_tokens_exactly() {
        assert_eq!(DECK.background, Color32::from_rgb(0x0B, 0x0C, 0x0A));
        assert_eq!(DECK.text, Color32::from_rgb(0xF3, 0xF1, 0xE8));
        assert_eq!(DECK.secondary, Color32::from_rgb(0xD5, 0xD3, 0xC8));
        assert_eq!(DECK.primary, Color32::from_rgb(0xDA, 0xFA, 0x9C));
        assert_eq!(DECK.accent_label(), DECK.primary);
    }

    #[test]
    fn contrast_ratio_matches_wcag_reference_points() {
        let black = Color32::BLACK;
        let white = Color32::WHITE;
        assert!((contrast_ratio(white, black) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(black, black) - 1.0).abs() < 0.01);
    }

    #[test]
    fn mix_returns_the_ends_and_clamps_the_fraction() {
        let ink = DECK.background;
        let lime = DECK.primary;
        assert_eq!(mix(ink, lime, 0.0), ink);
        assert_eq!(mix(ink, lime, 1.0), lime);
        assert_eq!(mix(ink, lime, -3.0), ink);
        assert_eq!(mix(ink, lime, 7.0), lime);
    }

    #[test]
    fn derived_tones_use_the_documented_alphas() {
        assert_eq!(DECK.hairline().a(), 26);
        assert_eq!(DECK.hairline_strong().a(), 51);
    }

    #[test]
    fn text_and_muted_read_on_every_fill() {
        for fill in fills(&DECK) {
            assert_contrast(MIN_TEXT_CONTRAST, DECK.text, fill, "text");
            assert_contrast(MIN_TEXT_CONTRAST, DECK.muted, fill, "muted");
        }
    }

    #[test]
    fn accent_label_reads_on_every_fill() {
        for fill in fills(&DECK) {
            assert_contrast(MIN_TEXT_CONTRAST, DECK.accent_label(), fill, "accent label");
        }
    }

    #[test]
    fn danger_and_warning_read_on_the_surface() {
        assert_contrast(MIN_TEXT_CONTRAST, DECK.danger, DECK.surface, "danger");
        assert_contrast(MIN_TEXT_CONTRAST, DECK.warning, DECK.surface, "warning");
    }

    #[test]
    fn on_primary_reads_on_primary() {
        assert_contrast(
            MIN_TEXT_CONTRAST,
            DECK.on_primary,
            DECK.primary,
            "on primary",
        );
    }
}
