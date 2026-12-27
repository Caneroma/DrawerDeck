//! Claude Code's settings file: one entry added for the hook and taken out again, everything
//! else left byte for byte. Every test works in a temporary folder; the real settings are never
//! touched.

use std::path::{Path, PathBuf};

use super::{
    COPY_NAME, Change, SettingsError, Status, apply, check_edit, edit, read_status,
    with_change_before_rename,
};

const URL: &str = "http://127.0.0.1:47111/claude/ask";
const SECRET: &str = "aa11bb22cc33dd44ee55ff6600112233445566778899aabbccddeeff00112233";

fn on() -> Change {
    Change::On {
        url: URL.to_string(),
        secret: SECRET.to_string(),
    }
}

fn file(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("settings.json");
    std::fs::write(&path, text).expect("written");
    path
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).expect("read")
}

const WITH_OTHER_HOOKS: &str = "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"PermissionRequest\": [\n      {\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\": \"echo\"}]}\n    ],\n    \"PreToolUse\": []\n  },\n  \"env\": {\"A\": \"1\"}\n}\n";

#[test]
fn on_then_off_gives_back_the_same_bytes_when_others_were_there() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), WITH_OTHER_HOOKS);
    apply(&path, &on()).expect("on");
    let switched = text(&path);
    assert!(switched.contains("/claude/ask"), "the entry is there");
    assert!(
        switched.contains("\"command\": \"echo\""),
        "the other hook is untouched"
    );
    apply(&path, &Change::Off).expect("off");
    assert_eq!(text(&path), WITH_OTHER_HOOKS, "byte for byte as it was");
}

#[test]
fn on_then_off_gives_back_the_same_bytes_when_the_file_had_no_hooks() {
    let dir = tempfile::tempdir().expect("temp dir");
    let original = "{\"model\":\"x\"}";
    let path = file(dir.path(), original);
    apply(&path, &on()).expect("on");
    apply(&path, &Change::Off).expect("off");
    assert_eq!(text(&path), original);
}

#[test]
fn switching_on_twice_leaves_one_entry_with_the_new_secret() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), WITH_OTHER_HOOKS);
    apply(&path, &on()).expect("on");
    let second = Change::On {
        url: "http://127.0.0.1:47222/claude/ask".to_string(),
        secret: "ff".repeat(32),
    };
    apply(&path, &second).expect("on again");
    let switched = text(&path);
    assert_eq!(switched.matches("/claude/ask").count(), 1);
    assert!(switched.contains("47222") && !switched.contains("47111"));
}

#[test]
fn a_hook_of_another_address_is_not_taken_out() {
    let dir = tempfile::tempdir().expect("temp dir");
    let other = "{\"hooks\":{\"PermissionRequest\":[{\"matcher\":\"*\",\"hooks\":[{\"type\":\"http\",\"url\":\"http://127.0.0.1:9/other\"}]}]}}";
    let path = file(dir.path(), other);
    apply(&path, &on()).expect("on");
    apply(&path, &Change::Off).expect("off");
    assert_eq!(text(&path), other);
}

#[test]
fn a_file_that_is_not_an_object_is_refused_and_left_alone() {
    for bad in ["[]", "\"text\"", "{not json", ""] {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = file(dir.path(), bad);
        assert_eq!(
            apply(&path, &on()),
            Err(SettingsError::NotAnObject),
            "{bad}"
        );
        assert_eq!(text(&path), bad);
    }
}

#[test]
fn hooks_of_an_unexpected_form_are_refused_and_left_alone() {
    for bad in [
        "{\"hooks\": []}",
        "{\"hooks\": {\"PermissionRequest\": {}}}",
    ] {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = file(dir.path(), bad);
        assert!(
            matches!(apply(&path, &on()), Err(SettingsError::HooksUnexpected(_))),
            "{bad}"
        );
        assert_eq!(text(&path), bad);
    }
}

