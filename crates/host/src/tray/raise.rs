//! Bringing the app's own window to the front through KWin. KWin may leave a new
//! window behind the one in use (its focus stealing prevention), even one that was
//! asked for on the icon. Its window runner brings a window forward by its exact
//! id; which id is ours is told by the process, never by a title.

use std::time::Duration;

use async_trait::async_trait;

/// What is asked of KWin.
#[async_trait]
pub trait Windows: Send + Sync {
    /// Runner ids of the windows that match `query`; none when KWin is not there.
    async fn matching(&self, query: &str) -> Vec<String>;
    /// The process the window with this runner id belongs to.
    async fn pid(&self, id: &str) -> Option<u32>;
    /// Brings the window with this runner id to the front.
    async fn activate(&self, id: &str);
}

/// The app id of the app's windows, by which the runner is asked for them.
pub const APP_ID: &str = "deck-host";
/// How often KWin is asked, and how long between: a window that just opened is
/// listed only once it has drawn its first frame.
pub const LOOKS: u32 = 30;
pub const LOOK_GAP: Duration = Duration::from_millis(100);

/// Brings the window of process `pid` to the front. False when KWin lists none.
pub async fn raise_own(windows: &impl Windows, pid: u32) -> bool {
    for look in 0..LOOKS {
        if look > 0 {
            tokio::time::sleep(LOOK_GAP).await;
        }
        let matched = windows.matching(APP_ID).await;
        for id in &matched {
            if windows.pid(id).await == Some(pid) {
                windows.activate(id).await;
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A pretend KWin: its windows and their processes, listed from the look `from` on.
    #[derive(Default)]
    struct Fake {
        windows: Vec<(&'static str, u32)>,
        from: u32,
        looks: Mutex<Vec<String>>,
        activated: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Windows for Fake {
        async fn matching(&self, query: &str) -> Vec<String> {
            let mut looks = self.looks.lock().expect("looks");
            looks.push(query.to_string());
            if looks.len() < self.from as usize {
                return Vec::new();
            }
            self.windows.iter().map(|(id, _)| id.to_string()).collect()
        }

        async fn pid(&self, id: &str) -> Option<u32> {
            self.windows
                .iter()
                .find(|(window, _)| *window == id)
                .map(|(_, pid)| *pid)
        }

        async fn activate(&self, id: &str) {
            self.activated
                .lock()
                .expect("activated")
                .push(id.to_string());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_window_of_this_process_is_brought_forward() {
        // Another copy of the app, or anything else with the same app id, comes first.
        let kwin = Fake {
            windows: vec![("0_{other}", 7), ("0_{ours}", 42), ("0_{more}", 8)],
            ..Fake::default()
        };
        assert!(raise_own(&kwin, 42).await);
        assert_eq!(*kwin.activated.lock().expect("activated"), ["0_{ours}"]);
        assert_eq!(*kwin.looks.lock().expect("looks"), [APP_ID]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_window_that_has_not_drawn_yet_is_waited_for() {
        let kwin = Fake {
            windows: vec![("0_{ours}", 42)],
            from: 4,
            ..Fake::default()
        };
        let start = tokio::time::Instant::now();
        assert!(raise_own(&kwin, 42).await);
        assert_eq!(start.elapsed(), LOOK_GAP * 3);
        assert_eq!(*kwin.activated.lock().expect("activated"), ["0_{ours}"]);
    }

    #[tokio::test(start_paused = true)]
    async fn with_no_window_of_its_own_nothing_is_touched() {
        let kwin = Fake {
            windows: vec![("0_{other}", 7)],
            ..Fake::default()
        };
        assert!(!raise_own(&kwin, 42).await);
        assert_eq!(kwin.looks.lock().expect("looks").len(), LOOKS as usize);
        assert!(kwin.activated.lock().expect("activated").is_empty());
    }
}
