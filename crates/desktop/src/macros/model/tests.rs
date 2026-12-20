use super::*;
use serde_json::json;

fn definition(value: serde_json::Value) -> MacroDefinition {
    serde_json::from_value(value).expect("fixture parses")
}

fn command_definition() -> MacroDefinition {
    definition(json!({
        "id": "open-notes",
        "label": "Open notes",
        "description": "Opens the notes app",
        "group": "Work",
        "icon": "N",
        "color": "#60A5FA",
        "confirm": true,
        "kind": "command",
        "command": "notes",
        "args": ["--new", "--quiet"],
        "cwd": "/home/user",
        "timeout_secs": 45,
        "env": {"MODE": "fast"},
    }))
}

fn valid_command_form() -> MacroForm {
    MacroForm {
        label: "Open notes".into(),
        program: "notes".into(),
        ..MacroForm::default()
    }
}

fn fields(errors: &[FieldError]) -> Vec<Field> {
    errors.iter().map(|error| error.field).collect()
}

#[test]
fn default_form_has_no_panics_and_reports_the_missing_fields() {
    let form = MacroForm::default();
    let errors = form.validate(&[]);
    assert_eq!(fields(&errors), vec![Field::Label, Field::Program]);
    assert_eq!(form.to_definition(&[]).label, "");
}

#[test]
fn from_definition_then_to_definition_keeps_every_field() {
    let original = command_definition();
    let form = MacroForm::from_definition(&original);
    assert_eq!(form.arguments, "--new\n--quiet");
    assert_eq!(form.timeout, "45");
    let rebuilt = form.to_definition(&[]);
    assert_eq!(rebuilt, original);
}

#[test]
fn hotkey_and_url_definitions_round_trip() {
    let hotkey = definition(json!({
        "id": "mute-mic", "label": "Mute mic", "kind": "hotkey",
        "keys": ["ctrl", "shift", "m"],
    }));
    assert_eq!(
        MacroForm::from_definition(&hotkey).to_definition(&[]),
        hotkey
    );

    let link = definition(json!({
        "id": "docs", "label": "Docs", "kind": "url",
        "url": "https://example.com/docs",
    }));
    assert_eq!(MacroForm::from_definition(&link).to_definition(&[]), link);
}

#[test]
fn to_definition_drops_fields_that_belong_to_another_kind() {
    let form = MacroForm {
        label: "Mute".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["mute".into()],
        program: "stale".into(),
        url: "https://example.com".into(),
        arguments: "left over".into(),
        cwd: Some("/tmp".into()),
        ..MacroForm::default()
    };
    let built = form.to_definition(&[]);
    assert_eq!(built.keys, ["mute"]);
    assert!(built.command.is_empty());
    assert!(built.args.is_empty());
    assert!(built.url.is_empty());
    assert_eq!(built.cwd, None);
}

#[test]
fn to_definition_trims_the_label_and_drops_blank_argument_lines() {
    let form = MacroForm {
        label: "  Open notes  ".into(),
        program: " notes ".into(),
        arguments: "--new\n\n   \n--quiet\r\n".into(),
        ..MacroForm::default()
    };
    let built = form.to_definition(&[]);
    assert_eq!(built.label, "Open notes");
    assert_eq!(built.command, "notes");
    assert_eq!(built.args, ["--new", "--quiet"]);
}

#[test]
fn new_button_gets_an_id_from_its_label_unique_among_existing_ids() {
    let existing = vec!["open-notes".to_string(), "open-notes-2".to_string()];
    let built = valid_command_form().to_definition(&existing);
    assert_eq!(built.id, "open-notes-3");
    let first = valid_command_form().to_definition(&[]);
    assert_eq!(first.id, "open-notes");
}

#[test]
fn editing_keeps_the_existing_id() {
    let mut form = MacroForm::from_definition(&command_definition());
    form.label = "Renamed".into();
    let built = form.to_definition(&["open-notes".to_string()]);
    assert_eq!(built.id, "open-notes");
    assert_eq!(built.label, "Renamed");
}

