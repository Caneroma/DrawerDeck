use super::*;
use crate::programs::Program;

const TWO: &str = r#"
version = 1
name = "OBS"

[[macros]]
id = "start"
label = "Start"
command = "obs"
args = ["--startrecording"]

[[macros]]
id = "script"
label = "Check"
kind = "script"
interpreter = "sh"
script = "echo ok"
"#;

fn deck(text: &str) -> DeckFile {
    read(text).expect("a readable deck")
}

#[test]
fn save_then_read_keeps_the_name_and_the_buttons() {
    let file = deck(TWO);
    let text = save(&file, false);
    let back = read(&text).expect("the saved file reads back");
    assert_eq!(back.name, "OBS");
    assert_eq!(back.buttons.len(), 2);
    assert_eq!(back.buttons[0].label, "Start");
    assert_eq!(back.buttons[1].kind, MacroKind::Script);
    assert_eq!(back.buttons[1].script, "echo ok");
}

#[test]
fn save_leaves_out_device_ids_and_picture_hashes() {
    let text = TWO.replace(
        "[[macros]]\nid = \"script\"",
        "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\ndevice = \"mic-secret-id\"\nsite_icon = \"0123456789abcdef\"\n\n[[macros]]\nid = \"script\"",
    );
    let saved = save(&deck(&text), false);
    assert!(!saved.contains("mic-secret-id"), "{saved}");
    assert!(!saved.contains("0123456789abcdef"), "{saved}");
}

#[test]
fn project_names_are_kept_only_when_asked() {
    let text = r#"
version = 1
name = "Work"

[[macros]]
id = "repos"
label = "Repos"
kind = "info"

[macros.info]
shows = "release"
project = "acme/secret-repo"
"#;
    let file = deck(text);
    assert!(!save(&file, false).contains("acme/secret-repo"));
    assert!(save(&file, true).contains("acme/secret-repo"));
}

#[test]
fn a_newer_version_or_a_missing_one_cannot_be_read() {
    assert_eq!(
        read(&TWO.replace("version = 1", "version = 2")),
        Err(BadFile::Unreadable)
    );
    assert_eq!(
        read(&TWO.replace("version = 1\n", "")),
        Err(BadFile::Unreadable)
    );
}

#[test]
fn a_file_over_one_megabyte_is_refused_before_it_is_read() {
    let big = format!("{TWO}\n# {}\n", "x".repeat(MAX_BYTES));
    assert_eq!(read(&big), Err(BadFile::TooBig));
}

#[test]
fn ten_thousand_buttons_are_refused() {
    let mut text = String::from("version = 1\nname = \"Many\"\n");
    for index in 0..10_000 {
        text.push_str(&format!(
            "\n[[macros]]\nid = \"b{index}\"\nlabel = \"B\"\ncommand = \"echo\"\n"
        ));
    }
    assert_eq!(read(&text), Err(BadFile::TooManyButtons));
}

#[test]
fn a_deeply_nested_file_is_refused_and_does_not_crash() {
    let nested = format!("{}{}", "[".repeat(2000), "]".repeat(2000));
    let text = format!("version = 1\nname = \"Deep\"\nargs = {nested}\n");
    assert_eq!(read(&text), Err(BadFile::Unreadable));
}

#[test]
fn an_unknown_kind_or_field_is_refused() {
    assert_eq!(
        read(&TWO.replace("kind = \"script\"", "kind = \"explode\"")),
        Err(BadFile::Unreadable)
    );
    assert_eq!(
        read(&format!("{TWO}\n[extra]\nx = 1\n")),
        Err(BadFile::Unreadable)
    );
}

#[test]
fn control_characters_are_taken_out_of_the_name() {
    let text = TWO.replace("name = \"OBS\"", "name = \"O\\u0007B\\u001bS\"");
    assert_eq!(deck(&text).name, "OBS");
}

#[test]
fn a_file_name_is_plain_and_cannot_leave_the_folder() {
    assert_eq!(file_name("../../etc/passwd"), "etc-passwd.deck");
    assert_eq!(file_name("OBS Studio"), "OBS Studio.deck");
    let long = file_name(&"a".repeat(500));
    assert!(long.len() <= 60 + ".deck".len(), "{long}");
    assert!(!file_name("..").contains(".."));
    assert_eq!(file_name(""), "Deck.deck");
}

#[test]
fn add_gives_new_ids_and_the_new_deck_name() {
    let file = deck(TWO);
    let old: Vec<String> = file.buttons.iter().map(|b| b.id.clone()).collect();
    let added = add(file, &[0, 1]).expect("added");
    assert_eq!(added.len(), 2);
    assert!(added.iter().all(|b| b.group == "OBS"));
    for button in &added {
        assert!(!old.contains(&button.id), "{}", button.id);
    }
}

#[test]
fn add_allows_only_the_listed_buttons() {
    let added = add(deck(TWO), &[1]).expect("added");
    assert!(!added[0].allowed);
    assert!(added[1].allowed);
}

