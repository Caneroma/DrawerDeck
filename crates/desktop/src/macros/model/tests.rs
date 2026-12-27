use super::*;
use crate::macros::colour::{SWATCHES, nearest_swatch};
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
    assert_eq!(form.program, "notes --new --quiet");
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
fn to_definition_trims_the_label_and_splits_the_program_line() {
    let form = MacroForm {
        label: "  Open notes  ".into(),
        program: "  notes   --new \"--my file\" ''  ".into(),
        ..MacroForm::default()
    };
    let built = form.to_definition(&[]);
    assert_eq!(built.label, "Open notes");
    assert_eq!(built.command, "notes");
    assert_eq!(built.args, ["--new", "--my file", ""]);
}

#[test]
fn an_unclosed_quote_in_the_program_line_is_reported_on_the_program_field() {
    let form = MacroForm {
        program: "\"C:\\Program Files\\app.exe".into(),
        ..valid_command_form()
    };
    let errors = form.validate(&[]);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, Field::Program);
    assert_eq!(errors[0].message, "A quote is not closed");
}

#[test]
fn a_program_line_with_quotes_round_trips_through_the_form() {
    let original = definition(json!({
        "id": "app", "label": "App", "kind": "command",
        "command": "C:\\Program Files\\App\\app.exe",
        "args": ["--new", "my file", ""],
    }));
    let form = MacroForm::from_definition(&original);
    assert_eq!(
        form.program,
        "\"C:\\Program Files\\App\\app.exe\" --new \"my file\" \"\""
    );
    assert_eq!(form.to_definition(&[]), original);
}

#[test]
fn a_web_address_typed_without_a_scheme_is_stored_with_one_and_the_field_keeps_it() {
    let form = MacroForm {
        label: "Video".into(),
        kind: MacroKind::Url,
        url: " youtube.com ".into(),
        ..MacroForm::default()
    };
    assert!(form.validate(&[]).is_empty());
    assert_eq!(form.url, " youtube.com ");
    assert_eq!(form.to_definition(&[]).url, "https://youtube.com");
    let local = MacroForm {
        url: "localhost:3000".into(),
        ..form.clone()
    };
    assert_eq!(local.to_definition(&[]).url, "http://localhost:3000");
}

#[test]
fn a_picture_name_is_a_valid_icon_and_a_long_symbol_is_not() {
    let named = MacroForm {
        icon: ":youtube-logo".into(),
        ..valid_command_form()
    };
    assert!(named.validate(&[]).is_empty());
    let bad = MacroForm {
        icon: ":YouTube".into(),
        ..valid_command_form()
    };
    let errors = bad.validate(&[]);
    assert_eq!(errors[0].field, Field::Icon);
    assert_eq!(
        errors[0].message,
        "Use a symbol of 4 characters or fewer, or a picture name such as :youtube-logo"
    );
}