#[test]
fn a_valid_form_has_no_errors() {
    assert!(valid_command_form().validate(&[]).is_empty());
    let hotkey = MacroForm {
        label: "Play".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["play_pause".into()],
        ..MacroForm::default()
    };
    assert!(hotkey.validate(&[]).is_empty());
    let link = MacroForm {
        label: "Docs".into(),
        kind: MacroKind::Url,
        url: "https://example.com/docs".into(),
        ..MacroForm::default()
    };
    assert!(link.validate(&[]).is_empty());
}

#[test]
fn empty_and_long_names_are_reported_on_the_label() {
    let blank = MacroForm {
        label: "   ".into(),
        ..valid_command_form()
    };
    let errors = blank.validate(&[]);
    assert_eq!(errors[0].field, Field::Label);
    assert_eq!(errors[0].message, "Give the button a name");

    let long = MacroForm {
        label: "x".repeat(MAX_LABEL_CHARS + 1),
        ..valid_command_form()
    };
    assert_eq!(long.validate(&[])[0].field, Field::Label);

    let exact = MacroForm {
        label: "x".repeat(MAX_LABEL_CHARS),
        ..valid_command_form()
    };
    assert!(exact.validate(&[]).is_empty());
}

#[test]
fn icon_longer_than_four_characters_is_reported() {
    let form = MacroForm {
        icon: "abcde".into(),
        ..valid_command_form()
    };
    assert_eq!(form.validate(&[])[0].field, Field::Icon);
    let symbol = MacroForm {
        icon: "🔊".into(),
        ..valid_command_form()
    };
    assert!(symbol.validate(&[]).is_empty());
}

#[test]
fn colour_must_be_a_six_digit_hex_value() {
    for colour in ["", "5EEAD4", "#5EEAD", "#GGGGGG"] {
        let form = MacroForm {
            colour: colour.into(),
            ..valid_command_form()
        };
        assert_eq!(form.validate(&[])[0].field, Field::Colour, "{colour:?}");
    }
}

#[test]
fn timeout_must_be_a_whole_number_from_one_to_3600() {
    for timeout in ["", "0", "3601", "abc", "-5", "1.5"] {
        let form = MacroForm {
            timeout: timeout.into(),
            ..valid_command_form()
        };
        let errors = form.validate(&[]);
        assert_eq!(fields(&errors), vec![Field::Timeout], "{timeout:?}");
    }
    for timeout in ["1", " 3600 "] {
        let form = MacroForm {
            timeout: timeout.into(),
            ..valid_command_form()
        };
        assert!(form.validate(&[]).is_empty(), "{timeout:?}");
    }
}

#[test]
fn command_needs_a_program() {
    let form = MacroForm {
        program: "  ".into(),
        ..valid_command_form()
    };
    let errors = form.validate(&[]);
    assert_eq!(errors[0].field, Field::Program);
    assert_eq!(errors[0].message, "Choose a program to run");
}

#[test]
fn hotkey_needs_a_chord() {
    let form = MacroForm {
        label: "Play".into(),
        kind: MacroKind::Hotkey,
        ..MacroForm::default()
    };
    let errors = form.validate(&[]);
    assert_eq!(fields(&errors), vec![Field::Hotkey]);
    assert_eq!(errors[0].message, "Press the keys this button should send");
}

#[test]
fn web_addresses_get_plain_sentences() {
    assert_eq!(url_problem(""), Some("Give the button a web address"));
    assert_eq!(
        url_problem("ftp://example.com"),
        Some("Web links must start with http:// or https://")
    );
    assert_eq!(
        url_problem("example.com"),
        Some("Web links must start with http:// or https://")
    );
    assert_eq!(
        url_problem("https://exa mple.com"),
        Some("Web links cannot contain spaces")
    );
    assert_eq!(
        url_problem("https://"),
        Some("Web links need a site name after http:// or https://")
    );
    assert_eq!(url_problem("HTTPS://example.com/a?b=c"), None);
}

