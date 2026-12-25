//! The sound server's outputs as `pactl list sinks` and `pactl info` write them,
//! read with invented names only. Nothing here reads this PC's sound.

use super::{Availability, parse_default_sink, parse_sinks};

/// A laptop card with a speaker and a headphone port, a Bluetooth headset and a
/// screen's HDMI output, as the sound server lists them.
const SINKS: &str = "Sink #55
\tState: SUSPENDED
\tName: alsa_output.card-one.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tDriver: PipeWire
\tMute: no
\tVolume: front-left: 65536 / 100% / 0.00 dB,   front-right: 65536 / 100% / 0.00 dB
\tProperties:
\t\talsa.resolution_bits = \"16\"
\t\tdevice.form_factor = \"internal\"
\t\tdevice.bus = \"pci\"
\t\tdevice.icon_name = \"audio-card-analog-pci\"
\tPorts:
\t\tanalog-output-speaker: Speakers (type: Speaker, priority: 10000, availability unknown)
\t\tanalog-output-headphones: Headphones (type: Headphones, priority: 9000, not available)
\tActive Port: analog-output-speaker
\tFormats:
\t\tpcm

Sink #60
\tState: IDLE
\tName: bluez_output.AA_BB_CC_DD_EE_FF.1
\tDescription: WH-1000XM4
\tProperties:
\t\tdevice.bus = \"bluetooth\"
\t\tdevice.form_factor = \"headphone\"
\tFormats:
\t\tpcm

Sink #61
\tState: RUNNING
\tName: alsa_output.card-two.hdmi-stereo
\tDescription: Navi 31 HDMI/DP Audio
\tProperties:
\t\tdevice.form_factor = \"tv\"
\tPorts:
\t\thdmi-output-0: HDMI / DisplayPort (type: HDMI / DisplayPort, priority: 5900, available)
\tActive Port: hdmi-output-0
\tFormats:
\t\tpcm
";

const INFO: &str = "Server String: /run/user/1000/pulse/native
Server Version: 15.0.0
Default Sink: alsa_output.card-one.analog-stereo
Default Source: alsa_input.card-one.analog-stereo
";

#[test]
fn the_sinks_are_read_with_their_names_ports_and_properties() {
    let sinks = parse_sinks(SINKS);
    assert_eq!(sinks.len(), 3);

    let card = &sinks[0];
    assert_eq!(card.name, "alsa_output.card-one.analog-stereo");
    assert_eq!(card.description, "Built-in Audio Analog Stereo");
    assert_eq!(card.form_factor, "internal");
    assert_eq!(card.icon_name, "audio-card-analog-pci");
    assert_eq!(card.active_port.as_deref(), Some("analog-output-speaker"));
    let ports: Vec<(&str, &str, Availability)> = card
        .ports
        .iter()
        .map(|port| (port.name.as_str(), port.kind.as_str(), port.availability))
        .collect();
    assert_eq!(
        ports,
        [
            ("analog-output-speaker", "Speaker", Availability::Unknown),
            (
                "analog-output-headphones",
                "Headphones",
                Availability::NotAvailable
            ),
        ]
    );

    let bluetooth = &sinks[1];
    assert_eq!(bluetooth.bus, "bluetooth");
    assert!(bluetooth.ports.is_empty(), "a sink with no ports says so");
    assert_eq!(bluetooth.active_port, None);

    let screen = &sinks[2];
    assert_eq!(screen.ports[0].kind, "HDMI / DisplayPort");
    assert_eq!(screen.ports[0].availability, Availability::Available);
}

#[test]
fn a_port_line_without_an_availability_word_is_unknown_not_available() {
    let text = "Sink #1\n\tName: sink.one\n\tPorts:\n\t\tport-a: Line (type: Line, priority: 1)\n";
    let sinks = parse_sinks(text);
    assert_eq!(sinks[0].ports[0].availability, Availability::Unknown);
    assert_eq!(sinks[0].ports[0].kind, "Line");
}

#[test]
fn the_default_sink_is_read_from_the_server_info() {
    assert_eq!(
        parse_default_sink(INFO).as_deref(),
        Some("alsa_output.card-one.analog-stereo")
    );
    assert_eq!(parse_default_sink("Server Version: 15.0.0\n"), None);
}

#[test]
fn a_listing_that_is_empty_has_no_sinks() {
    assert!(parse_sinks("").is_empty());
}

/// The sound tools take each name as one argument: the module that calls them
/// never runs a shell and never moves a stream to another output.
#[test]
fn the_tools_are_called_with_argument_lists_and_never_move_a_stream() {
    let linux = include_str!("linux.rs");
    assert!(!linux.contains("move-sink-input"));
    assert!(!linux.contains("move_sink_input"));
    assert!(!linux.contains("sh -c"));
}

/// Records each command as its program and argument list, so that an argument
/// with spaces or control characters is seen as the one argument it is.
#[derive(Default)]
struct Recorder {
    calls: std::sync::Mutex<Vec<Vec<String>>>,
}

#[async_trait::async_trait]
impl crate::media::volume::CommandRunner for Recorder {
    async fn run(
        &self,
        program: &str,
        args: &[&str],
    ) -> Result<String, crate::media::volume::CommandError> {
        let mut call = vec![program.to_string()];
        call.extend(args.iter().map(|arg| arg.to_string()));
        self.calls.lock().unwrap().push(call);
        Ok(String::new())
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_name_with_spaces_is_one_argument_and_a_name_that_is_not_plain_is_refused() {
    use crate::levels::linux::{set_default_output_with, set_output_port_with};
    let recorder = Recorder::default();
    assert!(set_default_output_with(&recorder, "Built in Audio").await);
    assert!(set_output_port_with(&recorder, "Built in Audio", "out headphones").await);
    assert!(!set_default_output_with(&recorder, "two\nlines").await);
    assert!(!set_default_output_with(&recorder, "-option").await);
    assert!(!set_output_port_with(&recorder, "card", "port\tx").await);
    assert!(!set_output_port_with(&recorder, "", "port").await);
    let calls = recorder.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        [
            vec!["pactl", "set-default-sink", "Built in Audio"],
            vec!["pactl", "set-sink-port", "Built in Audio", "out headphones"],
        ]
    );
}

/// A port whose own description has a bracket of its own: the port's details are
/// the text after the last " (type: ", so the description keeps its brackets.
#[test]
fn a_port_description_with_brackets_keeps_them_and_its_type_is_read_from_the_details() {
    let text = "Sink #2\n\tName: sink.two\n\tPorts:\n\t\tanalog-output-lineout: Line Out (Rear) (type: Line, priority: 100, available)\n";
    let sinks = parse_sinks(text);
    let port = &sinks[0].ports[0];
    assert_eq!(port.name, "analog-output-lineout");
    assert_eq!(port.description, "Line Out (Rear)");
    assert_eq!(port.kind, "Line");
    assert_eq!(port.availability, Availability::Available);
}
