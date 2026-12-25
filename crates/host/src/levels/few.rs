//! A button of one of a few: the outputs it offers, their short labels and
//! pictures, and what the sound server says of them.

use super::outputs::{Availability, Outputs, Port, Sink};
use crate::macros::few::{FewOutput, FewSpec};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    pub name: String,
    pub port: Option<String>,
    pub label: String,
    pub icon: String,
    pub there: bool,
    /// The sound server's own long name of the output, for the PC's window only: it never goes to a device.
    pub long: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FewReading {
    pub chosen: Option<u32>,
    pub gone: Vec<u32>,
    pub default_known: bool,
}

/// The most characters of a device's own words on a label.
const WORDS_CHARS: usize = 14;

/// The short label of one output: the word for its kind, the device's own name
/// for a Bluetooth output, else the device's words cut to 14 characters.
pub fn short_label(sink: &Sink, port: Option<&Port>) -> String {
    let label = match base_word(sink, port) {
        Some("Bluetooth") => {
            // The word "Bluetooth" goes first when the device's name still fits beside it.
            let words = device_words(sink);
            if words.is_empty() {
                "Bluetooth".to_string()
            } else if words.chars().count() + "Bluetooth ".len() <= WORDS_CHARS {
                format!("Bluetooth {words}")
            } else {
                words
            }
        }
        Some(word) => word.to_string(),
        None => {
            let words = device_words(sink);
            if words.is_empty() {
                "Output".to_string()
            } else {
                words
            }
        }
    };
    // A label is one word of at most 14 characters on the button: a longer one is cut.
    label
        .chars()
        .take(WORDS_CHARS)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The word for the kind of output, from the Bluetooth bus, the port's type or
/// the sink's form factor. None when none of them says.
fn base_word(sink: &Sink, port: Option<&Port>) -> Option<&'static str> {
    let form = sink.form_factor.to_ascii_lowercase();
    if sink.bus.eq_ignore_ascii_case("bluetooth") || sink.name.starts_with("bluez_") {
        return Some("Bluetooth");
    }
    if let Some(port) = port {
        let kind = port.kind.to_ascii_lowercase();
        if kind.contains("hdmi") || kind.contains("displayport") {
            return Some(if form == "tv" || form == "monitor" {
                "Screen"
            } else {
                "HDMI"
            });
        }
        match kind.as_str() {
            "headphones" => return Some("Headphones"),
            "headset" => return Some("Headset"),
            "speaker" => return Some("Speakers"),
            _ => {}
        }
    }
    match form.as_str() {
        "headset" => Some("Headset"),
        "headphone" | "headphones" => Some("Headphones"),
        "speaker" => Some("Speakers"),
        "tv" | "monitor" => Some("Screen"),
        _ => None,
    }
}

/// The picture of a kind of output, as the picture name the library has.
fn picture_of(word: Option<&str>) -> &'static str {
    match word {
        Some("Headphones") => ":headphones",
        Some("Headset") => ":headset",
        Some("Screen" | "HDMI") => ":monitor",
        Some("Bluetooth") => ":bluetooth",
        _ => ":speaker-high",
    }
}

/// The device's own words, cut to 14 characters.
fn device_words(sink: &Sink) -> String {
    let cut: String = sink.description.trim().chars().take(WORDS_CHARS).collect();
    cut.trim_end().to_string()
}

/// One output a button of one of a few can choose: a sink, or one port of a sink
/// that has several. `there` is whether the sound server lists it as available now.
pub fn offered(outputs: &Outputs) -> Vec<Offered> {
    let mut items: Vec<(Offered, Option<&'static str>, String)> = Vec::new();
    for sink in &outputs.sinks {
        if sink.ports.len() > 1 {
            for port in &sink.ports {
                let word = base_word(sink, Some(port));
                items.push((
                    Offered {
                        name: sink.name.clone(),
                        port: Some(port.name.clone()),
                        label: short_label(sink, Some(port)),
                        icon: picture_of(word).to_string(),
                        there: port.availability != Availability::NotAvailable,
                        long: sink.description.trim().to_string(),
                    },
                    word,
                    sink.description.clone(),
                ));
            }
        } else {
            let port = sink.ports.first();
            let word = base_word(sink, port);
            items.push((
                Offered {
                    name: sink.name.clone(),
                    port: None,
                    label: short_label(sink, port),
                    icon: picture_of(word).to_string(),
                    there: port.is_none_or(|port| port.availability != Availability::NotAvailable),
                    long: sink.description.trim().to_string(),
                },
                word,
                sink.description.clone(),
            ));
        }
    }
    // Two outputs with one label each get their device's own words instead.
    let labels: Vec<String> = items
        .iter()
        .map(|(item, _, _)| item.label.clone())
        .collect();
    for (item, _, description) in items.iter_mut() {
        let shared = labels.iter().filter(|label| **label == item.label).count() > 1;
        if shared {
            let words: String = description.trim().chars().take(WORDS_CHARS).collect();
            let words = words.trim_end();
            if !words.is_empty() {
                item.label = words.to_string();
            }
        }
    }
    items.into_iter().map(|(item, _, _)| item).collect()
}

/// Whether the sound server lists `output` as there now: its sink is listed, and
/// its port (when it has one) is listed and not "not available". A sink with one
/// port, or none, is there unless that one port is not available.
pub fn output_there(output: &FewOutput, outputs: &Outputs) -> bool {
    let Some(sink) = outputs.sinks.iter().find(|sink| sink.name == output.name) else {
        return false;
    };
    match &output.port {
        Some(port) => sink
            .ports
            .iter()
            .find(|known| known.name == *port)
            .is_some_and(|known| known.availability != Availability::NotAvailable),
        None => sink
            .ports
            .first()
            .filter(|_| sink.ports.len() == 1)
            .is_none_or(|known| known.availability != Availability::NotAvailable),
    }
}

/// What the sound server says of a button's outputs: the one that is the default
/// (when it is one of them), and the ones that are not there. Only the default
/// sink's active port counts for a port.
pub fn few_reading(spec: &FewSpec, outputs: &Outputs) -> FewReading {
    let there = |output: &FewOutput| output_there(output, outputs);
    let gone = spec
        .outputs
        .iter()
        .enumerate()
        .filter(|(_, output)| !there(output))
        .map(|(index, _)| index as u32 + 1)
        .collect();
    let chosen = outputs.default.as_deref().and_then(|default| {
        spec.outputs.iter().enumerate().find_map(|(index, output)| {
            if output.name != default || !there(output) {
                return None;
            }
            let active = outputs
                .sinks
                .iter()
                .find(|sink| sink.name == default)
                .and_then(|sink| sink.active_port.as_deref());
            let matches = match &output.port {
                Some(port) => active == Some(port.as_str()),
                None => true,
            };
            matches.then_some(index as u32 + 1)
        })
    });
    FewReading {
        chosen,
        gone,
        default_known: outputs.default.is_some(),
    }
}

#[cfg(test)]
#[path = "few_tests.rs"]
mod tests;
