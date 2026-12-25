//! The screen brightness against a pretended KDE service on a bus of its own.
//! The tests are only run where the session bus is private (a container):
//! `packaging/verify/run-kde-light-check.sh`. They never touch a screen.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::runtime::Runtime;
use zbus::Variant;

use super::SessionKde;
use crate::input::{InputController, MockInputSink};
use crate::levels::screen::KdeScreens;
use crate::levels::{LevelButtons, LevelService, system_tools};
use crate::macros::level::{LevelHow, LevelOf, LevelSpec};
use crate::media::mock::MockMediaBackend;
use crate::media::{MediaService, MediaSettings};

const ROOT: &str = "/org/kde/ScreenBrightness";

/// Answers one call to the pretended service, whose one screen has `level` of 100.
async fn answer(connection: &zbus::Connection, call: &zbus::Message, level: &AtomicI32) {
    let header = call.header();
    let path = header.path().map(|path| path.as_str()).unwrap_or_default();
    let member = header.member().map(|member| member.as_str());
    let _ = match member {
        Some("Get") => {
            let Ok((_, name)) = call.body().deserialize::<(String, String)>() else {
                return;
            };
            let value = match name.as_str() {
                "DisplaysDBusNames" if path == ROOT => Variant::from(vec!["display0".to_string()]),
                "Brightness" => Variant::from(level.load(Ordering::SeqCst)),
                "MaxBrightness" => Variant::from(100i32),
                "IsInternal" => Variant::from(true),
                _ => return,
            };
            connection.reply(&header, &(value,)).await
        }
        Some("SetBrightness") => {
            let Ok((value, _)) = call.body().deserialize::<(i32, u32)>() else {
                return;
            };
            level.store(value, Ordering::SeqCst);
            connection.reply(&header, &()).await
        }
        _ => return,
    };
}

/// The pretended service, for as long as what is returned is held.
fn service() -> (Runtime, Arc<AtomicI32>) {
    let runtime = Runtime::new().expect("runtime");
    let level = Arc::new(AtomicI32::new(80));
    let kept = Arc::clone(&level);
    runtime.block_on(async {
        let connection = zbus::Connection::session()
            .await
            .expect("the private session bus");
        let mut calls = zbus::MessageStream::from(&connection);
        connection
            .request_name("org.kde.ScreenBrightness")
            .await
            .expect("the name of the pretended service");
        tokio::spawn(async move {
            while let Some(Ok(call)) = calls.next().await {
                if call.message_type() == zbus::message::Type::MethodCall {
                    answer(&connection, &call, &kept).await;
                }
            }
        });
    });
    (runtime, level)
}

struct NoButtons;

impl LevelButtons for NoButtons {
    fn all(&self) -> Vec<(String, LevelSpec)> {
        Vec::new()
    }
    fn spec(&self, _macro_id: &str) -> Option<LevelSpec> {
        None
    }
}

/// The window asks what the PC offers from a thread without a runtime, and only
/// then a person turns the brightness.
#[test]
#[ignore = "needs a private session bus: packaging/verify/run-kde-light-check.sh"]
fn brightness_can_be_set_after_the_offers_were_asked() {
    let (_server, level) = service();
    let host = Runtime::new().expect("runtime");
    let levels = host.block_on(async {
        let media =
            MediaService::start(Arc::new(MockMediaBackend::new()), MediaSettings::default());
        let input = InputController::new(Arc::new(MockInputSink::new()));
        LevelService::new(system_tools(media, input), Arc::new(NoButtons))
    });
    let until = Instant::now() + Duration::from_secs(10);
    while levels.offers().is_none_or(|offers| !offers.light) {
        assert!(Instant::now() < until, "the brightness is not offered");
        std::thread::sleep(Duration::from_millis(20));
    }
    let spec = LevelSpec {
        of: LevelOf::Light,
        how: LevelHow::Slider,
        command: String::new(),
        args: Vec::new(),
        right: Vec::new(),
        left: Vec::new(),
    };
    host.block_on(levels.set("light", &spec, 0.4))
        .expect("the brightness is set");
    assert_eq!(level.load(Ordering::SeqCst), 40);
}

/// A connection whose runtime has ended is dead: it is thrown away and another
/// one made, within the same call.
#[test]
#[ignore = "needs a private session bus: packaging/verify/run-kde-light-check.sh"]
fn a_dead_connection_is_replaced_within_the_call() {
    let (_server, level) = service();
    let kde = SessionKde::default();
    let passing = Runtime::new().expect("runtime");
    assert!(passing.block_on(kde.present()));
    drop(passing);
    let later = Runtime::new().expect("runtime");
    assert!(later.block_on(kde.set("display0", 30, 1)));
    assert_eq!(level.load(Ordering::SeqCst), 30);
    assert!(later.block_on(kde.present()));
}