#[test]
fn a_blank_web_address_fails_on_the_url_field() {
    let form = MacroForm {
        label: "Docs".into(),
        kind: MacroKind::Url,
        ..MacroForm::default()
    };
    let errors = form.validate(&[]);
    assert_eq!(fields(&errors), vec![Field::Url]);
}

#[test]
fn host_rules_back_up_the_form_checks() {
    let repeated = MacroForm {
        label: "Copy".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "ctrl".into(), "c".into()],
        ..MacroForm::default()
    };
    let errors = repeated.validate(&[]);
    assert_eq!(errors[0].field, Field::Hotkey);
    assert_eq!(errors[0].message, "Keys entry 2 repeats a modifier");

    let modifier_last = MacroForm {
        label: "Copy".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into()],
        ..MacroForm::default()
    };
    assert_eq!(modifier_last.validate(&[])[0].field, Field::Hotkey);
}

#[test]
fn a_duplicate_id_is_a_general_error() {
    let others = vec![command_definition()];
    let form = MacroForm {
        id: "open-notes".into(),
        label: "Another".into(),
        program: "notes".into(),
        ..MacroForm::default()
    };
    let errors = form.validate(&others);
    assert_eq!(fields(&errors), vec![Field::General]);
    assert_eq!(errors[0].message, "Duplicate macro id");
}

#[test]
fn host_error_keeps_only_the_problem_and_names_the_field() {
    let error = host_error("macro[2] (id 'x'): url must start with http:// or https://");
    assert_eq!(error.field, Field::Url);
    assert_eq!(error.message, "Url must start with http:// or https://");

    let plain = host_error("macro[0]: id is required");
    assert_eq!(plain.field, Field::General);
    assert_eq!(plain.message, "Id is required");

    assert_eq!(host_error("").field, Field::General);
}

#[test]
fn parse_hex_reads_six_digit_colours_only() {
    assert_eq!(parse_hex("#5EEAD4"), Some([0x5E, 0xEA, 0xD4]));
    assert_eq!(parse_hex("#5eead4"), Some([0x5E, 0xEA, 0xD4]));
    for text in [
        "", "#", "5EEAD4", "#5EEAD", "#5EEAD44", "#GGGGGG", " #5EEAD4", "#5EEAD4 ", "#é12345",
    ] {
        assert_eq!(parse_hex(text), None, "{text:?}");
    }
}

#[test]
fn swatches_are_valid_colours_the_host_accepts() {
    assert_eq!(SWATCHES.len(), 8);
    assert!(SWATCHES.contains(&"#DAFA9C"));
    assert!(SWATCHES.contains(&DEFAULT_COLOUR));
    for colour in SWATCHES {
        assert!(parse_hex(colour).is_some(), "{colour}");
        let form = MacroForm {
            colour: colour.into(),
            ..valid_command_form()
        };
        assert!(form.validate(&[]).is_empty(), "{colour}");
    }
}

#[test]
fn slug_makes_lowercase_dash_separated_ids() {
    assert_eq!(slug("Play / Pause"), "play-pause");
    assert_eq!(slug("  Mute  "), "mute");
    assert_eq!(slug("Mute 🔇"), "mute");
    assert_eq!(slug(""), "macro");
    assert_eq!(slug("🔇"), "macro");
    let long = slug(&"ab-".repeat(40));
    assert!(long.len() <= MAX_SLUG_CHARS);
    assert!(!long.ends_with('-'));
}

#[test]
fn unique_id_adds_a_number_until_the_id_is_free() {
    assert_eq!(unique_id("Mute", &[]), "mute");
    let taken = vec!["mute".to_string(), "mute-2".to_string()];
    assert_eq!(unique_id("Mute", &taken), "mute-3");
}

fn valid_script_form() -> MacroForm {
    MacroForm {
        label: "Open home".into(),
        kind: MacroKind::Script,
        interpreter: Some(Interpreter::Sh),
        script: "xdg-open \"$HOME\"\n".into(),
        ..MacroForm::default()
    }
}

