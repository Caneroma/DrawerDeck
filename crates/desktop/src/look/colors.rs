//! The colours of the PC window. Every value is
//! written out once here; the parts take them from this file and never type a
//! hex value of their own.

use eframe::egui::Color32;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Behind everything, the tab bar and the browser's own bar.
pub const GROUND: Color32 = rgb(0x101828);
/// Sunk under buttons, readings, slots, fields, the side menu and the title bar.
pub const TRAY: Color32 = rgb(0x0B1120);
/// Music bar, PC editor and cards, the chosen menu entry, the pressed tab.
pub const PANEL: Color32 = rgb(0x172136);
/// Thin lines between rows.
pub const LINE: Color32 = rgb(0x25324C);
/// Text, the focus ring and the outline of the chosen button.
pub const TEXT: Color32 = rgb(0xEEF2FA);
/// Second-rank text and unchosen tabs.
pub const SOFT: Color32 = rgb(0xA3B0CB);
/// Text and pictures on bright surfaces.
pub const INK: Color32 = rgb(0x0B1120);
/// A lamp that is on.
pub const LAMP: Color32 = rgb(0xFF3B2F);
/// A lamp that is off.
pub const LAMP_OFF: Color32 = rgb(0x43303A);
/// Moving lamp, loud microphone, amber boxes.
pub const RUNNING: Color32 = rgb(0xFFC34D);
/// Green lamp and the microphone level.
pub const DONE: Color32 = rgb(0x5BE3A5);
/// Words and picture on a failed (white) button.
pub const FAILED: Color32 = rgb(0xB3190F);
/// Behind selected text in every field: the blue `#74A8FF` at 35%.
pub const SELECTION: Color32 = Color32::from_rgba_unmultiplied_const(0x74, 0xA8, 0xFF, 89);
/// The small dot that says the phone is connected.
pub const CONNECTED: Color32 = rgb(0x4FD69A);
/// The second line on an unlit button.
pub const SECOND_LINE: Color32 = rgb(0xD3DBEC);
/// Sheet and list ground.
pub const SHEET: Color32 = rgb(0x1B2740);
/// A list entry while the finger is on it.
pub const PRESSED_ENTRY: Color32 = rgb(0x111A2E);
/// The PC is away: the lying face and its picture.
pub const AWAY_FACE: Color32 = rgb(0x1B253A);
/// A failed button: white face and its side.
pub const FAILED_FACE: Color32 = rgb(0xF4F6FB);
pub const FAILED_SIDE: Color32 = rgb(0x8E97AB);
/// The choosing marker of the sliding row, and its side.
pub const MARKER: Color32 = rgb(0x2E3B56);
pub const MARKER_SIDE: Color32 = rgb(0x1A2438);
/// The open deck's tab: its face, the light inside its top and the side under it.
pub const TAB_FACE: Color32 = rgb(0x2B3954);
pub const TAB_EDGE: Color32 = rgb(0x41506F);
pub const TAB_SIDE: Color32 = rgb(0x1A2439);
/// The line numbers of a script.
pub const LINE_NUMBER: Color32 = rgb(0x8492B0);
/// The switch knob, its side, and its side when on.
pub const KNOB: Color32 = rgb(0x8492B0);
pub const KNOB_SIDE: Color32 = rgb(0x4A5672);
pub const KNOB_ON_SIDE: Color32 = rgb(0x1F7E96);
/// The microphone level: a lamp not lit, and all of them when muted.
pub const MIC_DARK: Color32 = rgb(0x33405C);
pub const MIC_MUTED: Color32 = rgb(0x1E2840);
/// Dashed outlines, scrollbars and greyed fills.
pub const DASHED: Color32 = rgb(0x3A4867);
/// Meters: the fill, and the warning fill.
pub const METER_FILL: Color32 = rgb(0x52CDEB);
pub const WARN_FILL: Color32 = rgb(0xFFBE55);
/// A switch that is on, and the cyan of the fader and the switch track.
pub const CYAN: Color32 = rgb(0x52CDEB);
/// The sunk keycap of the shortcut words.
pub const KEYCAP_FACE: Color32 = rgb(0x2E3B56);
pub const KEYCAP_SIDE: Color32 = rgb(0x1A2438);

