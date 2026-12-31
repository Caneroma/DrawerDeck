//! The speed test: the words of a result, the results file, and the service over a loopback server
//! that stands in for the test server. No test opens a connection to the internet.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{SpeedPhase, SpeedResult, SpeedTest};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

use super::link::{HttpLink, PretendLink};
use super::metered::metered_of;
use super::results;
use super::words::{FAILED_WORDS, words_of};
use super::{Direction, Limits, Link, Metered, SpeedConfig, SpeedService, result_of};
use crate::network::FixedAnswer;

fn result(at_ms: u64) -> SpeedResult {
    SpeedResult {
        at_ms,
        down_mbit: 100.0,
        up_mbit: 10.0,
        answer_ms: 12.0,
    }
}

#[test]
fn the_words_say_what_the_speed_is_good_for() {
    assert_eq!(words_of(4.9, 50.0), "Enough for mail and web pages.");
    assert_eq!(words_of(5.0, 50.0), "Good for video in HD.");
    assert_eq!(words_of(24.9, 50.0), "Good for video in HD.");
    assert_eq!(words_of(25.0, 50.0), "Good for video calls and 4K films.");
    assert_eq!(words_of(99.9, 50.0), "Good for video calls and 4K films.");
    assert_eq!(words_of(100.0, 50.0), "Fast enough for everything at once.");
}

#[test]
fn slow_sending_is_said_whatever_the_download_is() {
    assert_eq!(
        words_of(500.0, 2.9),
        "Video calls may stutter: sending is slow."
    );
    assert_eq!(words_of(500.0, 3.0), "Fast enough for everything at once.");
}

#[test]
fn the_last_three_results_are_kept_newest_first() {
    let mut list = Vec::new();
    for at in [1, 2, 3, 4] {
        results::push(&mut list, result(at));
    }
    let kept: Vec<u64> = list.iter().map(|result| result.at_ms).collect();
    assert_eq!(kept, vec![4, 3, 2]);
}

#[test]
fn results_are_written_and_read_back_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("speed-tests.json");
    let list = vec![result(7), result(8)];
    results::save(&path, &list).unwrap();
    assert_eq!(results::load(&path), list);
}

#[test]
fn a_missing_or_broken_results_file_is_no_results() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(results::load(&dir.path().join("none.json")), Vec::new());
    let broken = dir.path().join("broken.json");
    std::fs::write(&broken, "{ this is not a list").unwrap();
    assert_eq!(results::load(&broken), Vec::new());
    std::fs::write(&broken, r#"[{"at_ms":"soon"}]"#).unwrap();
    assert_eq!(results::load(&broken), Vec::new());
}

#[test]
fn the_metered_words_of_networkmanager_are_read() {
    assert_eq!(metered_of(1), Some(true));
    assert_eq!(metered_of(2), Some(true));
    assert_eq!(metered_of(3), Some(false));
    assert_eq!(metered_of(4), Some(false));
    assert_eq!(metered_of(0), None);
    assert_eq!(metered_of(9), None);
}

/// How the loopback server answers: as a test server does, or redirecting every download.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    RedirectDown,
    /// Each connection moves one kilobyte every this many milliseconds, both ways.
    Throttle(u64),
}

/// A loopback server with the test server's paths: `/__down?bytes=N` gives N bytes, `/__up` takes
/// the body and answers "ok". It counts its requests.
async fn serve(mode: Mode) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let counted = Arc::clone(&counted);
            tokio::spawn(async move {
                let _ = answer(stream, mode, counted).await;
            });
        }
    });
    (format!("http://{addr}"), requests)
}

