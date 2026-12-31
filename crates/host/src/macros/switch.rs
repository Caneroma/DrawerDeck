//! A button that stays on or off: its two words, how its state is known, and,
//! when a press does something else while it is off, that press. In
//! `macros.toml` it is an optional table of a button, `[macros.switch]`. A mic
//! or a sound button is a switch without one. Another way to know a state is one
//! more kind of `When`, with its own keys in the same table.

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::registry::{validate_hotkey, validate_script};
use super::script::Interpreter;

/// The most characters of a word for on or off.
pub const MAX_WORD_CHARS: usize = 24;
/// The most bytes of the name of an audio device or of a program.
const MAX_NAME_BYTES: usize = 256;

/// The optional table of a button that stays on or off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Switch {
    /// The word shown while it is on; empty: the usual one.
    #[serde(default)]
    pub on: String,
    /// The word shown while it is off; empty: the usual one.
    #[serde(default)]
    pub off: String,
    /// None: the button's own kind says it, for a mic or a sound button.
    #[serde(default)]
    pub when: Option<When>,
    /// What a press does while the button is on, when that is not the button's
    /// own press. None: the same press turns it on and off.
    #[serde(default)]
    pub off_press: Option<Press>,
}

/// What the state of a switch is read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    /// On while the microphone is not muted: the named one, or the PC's own.
    Mic { device: Option<String> },
    /// On while the sound is not muted: the named output, or the PC's own.
    Sound { device: Option<String> },
    /// On while this program is open.
    Running { command: String, args: Vec<String> },
    /// Unknown at first; each press that went well turns it to the other side.
    #[serde(rename = "last_press")]
    LastPress,
    /// On while this script ends well, off when it ends with an error; unknown
    /// when it does not end within its time.
    Check {
        interpreter: Interpreter,
        script: String,
    },
    /// On while a program of this name records sound.
    Records { program: String },
    /// On while a program of this name has a camera open.
    Camera { program: String },
    /// On while a program of this name plays sound.
    Plays { program: String },
}

/// What a press does, for a switch that is on: the same kinds as a button's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Press {
    Keys(Vec<String>),
    Command {
        command: String,
        args: Vec<String>,
    },
    Script {
        interpreter: Interpreter,
        script: String,
    },
}

impl When {
    /// The words of this way where the button has none of its own.
    pub fn words(&self) -> (&'static str, &'static str) {
        match self {
            Self::Mic { .. } | Self::Sound { .. } => ("On", "Muted"),
            Self::Running { .. }
            | Self::LastPress
            | Self::Check { .. }
            | Self::Records { .. }
            | Self::Camera { .. }
            | Self::Plays { .. } => ("On", "Off"),
        }
    }

    /// Whether off is a warning: something is muted.
    pub fn mutes(&self) -> bool {
        matches!(self, Self::Mic { .. } | Self::Sound { .. })
    }
}

/// The name of an audio device as it may stand in the file and be given to the
/// sound tools: a name that starts with `-` would be read as an option.
pub(super) fn check_device(device: &str) -> Result<(), &'static str> {
    let fine = !device.is_empty()
        && device.len() <= MAX_NAME_BYTES
        && !device.starts_with('-')
        && !device.chars().any(char::is_control);
    fine.then_some(())
        .ok_or("field 'device' is not the name of an audio device")
}

/// The name of a program as the person chose it, as it stands in the file.
fn check_program(program: &str) -> Result<(), &'static str> {
    let fine = !program.trim().is_empty()
        && program.len() <= MAX_NAME_BYTES
        && !program.chars().any(char::is_control);
    fine.then_some(())
        .ok_or("field 'program' is not the name of a program")
}

/// The words trimmed, and whether the table can be used.
pub(super) fn check(mut switch: Switch) -> Result<Switch, String> {
    for (field, word) in [("on", &mut switch.on), ("off", &mut switch.off)] {
        *word = word.trim().to_string();
        if word.chars().count() > MAX_WORD_CHARS || word.chars().any(char::is_control) {
            return Err(format!(
                "field 'switch.{field}' must be at most {MAX_WORD_CHARS} characters in one line"
            ));
        }
    }
    match &switch.when {
        Some(When::Mic { device } | When::Sound { device }) => {
            if let Some(device) = device {
                check_device(device)?;
            }
        }
        Some(When::Running { command, .. }) if command.trim().is_empty() => {
            return Err("field 'switch.command' is required".to_string());
        }
        Some(When::Check {
            interpreter,
            script,
        }) => {
            validate_script(Some(*interpreter), script)
                .map_err(|problem| format!("field 'switch.script': {problem}"))?;
        }
        Some(When::Records { program } | When::Camera { program } | When::Plays { program }) => {
            check_program(program)?
        }
        Some(When::Running { .. } | When::LastPress) | None => {}
    }
    if let Some(press) = &switch.off_press {
        check_press(press)?;
    }
    Ok(switch)
}

