//! The network reading: the rules of the answers, the link of the default route, and the
//! service that asks only while somebody watches. Nothing here opens a real connection.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{LinkKind, NetworkReading, NetworkState};
use tokio::sync::Mutex;

use super::link::{default_interface, kind_of, linux_link};
use super::{AnswerProbe, LinkReader, NetworkService, Tracker};

const ROUTE: &str = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n\
wlp3s0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";

fn reading(state: NetworkState, answer: Option<f64>, offline_since: u64) -> NetworkReading {
    NetworkReading {
        link: LinkKind::Wifi as i32,
        state: state as i32,
        answer_ms: answer,
        offline_since_ms: offline_since,
    }
}

#[test]
fn an_answer_of_150_ms_or_less_works_and_a_slower_one_is_slow() {
    let mut tracker = Tracker::default();
    assert_eq!(
        tracker.record(Some(12.0), 1_000, LinkKind::Wifi),
        reading(NetworkState::Works, Some(12.0), 0)
    );
    assert_eq!(
        tracker.record(Some(150.0), 2_000, LinkKind::Wifi),
        reading(NetworkState::Works, Some(150.0), 0)
    );
    assert_eq!(
        tracker.record(Some(150.5), 3_000, LinkKind::Wifi),
        reading(NetworkState::Slow, Some(150.5), 0)
    );
}

#[test]
fn one_missed_answer_keeps_the_state_and_two_in_a_row_are_offline() {
    let mut tracker = Tracker::default();
    tracker.record(Some(12.0), 1_000, LinkKind::Wifi);
    let first = tracker.record(None, 11_000, LinkKind::Wifi);
    assert_eq!(first, reading(NetworkState::Works, None, 0));
    let second = tracker.record(None, 21_000, LinkKind::Wifi);
    assert_eq!(second, reading(NetworkState::Offline, None, 11_000));
}

#[test]
fn the_first_answer_after_offline_clears_it() {
    let mut tracker = Tracker::default();
    tracker.record(None, 1_000, LinkKind::Cable);
    tracker.record(None, 11_000, LinkKind::Cable);
    let back = tracker.record(Some(240.0), 21_000, LinkKind::Cable);
    assert_eq!(back.state(), NetworkState::Slow);
    assert_eq!(back.offline_since_ms, 0);
    assert_eq!(back.link(), LinkKind::Cable);
}

#[test]
fn two_missed_answers_before_any_answer_are_offline_and_one_is_not_yet_known() {
    let mut tracker = Tracker::default();
    let one = tracker.record(None, 1_000, LinkKind::Other);
    assert_eq!(one.state(), NetworkState::Unspecified);
    let two = tracker.record(None, 11_000, LinkKind::Other);
    assert_eq!(two.state(), NetworkState::Offline);
    assert_eq!(two.offline_since_ms, 1_000);
}

#[test]
fn the_link_is_the_interface_of_the_default_route() {
    assert_eq!(default_interface(ROUTE).as_deref(), Some("wlp3s0"));
    assert_eq!(default_interface("Iface\tDestination\n"), None);
    assert_eq!(default_interface(""), None);
}

#[test]
fn a_wireless_interface_is_wifi_and_an_ethernet_one_is_cable() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("wlp3s0/wireless")).unwrap();
    std::fs::write(root.path().join("wlp3s0/type"), "1\n").unwrap();
    std::fs::create_dir_all(root.path().join("enp2s0")).unwrap();
    std::fs::write(root.path().join("enp2s0/type"), "1\n").unwrap();
    std::fs::create_dir_all(root.path().join("tun0")).unwrap();
    std::fs::write(root.path().join("tun0/type"), "65534\n").unwrap();
    assert_eq!(kind_of("wlp3s0", root.path()), LinkKind::Wifi);
    assert_eq!(kind_of("enp2s0", root.path()), LinkKind::Cable);
    assert_eq!(kind_of("tun0", root.path()), LinkKind::Other);
    assert_eq!(kind_of("gone0", root.path()), LinkKind::Other);
}

#[test]
fn no_default_route_is_other_whatever_the_interfaces_are() {
    let root = tempfile::tempdir().unwrap();
    let proc_route = root.path().join("route");
    std::fs::write(&proc_route, "Iface\tDestination\n docker0\t000011AC\n").unwrap();
    assert_eq!(linux_link(&proc_route, root.path()), LinkKind::Other);
    assert_eq!(
        linux_link(Path::new("/nonexistent/route"), root.path()),
        LinkKind::Other
    );
}

