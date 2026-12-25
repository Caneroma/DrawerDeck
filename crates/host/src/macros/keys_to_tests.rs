//! The program a keys button goes to first: `[macros.to]` in `macros.toml`, read,
//! checked and written back the same.

use super::KeysTo;
use crate::macros::MacroRegistry;

const KEYS: &str =
    "[[macros]]\nid = \"send\"\nlabel = \"Send\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"k\"]\n";

fn with_to(text: &str) -> String {
    format!("{KEYS}{text}")
}

#[test]
fn a_keys_button_with_a_program_reads_the_program_and_its_arguments() {
    let registry = MacroRegistry::from_toml(&with_to(
        "\n[macros.to]\ncommand = \"discord\"\nargs = [\"--start-minimized\"]\n",
    ))
    .expect("valid macros");
    let button = registry.get("send").expect("button");
    assert_eq!(
        button.to,
        Some(KeysTo {
            command: "discord".to_string(),
            args: vec!["--start-minimized".to_string()],
        })
    );
}

#[test]
fn a_program_without_arguments_has_none() {
    let registry = MacroRegistry::from_toml(&with_to("\n[macros.to]\ncommand = \"discord\"\n"))
        .expect("valid macros");
    let to = registry.get("send").and_then(|b| b.to.clone());
    assert_eq!(to.map(|to| to.args), Some(Vec::new()));
}

#[test]
fn a_keys_button_without_a_program_has_none() {
    let registry = MacroRegistry::from_toml(&with_to("")).expect("valid macros");
    assert_eq!(registry.get("send").and_then(|b| b.to.clone()), None);
}

#[test]
fn the_program_is_refused_for_every_other_kind() {
    for kind in ["command", "url", "script", "mic", "sound", "lock", "sleep"] {
        let text = match kind {
            "command" => "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"x\"\n[macros.to]\ncommand = \"discord\"\n".to_string(),
            "url" => "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"url\"\nurl = \"https://example.com\"\n[macros.to]\ncommand = \"discord\"\n".to_string(),
            "script" => "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"true\"\n[macros.to]\ncommand = \"discord\"\n".to_string(),
            other => format!("[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"{other}\"\n[macros.to]\ncommand = \"discord\"\n"),
        };
        let error = MacroRegistry::from_toml(&text).expect_err(kind).to_string();
        assert!(
            error.contains("field 'to' is not valid for kind"),
            "{kind}: {error}"
        );
    }
}

#[test]
fn a_program_needs_its_command_and_only_command_and_args() {
    let missing = MacroRegistry::from_toml(&with_to("\n[macros.to]\nargs = [\"x\"]\n"))
        .expect_err("command is required")
        .to_string();
    assert!(
        missing.contains("field 'to.command' is required"),
        "{missing}"
    );

    let unknown =
        MacroRegistry::from_toml(&with_to("\n[macros.to]\ncommand = \"discord\"\nenv = {}\n"))
            .expect_err("env is not a field of it")
            .to_string();
    assert!(unknown.contains("unknown field 'to.env'"), "{unknown}");

    let not_table = MacroRegistry::from_toml(&format!("{KEYS}to = \"discord\"\n"))
        .expect_err("a table is needed")
        .to_string();
    assert!(
        not_table.contains("field 'to' must be a table"),
        "{not_table}"
    );
}

#[test]
fn a_blank_program_or_one_with_a_control_character_is_refused() {
    for command in ["   ", "bad\\u0007name"] {
        let text = with_to(&format!("\n[macros.to]\ncommand = \"{command}\"\n"));
        let error = MacroRegistry::from_toml(&text)
            .expect_err("not a program")
            .to_string();
        assert!(error.contains("field 'to.command'"), "{command}: {error}");
    }
}

#[test]
fn arguments_are_an_array_of_strings() {
    let error = MacroRegistry::from_toml(&with_to(
        "\n[macros.to]\ncommand = \"discord\"\nargs = [1]\n",
    ))
    .expect_err("strings only")
    .to_string();
    assert!(
        error.contains("field 'to.args' must be an array of strings"),
        "{error}"
    );
}

