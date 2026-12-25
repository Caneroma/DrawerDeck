//! A device that has stopped reading but goes on sending. The queue to it fills,
//! and that must neither keep its connection open nor keep a mouse button or a key
//! down on the PC. A device that is only slow stays connected.
//!
//! The socket buffers are made small, so that a few thousand unread answers fill
//! everything between the host and the device.

mod common;

use std::collections::BTreeSet;
use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::input::{HoldTimes, InputCall};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    HoldKeysRequest, MouseButton, PointerButton, Scope, Stream, WatchRequest, envelope,
    input_event, request,
};

const BUTTONS: &str = r#"
[[macros]]
id = "talk"
label = "Talk"
kind = "hotkey"
keys = ["ctrl", "space"]
hold = true
"#;

/// More answers than the queue and the narrow buffers hold.
const FLOOD: u64 = 5_000;
/// A limit that a test does not reach: only what is under test can end the connection.
const NEVER: Duration = Duration::from_secs(600);

struct Limits {
    write: Option<Duration>,
    button_silence: Option<Duration>,
}

struct Pc {
    harness: Harness,
    device_id: String,
    phone: TestClient,
    /// The tasks that ran before the phone connected.
    tasks_before: usize,
}

fn tasks() -> usize {
    tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks()
}

/// A host with a narrow connection to one signed-in phone. Held keys go up only
/// when the connection lets them go, not by themselves.
async fn start(limits: Limits) -> Pc {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(BUTTONS).expect("valid buttons")),
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![
                Scope::UsageRead,
                Scope::SystemRead,
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::InputControl,
                Scope::ChatsRead,
            ],
        }),
        hold_times: HoldTimes {
            silence: NEVER,
            max: NEVER,
        },
        system_interval: Duration::from_millis(2),
        narrow: true,
        write_limit: limits.write,
        button_silence: limits.button_silence,
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    // What the host starts for itself has started.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let tasks_before = tasks();
    let mut phone = TestClient::connect_narrow(harness.addr, &harness.identity).await;
    let auth = authenticate_client(&mut phone, &creds, &device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    Pc {
        harness,
        device_id,
        phone,
        tasks_before,
    }
}

impl Pc {
    async fn watch(&mut self, stream: Stream) {
        let body = request::Body::Watch(WatchRequest {
            stream: stream as i32,
        });
        self.phone
            .send_envelope(&common::envelope(envelope::Body::Request(
                deck_protocol::Request {
                    id: 1,
                    body: Some(body),
                },
            )))
            .await;
    }

    async fn press_button(&mut self) {
        self.phone
            .send_input(input_event::Body::PointerButton(PointerButton {
                button: MouseButton::Left as i32,
                pressed: true,
            }))
            .await;
        until("the button is down", Duration::from_secs(3), || {
            self.button_down()
        })
        .await;
    }

    async fn hold_keys(&mut self) {
        let response = self
            .phone
            .send_request(
                2,
                request::Body::HoldKeys(HoldKeysRequest {
                    macro_id: "talk".to_string(),
                    again: false,
                }),
            )
            .await;
        assert!(response.ok, "{response:?}");
        assert!(!self.keys_down().is_empty());
    }

    fn connected(&self) -> bool {
        !self.harness.admin.connected_device_ids().is_empty()
    }

    fn button_down(&self) -> bool {
        self.harness
            .input_sink
            .calls()
            .iter()
            .rev()
            .find_map(|call| match call {
                InputCall::PointerButton(_, pressed) => Some(*pressed),
                _ => None,
            })
            .unwrap_or(false)
    }

    fn keys_down(&self) -> Vec<String> {
        let mut down = BTreeSet::new();
        for call in self.harness.input_sink.calls() {
            if let InputCall::Keys(modifiers, key, pressed) = call {
                for name in modifiers.iter().map(|m| format!("mod{m}")).chain(key) {
                    if pressed {
                        down.insert(name);
                    } else {
                        down.remove(&name);
                    }
                }
            }
        }
        down.into_iter().collect()
    }