#[test]
fn a_copy_of_the_file_without_our_entry_is_made_at_every_switching_on_and_is_owner_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), WITH_OTHER_HOOKS);
    apply(&path, &on()).expect("on");
    let copy = dir.path().join(COPY_NAME);
    assert_eq!(
        std::fs::read_to_string(&copy).expect("copy"),
        WITH_OTHER_HOOKS,
        "the copy is the file without our entry"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&copy).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    apply(&path, &on()).expect("on again, with our entry in the file");
    assert_eq!(
        std::fs::read_to_string(&copy).expect("copy"),
        WITH_OTHER_HOOKS,
        "the copy never holds our entry"
    );
    apply(&path, &Change::Off).expect("off");
    let changed = WITH_OTHER_HOOKS.replace("\"x\"", "\"y\"");
    std::fs::write(&path, &changed).expect("the person changes the file");
    apply(&path, &on()).expect("on after a change");
    assert_eq!(
        std::fs::read_to_string(&copy).expect("copy"),
        changed,
        "a new switching on renews the copy"
    );
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names.iter().all(|name| !name.ends_with(".tmp")),
        "no temporary file is left: {names:?}"
    );
}

#[test]
fn a_copy_that_cannot_be_made_stops_the_switching_on_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), WITH_OTHER_HOOKS);
    // A folder where the copy should go: the copy cannot be moved over it.
    std::fs::create_dir(dir.path().join(COPY_NAME)).expect("blocker");
    assert_eq!(apply(&path, &on()), Err(SettingsError::Unwritable));
    assert_eq!(
        text(&path),
        WITH_OTHER_HOOKS,
        "the settings file is untouched"
    );
}

#[test]
fn a_broken_edit_is_refused_before_anything_is_written() {
    let good = edit(WITH_OTHER_HOOKS, &on()).expect("the right edit");
    assert!(check_edit(WITH_OTHER_HOOKS, &good, &on()).is_ok());
    let broken = [
        good.replace("\"env\": {\"A\": \"1\"}", "\"env\": {}"),
        good.replace("\"command\": \"echo\"", "\"command\": \"ls\""),
        good.replace("\"model\": \"x\"", "\"model\": \"y\""),
        good.replacen("/claude/ask", "/claude/other", 1),
        good.replacen(SECRET, &"ff".repeat(32), 1),
        good.replace("PermissionRequest", "PermissionDenied"),
        WITH_OTHER_HOOKS.to_string(),
        format!("{good}\n{{}}"),
        good.replacen("\"PreToolUse\": []", "\"PreToolUse\": [1]", 1),
    ];
    for bad in broken {
        assert!(
            matches!(
                check_edit(WITH_OTHER_HOOKS, &bad, &on()),
                Err(SettingsError::HooksUnexpected(_))
            ),
            "refused: {bad}"
        );
    }
    assert!(
        matches!(
            check_edit(&good, &good, &Change::Off),
            Err(SettingsError::HooksUnexpected(_))
        ),
        "Off with our entry still there is refused"
    );
    assert!(check_edit(&good, WITH_OTHER_HOOKS, &Change::Off).is_ok());
}

#[test]
fn an_entry_with_our_hook_and_another_loses_only_our_hook() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mixed = "{\"hooks\":{\"PermissionRequest\":[{\"matcher\":\"*\",\"hooks\":[{\"type\":\"command\",\"command\":\"keep\"},{\"type\":\"http\",\"url\":\"http://127.0.0.1:47111/claude/ask\",\"headers\":{\"X-DrawerDeck-Key\":\"old\"},\"timeout\":65}]}]}}";
    let path = file(dir.path(), mixed);
    apply(&path, &on()).expect("on");
    let switched = text(&path);
    assert_eq!(switched.matches("/claude/ask").count(), 1, "{switched}");
    assert!(switched.contains("\"command\":\"keep\""), "{switched}");
    assert_eq!(read_status(&path, None), Status::On { note: None });
    apply(&path, &Change::Off).expect("off");
    assert_eq!(
        text(&path),
        "{\"hooks\":{\"PermissionRequest\":[{\"matcher\":\"*\",\"hooks\":[{\"type\":\"command\",\"command\":\"keep\"}]}]}}"
    );
}

#[cfg(unix)]
#[test]
fn a_new_file_is_owner_only_and_an_existing_one_keeps_its_rights() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    apply(&path, &on()).expect("on");
    let mode = std::fs::metadata(&path).expect("meta").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let shared = file(dir.path(), "{}");
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    apply(&shared, &on()).expect("on");
    let kept = std::fs::metadata(&shared)
        .expect("meta")
        .permissions()
        .mode();
    assert_eq!(kept & 0o777, 0o644);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_followed_and_stays_a_link() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("real-settings.json");
    std::fs::write(&target, WITH_OTHER_HOOKS).expect("target");
    let link = dir.path().join("settings.json");
    std::os::unix::fs::symlink(&target, &link).expect("link");
    apply(&link, &on()).expect("on");
    assert!(
        std::fs::symlink_metadata(&link)
            .expect("meta")
            .file_type()
            .is_symlink()
    );
    assert!(
        text(&target).contains("/claude/ask"),
        "the target holds the entry"
    );
    apply(&link, &Change::Off).expect("off");
    assert_eq!(text(&target), WITH_OTHER_HOOKS);
}

