//! Whether a program shows a window now: a window of one of its processes, or of
//! a process that is a child of one of them, as the desktop lists the windows.
//! Only a program that is opening is looked for. Windows are asked for all at
//! once; no window's title or class is read, so a name that a window does not
//! carry cannot make it missed.

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

/// One program to look for: the ids of its processes that are open now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub pids: Vec<u32>,
}

/// How long the windows may take to be listed before they count as not readable.
/// The state reading waits for them, so this stays well inside its own limit.
const ANSWER_WITHIN: Duration = Duration::from_millis(500);
/// How many parents up from a window's process are looked at.
const MOST_PARENTS: usize = 32;

/// What the processes say of each other. A process that cannot be read has none.
pub(crate) trait Processes {
    fn stat(&self, pid: u32) -> Option<Stat>;
}

/// A process's parent and session, as far as they are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stat {
    pub parent: Option<u32>,
    pub session: Option<u32>,
}

/// Whether a process is the root of the system and so never a program: process
/// 1 on Linux, the two System processes on Windows.
fn is_root(pid: u32) -> bool {
    pid <= if cfg!(windows) { 4 } else { 1 }
}

/// For each program in `looks`: whether one of its processes has a window
/// shown. None where the windows cannot be read at all, or do not answer in
/// time.
pub async fn shown(looks: &[Look]) -> Option<Vec<bool>> {
    within(ANSWER_WITHIN, async {
        #[cfg(target_os = "linux")]
        {
            linux::shown(looks).await
        }
        #[cfg(windows)]
        {
            win::shown(looks).await
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = looks;
            None
        }
    })
    .await
}

