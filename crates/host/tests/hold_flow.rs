//! Keys held by a finger on a button, over the real connection: they go down
//! once, come up when the finger lifts or the connection is gone or silent, and
//! a device can only let go of what it holds itself.

mod common;

use std::time::{Duration, Instant};

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::input::{HoldTimes, InputCall};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    HoldKeysRequest, ReleaseKeysRequest, Response, RunMacroRequest, Scope, StopMacroRequest,
    request,
};

const BUTTONS: &str = r#"
[[macros]]
id = "talk"
label = "Talk"
kind = "hotkey"
keys = ["ctrl", "space"]
hold = true

[[macros]]
id = "other"
label = "Other"
kind = "hotkey"
keys = ["ctrl", "b"]
hold = true

[[macros]]
id = "copy"
label = "Copy"
kind = "hotkey"
keys = ["ctrl", "c"]
"#;

const CTRL: i32 = 1;

struct Pc {
    harness: Harness,
    creds: DeviceCreds,
    device_id: String,
    next_id: u64,
}

impl Pc {
    async fn start(scopes: &[Scope], hold_times: HoldTimes) -> Self {
        let creds = DeviceCreds::generate();
        let harness = start_harness(HostOptions {
            macros: Some(MacroRegistry::from_toml(BUTTONS).expect("valid buttons")),
            pre_paired: Some(PrePairedDevice {
                name: "Phone".to_string(),
                public_key_der: creds.public_key_der.clone(),
                scopes: scopes.to_vec(),
            }),
            hold_times,
            ..HostOptions::default()
        })
        .await;
        let device_id = harness.pre_paired.as_ref().unwrap().device_id.clone();
        Self {
            harness,
            creds,
            device_id,
            next_id: 0,
        }
    }

    async fn usual() -> Self {
        Self::start(&[Scope::MacrosRun], HoldTimes::default()).await
    }

    async fn phone(&self) -> TestClient {
        let mut client = self.harness.connect().await;
        authenticate_client(&mut client, &self.creds, &self.device_id).await;
        client
    }

    async fn send(&mut self, phone: &mut TestClient, body: request::Body) -> Response {
        self.next_id += 1;
        phone.send_request(self.next_id, body).await
    }

    async fn hold(&mut self, phone: &mut TestClient, id: &str, again: bool) -> Response {
        let body = request::Body::HoldKeys(HoldKeysRequest {
            macro_id: id.to_string(),
            again,
        });
        self.send(phone, body).await
    }

    async fn release(&mut self, phone: &mut TestClient, id: &str) -> Response {
        let body = request::Body::ReleaseKeys(ReleaseKeysRequest {
            macro_id: id.to_string(),
            keep: false,
        });
        self.send(phone, body).await
    }

    /// The keys that are down now, from everything the pretended PC was told.
    fn down(&self) -> Vec<String> {
        let mut down = std::collections::BTreeSet::new();
        for call in self.harness.input_sink.calls() {
            if let InputCall::Keys(modifiers, key, pressed) = call {
                let names = modifiers.iter().map(|m| format!("mod{m}")).chain(key);
                for name in names {
                    if pressed {
                        assert!(down.insert(name), "pressed twice");
                    } else {
                        assert!(down.remove(&name), "lifted what was not down");
                    }
                }
            }
        }
        down.into_iter().collect()
    }

    /// How long until no key is down.
    async fn until_all_up(&self) -> Duration {
        let asked = Instant::now();
        while !self.down().is_empty() {
            assert!(
                asked.elapsed() < Duration::from_secs(8),
                "{:?}",
                self.down()
            );
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        asked.elapsed()
    }
}

fn ok(response: Response) {
    assert!(response.ok, "{:?}", response.error);
}

fn code(response: Response) -> String {
    assert!(!response.ok);
    response.error.expect("an error").code
}

fn talk() -> Vec<String> {
    vec![format!("mod{CTRL}"), "space".to_string()]
}

#[tokio::test]
async fn keys_are_down_until_the_finger_lifts() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.down(), talk());
    ok(pc.hold(&mut phone, "talk", true).await);
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.down(), talk(), "pressed once however often it is said");
    ok(pc.release(&mut phone, "talk").await);
    assert!(pc.down().is_empty());
    // A second lift and a late sign change nothing.
    ok(pc.release(&mut phone, "talk").await);
    assert_eq!(code(pc.hold(&mut phone, "talk", true).await), "NOT_HELD");
    assert!(pc.down().is_empty());
}

#[tokio::test]
async fn a_phone_lets_go_only_of_what_it_holds_itself() {
    let mut pc = Pc::usual().await;
    let mut first = pc.phone().await;
    let mut second = pc.phone().await;
    ok(pc.hold(&mut first, "talk", false).await);
    ok(pc.release(&mut second, "talk").await);
    assert_eq!(pc.down(), talk());
    assert_eq!(code(pc.hold(&mut second, "talk", true).await), "NOT_HELD");

    ok(pc.hold(&mut second, "talk", false).await);
    ok(pc.release(&mut first, "talk").await);
    assert_eq!(pc.down(), talk(), "the second phone still holds them");
    ok(pc.release(&mut second, "talk").await);
    assert!(pc.down().is_empty());
}