#[test]
fn a_valid_script_form_has_no_errors() {
    assert!(valid_script_form().validate(&[]).is_empty());
}

#[test]
fn script_definition_round_trips_with_interpreter_and_text_intact() {
    let script = definition(json!({
        "id": "open-home", "label": "Open home", "kind": "script",
        "interpreter": "powershell",
        "script": "  Start-Process $env:USERPROFILE\n\n  # keep indent\n",
    }));
    assert_eq!(
        MacroForm::from_definition(&script).to_definition(&[]),
        script
    );
}

#[test]
fn script_form_needs_an_interpreter_and_text() {
    let form = MacroForm {
        interpreter: None,
        script: "  \n".into(),
        ..valid_script_form()
    };
    let errors = form.validate(&[]);
    assert_eq!(fields(&errors), vec![Field::Interpreter, Field::Script]);
    assert_eq!(
        errors[0].message,
        "Choose the interpreter that runs this script"
    );
    assert_eq!(errors[1].message, "Write the script this button runs");
}

#[test]
fn script_text_is_limited_to_the_host_byte_limit_not_characters() {
    let too_long = MacroForm {
        script: "x".repeat(MAX_SCRIPT_BYTES + 1),
        ..valid_script_form()
    };
    let errors = too_long.validate(&[]);
    assert_eq!(fields(&errors), vec![Field::Script]);
    assert_eq!(errors[0].message, "Keep the script to 16384 bytes or fewer");

    let exact = MacroForm {
        script: "x".repeat(MAX_SCRIPT_BYTES),
        ..valid_script_form()
    };
    assert!(exact.validate(&[]).is_empty());

    // 9000 characters of two bytes each is 18000 bytes: over the limit.
    let multibyte = MacroForm {
        script: "é".repeat(9000),
        ..valid_script_form()
    };
    assert_eq!(fields(&multibyte.validate(&[])), vec![Field::Script]);
}

#[test]
fn script_definition_drops_fields_that_belong_to_other_kinds() {
    let form = MacroForm {
        program: "stale".into(),
        chord: vec!["mute".into()],
        url: "https://example.com".into(),
        cwd: Some("/tmp".into()),
        ..valid_script_form()
    };
    let built = form.to_definition(&[]);
    assert_eq!(built.interpreter, Some(Interpreter::Sh));
    assert!(built.command.is_empty());
    assert!(built.keys.is_empty());
    assert!(built.url.is_empty());
    assert_eq!(built.cwd, None);
    assert!(form.validate(&[]).is_empty());
}

#[test]
fn host_script_messages_map_to_the_script_fields() {
    assert_eq!(
        host_error("macro[0] (id 'x'): interpreter is required").field,
        Field::Interpreter
    );
    let error = host_error("macro[0] (id 'x'): script must be at most 16384 bytes");
    assert_eq!(error.field, Field::Script);
    assert_eq!(error.message, "Script must be at most 16384 bytes");
}

#[test]
fn a_site_icon_survives_loading_and_saving_a_web_link() {
    let icon = "0123456789abcdef";
    let saved = definition(json!({
        "id": "docs",
        "label": "Docs",
        "kind": "url",
        "url": "https://example.com/docs",
        "site_icon": icon,
    }));
    let form = MacroForm::from_definition(&saved);
    assert_eq!(form.site_icon.as_deref(), Some(icon));
    let rebuilt = form.to_definition(&[]);
    assert_eq!(rebuilt.site_icon.as_deref(), Some(icon));
}

#[test]
fn a_site_icon_is_kept_whatever_the_kind() {
    let form = MacroForm {
        kind: MacroKind::Command,
        label: "Open notes".into(),
        program: "notes".into(),
        site_icon: Some("0123456789abcdef".into()),
        ..MacroForm::default()
    };
    assert_eq!(
        form.to_definition(&[]).site_icon.as_deref(),
        Some("0123456789abcdef")
    );
}
