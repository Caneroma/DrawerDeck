//! Starter script buttons for the editor. Each one fits one operating system and
//! is offered only when its interpreter is on this PC. As with the other presets,
//! nothing is added to a file until the person picks one.

use deck_host::macros::registry::MacroKind;
use deck_host::macros::script::Interpreter;

use super::model::{DEFAULT_TIMEOUT_SECS, MacroForm};
use super::presets::numbered_title;

/// The operating system a script example is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Linux,
    Windows,
}

impl TargetOs {
    /// The system this window is running on.
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptPreset {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub icon: &'static str,
    pub colour: &'static str,
    pub os: TargetOs,
    pub interpreter: Interpreter,
    pub text: &'static str,
}

pub const SCRIPT_PRESETS: [ScriptPreset; 3] = [
    ScriptPreset {
        id: "open-home-sh",
        title: "Open home folder",
        group: "Files",
        icon: "📁",
        colour: "#FBBF24",
        os: TargetOs::Linux,
        interpreter: Interpreter::Sh,
        text: "xdg-open \"$HOME\"\n",
    },
    ScriptPreset {
        id: "open-home-powershell",
        title: "Open home folder",
        group: "Files",
        icon: "📁",
        colour: "#FBBF24",
        os: TargetOs::Windows,
        interpreter: Interpreter::Powershell,
        text: "Start-Process $env:USERPROFILE\n",
    },
    ScriptPreset {
        id: "send-chord-autohotkey",
        title: "Send Ctrl+Shift+M",
        group: "Keys",
        icon: "⌨",
        colour: "#5EEAD4",
        os: TargetOs::Windows,
        interpreter: Interpreter::Autohotkey,
        text: "#Requires AutoHotkey v2.0\nSend \"^+m\"\n",
    },
];

/// The examples for `os` whose interpreter `available` reports as found.
pub fn offered_script_presets(
    os: TargetOs,
    available: &[(Interpreter, bool)],
) -> Vec<ScriptPreset> {
    SCRIPT_PRESETS
        .into_iter()
        .filter(|preset| preset.os == os)
        .filter(|preset| {
            available
                .iter()
                .any(|(interpreter, found)| *interpreter == preset.interpreter && *found)
        })
        .collect()
}

impl ScriptPreset {
    /// A form for a new script button made from this example. The title gets a
    /// number when its id is taken, as the other presets do.
    pub fn to_form(self, existing_ids: &[String]) -> MacroForm {
        MacroForm {
            label: numbered_title(self.title, existing_ids),
            kind: MacroKind::Script,
            group: self.group.to_string(),
            icon: self.icon.to_string(),
            colour: self.colour.to_string(),
            interpreter: Some(self.interpreter),
            script: self.text.to_string(),
            timeout: DEFAULT_TIMEOUT_SECS.to_string(),
            ..MacroForm::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::macros::registry::MacroRegistry;
    use deck_host::macros::script::INTERPRETERS;

    use crate::macros::model::{SWATCHES, parse_hex};

    fn all_found() -> Vec<(Interpreter, bool)> {
        INTERPRETERS
            .into_iter()
            .map(|interpreter| (interpreter, true))
            .collect()
    }

    fn ids(presets: &[ScriptPreset]) -> Vec<&'static str> {
        presets.iter().map(|preset| preset.id).collect()
    }

    #[test]
    fn each_example_uses_interpreters_that_exist_on_its_system() {
        for preset in SCRIPT_PRESETS {
            let allowed: &[Interpreter] = match preset.os {
                TargetOs::Linux => &[Interpreter::Sh, Interpreter::Bash, Interpreter::Python],
                TargetOs::Windows => &[
                    Interpreter::Powershell,
                    Interpreter::Cmd,
                    Interpreter::Autohotkey,
                    Interpreter::Python,
                ],
            };
            assert!(allowed.contains(&preset.interpreter), "{}", preset.id);
            assert!(SWATCHES.contains(&preset.colour), "{}", preset.id);
            assert!(parse_hex(preset.colour).is_some(), "{}", preset.id);
        }
    }

    #[test]
    fn the_current_system_matches_the_compiled_target() {
        assert_eq!(TargetOs::current() == TargetOs::Windows, cfg!(windows));
    }

    #[test]
    fn example_ids_are_unique() {
        let mut ids = ids(&SCRIPT_PRESETS);
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before);
    }

    #[test]
    fn autohotkey_example_sends_a_key_chord_with_v2_syntax() {
        let ahk = SCRIPT_PRESETS
            .iter()
            .find(|preset| preset.interpreter == Interpreter::Autohotkey)
            .expect("autohotkey example");
        assert!(ahk.text.contains("#Requires AutoHotkey v2.0"));
        assert!(ahk.text.contains("Send \"^+m\""));
    }

    #[test]
    fn examples_are_offered_only_for_their_system_and_a_found_interpreter() {
        let linux_only_sh = [(Interpreter::Sh, true), (Interpreter::Bash, false)];
        assert_eq!(
            ids(&offered_script_presets(TargetOs::Linux, &linux_only_sh)),
            ["open-home-sh"]
        );

        let windows_no_ahk = [
            (Interpreter::Powershell, true),
            (Interpreter::Autohotkey, false),
        ];
        assert_eq!(
            ids(&offered_script_presets(TargetOs::Windows, &windows_no_ahk)),
            ["open-home-powershell"]
        );

        assert_eq!(
            ids(&offered_script_presets(TargetOs::Windows, &all_found())),
            ["open-home-powershell", "send-chord-autohotkey"]
        );
    }

    #[test]
    fn nothing_is_offered_when_no_interpreter_is_found() {
        assert!(offered_script_presets(TargetOs::Linux, &[]).is_empty());
        let none_found: Vec<(Interpreter, bool)> = INTERPRETERS
            .into_iter()
            .map(|interpreter| (interpreter, false))
            .collect();
        assert!(offered_script_presets(TargetOs::Windows, &none_found).is_empty());
    }

    #[test]
    fn every_example_passes_the_host_validator_as_a_new_button() {
        for preset in SCRIPT_PRESETS {
            let form = preset.to_form(&[]);
            assert_eq!(form.kind, MacroKind::Script, "{}", preset.id);
            assert!(form.validate(&[]).is_empty(), "{}", preset.id);
            let definition = form.to_definition(&[]);
            assert!(MacroRegistry::from_definitions(vec![definition]).is_ok());
        }
    }

    #[test]
    fn to_form_carries_the_interpreter_text_and_look() {
        let form = SCRIPT_PRESETS[0].to_form(&[]);
        assert_eq!(form.label, "Open home folder");
        assert_eq!(form.interpreter, Some(Interpreter::Sh));
        assert_eq!(form.script, SCRIPT_PRESETS[0].text);
        assert_eq!(form.group, "Files");
        assert_eq!(form.icon, "📁");
        assert_eq!(form.colour, "#FBBF24");
        assert!(form.program.is_empty());
    }

    #[test]
    fn to_form_numbers_the_title_when_its_id_is_taken() {
        let taken = vec!["open-home-folder".to_string()];
        assert_eq!(
            SCRIPT_PRESETS[0].to_form(&taken).label,
            "Open home folder 2"
        );
    }
}