/// A press for off, as the file may hold it.
fn check_press(press: &Press) -> Result<(), String> {
    match press {
        Press::Keys(keys) => {
            validate_hotkey(keys).map_err(|problem| format!("field 'switch.off_keys': {problem}"))
        }
        Press::Command { command, .. } if command.trim().is_empty() => {
            Err("field 'switch.off_command' is required".to_string())
        }
        Press::Command { .. } => Ok(()),
        Press::Script {
            interpreter,
            script,
        } => validate_script(Some(*interpreter), script)
            .map_err(|problem| format!("field 'switch.off_script': {problem}")),
    }
}

/// Every key of the table that belongs to one way or to a press for off.
const OWN_FIELDS: [&str; 11] = [
    "device",
    "command",
    "args",
    "interpreter",
    "script",
    "program",
    "off_keys",
    "off_command",
    "off_args",
    "off_interpreter",
    "off_script",
];

/// The table as the file has it.
pub(super) fn parse(table: &Table) -> Result<Switch, String> {
    const ALLOWED: [&str; 14] = [
        "when",
        "on",
        "off",
        "device",
        "command",
        "args",
        "interpreter",
        "script",
        "program",
        "off_keys",
        "off_command",
        "off_args",
        "off_interpreter",
        "off_script",
    ];
    if let Some(key) = table.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
        return Err(format!("unknown field 'switch.{key}'"));
    }
    let text = |key: &str| match table.get(key) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!("field 'switch.{key}' must be a string")),
    };
    let list = |key: &str| match table.get(key) {
        None => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .map(Some)
            .ok_or_else(|| format!("field 'switch.{key}' must be an array of strings")),
        Some(_) => Err(format!("field 'switch.{key}' must be an array of strings")),
    };
    let interpreter = |key: &str| {
        let value = text(key)?.ok_or_else(|| format!("field 'switch.{key}' is required"))?;
        Interpreter::parse(&value).ok_or_else(|| {
            format!("field 'switch.{key}' must be sh, bash, python, powershell, cmd, autohotkey, or node")
        })
    };
    let way = text("when")?;
    // Each way takes only its own fields. A press for off goes with a way that is
    // read from the PC, and never with a mic or a sound, whose press is its mute.
    let takes: &[&str] = match way.as_deref() {
        Some("mic" | "sound") => &["device"],
        Some("running") => &["command", "args"],
        Some("last_press") => &[],
        Some("check") => &["interpreter", "script"],
        Some("records" | "camera" | "plays") => &["program"],
        None => &[],
        Some(_) => {
            return Err(
                "field 'switch.when' must be mic, sound, running, last_press, check, records, camera, or plays"
                    .to_string(),
            );
        }
    };
    let press_takes: &[&str] = match way.as_deref() {
        None | Some("mic" | "sound") => &[],
        Some(_) => &[
            "off_keys",
            "off_command",
            "off_args",
            "off_interpreter",
            "off_script",
        ],
    };
    if let Some(key) = OWN_FIELDS
        .into_iter()
        .find(|key| table.contains_key(*key) && !takes.contains(key) && !press_takes.contains(key))
    {
        return Err(format!(
            "field 'switch.{key}' does not go with this 'switch.when'"
        ));
    }

    let off_keys = list("off_keys")?;
    let off_command = text("off_command")?;
    let off_args = list("off_args")?;
    let off_interpreter = match table.contains_key("off_interpreter") {
        true => Some(interpreter("off_interpreter")?),
        false => None,
    };
    let off_script = text("off_script")?;
    let off_press = if let Some(keys) = off_keys {
        if off_command.is_some()
            || off_args.is_some()
            || off_interpreter.is_some()
            || off_script.is_some()
        {
            return Err(
                "a press for off is keys, a program or a script, not more than one".to_string(),
            );
        }
        Some(Press::Keys(keys))
    } else if off_command.is_some() || off_args.is_some() {
        if off_interpreter.is_some() || off_script.is_some() {
            return Err(
                "a press for off is keys, a program or a script, not more than one".to_string(),
            );
        }
        Some(Press::Command {
            command: off_command.ok_or("field 'switch.off_command' is required")?,
            args: off_args.unwrap_or_default(),
        })
    } else if off_interpreter.is_some() || off_script.is_some() {
        Some(Press::Script {
            interpreter: off_interpreter.ok_or("field 'switch.off_interpreter' is required")?,
            script: off_script.ok_or("field 'switch.off_script' is required")?,
        })
    } else {
        None
    };

    let when = match way.as_deref() {
        Some("mic") => Some(When::Mic {
            device: text("device")?,
        }),
        Some("sound") => Some(When::Sound {
            device: text("device")?,
        }),
        Some("running") => Some(When::Running {
            command: text("command")?.ok_or("field 'switch.command' is required")?,
            args: list("args")?.unwrap_or_default(),
        }),
        Some("last_press") => Some(When::LastPress),
        Some("check") => Some(When::Check {
            interpreter: interpreter("interpreter")?,
            script: text("script")?.ok_or("field 'switch.script' is required")?,
        }),
        Some("records") => Some(When::Records {
            program: text("program")?.ok_or("field 'switch.program' is required")?,
        }),
        Some("camera") => Some(When::Camera {
            program: text("program")?.ok_or("field 'switch.program' is required")?,
        }),
        Some("plays") => Some(When::Plays {
            program: text("program")?.ok_or("field 'switch.program' is required")?,
        }),
        _ => None,
    };
    Ok(Switch {
        on: text("on")?.unwrap_or_default(),
        off: text("off")?.unwrap_or_default(),
        when,
        off_press,
    })
}

