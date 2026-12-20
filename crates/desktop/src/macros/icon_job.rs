//! One site-icon fetch running on its own thread, so the window never waits
//! for the network. The window polls it once a frame and then stores the result.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use deck_host::macros::icons::{IconError, SiteIcon};

pub struct IconJob {
    /// The saved button the icon is for.
    pub macro_id: String,
    /// True for the try made on the first save. Its failure is not shown.
    pub silent: bool,
    result: Receiver<Result<SiteIcon, IconError>>,
}

impl IconJob {
    /// Runs `fetch` on a new thread. `done` runs on that thread after the
    /// result is sent, so the window can wake up and poll.
    pub fn start<F, D>(macro_id: String, silent: bool, fetch: F, done: D) -> Self
    where
        F: FnOnce() -> Result<SiteIcon, IconError> + Send + 'static,
        D: FnOnce() + Send + 'static,
    {
        let (sender, result) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(fetch());
            done();
        });
        Self {
            macro_id,
            silent,
            result,
        }
    }

    /// The result once it is ready; the window drops the job after taking it.
    /// A thread that ended without a result counts as a failed fetch, so the
    /// window never waits forever.
    pub fn poll(&self) -> Option<Result<SiteIcon, IconError>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(IconError::Unavailable)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    fn wait(job: &IconJob) -> Option<Result<SiteIcon, IconError>> {
        for _ in 0..500 {
            if let Some(result) = job.poll() {
                return Some(result);
            }
            thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn a_finished_fetch_is_polled_once_and_wakes_the_window() {
        let woken = Arc::new(AtomicBool::new(false));
        let flag = woken.clone();
        let job = IconJob::start(
            "docs".into(),
            true,
            || {
                Ok(SiteIcon {
                    mime_type: "image/png",
                    data: vec![1, 2, 3],
                })
            },
            move || flag.store(true, Ordering::SeqCst),
        );
        assert_eq!(job.macro_id, "docs");
        assert!(job.silent);
        let result = wait(&job).expect("a result");
        assert_eq!(result.expect("an icon").data, vec![1, 2, 3]);
        for _ in 0..500 {
            if woken.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(woken.load(Ordering::SeqCst));
    }

    #[test]
    fn a_failed_fetch_is_reported_as_a_failure() {
        let job = IconJob::start("docs".into(), false, || Err(IconError::NotFound), || {});
        assert!(matches!(wait(&job), Some(Err(IconError::NotFound))));
    }

    #[test]
    fn a_thread_that_ends_without_a_result_counts_as_unavailable() {
        let job = IconJob::start("docs".into(), false, || panic!("the fetch fails"), || {});
        assert!(matches!(wait(&job), Some(Err(IconError::Unavailable))));
    }
}
