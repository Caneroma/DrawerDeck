//! The look of a button that shows what the PC really does: the mic, the sound, a talk
//! button, a level of the mic or the PC, and a program's mute. Devices and the window show
//! this look in place of the stored icon and colour. The stored file is not changed.

use super::level::LevelOf;
use super::registry::{MacroDefinition, MacroKind};
use crate::apps::Does;

/// The green of the store (`#4FD69A`, shown as "green").
const GREEN: &str = "#4FD69A";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedLook {
    pub icon: &'static str,
    /// None: the button keeps the colour it has.
    pub color: Option<&'static str>,
}

const fn look(icon: &'static str, color: Option<&'static str>) -> Option<FixedLook> {
    Some(FixedLook { icon, color })
}

/// The look this button shows, or None when its own icon and colour stay.
pub fn fixed_look(definition: &MacroDefinition) -> Option<FixedLook> {
    match definition.kind {
        MacroKind::Mic | MacroKind::Talk => look("microphone", Some(GREEN)),
        MacroKind::Sound => look("speaker-high", Some(GREEN)),
        MacroKind::Level => match definition.level.as_ref()?.of {
            LevelOf::Mic => look("microphone", None),
            LevelOf::Pc => look("speaker-high", None),
            _ => None,
        },
        MacroKind::App => {
            let spec = definition.app.as_ref()?;
            match spec.does {
                Does::Mute => look("microphone", Some(GREEN)),
                Does::SourceMute => look(source_picture(&spec.target), Some(GREEN)),
                Does::Sound => look(source_picture(&spec.target), None),
                Does::MicLevel => look("microphone", None),
                Does::SoundLevel => look("headphones", None),
                Does::Deafen => look("headphones", Some(GREEN)),
                Does::PushToTalk => look("hand-palm", Some(GREEN)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A source of OBS is a mic when its name says so ("Mic/Aux", "Desk mic"); else it is
/// something that is heard: the desktop, a game, music.
fn source_picture(name: &str) -> &'static str {
    let mic = name
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("mic") || word.eq_ignore_ascii_case("microphone"));
    if mic { "microphone" } else { "speaker-high" }
}

#[cfg(test)]
mod tests {
    use super::{FixedLook, GREEN, fixed_look};
    use crate::macros::MacroRegistry;

    fn one(body: &str) -> crate::macros::MacroDefinition {
        let text = format!("[[macros]]\nid = \"b\"\nlabel = \"B\"\n{body}");
        MacroRegistry::from_toml(&text)
            .expect("the test button is valid")
            .get("b")
            .expect("the button is there")
            .clone()
    }

    #[test]
    fn the_mic_and_the_sound_switch_show_green_pictures() {
        assert_eq!(
            fixed_look(&one("kind = \"mic\"\n")),
            Some(FixedLook {
                icon: "microphone",
                color: Some(GREEN)
            })
        );
        assert_eq!(
            fixed_look(&one("kind = \"sound\"\n")),
            Some(FixedLook {
                icon: "speaker-high",
                color: Some(GREEN)
            })
        );
    }

    #[test]
    fn talk_shows_the_mic_whether_it_opens_or_mutes_while_held() {
        let open = one("kind = \"talk\"\n");
        let muted = one("kind = \"talk\"\nwhile_held = \"muted\"\n");
        for definition in [open, muted] {
            assert_eq!(
                fixed_look(&definition),
                Some(FixedLook {
                    icon: "microphone",
                    color: Some(GREEN)
                })
            );
        }
    }

    #[test]
    fn levels_of_the_mic_and_the_pc_keep_their_own_colour() {
        let mic = one("kind = \"level\"\n\n[macros.level]\nof = \"mic\"\nhow = \"wheel\"\n");
        let pc = one("kind = \"level\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n");
        let program = one(
            "kind = \"level\"\n\n[macros.level]\nof = \"program\"\nhow = \"wheel\"\ncommand = \"chat-tool\"\n",
        );
        assert_eq!(
            fixed_look(&mic),
            Some(FixedLook {
                icon: "microphone",
                color: None
            })
        );
        assert_eq!(
            fixed_look(&pc),
            Some(FixedLook {
                icon: "speaker-high",
                color: None
            })
        );
        assert_eq!(fixed_look(&program), None);
    }

    #[test]
    fn a_program_mute_and_level_show_what_they_are() {
        let mute = one("kind = \"app\"\napp = \"discord\"\ndoes = \"mute\"\ntarget = \"\"\n");
        let deafen = one("kind = \"app\"\napp = \"discord\"\ndoes = \"deafen\"\ntarget = \"\"\n");
        let talk =
            one("kind = \"app\"\napp = \"discord\"\ndoes = \"push_to_talk\"\ntarget = \"\"\n");
        let green = |icon| {
            Some(FixedLook {
                icon,
                color: Some(GREEN),
            })
        };
        assert_eq!(fixed_look(&mute), green("microphone"));
        assert_eq!(fixed_look(&deafen), green("headphones"));
        assert_eq!(fixed_look(&talk), green("hand-palm"));
        for (does, icon) in [("mic_level", "microphone"), ("sound_level", "headphones")] {
            let level = one(&format!(
                "kind = \"app\"\napp = \"discord\"\ndoes = \"{does}\"\ntarget = \"\"\n"
            ));
            assert_eq!(fixed_look(&level), Some(FixedLook { icon, color: None }));
        }
    }

    #[test]
    fn a_source_of_obs_is_a_mic_when_its_name_has_the_word() {
        for (target, icon) in [
            ("Mic/Aux", "microphone"),
            ("Desk mic", "microphone"),
            ("MICROPHONE 2", "microphone"),
            ("Desktop Audio", "speaker-high"),
            ("Music", "speaker-high"),
            ("Mickey", "speaker-high"),
        ] {
            for (does, color) in [("source_mute", Some(GREEN)), ("sound", None)] {
                let source = one(&format!(
                    "kind = \"app\"\napp = \"obs\"\ndoes = \"{does}\"\ntarget = \"{target}\"\n"
                ));
                assert_eq!(
                    fixed_look(&source),
                    Some(FixedLook { icon, color }),
                    "{target}"
                );
            }
        }
    }

    /// Devices take a picture's name only as the store writes it, with a colon.
    #[test]
    fn every_fixed_look_is_told_as_a_name_the_picture_library_has() {
        let app = |app: &str, does: &str| {
            format!("kind = \"app\"\napp = \"{app}\"\ndoes = \"{does}\"\ntarget = \"\"\n")
        };
        let level = |of: &str| {
            format!("kind = \"level\"\n\n[macros.level]\nof = \"{of}\"\nhow = \"wheel\"\n")
        };
        for body in [
            "kind = \"mic\"\n".to_string(),
            "kind = \"sound\"\n".to_string(),
            "kind = \"talk\"\n".to_string(),
            level("mic"),
            level("pc"),
            app("discord", "mute"),
            app("discord", "deafen"),
            app("discord", "push_to_talk"),
            app("discord", "mic_level"),
            app("discord", "sound_level"),
            app("obs", "source_mute"),
            app("obs", "sound"),
        ] {
            let text = format!("[[macros]]\nid = \"b\"\nlabel = \"B\"\n{body}");
            let told = &MacroRegistry::from_toml(&text).expect("valid").metadata()[0];
            let name = told
                .icon
                .strip_prefix(':')
                .expect("a colon before the name");
            assert!((1..=30).contains(&name.len()), "{name}");
            assert!(
                crate::pictures::svg_for(&format!("{name}.svg")).is_some(),
                "{name}"
            );
        }
    }

    #[test]
    fn everything_else_keeps_its_own_look() {
        let command = one("command = \"echo\"\nicon = \":heart\"\n");
        assert_eq!(fixed_look(&command), None);
    }

    #[test]
    fn metadata_tells_the_look_and_the_file_keeps_the_stored_one() {
        let registry = MacroRegistry::from_toml(
            "[[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"mic\"\nicon = \":heart\"\ncolor = \"#FF7A66\"\n",
        )
        .expect("valid");
        let told = registry.metadata();
        assert_eq!(told[0].icon, ":microphone");
        assert_eq!(told[0].color, GREEN);
        assert_eq!(told[0].icon_hash, "");
        assert_eq!(registry.get("b").expect("there").icon, ":heart");
    }
}
