use std::collections::HashMap;

use super::*;

fn look(pids: &[u32]) -> Look {
    Look {
        pids: pids.to_vec(),
    }
}

/// Processes as a pretended `/proc` lists them: the parent and the session
/// of each process that is added.
#[derive(Default)]
struct Tree(HashMap<u32, Stat>);

impl Tree {
    fn with(mut self, pid: u32, parent: u32, session: u32) -> Self {
        self.0.insert(
            pid,
            Stat {
                parent: Some(parent),
                session: Some(session),
            },
        );
        self
    }
}

impl Processes for Tree {
    fn stat(&self, pid: u32) -> Option<Stat> {
        self.0.get(&pid).copied()
    }
}

#[test]
fn a_window_of_a_process_of_the_program_is_shown() {
    let tree = Tree::default().with(10, 2, 2);
    assert_eq!(answer(&[look(&[10])], &[10], &tree, None), [true]);
}

#[test]
fn a_window_of_a_grandchild_belongs_to_the_program_above_it() {
    // The program 10 starts 11, which starts 12; 12 is the one with the window.
    let tree = Tree::default()
        .with(10, 2, 2)
        .with(11, 10, 2)
        .with(12, 11, 2);
    assert_eq!(answer(&[look(&[10])], &[12], &tree, None), [true]);
}

#[test]
fn a_window_of_a_program_started_by_a_script_belongs_to_the_script() {
    // The script leads its session, and the program it starts shares that session.
    let tree = Tree::default().with(10, 2, 10).with(11, 10, 10);
    assert_eq!(answer(&[look(&[10])], &[11], &tree, None), [true]);
}

#[test]
fn a_window_of_an_unrelated_process_is_no_window_of_the_program() {
    let tree = Tree::default().with(10, 2, 2).with(30, 2, 2);
    assert_eq!(answer(&[look(&[10])], &[30], &tree, None), [false]);
}

#[test]
fn process_one_is_never_a_program_even_as_the_parent_of_a_window() {
    let tree = Tree::default().with(1, 0, 0).with(20, 1, 1);
    assert_eq!(answer(&[look(&[1])], &[20], &tree, None), [false]);
}

#[test]
fn the_desktop_and_its_session_are_never_a_program_and_nothing_above_them_counts() {
    // The desktop 40 runs in session 39, which 39 leads; 50 is started by the desktop.
    let tree = Tree::default()
        .with(39, 1, 39)
        .with(40, 39, 39)
        .with(50, 40, 39);
    let looks = [look(&[40]), look(&[39]), look(&[50])];
    assert_eq!(answer(&looks, &[50], &tree, Some(40)), [false, false, true]);
}

#[test]
fn a_window_is_traced_up_to_32_parents_and_no_further() {
    // A chain of processes 1000 down to 960, each the child of the one below it:
    // 1000 is the window's process, 968 is 32 parents up and 967 is 33 up.
    let mut tree = Tree::default();
    for pid in 960..=1000 {
        tree = tree.with(pid, pid - 1, 2);
    }
    let looks = [look(&[968]), look(&[967])];
    assert_eq!(answer(&looks, &[1000], &tree, None), [true, false]);
}

#[test]
fn a_program_that_is_not_open_is_shown_by_no_window() {
    let tree = Tree::default().with(10, 2, 2);
    assert_eq!(answer(&[look(&[])], &[10], &tree, None), [false]);
}

#[cfg(target_os = "linux")]
mod kwin {
    use std::sync::Mutex;
    use std::time::Duration;

    use async_trait::async_trait;

    use super::super::linux::{ProcFs, owners, shown_by};
    use super::*;
    use crate::media::MediaError;
    use crate::media::kwin::{KWinBus, KWinWindow, WindowMatch};

    /// A KWin that lists the windows it is given, with the process of each
    /// window's uuid. Its service is process `service`.
    #[derive(Default)]
    struct FakeKWin {
        windows: Vec<WindowMatch>,
        owners: HashMap<String, u32>,
        service: Option<u32>,
        /// Whether it never answers a match.
        silent: bool,
        queries: Mutex<Vec<String>>,
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl KWinBus for FakeKWin {
        async fn stacking(&self) -> Result<Vec<KWinWindow>, MediaError> {
            Err(MediaError::NotFound)
        }
        async fn front(&self) -> Result<Option<KWinWindow>, MediaError> {
            Err(MediaError::NotFound)
        }
        async fn put_back(&self, _: &str, _: &str, _: bool) -> Result<(), MediaError> {
            Err(MediaError::NotFound)
        }
        async fn match_windows(&self, query: &str) -> Result<Vec<WindowMatch>, MediaError> {
            self.queries.lock().unwrap().push(query.to_string());
            if self.silent {
                return std::future::pending().await;
            }
            Ok(self.windows.clone())
        }

        async fn run_window(&self, _id: &str) -> Result<(), MediaError> {
            Err(MediaError::NotFound)
        }

        async fn window_class(&self, _uuid: &str) -> Result<String, MediaError> {
            Err(MediaError::NotFound)
        }

        async fn window_pid(&self, uuid: &str) -> Result<u32, MediaError> {
            self.asked.lock().unwrap().push(uuid.to_string());
            self.owners.get(uuid).copied().ok_or(MediaError::NotFound)
        }

        async fn service_pid(&self) -> Result<u32, MediaError> {
            self.service.ok_or(MediaError::NotFound)
        }
    }