async fn answer(
    mut stream: TcpStream,
    mode: Mode,
    requests: Arc<AtomicUsize>,
) -> std::io::Result<()> {
    loop {
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).await? == 0 {
                return Ok(());
            }
            head.push(byte[0]);
        }
        requests.fetch_add(1, Ordering::SeqCst);
        let text = String::from_utf8_lossy(&head).to_string();
        let pause = match mode {
            Mode::Throttle(ms) => Some(Duration::from_millis(ms)),
            _ => None,
        };
        let line = text.lines().next().unwrap_or_default().to_string();
        let length: usize = text
            .lines()
            .find_map(|l| {
                l.strip_prefix("Content-Length: ")
                    .or(l.strip_prefix("content-length: "))
            })
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        match pause {
            Some(pause) => {
                for piece in body.chunks_mut(1024) {
                    stream.read_exact(piece).await?;
                    tokio::time::sleep(pause).await;
                }
            }
            None => {
                stream.read_exact(&mut body).await?;
            }
        }
        if line.starts_with("POST /__up") {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await?;
        } else if line.starts_with("GET /__down") && mode == Mode::RedirectDown {
            stream
                .write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n",
                )
                .await?;
        } else if let Some(bytes) = line
            .strip_prefix("GET /__down?bytes=")
            .and_then(|rest| rest.split(' ').next())
            .and_then(|value| value.parse::<usize>().ok())
        {
            stream
                .write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {bytes}\r\n\r\n").as_bytes())
                .await?;
            let chunk = vec![0u8; 65_536];
            let piece = if pause.is_some() { 1024 } else { chunk.len() };
            let mut left = bytes;
            while left > 0 {
                let take = left.min(piece);
                if stream.write_all(&chunk[..take]).await.is_err() {
                    return Ok(());
                }
                left -= take;
                if let Some(pause) = pause {
                    tokio::time::sleep(pause).await;
                }
            }
        } else {
            stream
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .await?;
        }
    }
}

/// Metered as the test says, or not known.
struct FixedMetered(Option<bool>);

#[async_trait]
impl Metered for FixedMetered {
    async fn metered(&self) -> Option<bool> {
        self.0
    }
}

fn quick_limits() -> Limits {
    Limits {
        time: Duration::from_secs(2),
        warm_up: Duration::ZERO,
        down_bytes: 2_000_000,
        up_bytes: 1_000_000,
    }
}

fn config(server: &str, results: Option<PathBuf>, limits: Limits) -> SpeedConfig {
    SpeedConfig {
        link: Arc::new(HttpLink::new(server)),
        answer: Arc::new(FixedAnswer(Some(12.0))),
        metered: Arc::new(FixedMetered(None)),
        results,
        limits,
    }
}

/// Waits until the state is one the test wants, within `limit`.
async fn until(
    states: &mut watch::Receiver<SpeedTest>,
    limit: Duration,
    wanted: impl Fn(&SpeedTest) -> bool,
) -> SpeedTest {
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        let current = states.borrow_and_update().clone();
        if wanted(&current) {
            return current;
        }
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        assert!(!left.is_zero(), "not in time: last state {current:?}");
        let _ = tokio::time::timeout(left, states.changed()).await;
    }
}

fn phase(test: &SpeedTest, wanted: SpeedPhase) -> bool {
    test.phase() == wanted
}

#[tokio::test]
async fn a_test_is_refused_while_nobody_watches_and_nothing_is_sent() {
    let (server, requests) = serve(Mode::Normal).await;
    let service = SpeedService::new(config(&server, None, quick_limits()));
    assert!(!service.start(), "nobody watches: the test does not start");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(requests.load(Ordering::SeqCst), 0);
    assert_eq!(service.latest().phase(), SpeedPhase::Idle);
}

#[tokio::test]
async fn a_watched_test_measures_both_ways_publishes_the_result_and_saves_it() {
    let (server, _requests) = serve(Mode::Normal).await;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("speed-tests.json");
    let service = SpeedService::new(config(&server, Some(file.clone()), quick_limits()));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let done = until(&mut states, Duration::from_secs(20), |test| {
        phase(test, SpeedPhase::Done) || phase(test, SpeedPhase::Failed)
    })
    .await;
    assert_eq!(done.phase(), SpeedPhase::Done, "{done:?}");
    assert!(done.down_mbit > 0.0 && done.up_mbit > 0.0, "{done:?}");
    assert_eq!(done.answer_ms, 12.0);
    assert_eq!(done.words, words_of(done.down_mbit, done.up_mbit));
    assert_eq!(done.last.len(), 1);
    assert_eq!(results::load(&file).len(), 1);
}