/// One button colour: the bright picture and lit face, the deep face at rest,
/// and the side under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    pub bright: Color32,
    pub deep: Color32,
    pub side: Color32,
}

impl Tint {
    /// The side of a button that is on: 45% bright mixed with the ink colour.
    pub fn lit_side(self) -> Color32 {
        mix(INK, self.bright, 0.45)
    }
}

pub const CORAL: Tint = Tint {
    bright: rgb(0xFF7A66),
    deep: rgb(0x5A2A35),
    side: rgb(0x35161E),
};
pub const AMBER: Tint = Tint {
    bright: rgb(0xFFBE55),
    deep: rgb(0x5F4413),
    side: rgb(0x38270A),
};
pub const GREEN: Tint = Tint {
    bright: rgb(0x4FD69A),
    deep: rgb(0x1B4C46),
    side: rgb(0x0D2E2A),
};
pub const CYAN_TINT: Tint = Tint {
    bright: rgb(0x52CDEB),
    deep: rgb(0x1B4A63),
    side: rgb(0x0D2D3F),
};
pub const BLUE: Tint = Tint {
    bright: rgb(0x74A8FF),
    deep: rgb(0x274279),
    side: rgb(0x15264C),
};
pub const VIOLET: Tint = Tint {
    bright: rgb(0xAC93FF),
    deep: rgb(0x40377C),
    side: rgb(0x241E4D),
};
/// The colour of ordinary buttons.
pub const SLATE: Tint = Tint {
    bright: rgb(0xD5DDEE),
    deep: rgb(0x2E3B56),
    side: rgb(0x1A2438),
};

/// The seven colours a button can have, in the order the colour row shows them.
pub const TINTS: [Tint; 7] = [CORAL, AMBER, GREEN, CYAN_TINT, BLUE, VIOLET, SLATE];

/// Mixes `a` towards `b` by `t` (0 is `a`, 1 is `b`), channel by channel.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// The colour made darker by `factor` (0.88 is 12% darker), as CSS `brightness()`.
pub fn dim(c: Color32, factor: f32) -> Color32 {
    let scale = |x: u8| (x as f32 * factor).round() as u8;
    Color32::from_rgb(scale(c.r()), scale(c.g()), scale(c.b()))
}

/// White at `percent` per cent, as the edge highlight inside the top of a raised face.
pub fn white_at(percent: f32) -> Color32 {
    Color32::from_white_alpha((255.0 * percent / 100.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_side_is_forty_five_per_cent_bright_over_ink() {
        // 0.45 * #FF7A66 + 0.55 * #0B1120, rounded per channel:
        // R 11 + 244 * 0.45 = 120.8 -> 121, G 17 + 105 * 0.45 = 64.25 -> 64, B 32 + 70 * 0.45 = 63.5 -> 64.
        assert_eq!(CORAL.lit_side(), rgb(0x794040));
    }

    #[test]
    fn mix_returns_its_ends() {
        assert_eq!(mix(TRAY, TEXT, 0.0), TRAY);
        assert_eq!(mix(TRAY, TEXT, 1.0), TEXT);
    }

    #[test]
    fn highlight_is_fourteen_per_cent_white() {
        assert_eq!(white_at(14.0), Color32::from_white_alpha(36));
        assert_eq!(white_at(40.0), Color32::from_white_alpha(102));
    }

    #[test]
    fn pressed_face_is_twelve_per_cent_darker() {
        // 100 * 0.88 = 88, 200 * 0.88 = 176, 160 * 0.88 = 140.8 -> 141.
        assert_eq!(dim(rgb(0x64C8A0), 0.88), rgb(0x58B08D));
    }
}