    /// A window with a title that says nothing of any program.
    fn window(uuid: &str) -> WindowMatch {
        WindowMatch {
            id: format!("0_{uuid}"),
            title: "Untitled 3".into(),
        }
    }

    #[tokio::test]
    async fn the_windows_are_listed_by_an_empty_query_and_found_by_their_process() {
        let bus = FakeKWin {
            windows: vec![window("u1")],
            owners: HashMap::from([("u1".to_string(), 10)]),
            ..FakeKWin::default()
        };
        let looks = [look(&[10])];
        assert_eq!(
            shown_by(&bus, &Tree::default().with(10, 2, 2), &looks).await,
            Some(vec![true])
        );
        assert_eq!(*bus.queries.lock().unwrap(), [String::new()]);
    }

    #[tokio::test]
    async fn a_window_listed_twice_is_asked_once() {
        let bus = FakeKWin {
            windows: vec![window("u1"), window("u1")],
            owners: HashMap::from([("u1".to_string(), 10)]),
            ..FakeKWin::default()
        };
        shown_by(&bus, &Tree::default(), &[look(&[10])]).await;
        assert_eq!(*bus.asked.lock().unwrap(), ["u1"]);
    }

    #[tokio::test]
    async fn no_window_at_all_means_the_windows_cannot_be_read() {
        let bus = FakeKWin::default();
        assert_eq!(owners(&bus).await, None);
        assert_eq!(shown_by(&bus, &Tree::default(), &[look(&[10])]).await, None);
    }

    #[tokio::test]
    async fn a_window_whose_process_cannot_be_asked_is_left_out_and_the_others_count() {
        let bus = FakeKWin {
            windows: vec![window("u1"), window("u2")],
            owners: HashMap::from([("u1".to_string(), 10)]),
            ..FakeKWin::default()
        };
        let looks = [look(&[10]), look(&[11])];
        let tree = Tree::default().with(10, 2, 2).with(11, 2, 2);
        assert_eq!(shown_by(&bus, &tree, &looks).await, Some(vec![true, false]));
    }

    #[tokio::test]
    async fn a_window_service_that_never_answers_is_not_readable_in_time() {
        let bus = FakeKWin {
            silent: true,
            ..FakeKWin::default()
        };
        let answered = within(Duration::from_millis(50), async {
            shown_by(&bus, &Tree::default(), &[look(&[10])]).await
        });
        assert_eq!(answered.await, None);
    }

    #[tokio::test]
    async fn the_processes_of_a_child_are_read_from_a_pretended_proc_and_the_desktop_is_never_a_program()
     {
        let dir = tempfile::tempdir().expect("temp dir");
        let proc = dir.path();
        // Names may hold brackets; the parent and the session come after the name.
        for (pid, stat) in [
            (10, "10 (player) S 2 10 10 0 -1"),
            (11, "11 (my (child)) S 10 10 10 0 -1"),
            (40, "40 (desktop) S 39 40 39 0 -1"),
        ] {
            let folder = proc.join(pid.to_string());
            std::fs::create_dir_all(&folder).expect("folder");
            std::fs::write(folder.join("stat"), format!("{stat}\n")).expect("stat");
        }
        let bus = FakeKWin {
            windows: vec![window("u1")],
            owners: HashMap::from([("u1".to_string(), 11)]),
            service: Some(40),
            ..FakeKWin::default()
        };
        let processes = ProcFs::at(proc);
        let looks = [look(&[10]), look(&[40])];
        assert_eq!(
            shown_by(&bus, &processes, &looks).await,
            Some(vec![true, false])
        );
    }

    #[tokio::test]
    async fn a_process_that_a_run_started_is_shown_by_its_window_whatever_it_is_called_now() {
        // A script that waits and then execs another program keeps the id of
        // its process, under a new name. The look carries that id, so the
        // window of the new program is the program's window.
        let dir = tempfile::tempdir().expect("temp dir");
        let folder = dir.path().join("12");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("stat"), "12 (other-program) S 1 12 12 0 -1\n").expect("stat");
        let bus = FakeKWin {
            windows: vec![window("u1")],
            owners: HashMap::from([("u1".to_string(), 12)]),
            ..FakeKWin::default()
        };
        let processes = ProcFs::at(dir.path());
        assert_eq!(
            shown_by(&bus, &processes, &[look(&[12])]).await,
            Some(vec![true])
        );
    }
}
