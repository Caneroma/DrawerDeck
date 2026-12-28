use super::*;
use std::fs;

fn program() -> PathBuf {
    PathBuf::from("/opt/DrawerDeck/deck-host")
}

fn commands_of(path: &Path, event: &str) -> Vec<String> {
    let value: Value = serde_json::from_slice(&fs::read(path).expect("read")).expect("json");
    value["hooks"][event]
        .as_array()
        .map(|list| {
            list.iter()
                .flat_map(|element| element["hooks"].as_array().cloned().unwrap_or_default())
                .filter_map(|hook| hook["command"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_command_text_is_constant_and_holds_no_port_secret_or_version() {
    let text = command_text(&program());
    assert_eq!(text, "/opt/DrawerDeck/deck-host drawerdeck-codex-hook");
    assert_eq!(text, command_text(&program()));
    assert!(!text.contains("secret") && !text.contains("47653") && !text.contains("0."));
    assert_eq!(
        command_text(Path::new("/my apps/deck's host")),
        "'/my apps/deck'\\''s host' drawerdeck-codex-hook"
    );
    assert_eq!(
        command_windows_text(Path::new(r"C:\Apps\DrawerDeck\deck-desktop.exe")),
        r#""C:\Apps\DrawerDeck\deck-desktop.exe" drawerdeck-codex-hook"#
    );
}

#[test]
fn only_our_commands_are_ours() {
    assert!(is_our_command(
        "/opt/DrawerDeck/deck-host drawerdeck-codex-hook"
    ));
    assert!(is_our_command(
        "'/home/me/My Apps/DrawerDeck-x86_64.AppImage' drawerdeck-codex-hook"
    ));
    assert!(is_our_command(
        "'/home/me/My Deck.AppImage' drawerdeck-codex-hook"
    ));
    assert!(is_our_command(
        r#""C:\Apps\renamed.exe" drawerdeck-codex-hook"#
    ));
    assert!(!is_our_command("/opt/DrawerDeck/deck-host codex-hook"));
    assert!(!is_our_command(
        "/opt/DrawerDeck/deck-host drawerdeck-codex-hookx"
    ));
    assert!(!is_our_command(
        "/opt/DrawerDeck/deck-hostdrawerdeck-codex-hook"
    ));
    assert!(!is_our_command("drawerdeck-codex-hook"));
}

#[test]
fn switching_on_writes_one_entry_for_each_event_and_off_takes_it_out() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    assert_eq!(read_status(&path), Status::Off);
    apply(&path, &Change::On { program: program() }).expect("on");
    assert_eq!(read_status(&path), Status::On);
    for event in EVENTS {
        assert_eq!(
            commands_of(&path, event),
            vec!["/opt/DrawerDeck/deck-host drawerdeck-codex-hook"],
            "{event}"
        );
    }
    assert!(
        !dir.path().join(COPY_NAME).exists(),
        "nothing existed before, so nothing is copied"
    );
    let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        value["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"],
        65
    );
    assert_eq!(value["hooks"]["SessionEnd"][0]["hooks"][0]["timeout"], 3);

    let on_text = fs::read(&path).unwrap();
    apply(&path, &Change::On { program: program() }).expect("again");
    assert_eq!(
        fs::read(&path).unwrap(),
        on_text,
        "already there: nothing changes"
    );

    apply(&path, &Change::Off).expect("off");
    assert_eq!(read_status(&path), Status::Off);
    let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(value.get("hooks").is_none(), "{value}");
}

#[test]
fn foreign_entries_stay_in_their_order_and_the_file_is_copied_first() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    let original = r#"{"model":"x","hooks":{"Stop":[{"hooks":[{"type":"command","command":"/usr/bin/first"}]},{"hooks":[{"type":"command","command":"/usr/bin/second"}]}],"Notify":[]}}"#;
    fs::write(&path, original).unwrap();
    apply(&path, &Change::On { program: program() }).expect("on");
    assert_eq!(
        commands_of(&path, "Stop"),
        vec![
            "/usr/bin/first",
            "/usr/bin/second",
            "/opt/DrawerDeck/deck-host drawerdeck-codex-hook"
        ]
    );
    assert_eq!(
        fs::read_to_string(dir.path().join(COPY_NAME)).unwrap(),
        original
    );
    apply(&path, &Change::Off).expect("off");
    assert_eq!(
        commands_of(&path, "Stop"),
        vec!["/usr/bin/first", "/usr/bin/second"]
    );
    let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["model"], "x");
    assert_eq!(value["hooks"]["Notify"], json!([]));
    assert!(value["hooks"].get("PermissionRequest").is_none());
}

#[test]
fn an_unexpected_form_is_refused_and_not_touched() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    for text in [
        "[]",
        "not json",
        r#"{"hooks":[]}"#,
        r#"{"hooks":{"Stop":{}}}"#,
        r#"{"hooks":{"Stop":[{"hooks":{}}]}}"#,
    ] {
        fs::write(&path, text).unwrap();
        assert!(
            apply(&path, &Change::On { program: program() }).is_err(),
            "{text}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert!(matches!(read_status(&path), Status::Refused(_)), "{text}");
    }
    assert!(!dir.path().join(COPY_NAME).exists());
}

#[test]
fn switching_on_and_off_gives_back_the_same_bytes() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    let originals = [
        "{}",
        "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"Stop\": [\n      {\"hooks\": [{\"type\": \"command\", \"command\": \"/usr/bin/first\"}]}\n    ]\n  }\n}\n",
        "{\"z\": 1, \"a\": [true, null]}",
    ];
    for original in originals {
        fs::write(&path, original).unwrap();
        apply(&path, &Change::On { program: program() }).expect("on");
        assert_eq!(read_status(&path), Status::On);
        apply(&path, &Change::Off).expect("off");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }
}