#[tokio::test]
async fn a_key_two_buttons_share_stays_for_the_one_still_held() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.hold(&mut phone, "other", false).await);
    ok(pc.release(&mut phone, "talk").await);
    assert_eq!(pc.down(), ["b".to_string(), format!("mod{CTRL}")]);
    ok(pc.release(&mut phone, "other").await);
    assert!(pc.down().is_empty());
}

#[tokio::test]
async fn a_connection_that_ends_lets_go_at_once() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    phone.send_close().await;
    let took = pc.until_all_up().await;
    assert!(took < Duration::from_millis(500), "{took:?}");

    // Cut, with no goodbye.
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    drop(phone);
    let took = pc.until_all_up().await;
    assert!(took < Duration::from_millis(500), "{took:?}");
}

#[tokio::test]
async fn a_phone_that_is_removed_lets_go_at_once() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert!(pc.harness.remove_device(&pc.device_id));
    let took = pc.until_all_up().await;
    assert!(took < Duration::from_millis(500), "{took:?}");
}

#[tokio::test]
async fn a_silent_connection_lets_go_after_the_silence_and_stays_let_go() {
    let times = HoldTimes {
        silence: Duration::from_millis(600),
        max: Duration::from_secs(60),
    };
    let mut pc = Pc::start(&[Scope::MacrosRun], times).await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        ok(pc.hold(&mut phone, "talk", true).await);
    }
    assert_eq!(pc.down(), talk());
    let took = pc.until_all_up().await;
    assert!(
        took > Duration::from_millis(450) && took < Duration::from_millis(900),
        "{took:?}"
    );
    assert_eq!(code(pc.hold(&mut phone, "talk", true).await), "NOT_HELD");
    assert!(pc.down().is_empty());
}

#[tokio::test]
async fn keys_go_up_at_the_longest_time_whatever_the_phone_says() {
    let times = HoldTimes {
        silence: Duration::from_secs(5),
        max: Duration::from_millis(900),
    };
    let mut pc = Pc::start(&[Scope::MacrosRun], times).await;
    let mut phone = pc.phone().await;
    let started = Instant::now();
    ok(pc.hold(&mut phone, "talk", false).await);
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if !pc.hold(&mut phone, "talk", true).await.ok {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(3));
    }
    assert!(started.elapsed() >= Duration::from_millis(900));
    assert!(pc.down().is_empty());
}

#[tokio::test]
async fn holding_and_stopping_need_the_scope_that_pressing_needs() {
    let mut pc = Pc::start(
        &[Scope::MacrosRead, Scope::InputControl],
        HoldTimes::default(),
    )
    .await;
    let mut phone = pc.phone().await;
    assert_eq!(
        code(pc.hold(&mut phone, "talk", false).await),
        "PERMISSION_DENIED"
    );
    assert_eq!(
        code(pc.release(&mut phone, "talk").await),
        "PERMISSION_DENIED"
    );
    let stop = request::Body::StopMacro(StopMacroRequest {
        macro_id: "talk".to_string(),
    });
    assert_eq!(code(pc.send(&mut phone, stop).await), "PERMISSION_DENIED");
    assert!(pc.harness.input_sink.calls().is_empty());
}

#[tokio::test]
async fn only_a_button_that_holds_can_be_held() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    for id in ["copy", "missing"] {
        assert_eq!(code(pc.hold(&mut phone, id, false).await), "NOT_FOUND");
    }
    let stop = request::Body::StopMacro(StopMacroRequest {
        macro_id: "missing".to_string(),
    });
    assert_eq!(code(pc.send(&mut phone, stop).await), "NOT_FOUND");
    assert!(pc.harness.input_sink.calls().is_empty());

    // A button that was changed while held is let go at the next sign.
    ok(pc.hold(&mut phone, "talk", false).await);
    let changed = BUTTONS.replace(
        "hold = true\n\n[[macros]]\nid = \"other\"",
        "\n[[macros]]\nid = \"other\"",
    );
    pc.harness
        .macros
        .replace_registry(MacroRegistry::from_toml(&changed).unwrap());
    assert_eq!(code(pc.hold(&mut phone, "talk", true).await), "NOT_FOUND");
    assert!(pc.down().is_empty());
}

/// A page from before held keys presses a button that holds like any other: the
/// keys are tapped once.
#[tokio::test]
async fn running_a_button_that_holds_taps_its_keys() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    let run = request::Body::RunMacro(RunMacroRequest {
        macro_id: "talk".to_string(),
        confirm_acknowledged: false,
        from_step: 0,
        ..Default::default()
    });
    ok(pc.send(&mut phone, run).await);
    assert!(pc.down().is_empty());
}