#[tokio::test]
async fn two_devices_that_start_at_once_run_one_test() {
    let (server, _requests) = serve(Mode::Normal).await;
    let service = SpeedService::new(config(&server, None, quick_limits()));
    let _first = service.watch();
    let _second = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    assert!(service.start(), "the second start joins the test that runs");
    until(&mut states, Duration::from_secs(20), |test| {
        phase(test, SpeedPhase::Done)
    })
    .await;
    assert_eq!(service.latest().last.len(), 1, "one test, one result");
}

#[tokio::test]
async fn stop_ends_a_test_at_once_and_keeps_no_result() {
    let (server, _requests) = serve(Mode::Normal).await;
    let limits = Limits {
        time: Duration::from_secs(30),
        warm_up: Duration::ZERO,
        down_bytes: 1_000_000_000,
        up_bytes: 1_000_000,
    };
    let service = SpeedService::new(config(&server, None, limits));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    until(&mut states, Duration::from_secs(5), |test| {
        phase(test, SpeedPhase::Down)
    })
    .await;
    service.stop();
    let idle = until(&mut states, Duration::from_millis(500), |test| {
        phase(test, SpeedPhase::Idle)
    })
    .await;
    assert!(idle.last.is_empty());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        service.latest().phase(),
        SpeedPhase::Idle,
        "it stays stopped"
    );
}

#[tokio::test]
async fn the_last_watcher_leaving_ends_the_test() {
    let (server, _requests) = serve(Mode::Normal).await;
    let limits = Limits {
        time: Duration::from_secs(30),
        warm_up: Duration::ZERO,
        down_bytes: 1_000_000_000,
        up_bytes: 1_000_000,
    };
    let service = SpeedService::new(config(&server, None, limits));
    let watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    until(&mut states, Duration::from_secs(5), |test| {
        phase(test, SpeedPhase::Down)
    })
    .await;
    drop(watch);
    until(&mut states, Duration::from_millis(500), |test| {
        phase(test, SpeedPhase::Idle)
    })
    .await;
    assert!(service.latest().last.is_empty());
}

#[tokio::test]
async fn a_test_that_moves_nothing_fails_with_the_plain_words() {
    let dead = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = dead.local_addr().unwrap();
    drop(dead);
    let service = SpeedService::new(config(&format!("http://{address}"), None, quick_limits()));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let failed = until(&mut states, Duration::from_secs(20), |test| {
        phase(test, SpeedPhase::Failed)
    })
    .await;
    assert_eq!(failed.words, FAILED_WORDS);
    assert!(failed.last.is_empty());
}