    /// Fills everything on the way to the phone, which reads none of it.
    async fn fill(&mut self) {
        self.phone.flood(FLOOD).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

async fn until(what: &str, limit: Duration, mut done: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + limit;
    while !done() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "not in time: {what}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn a_removed_phone_that_has_stopped_reading_is_disconnected() {
    let mut pc = start(Limits {
        write: Some(NEVER),
        button_silence: None,
    })
    .await;
    pc.fill().await;
    assert!(pc.connected());
    assert!(pc.harness.remove_device(&pc.device_id));
    until("disconnected", Duration::from_secs(5), || !pc.connected()).await;
}

#[tokio::test]
async fn a_right_taken_from_a_phone_that_has_stopped_reading_ends_its_connection() {
    let mut pc = start(Limits {
        write: Some(NEVER),
        button_silence: None,
    })
    .await;
    pc.watch(Stream::Chats).await;
    pc.fill().await;
    assert!(pc.connected());
    assert!(pc.harness.set_chats_read(&pc.device_id, false));
    until("disconnected", Duration::from_secs(5), || !pc.connected()).await;
}

#[tokio::test]
async fn a_button_is_let_go_after_silence_though_the_queue_to_the_phone_is_full() {
    let mut pc = start(Limits {
        write: Some(NEVER),
        button_silence: Some(Duration::from_millis(500)),
    })
    .await;
    pc.press_button().await;
    pc.fill().await;
    until("the button is up", Duration::from_secs(3), || {
        !pc.button_down()
    })
    .await;
}

#[tokio::test]
async fn a_removal_lets_go_of_the_button_and_the_keys_before_anything_else_is_sent() {
    let mut pc = start(Limits {
        write: Some(NEVER),
        button_silence: Some(NEVER),
    })
    .await;
    pc.press_button().await;
    pc.hold_keys().await;
    // Streams alone fill the queue, so the host is waiting for the phone's next
    // message when the removal comes, and ending the chats still has to send.
    pc.watch(Stream::Chats).await;
    pc.watch(Stream::System).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(pc.button_down() && pc.connected());
    assert!(pc.harness.remove_device(&pc.device_id));
    until("all up", Duration::from_millis(1_500), || {
        !pc.button_down() && pc.keys_down().is_empty()
    })
    .await;
    until("disconnected", Duration::from_secs(8), || !pc.connected()).await;
}

#[tokio::test]
async fn a_phone_that_reads_nothing_is_given_up_and_holds_nothing_down() {
    let mut pc = start(Limits {
        write: Some(Duration::from_millis(500)),
        button_silence: Some(NEVER),
    })
    .await;
    pc.press_button().await;
    pc.hold_keys().await;
    pc.fill().await;
    until("disconnected", Duration::from_secs(5), || !pc.connected()).await;
    assert!(!pc.button_down(), "the button is still down");
    assert_eq!(pc.keys_down(), Vec::<String>::new());
}

#[tokio::test]
async fn nothing_of_a_silent_phone_that_reads_nothing_stays_behind() {
    let mut pc = start(Limits {
        write: Some(Duration::from_millis(500)),
        button_silence: None,
    })
    .await;
    for stream in [
        Stream::Usage,
        Stream::System,
        Stream::Macros,
        Stream::Media,
        Stream::Config,
        Stream::Chats,
    ] {
        pc.watch(stream).await;
    }
    until("disconnected", Duration::from_secs(10), || !pc.connected()).await;
    // Its connection, its writer, its forwarders and what only they kept running are gone.
    until("no task left", Duration::from_secs(5), || {
        tasks() <= pc.tasks_before
    })
    .await;
}

#[tokio::test]
async fn a_phone_that_reads_nothing_for_three_seconds_and_goes_on_stays() {
    let mut pc = start(Limits {
        write: None,
        button_silence: None,
    })
    .await;
    pc.press_button().await;
    assert!(pc.phone.flood(FLOOD).await, "the pings did not all go out");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(pc.connected());
    assert!(pc.button_down(), "let go during a short pause");
    for answer in 0..FLOOD {
        let envelope = pc.phone.recv_envelope().await;
        assert!(
            matches!(envelope.body, Some(envelope::Body::Response(ref r)) if r.ok),
            "answer {answer}: {envelope:?}"
        );
    }
    assert!(pc.connected());
    let again = pc
        .phone
        .send_request(2, request::Body::Ping(Default::default()))
        .await;
    assert!(again.ok);
}