#[test]
fn a_change_keeps_the_rest_of_the_text_byte_for_byte_and_a_link_stays_a_link() {
    let dir = tempfile::tempdir().expect("dir");
    let target = dir.path().join("real-hooks.json");
    let original = "{\n  \"model\":  \"keep me\",\n  \"hooks\": {\"Stop\": []}\n}\n";
    fs::write(&target, original).unwrap();
    let link = dir.path().join("hooks.json");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).expect("link");
    #[cfg(not(unix))]
    fs::write(&link, original).unwrap();
    apply(&link, &Change::On { program: program() }).expect("on");
    let edited = fs::read_to_string(&target).unwrap();
    assert!(
        edited.starts_with("{\n  \"model\":  \"keep me\",\n  \"hooks\": {\"Stop\": ["),
        "{edited}"
    );
    #[cfg(unix)]
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        commands_of(&link, "Stop"),
        vec!["/opt/DrawerDeck/deck-host drawerdeck-codex-hook"]
    );
}

#[test]
fn post_tool_use_is_one_of_our_events_with_a_short_wait() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    apply(&path, &Change::On { program: program() }).expect("on");
    let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["hooks"]["PostToolUse"][0]["hooks"][0]["timeout"], 5);
    assert_eq!(
        commands_of(&path, "PostToolUse"),
        vec!["/opt/DrawerDeck/deck-host drawerdeck-codex-hook"]
    );
}

#[test]
fn switching_on_makes_codex_folder_when_codex_never_ran() {
    let dir = tempfile::tempdir().expect("dir");
    let home = dir.path().join("not-yet");
    let path = hooks_path(&home);
    apply(&path, &Change::On { program: program() }).expect("on");
    assert_eq!(read_status(&path), Status::On);
}

#[test]
fn the_program_of_a_real_install_is_ours_too() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(&dir.path().join("fresh"));
    apply(
        &path,
        &Change::On {
            program: PathBuf::from("/tmp/deck-desktop"),
        },
    )
    .expect("on");
    assert_eq!(read_status(&path), Status::On);
}

#[test]
fn a_renamed_program_is_switched_on_and_off_with_its_entries_replaced() {
    let dir = tempfile::tempdir().expect("dir");
    let path = hooks_path(dir.path());
    let renamed = PathBuf::from("/home/me/My Deck.AppImage");
    apply(&path, &Change::On { program: program() }).expect("on");
    apply(
        &path,
        &Change::On {
            program: renamed.clone(),
        },
    )
    .expect("on again, renamed");
    assert_eq!(read_status(&path), Status::On);
    for event in EVENTS {
        assert_eq!(
            commands_of(&path, event),
            vec!["'/home/me/My Deck.AppImage' drawerdeck-codex-hook"]
        );
    }
    apply(&path, &Change::Off).expect("off");
    assert_eq!(read_status(&path), Status::Off);
}