#[tokio::test]
async fn redirects_are_not_followed_so_nothing_is_measured() {
    let (server, _requests) = serve(Mode::RedirectDown).await;
    let link = HttpLink::new(server);
    let moved = Arc::new(std::sync::atomic::AtomicU64::new(0));
    link.transfer(Direction::Down, quick_limits(), Arc::clone(&moved))
        .await;
    assert_eq!(moved.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_test_is_asked_only_within_its_limits_and_stops_at_the_byte_limit() {
    let (server, _requests) = serve(Mode::Normal).await;
    let limits = Limits {
        time: Duration::from_secs(10),
        warm_up: Duration::ZERO,
        down_bytes: 1_000_000,
        up_bytes: 1_000_000,
    };
    let link = HttpLink::new(server);
    let moved = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let started = std::time::Instant::now();
    link.transfer(Direction::Down, limits, Arc::clone(&moved))
        .await;
    let total = moved.load(Ordering::SeqCst);
    assert!(total >= 1_000_000, "the limit is reached: {total}");
    assert!(
        total < 1_000_000 + 4 * 65_536 * 4,
        "and not passed much: {total}"
    );
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn a_metered_connection_is_said_before_the_start() {
    let (server, _requests) = serve(Mode::Normal).await;
    let mut config = config(&server, None, quick_limits());
    config.metered = Arc::new(FixedMetered(Some(true)));
    let service = SpeedService::new(config);
    let _watch = service.watch();
    let mut states = service.subscribe();
    until(&mut states, Duration::from_secs(2), |test| test.metered).await;
}

#[tokio::test]
async fn the_progress_is_sent_at_most_five_times_a_second() {
    let (server, _requests) = serve(Mode::Normal).await;
    let limits = Limits {
        time: Duration::from_secs(3),
        warm_up: Duration::ZERO,
        down_bytes: 1_000_000_000,
        up_bytes: 1_000_000,
    };
    let service = SpeedService::new(config(&server, None, limits));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    until(&mut states, Duration::from_secs(2), |test| {
        phase(test, SpeedPhase::Down)
    })
    .await;
    let mut changes = 0usize;
    let started = tokio::time::Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        if tokio::time::timeout(Duration::from_secs(1), states.changed())
            .await
            .is_ok_and(|changed| changed.is_ok())
        {
            changes += 1;
        } else {
            break;
        }
    }
    // Ticks are at least PROGRESS_EVERY apart, so five a second plus the first one at once.
    let elapsed = started.elapsed().as_secs_f64();
    assert!(
        changes as f64 <= elapsed * 5.0 + 1.0,
        "{changes} changes in {elapsed:.2} s"
    );
    service.stop();
}

#[tokio::test]
async fn a_pretended_test_for_a_dev_host_gives_numbers_without_traffic() {
    let config = SpeedConfig {
        link: Arc::new(PretendLink),
        answer: Arc::new(FixedAnswer(Some(12.0))),
        metered: Arc::new(FixedMetered(None)),
        results: None,
        limits: quick_limits(),
    };
    let service = SpeedService::new(config);
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let done = until(&mut states, Duration::from_secs(10), |test| {
        phase(test, SpeedPhase::Done)
    })
    .await;
    assert!(done.down_mbit > 0.0 && done.up_mbit > 0.0);
}

#[tokio::test]
async fn the_live_rate_is_published_while_each_direction_runs() {
    let (server, _requests) = serve(Mode::Throttle(16)).await;
    let limits = Limits {
        time: Duration::from_secs(10),
        warm_up: Duration::ZERO,
        down_bytes: 512_000,
        up_bytes: 512_000,
    };
    let service = SpeedService::new(config(&server, None, limits));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let mut live_down = false;
    let mut live_up_keeps_down = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let current = states.borrow_and_update().clone();
        if current.phase() == SpeedPhase::Down && current.down_mbit > 0.0 {
            live_down = true;
        }
        if current.phase() == SpeedPhase::Up && current.down_mbit > 0.0 && current.up_mbit > 0.0 {
            live_up_keeps_down = true;
        }
        if matches!(current.phase(), SpeedPhase::Done | SpeedPhase::Failed) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "not done: {current:?}"
        );
        let _ = tokio::time::timeout(Duration::from_secs(5), states.changed()).await;
    }
    assert!(live_down, "the download rate is shown while it runs");
    assert!(
        live_up_keeps_down,
        "the upload rate is shown while the download number stays"
    );
}

#[tokio::test]
async fn a_slow_upload_of_about_one_megabit_is_measured_and_not_failed() {
    // Each connection moves 1 kB every 32 ms, so the four streams together move about 1 Mbit/s.
    let (server, _requests) = serve(Mode::Throttle(32)).await;
    let limits = Limits {
        time: Duration::from_secs(6),
        warm_up: Duration::ZERO,
        down_bytes: 100_000,
        up_bytes: 400_000,
    };
    let service = SpeedService::new(config(&server, None, limits));
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let done = until(&mut states, Duration::from_secs(20), |test| {
        phase(test, SpeedPhase::Done) || phase(test, SpeedPhase::Failed)
    })
    .await;
    assert_eq!(
        done.phase(),
        SpeedPhase::Done,
        "slow sending is measured: {done:?}"
    );
    assert!(
        (0.5..=1.5).contains(&done.up_mbit),
        "about one megabit: {}",
        done.up_mbit
    );
}

/// An answer that comes once and never again: the second ask waits forever.
struct AnswerOnce(AtomicUsize);

#[async_trait]
impl crate::network::AnswerProbe for AnswerOnce {
    async fn answer_ms(&self) -> Option<f64> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            Some(12.0)
        } else {
            std::future::pending::<Option<f64>>().await
        }
    }
}

