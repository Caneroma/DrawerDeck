//! The ten colour themes, the same ids, names and values as the phone app.
//!
//! `android/app/src/main/java/com/rijhan/deck/ui/theme/Palettes.kt` is the
//! source of truth. The values below are copied from it, and the drift test at
//! the bottom of this file parses that Kotlin source and fails on any mismatch.
//! The accent label rule and the contrast measure match the Kotlin code too.

use eframe::egui::Color32;

/// Theme used when the settings file names no known theme.
pub const DEFAULT_ID: &str = "deck";

/// WCAG AA minimum for text and labels.
pub const MIN_TEXT_CONTRAST: f32 = 4.5;

const PRESSED_MIX: f32 = 0.06;
const ACCENT_HOVER_MIX: f32 = 0.15;
const HAIRLINE_ALPHA: f32 = 0.10;
const HAIRLINE_STRONG_ALPHA: f32 = 0.20;

/// One colour theme. Hairlines and the outline are derived from `text`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub id: &'static str,
    pub name: &'static str,
    pub background: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub highest: Color32,
    pub well: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub primary: Color32,
    pub primary_dim: Color32,
    pub on_primary: Color32,
    /// Body text between `text` and `muted`.
    pub secondary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    /// Alpha of the outline, as a fraction of `text`.
    pub outline_alpha: f32,
}

