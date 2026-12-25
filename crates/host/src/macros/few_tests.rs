//! A one-of-a-few button: `kind = "few"` with `[macros.few]` in `macros.toml`. Read,
//! checked and written back the same; the outputs are names of the sound system
//! that stay on the PC, and what a device learns is only the labels and pictures.

use super::label_key;
use deck_protocol::Control;

use crate::macros::MacroRegistry;

fn few(body: &str) -> String {
    format!("[[macros]]\nid = \"outputs\"\nlabel = \"Sound\"\nkind = \"few\"\n{body}")
}

fn two_outputs() -> &'static str {
    "\n[macros.few]\noutputs = [\n\
     { name = \"alsa_output.card\", port = \"analog-output-speaker\", label = \"Speakers\", icon = \":speaker-high\" },\n\
     { name = \"alsa_output.card\", port = \"analog-output-headphones\", label = \"Headphones\", icon = \":headphones\" },\n\
     ]\n"
}

fn error_of(text: &str) -> String {
    MacroRegistry::from_toml(text)
        .expect_err("the file is refused")
        .to_string()
}

#[test]
fn outputs_read_with_their_labels_pictures_and_ports_and_are_one_of_a_few_for_a_device() {
    let registry = MacroRegistry::from_toml(&few(two_outputs())).expect("valid macros");
    let definition = registry.get("outputs").expect("button");
    let spec = definition.few.as_ref().expect("a few");
    assert_eq!(spec.outputs.len(), 2);
    assert_eq!(spec.outputs[0].name, "alsa_output.card");
    assert_eq!(
        spec.outputs[0].port.as_deref(),
        Some("analog-output-speaker")
    );
    assert_eq!(spec.outputs[1].label, "Headphones");
    assert_eq!(spec.outputs[1].icon, ":headphones");

    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.control, Control::OneOfAFew as i32);
    assert!(!metadata.blind);
    assert!(!metadata.is_switch);
    let choices: Vec<(u32, &str, &str)> = metadata
        .choices
        .iter()
        .map(|choice| (choice.id, choice.label.as_str(), choice.icon.as_str()))
        .collect();
    assert_eq!(
        choices,
        [
            (1, "Speakers", ":speaker-high"),
            (2, "Headphones", ":headphones")
        ]
    );
}

#[test]
fn an_output_without_a_port_is_the_whole_sink() {
    let registry = MacroRegistry::from_toml(&few(
        "\n[macros.few]\noutputs = [\n{ name = \"alsa_output.hdmi\", label = \"Screen\" },\n{ name = \"bluez_output.headset\", label = \"Bluetooth\" },\n]\n",
    ))
    .expect("valid macros");
    let spec = registry.get("outputs").unwrap().few.clone().unwrap();
    assert!(spec.outputs.iter().all(|output| output.port.is_none()));
    assert!(spec.outputs.iter().all(|output| output.icon.is_empty()));
}

#[test]
fn a_few_needs_two_to_four_outputs() {
    let one = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"A\" }]\n",
    ));
    assert!(one.contains("outputs"), "{one}");

    let five: String = (1..=5)
        .map(|n| format!("{{ name = \"sink{n}\", label = \"S{n}\" }},\n"))
        .collect();
    let too_many = error_of(&few(&format!("\n[macros.few]\noutputs = [\n{five}]\n")));
    assert!(too_many.contains("outputs"), "{too_many}");

    for count in [2, 4] {
        let body: String = (1..=count)
            .map(|n| format!("{{ name = \"sink{n}\", label = \"S{n}\" }},\n"))
            .collect();
        MacroRegistry::from_toml(&few(&format!("\n[macros.few]\noutputs = [\n{body}]\n")))
            .unwrap_or_else(|error| panic!("{count} outputs are allowed: {error}"));
    }
}

#[test]
fn an_output_needs_a_name_and_a_label_of_at_most_14_characters() {
    let no_name = error_of(&few(
        "\n[macros.few]\noutputs = [{ label = \"A\" }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(no_name.contains("name"), "{no_name}");

    let empty_name = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"\", label = \"A\" }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(empty_name.contains("name"), "{empty_name}");

    let no_label = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\" }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(no_label.contains("label"), "{no_label}");

    let long = "L".repeat(15);
    let long_label = error_of(&few(&format!(
        "\n[macros.few]\noutputs = [{{ name = \"a\", label = \"{long}\" }}, {{ name = \"b\", label = \"B\" }}]\n"
    )));
    assert!(long_label.contains("label"), "{long_label}");

    let fourteen = "L".repeat(14);
    MacroRegistry::from_toml(&few(&format!(
        "\n[macros.few]\noutputs = [{{ name = \"a\", label = \"{fourteen}\" }}, {{ name = \"b\", label = \"B\" }}]\n"
    )))
    .expect("a label of 14 characters is kept");
}

/// Labels are compared with Unicode case folding: "É" and "é" are the same label.
#[test]
fn two_labels_that_differ_only_in_unicode_case_are_the_same_label() {
    assert!(label_key(" É ") == label_key("é"));
    let same = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"Écouteurs\" }, { name = \"b\", label = \"écouteurs\" }]\n",
    ));
    assert!(same.contains("same"), "{same}");
}