#[test]
fn an_old_colour_is_kept_until_another_is_chosen() {
    let original = definition(json!({
        "id": "old", "label": "Old", "kind": "command",
        "command": "notes", "color": "#5EEAD4",
    }));
    let form = MacroForm::from_definition(&original);
    assert_eq!(form.to_definition(&[]).color, "#5EEAD4");
    assert_eq!(nearest_swatch(&form.colour), "#52CDEB");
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
    for timeout in ["", "3601", "abc", "-5", "1.5"] {
        let form = MacroForm {
            timeout: timeout.into(),
            ..valid_command_form()
        };
        let errors = form.validate(&[]);
        assert_eq!(fields(&errors), vec![Field::Timeout], "{timeout:?}");
    }
    for timeout in ["0", "1", " 3600 "] {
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
    assert_eq!(SWATCHES.len(), 7);
    assert!(SWATCHES.contains(&"#FF7A66"));
    assert!(SWATCHES.contains(&DEFAULT_COLOUR));
    assert_eq!(DEFAULT_COLOUR, "#52CDEB");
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

#[test]
fn a_scripts_stop_after_does_not_become_a_programs_limit() {
    let mut form = MacroForm::from_definition(&definition(json!({
        "id": "tidy", "label": "Tidy", "kind": "script",
        "interpreter": "sh", "script": "true", "timeout_secs": 60,
    })));
    form.kind = MacroKind::Command;
    form.program = "game".into();
    assert_eq!(form.to_definition(&[]).timeout_secs, NO_LIMIT);

    // A limit that the program's own entry has stays with it, there and back.
    let mut form = MacroForm::from_definition(&command_definition());
    form.kind = MacroKind::Script;
    form.timeout = "3600".into();
    form.kind = MacroKind::Command;
    assert_eq!(form.to_definition(&[]).timeout_secs, 45);
}

#[test]
fn a_mic_button_keeps_its_device_and_its_words_when_it_is_saved() {
    let original = definition(json!({
        "id": "mic", "label": "Mic", "kind": "mic", "device": "desk",
        "switch": {"on": "Live", "off": "Not live"},
    }));
    let form = MacroForm::from_definition(&original);
    assert_eq!(form.to_definition(&[]), original);
    assert!(form.validate(&[]).is_empty());
    let watched = definition(json!({
        "id": "talk", "label": "Talk", "kind": "hotkey", "keys": ["a"],
        "switch": {"when": {"mic": {"device": null}}},
    }));
    assert_eq!(
        MacroForm::from_definition(&watched).to_definition(&[]),
        watched
    );
}

#[test]
fn a_new_script_has_no_limit_and_a_stored_one_keeps_its_own() {
    let mut form = MacroForm {
        label: "Tidy".into(),
        kind: MacroKind::Script,
        interpreter: Some(Interpreter::Sh),
        script: "true".into(),
        ..MacroForm::default()
    };
    assert_eq!(form.to_definition(&[]).timeout_secs, NO_LIMIT);
    form.timeout = "30".into();
    assert_eq!(form.to_definition(&[]).timeout_secs, 30);

    for stored in [NO_LIMIT, 30, 45] {
        let mut definition = form.to_definition(&[]);
        definition.timeout_secs = stored;
        let form = MacroForm::from_definition(&definition);
        assert_eq!(form.to_definition(&[]), definition);
    }
}

#[test]
fn a_keys_button_that_holds_does_not_ask_first() {
    let original = definition(json!({
        "id": "talk", "label": "Talk", "kind": "hotkey", "keys": ["a"], "hold": true,
    }));
    let mut form = MacroForm::from_definition(&original);
    assert!(form.hold);
    assert_eq!(form.to_definition(&[]), original);
    form.confirm = true;
    assert!(!form.to_definition(&[]).confirm);
    assert!(form.validate(&[]).is_empty());
    // Nothing but keys can hold.
    form.kind = MacroKind::Url;
    form.url = "example.com".into();
    assert!(!form.to_definition(&[]).hold);
}

#[test]
fn a_keys_button_keeps_its_program_through_the_form_and_back() {
    let stored = definition(json!({
        "id": "send",
        "label": "Send",
        "kind": "hotkey",
        "keys": ["ctrl", "k"],
        "to": { "command": "discord", "args": ["--start-minimized"] }
    }));
    let form = MacroForm::from_definition(&stored);
    assert_eq!(form.to, stored.to, "the form holds the stored program");
    assert_eq!(form.to_definition(&[]).to, stored.to);
}

#[test]
fn a_kind_without_keys_does_not_keep_a_program() {
    let stored = definition(json!({
        "id": "send",
        "label": "Send",
        "kind": "hotkey",
        "keys": ["ctrl", "k"],
        "to": { "command": "discord" }
    }));
    let mut form = MacroForm::from_definition(&stored);
    form.kind = MacroKind::Url;
    form.url = "https://example.com".to_string();
    assert_eq!(form.to_definition(&[]).to, None);
}

#[test]
fn a_mic_program_is_kept_by_the_form_and_a_device_is_not_kept_with_it() {
    let mut definition = definition(serde_json::json!({
        "id": "call",
        "label": "Call",
        "kind": "mic",
    }));
    definition.of = Some(deck_host::macros::KeysTo {
        command: "call-tool".into(),
        args: vec!["--room".into(), "1".into()],
    });
    let form = MacroForm::from_definition(&definition);
    assert_eq!(form.of, definition.of, "the form holds the stored program");
    let stored = form.to_definition(&[]);
    assert_eq!(stored.of, definition.of, "the program survives a save");
    assert_eq!(stored.device, None);

    let mut with_device = form.clone();
    with_device.device = Some("usb-mic".into());
    let saved = with_device.to_definition(&[]);
    assert_eq!(saved.device, None, "a mic that has a program has no device");
    assert_eq!(saved.of, definition.of);
}

#[test]
fn a_mic_program_is_dropped_when_the_button_becomes_another_kind() {
    let mut form = valid_command_form();
    form.kind = MacroKind::Sound;
    form.of = Some(deck_host::macros::KeysTo {
        command: "call-tool".into(),
        args: Vec::new(),
    });
    let stored = form.to_definition(&[]);
    assert_eq!(stored.of, None, "a sound button has no program of a mic");
}

/// A stored level button: a wheel for the PC's sound.
fn level_definition() -> MacroDefinition {
    MacroRegistry::from_toml(
        "[[macros]]\nid = \"volume-wheel\"\nlabel = \"Volume\"\ngroup = \"Sound\"\nkind = \"level\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    )
    .expect("valid level")
    .macros()[0]
        .clone()
}

#[test]
fn a_stored_level_is_kept_by_the_form_and_by_every_change_made_in_it() {
    let stored = level_definition();
    let mut form = MacroForm::from_definition(&stored);
    assert_eq!(form.kind, MacroKind::Level);
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));

    // Changing the name, the colour and the group leaves the level as it was.
    form.label = "Loudness".to_string();
    form.colour = "#52CDEB".to_string();
    form.group = "Desk".to_string();
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));
    let changed = form.to_definition(std::slice::from_ref(&stored.id));
    assert_eq!(changed.kind, MacroKind::Level);
    assert_eq!(changed.level, stored.level);
    assert_eq!(changed.label, "Loudness");

    let registry = MacroRegistry::from_definitions(vec![changed.clone()]).expect("still valid");
    let again = MacroRegistry::from_toml(&registry.to_toml()).expect("written file loads");
    assert_eq!(
        again.get("volume-wheel").and_then(|d| d.level.clone()),
        stored.level
    );
}