#[tokio::test]
async fn a_start_shows_the_test_at_once_with_no_old_numbers_while_the_answer_is_asked() {
    let (server, _requests) = serve(Mode::Normal).await;
    let config = SpeedConfig {
        link: Arc::new(HttpLink::new(server)),
        answer: Arc::new(AnswerOnce(AtomicUsize::new(0))),
        metered: Arc::new(FixedMetered(None)),
        results: None,
        limits: quick_limits(),
    };
    let service = SpeedService::new(config);
    let _watch = service.watch();
    let mut states = service.subscribe();
    assert!(service.start());
    let done = until(&mut states, Duration::from_secs(20), |test| {
        phase(test, SpeedPhase::Done)
    })
    .await;
    assert!(done.down_mbit > 0.0);
    service.stop();
    assert!(service.start(), "a second test starts");
    let down = until(&mut states, Duration::from_secs(5), |test| {
        phase(test, SpeedPhase::Down)
    })
    .await;
    assert_eq!(down.down_mbit, 0.0, "no old number stands: {down:?}");
    assert_eq!(down.up_mbit, 0.0);
    assert_eq!(down.progress, 0.0);
    assert_eq!(down.answer_ms, 0.0, "the answer is still asked");
    assert!(down.words.is_empty());
    service.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_test_never_publishes_again() {
    for _ in 0..30 {
        let limits = Limits {
            time: Duration::from_secs(30),
            warm_up: Duration::ZERO,
            down_bytes: 1_000_000_000,
            up_bytes: 1_000_000,
        };
        let service = SpeedService::new(SpeedConfig {
            link: Arc::new(super::link::NoTraffic),
            answer: Arc::new(FixedAnswer(Some(12.0))),
            metered: Arc::new(FixedMetered(None)),
            results: None,
            limits,
        });
        let _watch = service.watch();
        let mut states = service.subscribe();
        assert!(service.start());
        until(&mut states, Duration::from_secs(5), |test| {
            phase(test, SpeedPhase::Down)
        })
        .await;
        service.stop();
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(service.latest().phase(), SpeedPhase::Idle);
    }
}

#[tokio::test]
async fn this_pc_keeps_its_last_results_in_the_file_it_is_given() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("speed-tests.json");
    results::save(&file, &[result(5)]).unwrap();
    assert_eq!(SpeedService::this_pc(Some(file)).latest().last.len(), 1);
    assert!(SpeedService::this_pc(None).latest().last.is_empty());
}

#[test]
fn the_warm_up_is_not_counted_and_the_rest_is_over_its_time() {
    // 1 MB in the first 2 seconds, then 10 MB a second for 6 seconds.
    let mut samples = vec![(0.0, 0), (1.0, 500_000), (2.0, 1_000_000)];
    for i in 1..=12u64 {
        samples.push((2.0 + i as f64 * 0.5, 1_000_000 + i * 5_000_000));
    }
    assert_eq!(result_of(&samples, 2.0), (60_000_000, 6.0));
}

#[test]
fn a_steady_line_gives_its_rate_after_the_warm_up() {
    let samples: Vec<(f64, u64)> = (0..=16u64)
        .map(|i| (i as f64 * 0.5, i * 5_000_000))
        .collect();
    assert_eq!(result_of(&samples, 2.0), (60_000_000, 6.0));
}

#[test]
fn a_test_whose_bytes_run_out_early_counts_everything() {
    // The bytes ran out 2.5 seconds in: less than 3 seconds after the warm-up, so all counts.
    let samples = [(0.0, 0), (1.0, 500_000), (2.0, 1_000_000), (2.5, 1_200_000)];
    assert_eq!(result_of(&samples, 2.0), (1_200_000, 2.5));
}

#[test]
fn nothing_moved_counts_nothing() {
    assert_eq!(result_of(&[(0.0, 0), (1.0, 0)], 2.0), (0, 1.0));
    assert_eq!(result_of(&[(0.0, 0), (8.0, 0)], 2.0).0, 0);
    assert_eq!(result_of(&[], 2.0), (0, 0.0));
}
