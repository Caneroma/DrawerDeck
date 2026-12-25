//! A level button: `kind = "level"` with `[macros.level]` in `macros.toml`. Read,
//! checked and written back the same; older files read as before.

use deck_protocol::Control;

use crate::macros::MacroRegistry;
use crate::macros::level::{LevelHow, LevelOf};

fn level(body: &str) -> String {
    format!("[[macros]]\nid = \"vol\"\nlabel = \"Volume\"\nkind = \"level\"\n{body}")
}

fn error_of(text: &str) -> String {
    MacroRegistry::from_toml(text)
        .expect_err("the file is refused")
        .to_string()
}

#[test]
fn a_pc_wheel_reads_its_level_and_is_a_wheel_for_a_device() {
    let registry =
        MacroRegistry::from_toml(&level("\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n"))
            .expect("valid macros");
    let definition = registry.get("vol").expect("button");
    let spec = definition.level.as_ref().expect("a level");
    assert_eq!(spec.of, LevelOf::Pc);
    assert_eq!(spec.how, LevelHow::Wheel);
    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.control, Control::Wheel as i32);
    assert!(!metadata.blind);
    assert!(!metadata.is_switch);
}

#[test]
fn a_light_slider_is_a_slider_and_a_mic_level_is_read() {
    let registry = MacroRegistry::from_toml(&format!(
        "{}{}",
        level("\n[macros.level]\nof = \"light\"\nhow = \"slider\"\n"),
        "\n[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"level\"\n\n[macros.level]\nof = \"mic\"\nhow = \"wheel\"\n"
    ))
    .expect("valid macros");
    let metadata = registry.metadata();
    assert_eq!(metadata[0].control, Control::Slider as i32);
    assert_eq!(metadata[1].control, Control::Wheel as i32);
}

#[test]
fn a_program_level_needs_its_command_and_takes_arguments() {
    let registry = MacroRegistry::from_toml(&level(
        "\n[macros.level]\nof = \"program\"\nhow = \"wheel\"\ncommand = \"spotify\"\nargs = [\"--minimized\"]\n",
    ))
    .expect("valid macros");
    let spec = registry.get("vol").unwrap().level.clone().unwrap();
    assert_eq!(spec.command, "spotify");
    assert_eq!(spec.args, ["--minimized"]);

    let text = error_of(&level(
        "\n[macros.level]\nof = \"program\"\nhow = \"wheel\"\n",
    ));
    assert!(text.contains("command"), "{text}");
}

#[test]
fn keys_are_a_blind_wheel_with_a_right_and_a_left_chord() {
    let registry = MacroRegistry::from_toml(&level(
        "\n[macros.level]\nof = \"keys\"\nhow = \"wheel\"\nright = [\"ctrl\", \"right\"]\nleft = [\"left\"]\n",
    ))
    .expect("valid macros");
    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.control, Control::Wheel as i32);
    assert!(metadata.blind);
    let spec = registry.get("vol").unwrap().level.clone().unwrap();
    assert_eq!(spec.right, ["ctrl", "right"]);
    assert_eq!(spec.left, ["left"]);
}

#[test]
fn keys_need_both_chords_and_only_a_wheel() {
    let no_left = error_of(&level(
        "\n[macros.level]\nof = \"keys\"\nhow = \"wheel\"\nright = [\"right\"]\n",
    ));
    assert!(no_left.contains("left"), "{no_left}");

    let slider = error_of(&level(
        "\n[macros.level]\nof = \"keys\"\nhow = \"slider\"\nright = [\"right\"]\nleft = [\"left\"]\n",
    ));
    assert!(slider.contains("wheel"), "{slider}");

    let bad_key = error_of(&level(
        "\n[macros.level]\nof = \"keys\"\nhow = \"wheel\"\nright = [\"nonsense\"]\nleft = [\"left\"]\n",
    ));
    assert!(bad_key.contains("right"), "{bad_key}");
}

#[test]
fn a_level_refuses_fields_of_other_kinds_and_unknown_fields() {
    let chord = error_of(&level(
        "\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\nright = [\"right\"]\n",
    ));
    assert!(chord.contains("right"), "{chord}");

    let command = error_of(&level(
        "command = \"echo\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    ));
    assert!(command.contains("command"), "{command}");

    let unknown = error_of(&level(
        "\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\nspeed = 2\n",
    ));
    assert!(
        unknown.contains("level.speed") || unknown.contains("speed"),
        "{unknown}"
    );

    let of_top = error_of(&level(
        "of = \"pc\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    ));
    assert!(of_top.contains("'of'"), "{of_top}");
}

#[test]
fn a_level_needs_its_table_and_a_known_place_and_form() {
    let no_table = error_of(&level(""));
    assert!(no_table.contains("level"), "{no_table}");

    let bad_of = error_of(&level(
        "\n[macros.level]\nof = \"speakers\"\nhow = \"wheel\"\n",
    ));
    assert!(bad_of.contains("of"), "{bad_of}");

    let bad_how = error_of(&level("\n[macros.level]\nof = \"pc\"\nhow = \"knob\"\n"));
    assert!(bad_how.contains("how"), "{bad_how}");
}

#[test]
fn a_level_is_never_a_confirmed_button() {
    let text = error_of(&level(
        "confirm = true\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    ));
    assert!(text.contains("confirm"), "{text}");
}

#[test]
fn other_kinds_refuse_a_level_table() {
    let text = error_of(
        "[[macros]]\nid = \"run\"\nlabel = \"Run\"\ncommand = \"echo\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    );
    assert!(text.contains("level"), "{text}");
}

#[test]
fn levels_are_written_and_read_back_unchanged() {
    let registry = MacroRegistry::from_toml(&format!(
        "{}{}{}",
        level("\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n"),
        "\n[[macros]]\nid = \"spot\"\nlabel = \"Spot\"\nkind = \"level\"\n\n[macros.level]\nof = \"program\"\nhow = \"slider\"\ncommand = \"spotify\"\nargs = [\"--minimized\"]\n",
        "\n[[macros]]\nid = \"keys\"\nlabel = \"Keys\"\nkind = \"level\"\n\n[macros.level]\nof = \"keys\"\nhow = \"wheel\"\nright = [\"ctrl\", \"right\"]\nleft = [\"left\"]\n",
    ))
    .expect("valid macros");
    let text = registry.to_toml();
    assert!(text.contains("[macros.level]"), "{text}");
    let again = MacroRegistry::from_toml(&text).expect("written file loads");
    assert_eq!(again, registry);
}

#[test]
fn a_file_without_levels_reads_as_before() {
    let registry = MacroRegistry::from_toml(
        "[[macros]]\nid = \"echo\"\nlabel = \"Echo\"\ncommand = \"echo\"\n",
    )
    .expect("valid macros");
    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.control, Control::Button as i32);
    assert!(!metadata.blind);
    assert!(metadata.choices.is_empty());
}