/// The built-in themes in picker order. Ids are stored in settings and must not change.
pub static ALL: [Palette; 10] = [
    Palette {
        id: "deck",
        name: "Deck",
        background: Color32::from_rgb(0x0B, 0x0C, 0x0A),
        surface: Color32::from_rgb(0x15, 0x16, 0x13),
        raised: Color32::from_rgb(0x1C, 0x1D, 0x19),
        highest: Color32::from_rgb(0x26, 0x27, 0x21),
        well: Color32::from_rgb(0x0D, 0x0E, 0x0B),
        text: Color32::from_rgb(0xF3, 0xF1, 0xE8),
        muted: Color32::from_rgb(0xA3, 0xA5, 0x99),
        faint: Color32::from_rgb(0x8A, 0x8C, 0x80),
        primary: Color32::from_rgb(0xDA, 0xFA, 0x9C),
        primary_dim: Color32::from_rgb(0xB8, 0xD6, 0x7E),
        on_primary: Color32::from_rgb(0x0B, 0x0C, 0x0A),
        secondary: Color32::from_rgb(0xD5, 0xD3, 0xC8),
        success: Color32::from_rgb(0x4A, 0xDE, 0x80),
        warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
        info: Color32::from_rgb(0x60, 0xA5, 0xFA),
        outline_alpha: 0.40_f32,
    },
    Palette {
        id: "github-dark",
        name: "GitHub Dark",
        background: Color32::from_rgb(0x0D, 0x11, 0x17),
        surface: Color32::from_rgb(0x16, 0x1B, 0x22),
        raised: Color32::from_rgb(0x21, 0x26, 0x2D),
        highest: Color32::from_rgb(0x30, 0x36, 0x3D),
        well: Color32::from_rgb(0x01, 0x04, 0x09),
        text: Color32::from_rgb(0xE6, 0xED, 0xF3),
        muted: Color32::from_rgb(0x8B, 0x94, 0x9E),
        faint: Color32::from_rgb(0x85, 0x8D, 0x97),
        primary: Color32::from_rgb(0x58, 0xA6, 0xFF),
        primary_dim: Color32::from_rgb(0x38, 0x8B, 0xFD),
        on_primary: Color32::from_rgb(0x0D, 0x11, 0x17),
        secondary: Color32::from_rgb(0xB9, 0xC1, 0xC9),
        success: Color32::from_rgb(0x3F, 0xB9, 0x50),
        warning: Color32::from_rgb(0xD2, 0x99, 0x22),
        danger: Color32::from_rgb(0xF8, 0x51, 0x49),
        info: Color32::from_rgb(0x79, 0xC0, 0xFF),
        outline_alpha: 0.40_f32,
    },
    Palette {
        id: "github-dimmed",
        name: "GitHub Dark Dimmed",
        background: Color32::from_rgb(0x22, 0x27, 0x2E),
        surface: Color32::from_rgb(0x2C, 0x32, 0x3A),
        raised: Color32::from_rgb(0x37, 0x3E, 0x47),
        highest: Color32::from_rgb(0x43, 0x4A, 0x54),
        well: Color32::from_rgb(0x1C, 0x21, 0x28),
        text: Color32::from_rgb(0xAD, 0xBA, 0xC7),
        muted: Color32::from_rgb(0x9C, 0xA9, 0xB6),
        faint: Color32::from_rgb(0x9C, 0xA9, 0xB6),
        primary: Color32::from_rgb(0x53, 0x9B, 0xF5),
        primary_dim: Color32::from_rgb(0x41, 0x84, 0xE4),
        on_primary: Color32::from_rgb(0x22, 0x27, 0x2E),
        secondary: Color32::from_rgb(0xA5, 0xB2, 0xBF),
        success: Color32::from_rgb(0x59, 0xAC, 0x5C),
        warning: Color32::from_rgb(0xC6, 0x90, 0x26),
        danger: Color32::from_rgb(0xEE, 0x8D, 0x88),
        info: Color32::from_rgb(0x6C, 0xB6, 0xFF),
        outline_alpha: 0.60_f32,
    },
    Palette {
        id: "catppuccin-mocha",
        name: "Catppuccin Mocha",
        background: Color32::from_rgb(0x1E, 0x1E, 0x2E),
        surface: Color32::from_rgb(0x23, 0x23, 0x34),
        raised: Color32::from_rgb(0x31, 0x32, 0x44),
        highest: Color32::from_rgb(0x45, 0x47, 0x5A),
        well: Color32::from_rgb(0x18, 0x18, 0x25),
        text: Color32::from_rgb(0xCD, 0xD6, 0xF4),
        muted: Color32::from_rgb(0xA6, 0xAD, 0xC8),
        faint: Color32::from_rgb(0x94, 0x9A, 0xB4),
        primary: Color32::from_rgb(0xCB, 0xA6, 0xF7),
        primary_dim: Color32::from_rgb(0xB4, 0x8E, 0xF0),
        on_primary: Color32::from_rgb(0x1E, 0x1E, 0x2E),
        secondary: Color32::from_rgb(0xBA, 0xC2, 0xDE),
        success: Color32::from_rgb(0xA6, 0xE3, 0xA1),
        warning: Color32::from_rgb(0xF9, 0xE2, 0xAF),
        danger: Color32::from_rgb(0xF3, 0x8B, 0xA8),
        info: Color32::from_rgb(0x89, 0xB4, 0xFA),
        outline_alpha: 0.45_f32,
    },
    Palette {
        id: "dracula",
        name: "Dracula",
        background: Color32::from_rgb(0x28, 0x2A, 0x36),
        surface: Color32::from_rgb(0x30, 0x32, 0x3F),
        raised: Color32::from_rgb(0x44, 0x47, 0x5A),
        highest: Color32::from_rgb(0x56, 0x5B, 0x70),
        well: Color32::from_rgb(0x21, 0x22, 0x2C),
        text: Color32::from_rgb(0xF8, 0xF8, 0xF2),
        muted: Color32::from_rgb(0xAE, 0xB6, 0xCC),
        faint: Color32::from_rgb(0xAE, 0xB6, 0xCC),
        primary: Color32::from_rgb(0xBD, 0x93, 0xF9),
        primary_dim: Color32::from_rgb(0xA7, 0x7E, 0xE6),
        on_primary: Color32::from_rgb(0x28, 0x2A, 0x36),
        secondary: Color32::from_rgb(0xD3, 0xD7, 0xDF),
        success: Color32::from_rgb(0x50, 0xFA, 0x7B),
        warning: Color32::from_rgb(0xF1, 0xFA, 0x8C),
        danger: Color32::from_rgb(0xFF, 0x9B, 0x9B),
        info: Color32::from_rgb(0x8B, 0xE9, 0xFD),
        outline_alpha: 0.44_f32,
    },
    Palette {
        id: "nord",
        name: "Nord",
        background: Color32::from_rgb(0x2E, 0x34, 0x40),
        surface: Color32::from_rgb(0x3B, 0x42, 0x52),
        raised: Color32::from_rgb(0x43, 0x4C, 0x5E),
        highest: Color32::from_rgb(0x4C, 0x56, 0x6A),
        well: Color32::from_rgb(0x27, 0x2C, 0x36),
        text: Color32::from_rgb(0xEC, 0xEF, 0xF4),
        muted: Color32::from_rgb(0xD8, 0xDE, 0xE9),
        faint: Color32::from_rgb(0xB4, 0xBC, 0xC9),
        primary: Color32::from_rgb(0x88, 0xC0, 0xD0),
        primary_dim: Color32::from_rgb(0x81, 0xA1, 0xC1),
        on_primary: Color32::from_rgb(0x2E, 0x34, 0x40),
        secondary: Color32::from_rgb(0xE2, 0xE7, 0xEF),
        success: Color32::from_rgb(0xA3, 0xBE, 0x8C),
        warning: Color32::from_rgb(0xEB, 0xCB, 0x8B),
        danger: Color32::from_rgb(0xDF, 0xB0, 0xB4),
        info: Color32::from_rgb(0x9A, 0xB0, 0xCB),
        outline_alpha: 0.48_f32,
    },
    Palette {
        id: "tokyo-night",
        name: "Tokyo Night",
        background: Color32::from_rgb(0x1A, 0x1B, 0x26),
        surface: Color32::from_rgb(0x1F, 0x23, 0x35),
        raised: Color32::from_rgb(0x29, 0x2E, 0x42),
        highest: Color32::from_rgb(0x3B, 0x42, 0x61),
        well: Color32::from_rgb(0x16, 0x16, 0x1E),
        text: Color32::from_rgb(0xC0, 0xCA, 0xF5),
        muted: Color32::from_rgb(0xA9, 0xB1, 0xD6),
        faint: Color32::from_rgb(0x8B, 0x94, 0xBC),
        primary: Color32::from_rgb(0x7A, 0xA2, 0xF7),
        primary_dim: Color32::from_rgb(0x61, 0x83, 0xBB),
        on_primary: Color32::from_rgb(0x1A, 0x1B, 0x26),
        secondary: Color32::from_rgb(0xB5, 0xBE, 0xE6),
        success: Color32::from_rgb(0x9E, 0xCE, 0x6A),
        warning: Color32::from_rgb(0xE0, 0xAF, 0x68),
        danger: Color32::from_rgb(0xF7, 0x76, 0x8E),
        info: Color32::from_rgb(0x7D, 0xCF, 0xFF),
        outline_alpha: 0.48_f32,
    },
    Palette {
        id: "gruvbox-dark",
        name: "Gruvbox Dark",
        background: Color32::from_rgb(0x28, 0x28, 0x28),
        surface: Color32::from_rgb(0x32, 0x30, 0x2F),
        raised: Color32::from_rgb(0x3C, 0x38, 0x36),
        highest: Color32::from_rgb(0x50, 0x49, 0x45),
        well: Color32::from_rgb(0x1D, 0x20, 0x21),
        text: Color32::from_rgb(0xEB, 0xDB, 0xB2),
        muted: Color32::from_rgb(0xAF, 0xA0, 0x89),
        faint: Color32::from_rgb(0xAF, 0xA0, 0x88),
        primary: Color32::from_rgb(0xFA, 0xBD, 0x2F),
        primary_dim: Color32::from_rgb(0xD7, 0x99, 0x21),
        on_primary: Color32::from_rgb(0x28, 0x28, 0x28),
        secondary: Color32::from_rgb(0xCD, 0xBE, 0x9E),
        success: Color32::from_rgb(0xB8, 0xBB, 0x26),
        warning: Color32::from_rgb(0xFE, 0x80, 0x19),
        danger: Color32::from_rgb(0xFC, 0x7C, 0x6D),
        info: Color32::from_rgb(0x83, 0xA5, 0x98),
        outline_alpha: 0.45_f32,
    },
    Palette {
        id: "rose-pine",
        name: "Rosé Pine",
        background: Color32::from_rgb(0x19, 0x17, 0x24),
        surface: Color32::from_rgb(0x1F, 0x1D, 0x2E),
        raised: Color32::from_rgb(0x26, 0x23, 0x3A),
        highest: Color32::from_rgb(0x39, 0x35, 0x52),
        well: Color32::from_rgb(0x16, 0x14, 0x1F),
        text: Color32::from_rgb(0xE0, 0xDE, 0xF4),
        muted: Color32::from_rgb(0x90, 0x8C, 0xAA),
        faint: Color32::from_rgb(0x8D, 0x89, 0xA4),
        primary: Color32::from_rgb(0xC4, 0xA7, 0xE7),
        primary_dim: Color32::from_rgb(0xA7, 0x8B, 0xD0),
        on_primary: Color32::from_rgb(0x19, 0x17, 0x24),
        secondary: Color32::from_rgb(0xB8, 0xB5, 0xCF),
        success: Color32::from_rgb(0x9C, 0xCF, 0xD8),
        warning: Color32::from_rgb(0xF6, 0xC1, 0x77),
        danger: Color32::from_rgb(0xEB, 0x6F, 0x92),
        info: Color32::from_rgb(0x3C, 0x8F, 0xB0),
        outline_alpha: 0.40_f32,
    },
    Palette {
        id: "one-dark",
        name: "One Dark",
        background: Color32::from_rgb(0x21, 0x25, 0x2B),
        surface: Color32::from_rgb(0x28, 0x2C, 0x34),
        raised: Color32::from_rgb(0x2C, 0x31, 0x3A),
        highest: Color32::from_rgb(0x3E, 0x44, 0x51),
        well: Color32::from_rgb(0x1B, 0x1F, 0x23),
        text: Color32::from_rgb(0xAB, 0xB2, 0xBF),
        muted: Color32::from_rgb(0x91, 0x98, 0xA6),
        faint: Color32::from_rgb(0x91, 0x98, 0xA5),
        primary: Color32::from_rgb(0x61, 0xAF, 0xEF),
        primary_dim: Color32::from_rgb(0x52, 0x8B, 0xCB),
        on_primary: Color32::from_rgb(0x21, 0x25, 0x2B),
        secondary: Color32::from_rgb(0x9E, 0xA5, 0xB3),
        success: Color32::from_rgb(0x98, 0xC3, 0x79),
        warning: Color32::from_rgb(0xE5, 0xC0, 0x7B),
        danger: Color32::from_rgb(0xE3, 0x79, 0x81),
        info: Color32::from_rgb(0x56, 0xB6, 0xC2),
        outline_alpha: 0.58_f32,
    },
];

