//! Buttons that stay on or off: how `macros.toml` stores them, what a device is
//! told about them, and that a file without them is written as it always was.

use deck_host::macros::MacroRegistry;

fn load(text: &str) -> MacroRegistry {
    MacroRegistry::from_toml(text).expect("the file loads")
}

fn refused(text: &str) -> String {
    MacroRegistry::from_toml(text)
        .expect_err("the file is refused")
        .to_string()
}

const MIC: &str = r#"
[[macros]]
id = "mic"
label = "Mic"
kind = "mic"
"#;

#[test]
fn a_mic_and_a_sound_button_are_switches_that_say_on_and_muted() {
    let registry = load(&format!(
        "{MIC}\n[[macros]]\nid = \"sound\"\nlabel = \"Sound\"\nkind = \"sound\"\n"
    ));
    for told in registry.metadata() {
        assert!(told.is_switch, "{}", told.id);
        assert!(told.warn_when_off, "{}", told.id);
        assert_eq!(
            (told.on_word.as_str(), told.off_word.as_str()),
            ("On", "Muted")
        );
    }
}

#[test]
fn a_named_mic_is_kept_and_its_name_is_not_told_to_devices() {
    let text = format!("{MIC}device = \"alsa_input.usb-Secret_Headset\"\n");
    let registry = load(&text);
    let again = load(&registry.to_toml());
    assert!(
        again
            .to_toml()
            .contains("device = \"alsa_input.usb-Secret_Headset\"")
    );
    let told = format!("{:?}", registry.metadata());
    assert!(!told.contains("Secret"), "{told}");
}

#[test]
fn own_words_stand_in_a_table_of_the_button_and_are_read_back() {
    let text = format!("{MIC}\n[macros.switch]\non = \"Live\"\noff = \" Not live \"\n");
    let registry = load(&text);
    let told = &registry.metadata()[0];
    assert_eq!(
        (told.on_word.as_str(), told.off_word.as_str()),
        ("Live", "Not live")
    );
    let written = registry.to_toml();
    assert!(
        written.ends_with("kind = \"mic\"\n\n[macros.switch]\non = \"Live\"\noff = \"Not live\"\n"),
        "{written}"
    );
    assert_eq!(load(&written).to_toml(), written);
}

#[test]
fn a_button_whose_state_is_a_running_program_is_stored_and_says_on_and_off() {
    let text = r#"
[[macros]]
id = "vpn"
label = "VPN"
kind = "hotkey"
keys = ["ctrl", "v"]

[macros.switch]
when = "running"
command = "/usr/bin/tunnel"
args = ["--up"]
"#;
    let registry = load(text);
    let told = &registry.metadata()[0];
    assert!(told.is_switch && !told.warn_when_off);
    assert_eq!(
        (told.on_word.as_str(), told.off_word.as_str()),
        ("On", "Off")
    );
    let written = registry.to_toml();
    assert!(
        written.contains("when = \"running\"\ncommand = \"/usr/bin/tunnel\"\nargs = [\"--up\"]\n")
    );
    assert_eq!(load(&written).to_toml(), written);
    let shown = format!("{told:?}");
    assert!(!shown.contains("tunnel"), "{shown}");
}

#[test]
fn a_switch_read_from_the_mic_may_stand_on_keys_and_keeps_an_env_table_before_it() {
    let text = r#"
[[macros]]
id = "talk"
label = "Talk"
kind = "command"
command = "talk"

[macros.env]
A = "1"

[macros.switch]
when = "mic"
device = "desk"
"#;
    let written = load(text).to_toml();
    assert!(written.contains("[macros.env]\nA = \"1\"\n"), "{written}");
    assert!(
        written.ends_with("[macros.switch]\nwhen = \"mic\"\ndevice = \"desk\"\n"),
        "{written}"
    );
    assert_eq!(load(&written).to_toml(), written);
}

#[test]
fn a_table_that_cannot_be_read_is_refused_without_repeating_what_it_holds() {
    let keys = "[[macros]]\nid = \"k\"\nlabel = \"K\"\nkind = \"hotkey\"\nkeys = [\"a\"]\n\n[macros.switch]\n";
    for (table, part) in [
        ("on = \"Up\"\n", "when"),
        ("when = \"moon\"\n", "when"),
        ("when = \"running\"\n", "command"),
        ("when = \"mic\"\ncommand = \"x\"\n", "command"),
        (
            "when = \"running\"\ncommand = \"x\"\ndevice = \"d\"\n",
            "device",
        ),
        ("when = \"mic\"\nvolume = 1\n", "volume"),
    ] {
        let message = refused(&format!("{keys}{table}"));
        assert!(message.contains(part), "{table}: {message}");
    }
    let message = refused(&format!("{MIC}\n[macros.switch]\nwhen = \"sound\"\n"));
    assert!(message.contains("when"), "{message}");
    let long = "w".repeat(25);
    assert!(refused(&format!("{MIC}\n[macros.switch]\non = \"{long}\"\n")).contains("on"));
    for device in ["--secret", "", "secret\\u0007"] {
        let message = refused(&format!("{MIC}device = \"{device}\"\n"));
        assert!(!message.contains("secret"), "{message}");
    }
}

#[test]
fn a_mic_button_takes_nothing_that_starts_a_program_and_only_it_and_sound_take_a_device() {
    assert!(refused(&format!("{MIC}command = \"firefox\"\n")).contains("command"));
    assert!(refused(&format!("{MIC}keys = [\"a\"]\n")).contains("keys"));
    let program = "[[macros]]\nid = \"p\"\nlabel = \"P\"\ncommand = \"p\"\ndevice = \"d\"\n";
    assert!(refused(program).contains("device"));
}

/// What the app before this format wrote for these buttons, byte for byte.
const EARLIER: &str = r##"# Open Deck macros.
# Saved by Open Deck on this PC. Connected phones and tablets see each macro's
# label, description, group, icon, and color. They never see its keys, URL,
# command, arguments, working directory, or environment.

[[macros]]
id = "browser"
label = "Browser"
icon = ":globe"
color = "#74A8FF"
command = "firefox"
args = ["--new-window"]
timeout_secs = 90

[macros.env]
MOZ = "1"

[[macros]]
id = "copy"
label = "Copy"
confirm = true
kind = "hotkey"
keys = ["ctrl", "c"]

[[macros]]
id = "backup"
label = "Backup"
group = "Work"
kind = "script"
interpreter = "sh"
script = "echo hi"
"##;

#[test]
fn a_file_without_a_switch_is_written_as_it_was() {
    let registry = load(EARLIER);
    // The header names the app as it is now; every macro is written as it was.
    let renamed = EARLIER.replacen("Open Deck", "DrawerDeck", 2);
    assert_eq!(registry.to_toml(), renamed);
    assert!(registry.metadata().iter().all(|told| {
        !told.is_switch
            && !told.warn_when_off
            && told.on_word.is_empty()
            && told.off_word.is_empty()
    }));
}
