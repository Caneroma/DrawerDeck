//! The pretended level tools of a dev host: each kind is answered in memory, and
//! what is set is read back. The media and the input are the pretended ones too.

use std::sync::Arc;

use super::PRETEND_PROGRAM;
use crate::input::{InputController, MockInputSink};
use crate::levels::few::offered;
use crate::levels::pretend_tools;
use crate::media::{MediaService, MediaSettings, MockMediaBackend};

fn tools() -> (Arc<dyn crate::levels::LevelTools>, Arc<MockInputSink>) {
    let input_sink = Arc::new(MockInputSink::new());
    let input = InputController::new(input_sink.clone());
    let media = MediaService::start(Arc::new(MockMediaBackend::new()), MediaSettings::default());
    (pretend_tools(media, input), input_sink)
}

#[tokio::test]
async fn each_kind_of_level_is_pretended_and_reads_back_what_was_set() {
    let (tools, _) = tools();
    assert_eq!(tools.mic().await, Some(0.6));
    assert_eq!(tools.light().await, Some(0.7));
    assert!(tools.set_mic(0.25).await);
    assert!(tools.set_light(0.4).await);
    assert_eq!(tools.mic().await, Some(0.25));
    assert_eq!(tools.light().await, Some(0.4));

    let playing = tools.streams(PRETEND_PROGRAM, &[]).await.expect("listed");
    assert_eq!(playing.len(), 1);
    assert_eq!(playing[0].volume, Some(0.5));
    assert!(tools.set_stream(playing[0].id, 0.8).await);
    assert_eq!(
        tools.streams(PRETEND_PROGRAM, &[]).await.unwrap()[0].volume,
        Some(0.8)
    );
    assert!(tools.streams("spotify", &[]).await.unwrap().is_empty());
    assert!(!tools.set_stream(99, 0.2).await);

    assert!(tools.keys_available());
}

#[tokio::test]
async fn the_pc_sound_is_pretended_through_the_media_backend() {
    let (tools, _) = tools();
    assert!(tools.set_pc(0.35).await);
    assert_eq!(tools.pc().await, Some(0.35));
}

#[tokio::test]
async fn keys_go_to_the_pretended_input() {
    let (tools, sink) = tools();
    assert!(tools.press(&[], "right").await);
    assert!(
        !sink.calls().is_empty(),
        "the press reached the pretended input"
    );
}

#[tokio::test]
async fn the_outputs_are_speakers_a_headset_and_a_tv_that_is_not_connected() {
    let (tools, _) = tools();
    let listing = tools.outputs().await.expect("outputs are offered");
    let items = offered(&listing);
    let shown: Vec<(&str, bool)> = items
        .iter()
        .map(|item| (item.label.as_str(), item.there))
        .collect();
    assert_eq!(
        shown,
        [("Speakers", true), ("Headset", true), ("TV", false)]
    );

    assert!(tools.set_default_output("pretend-headset").await);
    assert_eq!(
        tools.outputs().await.unwrap().default.as_deref(),
        Some("pretend-headset")
    );
    assert!(!tools.set_default_output("pretend-missing").await);
    assert!(
        !tools
            .set_output_port("pretend-speakers", "no-such-port")
            .await
    );
}

/// A dev host is given `tools_for(true, ..)`: each kind reads the pretended value,
/// which this PC's own sound, microphone or brightness would not give.
#[tokio::test]
async fn a_dev_host_gets_the_pretended_tools_for_each_kind_and_never_the_system_ones() {
    let input = InputController::new(Arc::new(MockInputSink::new()));
    let media = MediaService::start(Arc::new(MockMediaBackend::new()), MediaSettings::default());
    let tools = crate::levels::tools_for(true, media, input);
    assert_eq!(tools.mic().await, Some(0.6), "the pretended microphone");
    assert_eq!(tools.light().await, Some(0.7), "the pretended brightness");
    assert_eq!(
        tools.streams(PRETEND_PROGRAM, &[]).await.unwrap()[0].volume,
        Some(0.5),
        "the pretended program"
    );
    assert!(tools.streams("spotify", &[]).await.unwrap().is_empty());
    let labels: Vec<String> = offered(&tools.outputs().await.unwrap())
        .into_iter()
        .map(|item| item.label)
        .collect();
    assert_eq!(labels, ["Speakers", "Headset", "TV"]);
}
