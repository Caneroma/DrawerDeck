//! The outputs a button of one of a few offers, their short labels and pictures,
//! and the state read from the sound server. Invented names only.

use super::{Offered, few_reading, offered, short_label};
use crate::levels::outputs::{Availability, Outputs, Port, Sink};
use crate::macros::few::{FewOutput, FewSpec};

fn port(name: &str, kind: &str, availability: Availability) -> Port {
    Port {
        name: name.to_string(),
        description: kind.to_string(),
        kind: kind.to_string(),
        availability,
    }
}

fn sink(name: &str, description: &str) -> Sink {
    Sink {
        name: name.to_string(),
        description: description.to_string(),
        form_factor: String::new(),
        bus: String::new(),
        icon_name: String::new(),
        ports: Vec::new(),
        active_port: None,
    }
}

/// One card with a speaker port (unplugged headphones port), and a second card.
fn listing(default: Option<&str>) -> Outputs {
    let mut card = sink("sink.card", "Built-in Audio");
    card.ports = vec![
        port("out-speaker", "Speaker", Availability::Unknown),
        port("out-headphones", "Headphones", Availability::NotAvailable),
    ];
    card.active_port = Some("out-speaker".to_string());
    Outputs {
        default: default.map(str::to_string),
        sinks: vec![card, sink("sink.other", "Other Card")],
    }
}

fn spec(outputs: &[(&str, Option<&str>, &str)]) -> FewSpec {
    FewSpec {
        outputs: outputs
            .iter()
            .map(|(name, port, label)| FewOutput {
                name: name.to_string(),
                port: port.map(str::to_string),
                label: label.to_string(),
                icon: String::new(),
            })
            .collect(),
    }
}

/// A label is at most 14 characters, even when the device's own words are long.
#[test]
fn a_label_is_cut_to_fourteen_characters_even_when_the_device_has_long_words() {
    let mut headset = sink("bluez_output.a", "An Extremely Long Headset Name");
    headset.bus = "bluetooth".into();
    let label = short_label(&headset, None);
    assert!(label.chars().count() <= 14 && !label.is_empty(), "{label}");
    assert_eq!(label, "An Extremely L");
}

#[test]
fn a_short_label_comes_from_the_port_type_and_the_sink_properties() {
    let mut speakers = sink("s", "Built-in");
    speakers.ports = vec![port("p", "Speaker", Availability::Unknown)];
    assert_eq!(
        short_label(&speakers, Some(&speakers.ports[0].clone())),
        "Speakers"
    );

    let headphones = port("p", "Headphones", Availability::Available);
    assert_eq!(
        short_label(&sink("s", "Built-in"), Some(&headphones)),
        "Headphones"
    );

    let headset = port("p", "Headset", Availability::Available);
    assert_eq!(short_label(&sink("s", "Card"), Some(&headset)), "Headset");

    let mut hdmi = sink("s", "Navi 31 HDMI/DP Audio");
    hdmi.form_factor = "tv".into();
    let hdmi_port = port("p", "HDMI / DisplayPort", Availability::Available);
    assert_eq!(short_label(&hdmi, Some(&hdmi_port)), "Screen");
    assert_eq!(short_label(&sink("s", "Card"), Some(&hdmi_port)), "HDMI");
}

#[test]
fn a_bluetooth_output_is_bluetooth_with_the_device_name() {
    let mut headset = sink("bluez_output.AA", "WH-1000XM4");
    headset.bus = "bluetooth".into();
    assert_eq!(
        short_label(&headset, None),
        "WH-1000XM4",
        "the name alone fits in 14"
    );
    let mut short = sink("bluez_output.CC", "Buds");
    short.bus = "bluetooth".into();
    assert_eq!(short_label(&short, None), "Bluetooth Buds");

    let mut unnamed = sink("bluez_output.BB", "");
    unnamed.bus = "bluetooth".into();
    assert_eq!(short_label(&unnamed, None), "Bluetooth");
}