/// A probe that gives the answers it is given, one per call; when they run out it misses.
#[derive(Default)]
struct FakeProbe {
    answers: Mutex<VecDeque<Option<f64>>>,
    calls: AtomicUsize,
}

impl FakeProbe {
    fn with(answers: Vec<Option<f64>>) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers.into()),
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl AnswerProbe for FakeProbe {
    async fn answer_ms(&self) -> Option<f64> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answers.lock().await.pop_front().unwrap_or(None)
    }
}

struct FakeLink;

impl LinkReader for FakeLink {
    fn link(&self) -> LinkKind {
        LinkKind::Cable
    }
}

const EVERY: Duration = Duration::from_secs(10);

/// Lets the spawned tasks run until they wait for the clock or a change.
async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_asked_while_nobody_watches() {
    let probe = FakeProbe::with(vec![Some(12.0)]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    settle().await;
    tokio::time::advance(Duration::from_secs(120)).await;
    settle().await;
    assert_eq!(probe.calls(), 0);
    assert_eq!(service.latest(), None);
}

#[tokio::test(start_paused = true)]
async fn a_watched_network_answers_at_once_and_then_every_ten_seconds() {
    let probe = FakeProbe::with(vec![Some(12.0), Some(13.0), Some(14.0)]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    let _watch = service.watch();
    settle().await;
    assert_eq!(probe.calls(), 1);
    assert_eq!(service.latest().unwrap().answer_ms, Some(12.0));
    tokio::time::advance(Duration::from_secs(10)).await;
    settle().await;
    assert_eq!(probe.calls(), 2);
    assert_eq!(service.latest().unwrap().answer_ms, Some(13.0));
}

#[tokio::test(start_paused = true)]
async fn the_last_watcher_leaving_stops_the_asks_and_clears_the_reading() {
    let probe = FakeProbe::with(vec![Some(12.0); 10]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    let watch = service.watch();
    settle().await;
    drop(watch);
    settle().await;
    let calls = probe.calls();
    tokio::time::advance(Duration::from_secs(60)).await;
    settle().await;
    assert_eq!(probe.calls(), calls);
    assert_eq!(service.latest(), None);
}

#[tokio::test(start_paused = true)]
async fn one_of_two_watchers_leaving_keeps_it_running() {
    let probe = FakeProbe::with(vec![Some(12.0); 10]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    let first = service.watch();
    let second = service.watch();
    settle().await;
    drop(first);
    settle().await;
    tokio::time::advance(Duration::from_secs(10)).await;
    settle().await;
    assert_eq!(probe.calls(), 2);
    drop(second);
}

#[tokio::test(start_paused = true)]
async fn offline_then_back_is_what_the_watchers_see() {
    let probe = FakeProbe::with(vec![Some(12.0), None, None, Some(240.0)]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    let mut seen = service.subscribe();
    let _watch = service.watch();
    settle().await;
    let mut states = vec![seen.borrow_and_update().as_ref().map(|r| r.state())];
    for _ in 0..3 {
        tokio::time::advance(Duration::from_secs(10)).await;
        settle().await;
        states.push(seen.borrow_and_update().as_ref().map(|r| r.state()));
    }
    assert_eq!(
        states,
        vec![
            Some(NetworkState::Works),
            Some(NetworkState::Works),
            Some(NetworkState::Offline),
            Some(NetworkState::Slow),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn after_a_missed_answer_it_asks_again_after_three_seconds() {
    let probe = FakeProbe::with(vec![Some(12.0), None, Some(12.0)]);
    let service = NetworkService::start(probe.clone(), Arc::new(FakeLink), EVERY);
    let _watch = service.watch();
    settle().await;
    assert_eq!(probe.calls(), 1);
    tokio::time::advance(Duration::from_secs(10)).await;
    settle().await;
    assert_eq!(probe.calls(), 2, "the missed answer");
    tokio::time::advance(Duration::from_secs(3)).await;
    settle().await;
    assert_eq!(probe.calls(), 3, "asked again after three seconds, not ten");
}
