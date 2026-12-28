//! The answer time of the internet: a connection is opened to one address and closed at once. Nothing
//! is sent over it, and the time it took to be let in is the answer.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::select_ok;
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout};

use super::AnswerProbe;

/// The addresses that the answer time is read from, in the order they are asked: Cloudflare's DNS
/// service twice, then Google's, all on port 443. One router refuses one of them, so one silent
/// address proves nothing.
pub const ANSWER_ADDRESSES: [&str; 3] = ["1.1.1.1:443", "1.0.0.1:443", "8.8.8.8:443"];
/// How long a connection may take to be let in before it counts as no answer.
pub const ANSWER_WAIT: Duration = Duration::from_secs(3);

/// Opens a connection to the addresses and times it.
pub struct TcpProbe {
    addresses: Vec<String>,
    /// The index of the address that answered last; it is asked alone first.
    last: AtomicUsize,
}

impl TcpProbe {
    /// The probe of this PC: the addresses of `ANSWER_ADDRESSES`.
    pub fn this_pc() -> Self {
        Self::to(ANSWER_ADDRESSES)
    }

    /// The probe of other addresses; the tests use loopback ones.
    pub fn to<I, S>(addresses: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            addresses: addresses.into_iter().map(Into::into).collect(),
            last: AtomicUsize::new(0),
        }
    }

    /// The time it takes to be let in at one address; None when it refuses or stays silent.
    async fn time_to(&self, index: usize) -> Option<f64> {
        let started = Instant::now();
        match timeout(ANSWER_WAIT, TcpStream::connect(&self.addresses[index])).await {
            Ok(Ok(stream)) => {
                drop(stream);
                Some(started.elapsed().as_secs_f64() * 1000.0)
            }
            _ => None,
        }
    }
}

#[async_trait]
impl AnswerProbe for TcpProbe {
    async fn answer_ms(&self) -> Option<f64> {
        let last = self.last.load(Ordering::Relaxed);
        if let Some(ms) = self.time_to(last).await {
            return Some(ms);
        }
        // The others side by side: the first answer counts and is remembered.
        let others = (0..self.addresses.len())
            .filter(|&index| index != last)
            .map(|index| {
                Box::pin(async move { self.time_to(index).await.map(|ms| (index, ms)).ok_or(()) })
            });
        match select_ok(others).await {
            Ok(((index, ms), _)) => {
                self.last.store(index, Ordering::Relaxed);
                Some(ms)
            }
            Err(()) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// A loopback address that stays silent: nothing accepts, so its queue of waiting connections
    /// is filled and the next SYNs are dropped. The caller keeps the queue alive.
    async fn silent() -> (TcpListener, Vec<TcpStream>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let mut queued = Vec::new();
        while let Ok(Ok(stream)) =
            timeout(Duration::from_millis(50), TcpStream::connect(&address)).await
        {
            queued.push(stream);
        }
        (listener, queued, address)
    }

    /// A loopback address that refuses: a port that was open a moment ago and is closed now.
    fn refusing() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        drop(listener);
        address
    }

    /// A loopback listener that lets in; it is kept alive by the caller.
    fn answering() -> (TcpListener, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        (listener, address)
    }

    #[tokio::test]
    async fn a_refusing_address_is_passed_over_for_the_one_that_answers() {
        let (_listener, answers) = answering();
        let probe = TcpProbe::to([refusing(), answers]);
        assert!(probe.answer_ms().await.is_some());
        assert_eq!(probe.last.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn the_address_that_answered_last_is_asked_alone_first() {
        let (_listener, answers) = answering();
        let probe = TcpProbe::to([refusing(), answers]);
        probe.answer_ms().await;
        probe.last.store(1, Ordering::Relaxed);
        assert!(probe.answer_ms().await.is_some());
        assert_eq!(probe.last.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn a_silent_address_is_waited_for_and_the_one_that_answers_is_timed_on_its_own() {
        let (_queue, _queued, quiet) = silent().await;
        let (_listener, answers) = answering();
        let probe = TcpProbe::to([quiet, answers]);
        let ms = probe.answer_ms().await.unwrap();
        assert!(ms < ANSWER_WAIT.as_secs_f64() * 1000.0, "{ms} ms");
        assert_eq!(probe.last.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn when_all_refuse_there_is_no_answer() {
        let probe = TcpProbe::to([refusing(), refusing(), refusing()]);
        assert_eq!(probe.answer_ms().await, None);
    }
}