/// The table's lines, after its heading.
pub(super) fn lines(switch: &Switch) -> Vec<(&'static str, Value)> {
    let string = |text: &str| Value::String(text.to_string());
    let array = |items: &[String]| Value::Array(items.iter().map(|item| string(item)).collect());
    let mut lines = Vec::new();
    match &switch.when {
        Some(When::Mic { device }) => {
            lines.push(("when", string("mic")));
            lines.extend(device.as_deref().map(|name| ("device", string(name))));
        }
        Some(When::Sound { device }) => {
            lines.push(("when", string("sound")));
            lines.extend(device.as_deref().map(|name| ("device", string(name))));
        }
        Some(When::Running { command, args }) => {
            lines.push(("when", string("running")));
            lines.push(("command", string(command)));
            if !args.is_empty() {
                lines.push(("args", array(args)));
            }
        }
        Some(When::LastPress) => lines.push(("when", string("last_press"))),
        Some(When::Check {
            interpreter,
            script,
        }) => {
            lines.push(("when", string("check")));
            lines.push(("interpreter", string(interpreter.as_str())));
            lines.push(("script", string(script)));
        }
        Some(When::Records { program }) => {
            lines.push(("when", string("records")));
            lines.push(("program", string(program)));
        }
        Some(When::Camera { program }) => {
            lines.push(("when", string("camera")));
            lines.push(("program", string(program)));
        }
        Some(When::Plays { program }) => {
            lines.push(("when", string("plays")));
            lines.push(("program", string(program)));
        }
        None => {}
    }
    for (key, word) in [("on", &switch.on), ("off", &switch.off)] {
        if !word.is_empty() {
            lines.push((key, string(word)));
        }
    }
    match &switch.off_press {
        Some(Press::Keys(keys)) => lines.push(("off_keys", array(keys))),
        Some(Press::Command { command, args }) => {
            lines.push(("off_command", string(command)));
            if !args.is_empty() {
                lines.push(("off_args", array(args)));
            }
        }
        Some(Press::Script {
            interpreter,
            script,
        }) => {
            lines.push(("off_interpreter", string(interpreter.as_str())));
            lines.push(("off_script", string(script)));
        }
        None => {}
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_text(text: &str) -> Result<Switch, String> {
        let table: Table = toml::from_str(text).expect("valid toml");
        parse(&table)
    }

    fn keys_written(switch: &Switch) -> Vec<&'static str> {
        lines(switch).into_iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn a_last_press_switch_takes_no_field_of_its_own_and_is_written_back_the_same() {
        let switch = parse_text("when = \"last_press\"\non = \"Live\"").expect("parses");
        assert_eq!(switch.when, Some(When::LastPress));
        assert_eq!(switch.on, "Live");
        assert_eq!(keys_written(&switch), ["when", "on"]);
        assert!(parse_text("when = \"last_press\"\ncommand = \"tool\"").is_err());
    }

    #[test]
    fn a_way_that_is_not_known_is_refused_with_all_of_them_named() {
        assert_eq!(
            parse_text("when = \"sometimes\"").unwrap_err(),
            "field 'switch.when' must be mic, sound, running, last_press, check, records, camera, or plays"
        );
    }

    #[test]
    fn a_check_takes_an_interpreter_and_its_script_and_nothing_else() {
        let switch = parse_text("when = \"check\"\ninterpreter = \"sh\"\nscript = \"true\"")
            .expect("parses");
        assert_eq!(
            switch.when,
            Some(When::Check {
                interpreter: Interpreter::Sh,
                script: "true".into()
            })
        );
        assert_eq!(keys_written(&switch), ["when", "interpreter", "script"]);
        assert!(parse_text("when = \"check\"\ncommand = \"tool\"").is_err());
        assert!(parse_text("when = \"check\"\ninterpreter = \"nope\"\nscript = \"x\"").is_err());
        assert!(
            parse_text("when = \"check\"\nscript = \"x\"").is_err(),
            "an interpreter is needed"
        );
    }

    #[test]
    fn records_takes_the_program_as_the_person_chose_it() {
        let switch =
            parse_text("when = \"records\"\nprogram = \"dictation-tool\"").expect("parses");
        assert_eq!(
            switch.when,
            Some(When::Records {
                program: "dictation-tool".into()
            })
        );
        assert_eq!(keys_written(&switch), ["when", "program"]);
        assert!(
            parse_text("when = \"records\"").is_err(),
            "a program is needed"
        );
    }

    #[test]
    fn a_press_for_off_is_keys_or_a_program_or_a_script_and_never_two_of_them() {
        let keys =
            parse_text("when = \"last_press\"\noff_keys = [\"ctrl\", \"x\"]").expect("parses");
        assert_eq!(
            keys.off_press,
            Some(Press::Keys(vec!["ctrl".into(), "x".into()]))
        );
        let program =
            parse_text("when = \"last_press\"\noff_command = \"stop-it\"\noff_args = [\"-q\"]")
                .expect("parses");
        assert_eq!(
            program.off_press,
            Some(Press::Command {
                command: "stop-it".into(),
                args: vec!["-q".into()]
            })
        );
        let script = parse_text(
            "when = \"check\"\ninterpreter = \"sh\"\nscript = \"true\"\noff_interpreter = \"sh\"\noff_script = \"false\"",
        )
        .expect("parses");
        assert_eq!(
            script.off_press,
            Some(Press::Script {
                interpreter: Interpreter::Sh,
                script: "false".into()
            })
        );
        assert!(
            parse_text("when = \"last_press\"\noff_keys = [\"x\"]\noff_command = \"y\"").is_err()
        );
        assert!(
            parse_text("when = \"last_press\"\noff_interpreter = \"sh\"").is_err(),
            "a script needs its text"
        );
        assert!(
            parse_text("off_keys = [\"x\"]").is_err(),
            "a switch without a way takes no press for off"
        );
        assert!(parse_text("when = \"mic\"\noff_keys = [\"x\"]").is_err());
    }

    #[test]
    fn a_press_for_off_is_written_after_the_words() {
        let switch = parse_text(
            "when = \"last_press\"\noff = \"Stopped\"\noff_command = \"stop-it\"\noff_args = [\"-q\"]",
        )
        .expect("parses");
        assert_eq!(
            keys_written(&switch),
            ["when", "off", "off_command", "off_args"]
        );
    }

    #[test]
    fn a_camera_or_a_playing_switch_takes_a_program_and_nothing_else_and_is_written_back_the_same()
    {
        for way in ["camera", "plays"] {
            let switch =
                parse_text(&format!("when = \"{way}\"\nprogram = \"call-tool\"")).expect("parses");
            assert_eq!(keys_written(&switch), ["when", "program"]);
            assert!(
                parse_text(&format!("when = \"{way}\"")).is_err(),
                "a program is needed"
            );
            assert!(
                parse_text(&format!(
                    "when = \"{way}\"\nprogram = \"x\"\ncommand = \"tool\""
                ))
                .is_err()
            );
        }
        let camera = parse_text("when = \"camera\"\nprogram = \"call-tool\"").expect("parses");
        assert_eq!(
            camera.when,
            Some(When::Camera {
                program: "call-tool".into()
            })
        );
        assert_eq!(camera.when.as_ref().map(When::words), Some(("On", "Off")));
        assert!(!camera.when.as_ref().is_some_and(When::mutes));
        let plays = parse_text("when = \"plays\"\nprogram = \"player\"").expect("parses");
        assert_eq!(
            plays.when,
            Some(When::Plays {
                program: "player".into()
            })
        );
    }
}