/// Two outputs never share a label, whatever their case: a button of one of a few shows
/// each output by its word, and two equal words would not tell them apart.
#[test]
fn two_outputs_never_have_the_same_label() {
    let same = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"Speakers\" }, { name = \"b\", label = \" speakers \" }]\n",
    ));
    assert!(same.contains("label"), "{same}");
    assert!(same.contains("same"), "{same}");
}

#[test]
fn a_name_or_port_is_one_plain_argument_or_refused() {
    // Spaces are kept: the name is one argument of the sound tool, never a shell's words.
    MacroRegistry::from_toml(&few(
        "\n[macros.few]\noutputs = [{ name = \"Built in Audio\", label = \"A\" }, { name = \"b\", label = \"B\" }]\n",
    ))
    .expect("a name with a space is one argument");

    for bad in ["a\nb", "a\tb", "a\u{7}b", "-option", "a\u{0}b"] {
        let text = format!(
            "\n[macros.few]\noutputs = [{{ name = \"{}\", label = \"A\" }}, {{ name = \"b\", label = \"B\" }}]\n",
            bad.replace('\n', "\\n")
                .replace('\t', "\\t")
                .replace('\u{7}', "\\u0007")
                .replace('\u{0}', "\\u0000")
        );
        let problem = error_of(&few(&text));
        assert!(problem.contains("name"), "{bad:?}: {problem}");
    }

    let port = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", port = \"x\\ny\", label = \"A\" }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(port.contains("port"), "{port}");
}

#[test]
fn the_same_output_twice_is_refused_and_one_card_with_two_ports_is_not() {
    let same = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"A\" }, { name = \"a\", label = \"B\" }]\n",
    ));
    assert!(same.contains("outputs"), "{same}");

    MacroRegistry::from_toml(&few(two_outputs())).expect("one card, two ports");
}

#[test]
fn an_icon_must_be_a_valid_icon_when_one_is_given() {
    let long = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"A\", icon = \"toolongicon\" }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(long.contains("icon"), "{long}");
}

#[test]
fn a_few_is_never_a_confirmed_button_and_refuses_the_fields_of_other_kinds() {
    let confirm = error_of(&few(&format!("confirm = true\n{}", two_outputs())));
    assert!(confirm.contains("confirm"), "{confirm}");

    let command = error_of(&few(&format!("command = \"echo\"\n{}", two_outputs())));
    assert!(command.contains("command"), "{command}");

    let level = error_of(&few(&format!(
        "{}\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
        two_outputs()
    )));
    assert!(level.contains("level"), "{level}");

    let unknown = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"A\" }, { name = \"b\", label = \"B\" }]\nspeed = 2\n",
    ));
    assert!(unknown.contains("speed"), "{unknown}");

    let unknown_output = error_of(&few(
        "\n[macros.few]\noutputs = [{ name = \"a\", label = \"A\", volume = 5 }, { name = \"b\", label = \"B\" }]\n",
    ));
    assert!(unknown_output.contains("volume"), "{unknown_output}");
}

#[test]
fn a_few_needs_its_table_and_other_kinds_refuse_it() {
    let no_table = error_of(&few(""));
    assert!(no_table.contains("few"), "{no_table}");

    let command = error_of(&format!(
        "[[macros]]\nid = \"run\"\nlabel = \"Run\"\ncommand = \"echo\"\n{}",
        two_outputs()
    ));
    assert!(command.contains("few"), "{command}");
}

#[test]
fn a_few_is_written_and_read_back_unchanged() {
    let registry = MacroRegistry::from_toml(&few(two_outputs())).expect("valid macros");
    let text = registry.to_toml();
    assert!(text.contains("[macros.few]"), "{text}");
    assert!(text.contains("alsa_output.card"), "{text}");
    let again = MacroRegistry::from_toml(&text).expect("written file loads");
    assert_eq!(again, registry);
}