#[test]
fn a_file_changed_meanwhile_is_read_again_and_never_overwritten_by_the_old_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), "{\"model\":\"x\"}");
    let other_path = path.clone();
    let mut changed_once = false;
    with_change_before_rename(&path, &on(), || {
        if !changed_once {
            changed_once = true;
            std::fs::write(&other_path, "{\"model\":\"y\",\"added\":true}").expect("changed");
        }
    })
    .expect("applied on the new text");
    let now = text(&path);
    assert!(
        now.contains("\"model\":\"y\"") && now.contains("\"added\":true"),
        "{now}"
    );
    assert!(now.contains("/claude/ask"));
}

#[test]
fn the_state_says_off_on_or_refused_and_notes_disabled_hooks() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    assert_eq!(
        read_status(&path, None),
        Status::Off { note: None },
        "no file is off"
    );
    let path = file(dir.path(), "{\"disableAllHooks\": true}");
    assert!(matches!(
        read_status(&path, None),
        Status::Off { note: Some(_) }
    ));
    apply(&path, &on()).expect("on");
    assert!(matches!(
        read_status(&path, None),
        Status::On { note: Some(_) }
    ));
    let bad = file(dir.path(), "[]");
    assert!(matches!(read_status(&bad, None), Status::Refused(_)));
}

/// A small fixed pseudo-random sequence (xorshift), so the made-up files are the same every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
}

const SPACING: [&str; 7] = ["", " ", "  ", "\n", "\r\n", "\t", " \r\n\t "];
const STRINGS: [&str; 9] = [
    r#""plain""#,
    r#""ünïcødé""#,
    r#""日本語""#,
    r#""say \"hi\"""#,
    r#""back\\slash""#,
    r#""tab\tinside""#,
    r#""🙂 emoji""#,
    r#""{[brackets]}""#,
    r#""a, b: c""#,
];

/// A made-up JSON value without any hook in it: nested, odd spacing, unicode, escaped quotes.
fn value(rng: &mut Rng, depth: usize) -> String {
    let space = rng.pick(&SPACING);
    match rng.below(if depth > 2 { 4 } else { 6 }) {
        0 => rng.pick(&STRINGS).to_string(),
        1 => rng
            .pick(&["0", "-1.5e3", "true", "false", "null", "42"])
            .to_string(),
        2 => format!("[{space}{}{space}]", value(rng, depth + 1)),
        3 => rng.pick(&["\"\"", "{}", "[]"]).to_string(),
        _ => {
            let keys = ["\"alpha\"", "\"beta \\\"q\\\"\"", "\"ключ\"", "\"k\\nx\""];
            let mut members = Vec::new();
            for key in keys.iter().take(1 + rng.below(keys.len())) {
                members.push(format!("{key}{space}:{space}{}", value(rng, depth + 1)));
            }
            format!("{{{space}{}{space}}}", members.join(&format!(",{space}")))
        }
    }
}