/// The palette with `id`, or the Deck palette when the id is unknown.
pub fn by_id(id: &str) -> &'static Palette {
    ALL.iter()
        .find(|palette| palette.id == id)
        .unwrap_or(&ALL[0])
}

impl Palette {
    /// Text at 10 percent: hairline separators.
    pub fn hairline(&self) -> Color32 {
        with_alpha(self.text, HAIRLINE_ALPHA)
    }

    /// Text at 20 percent: strong hairlines.
    pub fn hairline_strong(&self) -> Color32 {
        with_alpha(self.text, HAIRLINE_STRONG_ALPHA)
    }

    /// Text at `outline_alpha`: the outline of low emphasis actions.
    pub fn outline(&self) -> Color32 {
        with_alpha(self.text, self.outline_alpha)
    }

    /// Quiet button fill while pressed: `highest`, one step toward `text`.
    pub fn pressed_fill(&self) -> Color32 {
        mix(self.highest, self.text, PRESSED_MIX)
    }

    /// Accent fill while hovered: `primary`, one step toward `text`.
    pub fn accent_hover(&self) -> Color32 {
        mix(self.primary, self.text, ACCENT_HOVER_MIX)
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

    const KOTLIN: &str =
        include_str!("../../../android/app/src/main/java/com/rijhan/deck/ui/theme/Palettes.kt");

    /// Text of the `val <name> = DeckPalette(` block, up to its closing parenthesis.
    fn kotlin_block<'a>(source: &'a str, val_name: &str) -> &'a str {
        let header = format!("val {val_name} = DeckPalette(");
        let start = source
            .find(&header)
            .unwrap_or_else(|| panic!("{header} not found in Palettes.kt"));
        let rest = &source[start..];
        let end = rest
            .find("\n    )")
            .unwrap_or_else(|| panic!("{header} has no closing parenthesis"));
        &rest[..end]
    }

    /// The right-hand side of `field = ...` on its own line in a block.
    fn kotlin_value<'a>(block: &'a str, field: &str) -> Option<&'a str> {
        block.lines().map(str::trim).find_map(|line| {
            line.strip_prefix(field)
                .and_then(|rest| rest.strip_prefix(" = "))
                .map(|value| value.trim_end_matches(','))
        })
    }

    fn kotlin_colour(block: &str, field: &str) -> Option<Color32> {
        let value = kotlin_value(block, field)?;
        let hex = value.strip_prefix("Color(0x")?.strip_suffix(')')?;
        assert_eq!(hex.len(), 8, "{field} must be an ARGB literal");
        assert_eq!(&hex[..2], "FF", "{field} must be opaque");
        let channel = |range: std::ops::Range<usize>| {
            u8::from_str_radix(&hex[range], 16).expect("hex channel")
        };
        Some(Color32::from_rgb(
            channel(2..4),
            channel(4..6),
            channel(6..8),
        ))
    }

    fn kotlin_string(block: &str, field: &str) -> String {
        let value = kotlin_value(block, field).unwrap_or_else(|| panic!("{field} missing"));
        value.trim_matches('"').to_string()
    }

    /// Names in `val all: List<DeckPalette> = listOf(...)`, in picker order.
    fn kotlin_picker_order(source: &str) -> Vec<String> {
        let start = source
            .find("val all: List<DeckPalette> = listOf(")
            .expect("picker list");
        let rest = &source[start..];
        let body = &rest[rest.find('(').expect("opening parenthesis") + 1..];
        let body = &body[..body.find(')').expect("closing parenthesis")];
        body.split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn ids_and_names_match_the_kotlin_picker_order() {
        let order = kotlin_picker_order(KOTLIN);
        assert_eq!(order.len(), ALL.len());
        for (index, palette) in ALL.iter().enumerate() {
            let block = kotlin_block(KOTLIN, &order[index]);
            assert_eq!(
                kotlin_string(block, "id"),
                palette.id,
                "id at index {index}"
            );
            assert_eq!(
                kotlin_string(block, "name"),
                palette.name,
                "name of {}",
                palette.id
            );
        }
    }

    #[test]
    fn colours_and_outline_alpha_match_the_kotlin_values() {
        let order = kotlin_picker_order(KOTLIN);
        for (index, palette) in ALL.iter().enumerate() {
            let block = kotlin_block(KOTLIN, &order[index]);
            let pairs = [
                ("background", palette.background),
                ("surface", palette.surface),
                ("raised", palette.raised),
                ("highest", palette.highest),
                ("well", palette.well),
                ("text", palette.text),
                ("muted", palette.muted),
                ("faint", palette.faint),
                ("primary", palette.primary),
                ("primaryDim", palette.primary_dim),
                ("onPrimary", palette.on_primary),
                ("success", palette.success),
                ("warning", palette.warning),
                ("danger", palette.danger),
                ("info", palette.info),
            ];
            for (field, value) in pairs {
                let expected = kotlin_colour(block, field)
                    .unwrap_or_else(|| panic!("{}: {field} missing in Kotlin", palette.id));
                assert_eq!(value, expected, "{}: {field}", palette.id);
            }
            let secondary = kotlin_colour(block, "secondary").unwrap_or_else(|| {
                // Kotlin default: lerp(text, muted, 0.5).
                let from = kotlin_colour(block, "text").expect("text");
                let to = kotlin_colour(block, "muted").expect("muted");
                mix(from, to, 0.5)
            });
            assert_eq!(palette.secondary, secondary, "{}: secondary", palette.id);

            let alpha = kotlin_value(block, "outlineAlpha")
                .map(|value| value.trim_end_matches('f').parse::<f32>().expect("alpha"))
                .unwrap_or(0.40);
            assert!(
                (palette.outline_alpha - alpha).abs() < 1e-6,
                "{}: outline alpha",
                palette.id
            );
        }
    }

    #[test]
    fn ids_are_unique_and_known_ids_resolve() {
        let mut ids: Vec<&str> = ALL.iter().map(|palette| palette.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        assert_eq!(by_id("nord").id, "nord");
        assert_eq!(by_id("rose-pine").name, "Rosé Pine");
    }

    #[test]
    fn unknown_ids_fall_back_to_deck() {
        assert_eq!(by_id(DEFAULT_ID).id, "deck");
        assert_eq!(by_id("missing").id, "deck");
        assert_eq!(by_id("").id, "deck");
        assert_eq!(by_id("Nord").id, "deck");
    }

    #[test]
    fn names_fit_one_picker_row() {
        for palette in &ALL {
            assert!(palette.name.chars().count() <= 22, "{}", palette.name);
        }
    }

    #[test]
    fn every_theme_is_dark() {
        for palette in &ALL {
            assert!(
                relative_luminance(palette.text) > relative_luminance(palette.background),
                "{}",
                palette.id
            );
        }
    }

    #[test]
    fn derived_tones_use_the_documented_alphas() {
        for palette in &ALL {
            assert_eq!(palette.hairline().a(), 26, "{} hairline", palette.id);
            assert_eq!(palette.hairline_strong().a(), 51, "{} strong", palette.id);
            let expected = (palette.outline_alpha * 255.0).round() as u8;
            assert_eq!(palette.outline().a(), expected, "{} outline", palette.id);
            assert!(palette.outline_alpha >= 0.40, "{} outline", palette.id);
        }
    }

    #[test]
    fn deck_matches_the_phone_tokens_exactly() {
        let deck = by_id("deck");
        assert_eq!(deck.background, Color32::from_rgb(0x0B, 0x0C, 0x0A));
        assert_eq!(deck.text, Color32::from_rgb(0xF3, 0xF1, 0xE8));
        assert_eq!(deck.secondary, Color32::from_rgb(0xD5, 0xD3, 0xC8));
        assert_eq!(deck.primary, Color32::from_rgb(0xDA, 0xFA, 0x9C));
        assert_eq!(deck.accent_label(), deck.primary);
    }

    #[test]
    fn contrast_ratio_matches_wcag_reference_points() {
        let black = Color32::BLACK;
        let white = Color32::WHITE;
        assert!((contrast_ratio(white, black) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(black, black) - 1.0).abs() < 0.01);
    }

    #[test]
    fn mix_returns_the_ends_and_a_midpoint() {
        let ink = Color32::from_rgb(0x0B, 0x0C, 0x0A);
        let lime = Color32::from_rgb(0xDA, 0xFA, 0x9C);
        assert_eq!(mix(ink, lime, 0.0), ink);
        assert_eq!(mix(ink, lime, 1.0), lime);
        assert_eq!(
            mix(Color32::BLACK, Color32::WHITE, 0.5),
            Color32::from_rgb(128, 128, 128)
        );
        assert_eq!(mix(ink, lime, 7.0), lime);
    }

    fn fills(palette: &Palette) -> [(&'static str, Color32); 3] {
        [
            ("background", palette.background),
            ("surface", palette.surface),
            ("raised", palette.raised),
        ]
    }

    fn assert_contrast(minimum: f32, foreground: Color32, background: Color32, label: &str) {
        let ratio = contrast_ratio(foreground, background);
        assert!(
            ratio >= minimum,
            "{label}: ratio {ratio:.2} is below {minimum}"
        );
    }

    #[test]
    fn text_muted_and_faint_read_on_background_surface_and_raised() {
        for palette in &ALL {
            for text in [palette.text, palette.muted, palette.faint] {
                for (name, fill) in fills(palette) {
                    assert_contrast(
                        MIN_TEXT_CONTRAST,
                        text,
                        fill,
                        &format!("{} text on {name}", palette.id),
                    );
                }
            }
        }
    }

    #[test]
    fn accent_label_reads_on_background_surface_and_raised() {
        for palette in &ALL {
            for (name, fill) in fills(palette) {
                assert_contrast(
                    MIN_TEXT_CONTRAST,
                    palette.accent_label(),
                    fill,
                    &format!("{} accent label on {name}", palette.id),
                );
            }
        }
    }

    #[test]
    fn accent_label_is_the_primary_when_the_primary_already_passes() {
        for palette in &ALL {
            let passes = fills(palette)
                .iter()
                .all(|(_, fill)| contrast_ratio(palette.primary, *fill) >= MIN_TEXT_CONTRAST);
            if passes {
                assert_eq!(palette.accent_label(), palette.primary, "{}", palette.id);
            }
        }
    }

    #[test]
    fn on_primary_reads_on_primary() {
        for palette in &ALL {
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.on_primary,
                palette.primary,
                &format!("{} on-accent on accent", palette.id),
            );
        }
    }

    #[test]
    fn semantic_tones_read_on_surface() {
        for palette in &ALL {
            for (name, tone) in [
                ("success", palette.success),
                ("warning", palette.warning),
                ("danger", palette.danger),
                ("info", palette.info),
            ] {
                assert_contrast(
                    MIN_TEXT_CONTRAST,
                    tone,
                    palette.surface,
                    &format!("{} {name} on surface", palette.id),
                );
            }
        }
    }

    #[test]
    fn danger_labels_read_on_raised_and_neutral_labels_read_on_the_pressed_fill() {
        for palette in &ALL {
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.danger,
                palette.raised,
                &format!("{} danger label on raised", palette.id),
            );
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.text,
                palette.highest,
                &format!("{} neutral label on highest", palette.id),
            );
        }
    }

    #[test]
    fn text_reads_on_the_row_well_and_the_hover_fill() {
        // Rows sit on the well; hovered controls use the highest fill and switch to
        // full text, so only the muted description needs the well.
        for palette in &ALL {
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.muted,
                palette.well,
                &format!("{} muted text on well", palette.id),
            );
            for (name, fill) in [("well", palette.well), ("highest", palette.highest)] {
                assert_contrast(
                    MIN_TEXT_CONTRAST,
                    palette.text,
                    fill,
                    &format!("{} text on {name}", palette.id),
                );
            }
        }
    }

    #[test]
    fn outline_reaches_non_text_contrast_on_background_surface_and_raised() {
        for palette in &ALL {
            for (name, fill) in fills(palette) {
                let outline = mix_over(palette.outline(), fill);
                assert_contrast(
                    3.0,
                    outline,
                    fill,
                    &format!("{} outline on {name}", palette.id),
                );
            }
        }
    }

    #[test]
    fn quiet_labels_read_on_raised_and_highest_in_every_palette() {
        for palette in &ALL {
            for (name, fill) in [("raised", palette.raised), ("highest", palette.highest)] {
                assert_contrast(
                    MIN_TEXT_CONTRAST,
                    palette.text,
                    fill,
                    &format!("{} quiet label on {name}", palette.id),
                );
            }
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.danger,
                palette.raised,
                &format!("{} danger quiet label on raised", palette.id),
            );
        }
    }

    #[test]
    fn on_accent_reads_on_the_accent_hover_fill() {
        for palette in &ALL {
            assert_contrast(
                MIN_TEXT_CONTRAST,
                palette.on_primary,
                palette.accent_hover(),
                &format!("{} on-accent on accent hover", palette.id),
            );
        }
    }

    #[test]
    fn highest_is_distinguishable_from_raised() {
        for palette in &ALL {
            let ratio = contrast_ratio(palette.highest, palette.raised);
            assert!(ratio >= 1.1, "{}: highest on raised {ratio:.2}", palette.id);
        }
    }

    /// `over` composited onto an opaque `fill`, giving an opaque colour.
    fn mix_over(over: Color32, fill: Color32) -> Color32 {
        let [r, g, b, a] = over.to_srgba_unmultiplied();
        let alpha = f32::from(a) / 255.0;
        let blend = |top: u8, bottom: u8| {
            (f32::from(top) * alpha + f32::from(bottom) * (1.0 - alpha)).round() as u8
        };
        Color32::from_rgb(blend(r, fill.r()), blend(g, fill.g()), blend(b, fill.b()))
    }
}