#[test]
fn a_held_keys_button_may_go_to_a_program() {
    let registry = MacroRegistry::from_toml(&with_to(
        "hold = true\n\n[macros.to]\ncommand = \"discord\"\n",
    ))
    .expect("holding keys in a program is one button");
    assert!(
        registry
            .get("send")
            .is_some_and(|b| b.hold && b.to.is_some())
    );
}

#[test]
fn the_program_is_written_back_and_reads_back_the_same() {
    let registry = MacroRegistry::from_toml(&with_to(
        "\n[macros.to]\ncommand = \"discord\"\nargs = [\"--a b\", \"c\"]\n",
    ))
    .expect("valid macros");
    let text = registry.to_toml();
    assert!(text.contains("[macros.to]"), "{text}");
    let again = MacroRegistry::from_toml(&text).expect("written file loads");
    assert_eq!(again, registry);
}

#[test]
fn a_button_without_a_program_writes_no_program_table() {
    let registry = MacroRegistry::from_toml(&with_to("")).expect("valid macros");
    assert!(!registry.to_toml().contains("[macros.to]"));
}

#[test]
fn a_mic_button_with_a_program_reads_the_program_and_its_arguments() {
    let registry = MacroRegistry::from_toml(
        "[[macros]]\nid = \"call\"\nlabel = \"Call\"\nkind = \"mic\"\n[macros.of]\ncommand = \"call-tool\"\nargs = [\"--room\", \"1\"]\n",
    )
    .expect("valid macros");
    let button = registry.get("call").expect("button");
    assert_eq!(
        button.of,
        Some(KeysTo {
            command: "call-tool".to_string(),
            args: vec!["--room".to_string(), "1".to_string()],
        })
    );
    assert_eq!(button.to, None, "the mic's program is not a keys button's");
}

#[test]
fn a_mic_program_is_refused_with_a_device_and_needs_a_command() {
    let with_device = "[[macros]]\nid = \"call\"\nlabel = \"Call\"\nkind = \"mic\"\ndevice = \"usb-mic\"\n[macros.of]\ncommand = \"call-tool\"\n";
    let error = MacroRegistry::from_toml(with_device)
        .expect_err("a device and a program")
        .to_string();
    assert!(error.contains("field 'device' is not valid"), "{error}");
    let no_command =
        "[[macros]]\nid = \"call\"\nlabel = \"Call\"\nkind = \"mic\"\n[macros.of]\nargs = []\n";
    let error = MacroRegistry::from_toml(no_command)
        .expect_err("no command")
        .to_string();
    assert!(error.contains("field 'of.command' is required"), "{error}");
}

#[test]
fn the_mic_program_is_refused_for_every_other_kind() {
    for kind in [
        "command", "hotkey", "url", "script", "sound", "lock", "sleep",
    ] {
        let text = format!(
            "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"{kind}\"\n{}\n[macros.of]\ncommand = \"call-tool\"\n",
            match kind {
                "hotkey" => "keys = [\"x\"]",
                "url" => "url = \"https://example.com\"",
                "script" => "interpreter = \"sh\"\nscript = \"true\"",
                _ => "",
            }
        );
        let error = MacroRegistry::from_toml(&text).expect_err(kind).to_string();
        assert!(
            error.contains("field 'of' is not valid for kind"),
            "{kind}: {error}"
        );
    }
}

#[test]
fn a_mic_program_is_written_and_read_back_the_same() {
    let text = "[[macros]]\nid = \"call\"\nlabel = \"Call\"\nkind = \"mic\"\n[macros.of]\ncommand = \"call-tool\"\nargs = [\"--room\", \"1\"]\n";
    let registry = MacroRegistry::from_toml(text).expect("valid macros");
    let written = registry.to_toml();
    assert!(written.contains("[macros.of]"), "{written}");
    let again = MacroRegistry::from_toml(&written).expect("written file loads");
    assert_eq!(again, registry);
}