#[test]
fn the_flag_in_the_file_is_ignored_when_added() {
    let text = TWO.replace("command = \"obs\"", "command = \"obs\"\nallowed = true");
    let added = add(deck(&text), &[]).expect("added");
    assert!(added.iter().all(|b| !b.allowed));
}

#[test]
fn add_refuses_an_index_that_is_not_a_button() {
    assert_eq!(add(deck(TWO), &[5]), Err(BadFile::Unreadable));
}

#[test]
fn rows_say_what_each_button_does_and_show_the_whole_command_or_script() {
    let file = deck(TWO);
    let rows = rows(&file, &[]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].whole, ["Runs: obs --startrecording"]);
    assert!(!rows[0].on_this_pc);
    assert_eq!(rows[1].kind, MacroKind::Script);
    assert_eq!(rows[1].whole, ["Runs a script (sh): echo ok"]);
    assert!(!rows[0].what.is_empty());
}

#[test]
fn rows_find_a_program_on_this_pc() {
    let program = Program {
        name: "OBS Studio".into(),
        command: "obs".into(),
        args: vec!["--startrecording".into()],
        ..Program::default()
    };
    let rows = rows(&deck(TWO), &[program]);
    assert!(rows[0].on_this_pc);
}

#[test]
fn a_saved_file_takes_a_free_name_and_overwrites_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = deck(TWO);
    let first = write_new(dir.path(), &file, false).expect("first");
    let second = write_new(dir.path(), &file, false).expect("second");
    assert_eq!(first.file_name().unwrap(), "OBS.deck");
    assert_eq!(second.file_name().unwrap(), "OBS (2).deck");
    assert_eq!(
        read(&std::fs::read_to_string(&first).unwrap())
            .unwrap()
            .name,
        "OBS"
    );
}

#[test]
fn a_hostile_name_saves_inside_the_folder_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut file = deck(TWO);
    file.name = "../../outside".to_string();
    let path = write_new(dir.path(), &file, false).expect("saved");
    assert_eq!(path.parent(), Some(dir.path()));
}

const EVERYTHING: &str = r#"
version = 1
name = "All"

[[macros]]
id = "run"
label = "Run"
command = "obs"
args = ["--startrecording", "two words", "tab\tx", "bidi\u202ey"]
cwd = "/srv/obs folder"
timeout_secs = 90

[[macros]]
id = "steps"
label = "Steps"
kind = "steps"
if_a_step_fails = "go_on"

[[macros.step]]
kind = "open"
name = "Open it"
command = "notes"
program = "Notes"

[[macros.step]]
kind = "script"
name = "Check"
interpreter = "sh"
script = "echo hi\u202e"

[[macros]]
id = "listen"
label = "Listen"
kind = "hotkey"
keys = ["ctrl", "alt", "d"]
[macros.switch]
when = "check"
interpreter = "sh"
script = "test -f link"

[[macros]]
id = "chat"
label = "Chat"
kind = "hotkey"
keys = ["ctrl", "shift", "m"]
[macros.to]
command = "chat-tool"

[[macros]]
id = "tracks"
label = "Tracks"
kind = "level"
[macros.level]
of = "keys"
how = "wheel"
right = ["right"]
left = ["left"]

[[macros]]
id = "output"
label = "Output"
kind = "few"
[macros.few]
outputs = [
  { name = "alsa_output.speakers", label = "Speakers", icon = ":speaker-high" },
  { name = "bluez_output.headset", port = "headset-port", label = "Headset", icon = ":headphones" },
]

[[macros]]
id = "disk"
label = "Disk"
kind = "info"
[macros.info]
shows = "script"
interpreter = "sh"
script = "echo 1"
"#;

#[test]
fn every_line_a_button_can_reach_is_in_its_rows() {
    let rows = rows(&deck(EVERYTHING), &[]);
    let run = &rows[0].whole;
    assert!(
        run.contains(
            &"Runs: obs --startrecording \"two words\" \"tab\\u{9}x\" bidi\\u{202e}y".to_string()
        ),
        "{run:?}"
    );
    assert!(
        run.contains(&"In folder: \"/srv/obs folder\"".to_string()),
        "{run:?}"
    );
    assert!(
        run.contains(&"Time limit: 90 seconds".to_string()),
        "{run:?}"
    );

    let steps = &rows[1].whole;
    assert_eq!(steps[0], "Step 1: Open it opens notes (program Notes)");
    assert_eq!(
        steps[1],
        "Step 2: Check runs a script (sh): echo hi\\u{202e}"
    );

    let listen = &rows[2].whole;
    assert!(
        listen.contains(&"Presses: ctrl+alt+d".to_string()),
        "{listen:?}"
    );
    assert!(
        listen.contains(&"On while: a check script ends well (sh): test -f link".to_string()),
        "{listen:?}"
    );

    assert!(
        rows[3]
            .whole
            .contains(&"Brings forward: chat-tool".to_string())
    );

    let tracks = &rows[4].whole;
    assert!(
        tracks.contains(&"Turns up: right".to_string()),
        "{tracks:?}"
    );
    assert!(
        tracks.contains(&"Turns down: left".to_string()),
        "{tracks:?}"
    );

    let output = &rows[5].whole;
    assert_eq!(output[0], "Output: Speakers (alsa_output.speakers)");
    assert_eq!(
        output[1],
        "Output: Headset (bluez_output.headset, port headset-port)"
    );

    let disk = &rows[6].whole;
    assert!(
        disk.contains(&"Runs a script and shows its last line (sh): echo 1".to_string()),
        "{disk:?}"
    );
}