#[test]
fn a_level_is_not_given_a_table_of_another_kind_when_it_is_saved() {
    let stored = level_definition();
    let form = MacroForm::from_definition(&stored);
    let saved = form.to_definition(&[]);
    assert!(saved.command.is_empty() && saved.keys.is_empty() && saved.of.is_none());
}

/// A stored button of one of a few: two outputs of one card, with ports.
fn few_definition() -> MacroDefinition {
    MacroRegistry::from_toml(
        "[[macros]]\nid = \"outputs\"\nlabel = \"Sound\"\ngroup = \"Sound\"\nkind = \"few\"\n\n[macros.few]\noutputs = [\n\
         { name = \"alsa_output.card\", port = \"analog-output-speaker\", label = \"Speakers\", icon = \":speaker-high\" },\n\
         { name = \"alsa_output.card\", port = \"analog-output-headphones\", label = \"Headphones\", icon = \":headphones\" },\n\
         ]\n",
    )
    .expect("valid few")
    .macros()[0]
        .clone()
}

#[test]
fn a_stored_one_of_a_few_keeps_its_outputs_through_every_change_made_in_the_form() {
    let stored = few_definition();
    let mut form = MacroForm::from_definition(&stored);
    assert_eq!(form.kind, MacroKind::Few);
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));

    form.label = "Output".to_string();
    form.colour = "#52CDEB".to_string();
    form.description = "Speakers or headphones".to_string();
    form.group = "Desk".to_string();
    form.icon = ":speaker-high".to_string();
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));
    let changed = form.to_definition(std::slice::from_ref(&stored.id));
    assert_eq!(changed.kind, MacroKind::Few);
    assert_eq!(changed.few, stored.few);
    assert_eq!(changed.label, "Output");

    let registry = MacroRegistry::from_definitions(vec![changed]).expect("still valid");
    let again = MacroRegistry::from_toml(&registry.to_toml()).expect("written file loads");
    assert_eq!(again.get("outputs").and_then(|d| d.few.clone()), stored.few);
}

#[test]
fn an_info_tile_keeps_its_table_when_it_is_renamed_in_the_window() {
    let registry = deck_host::macros::MacroRegistry::from_toml(
        "[[macros]]\nid = \"room\"\nlabel = \"Room\"\nkind = \"info\"\n\
         [macros.info]\nshows = \"disk\"\npath = \"/data\"\nwarn_over = 90\n",
    )
    .expect("valid macros");
    let original = registry.get("room").expect("the tile").clone();
    let mut form = MacroForm::from_definition(&original);
    form.label = "Disk".into();
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));
    let rebuilt = form.to_definition(&[]);
    assert_eq!(rebuilt.info, original.info);
    assert_eq!(rebuilt.label, "Disk");
    let written = deck_host::macros::MacroRegistry::from_definitions(vec![rebuilt])
        .expect("the renamed tile is valid")
        .to_toml();
    assert!(
        written.contains("[macros.info]\nshows = \"disk\"\npath = \"/data\"\nwarn_over = 90\n"),
        "{written}"
    );
}

const STEPS_BUTTON: &str = r#"
[[macros]]
id = "work-start"
label = "Start work"
kind = "steps"
if_a_step_fails = "go_on"

[[macros.step]]
kind = "open"
command = "/usr/bin/OBS.exe"
args = ["--minimized"]
program = "OBS"

[[macros.step]]
kind = "open"
url = "https://example.com/a?b=c"

[[macros.step]]
kind = "keys"
keys = ["ctrl", "1"]
name = "Scene one"

[[macros.step]]
kind = "keys"
keys = ["ctrl", "2"]
to = { command = "obs", args = ["--scene"] }

[[macros.step]]
kind = "volume"
volume = 60

[[macros.step]]
kind = "wait"
seconds = 3

[[macros.step]]
kind = "script"
interpreter = "sh"
script = "echo hello\necho bye\n"
"#;

#[test]
fn a_stored_steps_button_keeps_every_step_when_only_its_name_changes() {
    let registry = MacroRegistry::from_toml(STEPS_BUTTON).expect("valid macros");
    let original = registry.get("work-start").expect("the button").clone();
    assert_eq!(original.steps.len(), 7);
    let mut form = MacroForm::from_definition(&original);
    form.label = "Start work now".into();
    assert!(form.validate(&[]).is_empty(), "{:?}", form.validate(&[]));
    let rebuilt = form.to_definition(&[]);
    assert_eq!(rebuilt.steps, original.steps);
    assert_eq!(rebuilt.if_a_step_fails, original.if_a_step_fails);
    let written = MacroRegistry::from_definitions(vec![rebuilt])
        .expect("the renamed button is valid")
        .to_toml();
    assert_eq!(written.matches("[[macros.step]]").count(), 7, "{written}");
    assert!(written.contains("if_a_step_fails = \"go_on\""), "{written}");
}
