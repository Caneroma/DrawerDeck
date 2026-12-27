//! Which buttons show the PC's mic level (`shows_mic_level`): a mic button of the
//! PC's own mic and a switch that reads the PC's mic. Not a talk tile, not a
//! mic of one program, not a named mic.

use crate::macros::MacroRegistry;

fn metadata_of(text: &str) -> deck_protocol::Macro {
    MacroRegistry::from_toml(text)
        .expect("valid macros")
        .metadata()
        .remove(0)
}

#[test]
fn a_mic_button_of_the_pc_shows_the_mic_level() {
    let text = "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n";
    assert!(metadata_of(text).shows_mic_level);
}

#[test]
fn a_switch_that_reads_the_pc_mic_shows_the_mic_level() {
    let text = "[[macros]]\nid = \"mute\"\nlabel = \"Mute\"\nkind = \"hotkey\"\nkeys = [\"m\"]\n\n[macros.switch]\nwhen = \"mic\"\n";
    assert!(metadata_of(text).shows_mic_level);
}

#[test]
fn a_named_mic_does_not_show_the_mic_level() {
    let text = "[[macros]]\nid = \"usb\"\nlabel = \"USB\"\nkind = \"mic\"\ndevice = \"usb-mic\"\n";
    assert!(!metadata_of(text).shows_mic_level);
}

#[test]
fn a_mic_of_one_program_does_not_show_the_mic_level() {
    let text = "[[macros]]\nid = \"call\"\nlabel = \"Call\"\nkind = \"mic\"\n[macros.of]\ncommand = \"call-tool\"\n";
    assert!(!metadata_of(text).shows_mic_level);
}

#[test]
fn a_talk_tile_does_not_show_the_mic_level() {
    let text = "[[macros]]\nid = \"talk\"\nlabel = \"Talk\"\nkind = \"talk\"\n";
    assert!(!metadata_of(text).shows_mic_level);
}

#[test]
fn a_command_button_does_not_show_the_mic_level() {
    let text =
        "[[macros]]\nid = \"run\"\nlabel = \"Run\"\nkind = \"command\"\ncommand = \"tool\"\n";
    assert!(!metadata_of(text).shows_mic_level);
}