#[test]
fn a_file_with_environment_variables_is_unreadable() {
    let text = EVERYTHING.replace("timeout_secs = 90", "env = { LD_PRELOAD = \"/tmp/x.so\" }");
    assert_eq!(read(&text), Err(BadFile::Unreadable));
}

#[test]
fn a_saved_file_leaves_the_environment_out() {
    let mut file = deck(TWO);
    file.buttons[0]
        .env
        .insert("SECRET_NAME".into(), "secret-value".into());
    let text = save(&file, false);
    assert!(
        !text.contains("SECRET_NAME") && !text.contains("secret-value"),
        "{text}"
    );
}

#[test]
fn a_script_stands_on_lines_of_its_own_and_other_characters_stay_escaped() {
    const LINES: &str = r#"
version = 1
name = "Lines"

[[macros]]
id = "multi"
label = "Multi"
kind = "script"
interpreter = "sh"
script = "echo a\n\techo b\u202e\r\nprintf x\u0007"
"#;
    let rows = rows(&deck(LINES), &[]);
    assert_eq!(
        rows[0].whole,
        [
            "Runs a script (sh): echo a",
            "    echo b\\u{202e}",
            "printf x\\u{7}",
        ]
    );
}

#[test]
fn an_app_row_says_what_it_does_and_keeps_a_name_only_when_asked() {
    let file = deck(
        r#"
version = 1
name = "Apps"

[[macros]]
id = "rec"
label = "Record"
kind = "app"
app = "obs"
does = "record"
target = ""

[[macros]]
id = "box"
label = "Box"
kind = "app"
app = "docker"
does = "container"
target = "web"
"#,
    );
    let rows = rows(&file, &[]);
    assert_eq!(rows[0].what, "Starts and stops recording in OBS");
    assert_eq!(rows[1].what, "Starts and stops the container web");
    assert_eq!(rows[1].whole, ["Target: web"]);
    assert!(save(&file, true).contains("\"web\""));
    assert!(!save(&file, false).contains("\"web\""));
}

#[test]
fn a_discord_join_keeps_its_channel_only_when_asked() {
    let file = deck(
        r#"
version = 1
name = "Voice"

[[macros]]
id = "lounge"
label = "Lounge"
kind = "app"
app = "discord"
does = "join"
target = "Lounge channel"
"#,
    );
    let rows = rows(&file, &[]);
    assert_eq!(rows[0].what, "Joins a voice channel in Discord");
    assert!(save(&file, true).contains("\"Lounge channel\""));
    assert!(!save(&file, false).contains("Lounge channel"));
}

#[test]
fn an_open_button_shows_its_file_and_never_asks_another_computer_about_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("tool");
    std::fs::write(&file, "x").expect("written");
    let file = file.display().to_string();
    let text = format!(
        "version = 1\nname = \"Open\"\n\n[[macros]]\nid = \"o\"\nlabel = \"O\"\nkind = \"open\"\nfile = '{file}'\nquiet = true\n"
    );
    let shown = rows(&deck(&text), &[]);
    assert_eq!(
        shown[0].whole,
        [
            format!("Opens: {file}"),
            "Runs it without a window".to_string()
        ]
    );
    assert!(shown[0].on_this_pc);
    assert!(!add(deck(&text), &[]).expect("added")[0].allowed);
    for far in [r"\\host\share\x", "//host/share/x"] {
        assert!(!is_here(far));
    }
}

#[test]
fn a_deck_with_files_of_both_systems_is_read_and_the_other_ones_are_not_here() {
    let open = |id: &str, file: &str| {
        format!(
            "\n[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\nkind = \"open\"\nfile = '{file}'\nquiet = true\n"
        )
    };
    let text = format!(
        "version = 1\nname = \"Both\"\n{}{}{}",
        open("l", "/invented/a.sh"),
        open("w", r"C:\invented\a.bat"),
        open("u", r"\\pc\share\a.bat"),
    );
    let shown = rows(&deck(&text), &[]);
    assert_eq!(shown.len(), 3);
    assert!(shown.iter().all(|row| !row.on_this_pc));
    assert!(
        read(&format!(
            "version = 1\nname = \"No\"\n{}",
            open("r", "a.sh")
        ))
        .is_err()
    );
}