/// A hook of another kind (never ours), with a marker that tells it apart.
fn other_hook(rng: &mut Rng, marker: usize) -> String {
    match rng.below(3) {
        0 => format!(r#"{{"type":"command","command":"cmd-{marker}"}}"#),
        1 => format!(r#"{{"type":"http","url":"https://example.com/cmd-{marker}"}}"#),
        _ => format!(r#"{{"type":"http","url":"http://127.0.0.1:9/cmd-{marker}"}}"#),
    }
}

/// A made-up settings file. `ours` adds an entry of ours, alone or with another hook.
/// Lists and objects are never empty where the switch could take them away.
fn made_up_settings(rng: &mut Rng, ours: bool) -> (String, Vec<String>) {
    let mut markers = Vec::new();
    let mut members = vec![format!(
        "\"model\"{}:{}\"x\"",
        rng.pick(&SPACING),
        rng.pick(&SPACING)
    )];
    if rng.chance(2) {
        members.push(format!("\"env\":{}", value(rng, 0)));
    }
    if rng.chance(4) {
        members.push(format!("\"unknown\":{}", value(rng, 0)));
    }
    if rng.chance(4) {
        members.push(r#""disableAllHooks": false"#.to_string());
    }
    let mut hooks = Vec::new();
    if rng.chance(3) {
        hooks.push(format!("\"PreToolUse\": {}", value_list(rng, &mut markers)));
    }
    if rng.chance(3) {
        hooks.push(format!(
            "\"Notification\": {}",
            value_list(rng, &mut markers)
        ));
    }
    let mut elements = Vec::new();
    let count = 1 + rng.below(3);
    for _ in 0..count {
        elements.push(permission_element(rng, &mut markers, false));
    }
    let mut permission = elements;
    if ours {
        permission.insert(
            rng.below(permission.len() + 1),
            permission_element(rng, &mut markers, true),
        );
    }
    if !permission.is_empty() {
        hooks.push(format!("\"PermissionRequest\": [{}]", permission.join(",")));
    }
    if !hooks.is_empty() {
        let space = rng.pick(&SPACING);
        members.push(format!(
            "\"hooks\":{space}{{{}}}",
            hooks.join(&format!(",{space}"))
        ));
    }
    let eol = rng.pick(&["\n", "\r\n", " "]);
    let mut text = String::new();
    text.push_str(rng.pick(&SPACING));
    text.push('{');
    text.push_str(&members.join(&format!(",{eol}{}", rng.pick(&SPACING))));
    text.push_str(rng.pick(&SPACING));
    text.push('}');
    text.push_str(rng.pick(&SPACING));
    (text, markers)
}

fn value_list(rng: &mut Rng, markers: &mut Vec<String>) -> String {
    let mut items = Vec::new();
    for _ in 0..rng.below(3) {
        let marker = markers.len();
        markers.push(format!("cmd-{marker}"));
        items.push(other_hook(rng, marker));
    }
    format!("[{}]", items.join(","))
}

/// One entry of `PermissionRequest`: another's hooks, and ours when `ours` is set.
fn permission_element(rng: &mut Rng, markers: &mut Vec<String>, ours: bool) -> String {
    let mut hooks = Vec::new();
    if !ours || rng.chance(2) {
        let marker = markers.len();
        markers.push(format!("cmd-{marker}"));
        hooks.push(other_hook(rng, marker));
    }
    if ours {
        let port = 1024 + rng.below(60000);
        let secret = format!("{:064x}", rng.next());
        hooks.push(format!(
            r#"{{"type":"http","url":"http://127.0.0.1:{port}/claude/ask","headers":{{"X-DrawerDeck-Key":"{secret}"}},"timeout":65}}"#
        ));
    }
    format!(
        r#"{{"matcher":{},"hooks":[{}]}}"#,
        rng.pick(&[r#""*""#, r#""Bash""#, r#""Edit|Write""#]),
        hooks.join(",")
    )
}

#[test]
fn two_thousand_made_up_settings_files_come_back_as_they_were() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    for round in 0..2000 {
        let ours = round % 3 == 0;
        let (original, markers) = made_up_settings(&mut rng, ours);
        serde_json::from_str::<serde_json::Value>(&original)
            .unwrap_or_else(|error| panic!("the made-up file is JSON: {error}\n{original}"));
        std::fs::write(&path, &original).expect("written");
        apply(&path, &on()).expect("on");
        let switched = text(&path);
        assert_eq!(
            switched.matches("/claude/ask").count(),
            1,
            "one entry: {switched}"
        );
        assert_eq!(
            read_status(&path, None),
            Status::On { note: None },
            "{switched}"
        );
        apply(&path, &on()).expect("on twice");
        let twice = text(&path);
        assert_eq!(
            twice.matches("/claude/ask").count(),
            1,
            "still one: {twice}"
        );
        apply(&path, &Change::Off).expect("off");
        let back = text(&path);
        assert!(!back.contains("/claude/ask"), "{back}");
        for marker in &markers {
            assert!(back.contains(marker), "{marker} kept in {back}");
        }
        if !ours {
            assert_eq!(back, original, "round {round}: the same bytes");
        }
    }
}

#[test]
fn an_empty_list_the_file_already_had_is_taken_away_by_the_switch_off() {
    // The one known difference: the switch cannot tell its own empty list from one that was
    // there already, so an empty `PermissionRequest` (and an `hooks` that holds nothing else)
    // goes on the switch off. The check counts that as equal.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = file(dir.path(), "{\"hooks\":{\"PermissionRequest\":[]}}");
    apply(&path, &on()).expect("on");
    apply(&path, &Change::Off).expect("off");
    assert_eq!(text(&path), "{}");
}