/// This PC's processes, as a window's process is looked up in them. None where
/// the processes cannot be read.
pub(crate) fn this_pc_processes() -> Option<Arc<dyn Processes + Send + Sync>> {
    #[cfg(target_os = "linux")]
    {
        Some(Arc::new(linux::ProcFs::default()))
    }
    #[cfg(windows)]
    {
        Some(Arc::new(win::Snapshot::read()))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// What `future` gives, if it gives it within `limit`; none when it does not.
async fn within(
    limit: Duration,
    future: impl Future<Output = Option<Vec<bool>>>,
) -> Option<Vec<bool>> {
    tokio::time::timeout(limit, future).await.ok().flatten()
}

/// For each look: whether one of its processes is the process of a window or a
/// parent of one, going up from the window's process. A walk stops at the root,
/// at the desktop and at the desktop's session, and at 32 parents, so none of
/// them is ever a program's window.
pub(crate) fn answer(
    looks: &[Look],
    owners: &[u32],
    processes: &(impl Processes + ?Sized),
    desktop: Option<u32>,
) -> Vec<bool> {
    let desktop_session = desktop
        .and_then(|pid| processes.stat(pid))
        .and_then(|stat| stat.session);
    let never: Vec<u32> = desktop.into_iter().chain(desktop_session).collect();
    let belonging: HashSet<u32> = owners
        .iter()
        .flat_map(|owner| chain(*owner, processes, &never))
        .collect();
    looks
        .iter()
        .map(|look| look.pids.iter().any(|pid| belonging.contains(pid)))
        .collect()
}

/// The processes that a window of `owner` belongs to: the process itself, then its
/// parents, until a root or one of `never` or the 32nd parent.
fn chain(owner: u32, processes: &(impl Processes + ?Sized), never: &[u32]) -> Vec<u32> {
    let mut found = Vec::new();
    let mut pid = owner;
    for _ in 0..=MOST_PARENTS {
        if is_root(pid) || never.contains(&pid) {
            break;
        }
        found.push(pid);
        match processes.stat(pid).and_then(|stat| stat.parent) {
            Some(parent) if parent != pid => pid = parent,
            _ => break,
        }
    }
    found
}

#[cfg(windows)]
mod win {
    use std::collections::{HashMap, HashSet};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    use super::{Look, Processes, Stat, answer};

    /// The processes that have a window on screen. A console window counts for
    /// the program that uses it. Also used by the end of a script (see `macros`).
    pub(crate) fn visible_window_pids() -> HashSet<u32> {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn take(window: HWND, list: LPARAM) -> BOOL {
            // SAFETY: `list` is the set passed to `EnumWindows` below, which calls
            // this only while that set is borrowed.
            let pids = unsafe { &mut *(list.0 as *mut HashSet<u32>) };
            // SAFETY: the window handle is the one Windows just gave.
            unsafe {
                if IsWindowVisible(window).as_bool() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(window, Some(&mut pid));
                    pids.insert(pid);
                }
            }
            BOOL(1)
        }
        let mut pids = HashSet::new();
        // SAFETY: the callback gets a pointer to `pids`, which outlives the call.
        unsafe {
            let _ = EnumWindows(Some(take), LPARAM(std::ptr::from_mut(&mut pids) as isize));
        }
        pids
    }

    /// The parent of every process, read once for one look.
    pub(super) struct Snapshot(HashMap<u32, Stat>);

    impl Snapshot {
        pub(super) fn read() -> Self {
            let mut system = System::new();
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let stats = system
                .processes()
                .iter()
                .map(|(pid, process)| {
                    // A parent whose number was given to a process started later is not the parent.
                    let parent = process
                        .parent()
                        .filter(|parent| {
                            system
                                .process(*parent)
                                .is_some_and(|p| p.start_time() <= process.start_time())
                        })
                        .map(|parent| parent.as_u32());
                    // Windows has no session leader to tell apart here, so none is known.
                    (
                        pid.as_u32(),
                        Stat {
                            parent,
                            session: None,
                        },
                    )
                })
                .collect();
            Self(stats)
        }
    }

    impl Processes for Snapshot {
        fn stat(&self, pid: u32) -> Option<Stat> {
            self.0.get(&pid).copied()
        }
    }

    /// The windows are enumerated and the processes read off the threads that
    /// serve the devices. The desktop is not known here, so none is excluded
    /// beyond the System processes.
    pub(super) async fn shown(looks: &[Look]) -> Option<Vec<bool>> {
        let looks = looks.to_vec();
        tokio::task::spawn_blocking(move || {
            let owners: Vec<u32> = visible_window_pids().into_iter().collect();
            answer(&looks, &owners, &Snapshot::read(), None)
        })
        .await
        .ok()
    }
}

#[cfg(windows)]
pub(crate) use win::visible_window_pids;

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    use super::{Look, Processes, Stat, answer, within};
    use crate::media::kwin::{KWinBus, WindowMatch, window_uuid};
    use crate::media::linux::ZbusPlayerBus;
    use crate::programs::parse_stat;

    /// The processes of this PC, read from a `/proc` folder.
    pub(crate) struct ProcFs {
        root: PathBuf,
    }

    impl ProcFs {
        pub(crate) fn at(root: &Path) -> Self {
            Self {
                root: root.to_path_buf(),
            }
        }
    }

    impl Default for ProcFs {
        fn default() -> Self {
            Self::at(Path::new("/proc"))
        }
    }

    impl Processes for ProcFs {
        fn stat(&self, pid: u32) -> Option<Stat> {
            let bytes = std::fs::read(self.root.join(pid.to_string()).join("stat")).ok()?;
            let (_, parent, session) = parse_stat(&bytes)?;
            Some(Stat {
                parent: Some(parent),
                session: Some(session),
            })
        }
    }

    /// The process of each window KWin lists, each window asked once. The
    /// query is empty, so every window is listed and none is looked for by its
    /// name. None when KWin lists no window: that is taken as a desktop that
    /// cannot be read. A desktop with no window while a program opens is
    /// therefore waited for 3 s only.
    pub(crate) async fn owners(bus: &impl KWinBus) -> Option<Vec<u32>> {
        let windows: Vec<WindowMatch> = bus.match_windows("").await.ok()?;
        if windows.is_empty() {
            return None;
        }
        let mut asked = HashSet::new();
        let mut owners = Vec::new();
        for window in windows {
            let Some(uuid) = window_uuid(&window.id) else {
                continue;
            };
            if !asked.insert(uuid.to_string()) {
                continue;
            }
            if let Ok(pid) = bus.window_pid(uuid).await {
                owners.push(pid);
            }
        }
        Some(owners)
    }

    /// The answer for `looks` from one KWin and one process listing.
    pub(crate) async fn shown_by(
        bus: &impl KWinBus,
        processes: &impl Processes,
        looks: &[Look],
    ) -> Option<Vec<bool>> {
        let owners = owners(bus).await?;
        let desktop = bus.service_pid().await.ok();
        Some(answer(looks, &owners, processes, desktop))
    }

    pub(super) async fn shown(looks: &[Look]) -> Option<Vec<bool>> {
        let bus = ZbusPlayerBus::session().await.ok()?;
        within(
            super::ANSWER_WITHIN,
            shown_by(&bus, &ProcFs::default(), looks),
        )
        .await
    }
}

#[cfg(test)]
#[path = "shown_windows_tests.rs"]
mod tests;