#[test]
fn an_output_with_nothing_known_is_called_by_the_device_words_cut_to_14() {
    let words = short_label(&sink("s", "Family 17h HD Audio Controller"), None);
    assert_eq!(words, "Family 17h HD");
    assert!(words.chars().count() <= 14);
    assert_eq!(short_label(&sink("s", ""), None), "Output");
}

#[test]
fn outputs_that_share_a_label_get_their_devices_words() {
    let mut first = sink("a", "Built-in Audio Controller");
    first.ports = vec![port("p", "Headphones", Availability::Available)];
    let mut second = sink("b", "USB Headset Adapter");
    second.ports = vec![port("p", "Headphones", Availability::Available)];
    let listing = Outputs {
        default: None,
        sinks: vec![first, second],
    };
    let labels: Vec<String> = offered(&listing)
        .into_iter()
        .map(|item| item.label)
        .collect();
    assert_eq!(labels, ["Built-in Audio", "USB Headset Ad"]);
    assert!(labels.iter().all(|label| label.chars().count() <= 14));
}

#[test]
fn offered_outputs_are_the_ports_of_a_card_and_say_which_are_there() {
    let items: Vec<Offered> = offered(&listing(None));
    let shown: Vec<(&str, Option<&str>, &str, &str, bool)> = items
        .iter()
        .map(|item| {
            (
                item.name.as_str(),
                item.port.as_deref(),
                item.label.as_str(),
                item.icon.as_str(),
                item.there,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "sink.card",
                Some("out-speaker"),
                "Speakers",
                ":speaker-high",
                true
            ),
            (
                "sink.card",
                Some("out-headphones"),
                "Headphones",
                ":headphones",
                false
            ),
            ("sink.other", None, "Other Card", ":speaker-high", true),
        ]
    );
}

#[test]
fn a_reading_says_which_output_is_chosen_only_when_it_is_the_default() {
    let outputs = spec(&[
        ("sink.card", Some("out-speaker"), "Speakers"),
        ("sink.other", None, "Other"),
    ]);
    let reading = few_reading(&outputs, &listing(Some("sink.card")));
    assert_eq!(reading.chosen, Some(1));
    assert!(reading.gone.is_empty());

    let other = few_reading(&outputs, &listing(Some("sink.other")));
    assert_eq!(other.chosen, Some(2));

    let elsewhere = few_reading(&outputs, &listing(Some("sink.not.listed")));
    assert_eq!(
        elsewhere.chosen, None,
        "another output is the default: nothing is lit"
    );
}

#[test]
fn a_port_is_chosen_only_while_it_is_the_active_port() {
    let headphones = spec(&[("sink.card", Some("out-headphones"), "Headphones")]);
    let mut plugged = listing(Some("sink.card"));
    plugged.sinks[0].ports[1].availability = Availability::Available;
    assert_eq!(
        few_reading(&headphones, &plugged).chosen,
        None,
        "the speaker port is active"
    );
    plugged.sinks[0].active_port = Some("out-headphones".into());
    assert_eq!(few_reading(&headphones, &plugged).chosen, Some(1));
}

#[test]
fn an_output_that_is_not_there_is_gone_and_cannot_be_chosen() {
    let outputs = spec(&[
        ("sink.card", Some("out-headphones"), "Headphones"),
        ("sink.missing", None, "Dock"),
        ("sink.other", None, "Other"),
    ]);
    let reading = few_reading(&outputs, &listing(Some("sink.card")));
    assert_eq!(
        reading.gone,
        [1, 2],
        "a port that is not available, and a sink not listed"
    );
    assert_eq!(reading.chosen, None);
}

#[test]
fn an_output_that_comes_back_is_no_longer_gone() {
    let outputs = spec(&[("sink.card", Some("out-headphones"), "Headphones")]);
    let mut back = listing(None);
    back.sinks[0].ports[1].availability = Availability::Available;
    assert!(few_reading(&outputs, &back).gone.is_empty());
}

#[test]
fn the_default_being_unknown_is_not_claimed_as_a_choice() {
    let outputs = spec(&[("sink.card", None, "Card")]);
    let reading = few_reading(&outputs, &listing(None));
    assert_eq!(reading.chosen, None);
    assert!(!reading.default_known);
}
