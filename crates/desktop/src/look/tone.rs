//! The colour of an info tile's picture, and whether its outline is drawn, as the PC
//! shows the tone the host sends: green when it is good, amber and outlined when it
//! waits, coral and outlined when it failed, cyan while it runs, soft when it is later.
//! A tile without a tone keeps its own look.

use deck_protocol::InfoTone;
use eframe::egui::Color32;

use super::colors::{AMBER, CORAL, CYAN_TINT, GREEN, SOFT};

/// The colour of the picture and, for WAITS and FAILED, of the outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shade {
    pub colour: Color32,
    pub outline: bool,
}

/// The shade of a tone; None for a tile that has none.
pub fn of(tone: InfoTone) -> Option<Shade> {
    let (colour, outline) = match tone {
        InfoTone::Unspecified => return None,
        InfoTone::Good => (GREEN.bright, false),
        InfoTone::Waits => (AMBER.bright, true),
        InfoTone::Failed => (CORAL.bright, true),
        InfoTone::Running => (CYAN_TINT.bright, false),
        InfoTone::Later => (SOFT, false),
    };
    Some(Shade { colour, outline })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tone_has_its_colour_and_only_waits_and_failed_are_outlined() {
        assert_eq!(of(InfoTone::Unspecified), None);
        assert_eq!(
            of(InfoTone::Good).map(|s| (s.colour, s.outline)),
            Some((GREEN.bright, false))
        );
        assert_eq!(
            of(InfoTone::Waits).map(|s| (s.colour, s.outline)),
            Some((AMBER.bright, true))
        );
        assert_eq!(
            of(InfoTone::Failed).map(|s| (s.colour, s.outline)),
            Some((CORAL.bright, true))
        );
        assert_eq!(
            of(InfoTone::Running).map(|s| (s.colour, s.outline)),
            Some((CYAN_TINT.bright, false))
        );
        assert_eq!(
            of(InfoTone::Later).map(|s| (s.colour, s.outline)),
            Some((SOFT, false))
        );
    }
}
