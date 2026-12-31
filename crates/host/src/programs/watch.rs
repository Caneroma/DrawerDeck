//! Which of a few programs are open, and since when: what a button that opens a
//! program shows. It is asked once a second, so what is known of a process is
//! kept and only its `stat` is read again. No program has a rule of its own.

use super::{Program, RunsAs, running, shortcut};

/// What only hands over to something else: its processes are not a program.
const HANDS_OVER: [&str; 7] = [
    "xdg-open",
    "gio",
    "gtk-launch",
    "kde-open",
    "kde-open5",
    "exo-open",
    "rundll32",
];

fn file_name(path: &str) -> &str {
    #[cfg(windows)]
    let parts = path.rsplit(['/', '\\']);
    #[cfg(not(windows))]
    let parts = path.rsplit('/');
    parts.into_iter().next().unwrap_or(path)
}

/// Whether a button that runs `command` with `args` opens a program, so that it
/// can be told whether that program is open. A folder or a file is not one.
pub fn is_program(command: &str, args: &[String]) -> bool {
    let file = file_name(command).to_ascii_lowercase();
    let file = file.strip_suffix(".exe").unwrap_or(&file);
    // A start menu shortcut is a program, though the file explorer opens it.
    let explorer =
        file == "explorer" && !matches!(args, [one] if one.to_ascii_lowercase().ends_with(".lnk"));
    !file.is_empty() && !explorer && !HANDS_OVER.contains(&file)
}

/// How the processes are known of the program that `command` with `args`
/// starts, with the help of the programs of this PC. What it is given to open
/// does not count, an option does: it can make it something else.
pub fn known_as(programs: &[Program], command: &str, args: &[String]) -> RunsAs {
    if args.is_empty()
        && let Some(known) = known_by_file(programs, command)
    {
        return known;
    }
    known_command(programs, command, args)
}

/// A file that only names a program: a Windows shortcut, or a desktop entry.
fn known_by_file(programs: &[Program], file: &str) -> Option<RunsAs> {
    let path = std::path::Path::new(file);
    let ending = path.extension()?.to_str()?;
    if ending.eq_ignore_ascii_case("lnk") {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let shortcut = shortcut::of_file(path);
        return Some(RunsAs {
            names: shortcut::names_for(shortcut.as_ref(), &shortcut::short_name(&stem)),
            ..RunsAs::default()
        });
    }
    #[cfg(any(target_os = "linux", test))]
    if ending == "desktop" {
        let (command, args) = entry_command(path)?;
        return Some(known_command(programs, &command, &args));
    }
    let _ = programs;
    None
}

/// What the desktop entry at `path` starts.
#[cfg(any(target_os = "linux", test))]
fn entry_command(path: &std::path::Path) -> Option<(String, Vec<String>)> {
    use super::entry::{ENTRY_BYTES, Entry, exec_words};

    let text = super::first_bytes(path, ENTRY_BYTES)?;
    let entry = Entry::parse(&String::from_utf8_lossy(&text));
    let mut words = exec_words(&entry.string("Exec")?)?;
    if words.is_empty() {
        return None;
    }
    let command = words.remove(0);
    Some((command, words))
}

/// The program of the list that `command` with `args` starts.
pub(crate) fn listed<'a>(
    programs: &'a [Program],
    command: &str,
    args: &[String],
) -> Option<&'a Program> {
    let bare = |path: &str| !path.contains(['/', '\\']);
    programs
        .iter()
        .find(|p| p.command == command && p.args == args)
        .or_else(|| {
            programs
                .iter()
                .filter(|p| p.command == command && args.starts_with(&p.args))
                .max_by_key(|p| p.args.len())
        })
        .or_else(|| {
            programs.iter().find(|p| {
                p.args.is_empty()
                    && (bare(&p.command) || bare(command))
                    && file_name(&p.command) == file_name(command)
            })
        })
}

/// The program of the list that opening `file` starts: its own file, its start
/// menu shortcut or its desktop entry. A file with only the same name is not one.
pub(crate) fn opened_by<'a>(programs: &'a [Program], file: &str) -> Option<&'a Program> {
    let own = programs.iter().find(|p| {
        (p.command == file && p.args.is_empty()) || (p.command == super::OPENER && p.args == [file])
    });
    #[cfg(any(target_os = "linux", test))]
    if own.is_none() && file.ends_with(".desktop") {
        let (command, args) = entry_command(std::path::Path::new(file))?;
        return listed(programs, &command, &args);
    }
    own
}

fn known_command(programs: &[Program], command: &str, args: &[String]) -> RunsAs {
    let option = |extra: &[String]| extra.iter().any(|a| a.starts_with('-'));
    let found = listed(programs, command, args);
    if let Some(program) = found {
        let mut known = program.runs_as.clone();
        let extra = args.get(program.args.len()..).unwrap_or_default();
        if known.sandbox.is_none() && option(extra) {
            known
                .needs
                .extend(extra.iter().filter(|a| !a.starts_with("@@")).cloned());
        }
        return known;
    }
    let told = if option(args) || running::is_runner(file_name(command)) {
        args
    } else {
        &[]
    };
    let linked = linked_to(command);
    running::runs_as(command, told, linked.as_deref())
}

/// The file name of what `command` leads to, when it is a link or on the path.
pub(super) fn linked_to(command: &str) -> Option<String> {
    let path = std::path::Path::new(command);
    let found = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|folder| folder.join(command))
            .find(|path| path.is_file())?
    };
    let real = std::fs::canonicalize(found).ok()?;
    Some(real.file_name()?.to_str()?.to_string())
}

#[cfg(target_os = "linux")]
pub use linux::ProcessWatch;
#[cfg(all(test, target_os = "linux"))]
use linux::ticks_per_second;

#[cfg(windows)]
pub use self::windows::ProcessWatch;

/// A program that is open: since when, and the ids of its processes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// Since when a process of it has been there, in milliseconds since 1970.
    pub since_ms: u64,
    /// The ids of its processes, in order.
    pub pids: Vec<u32>,
}

/// Where the processes cannot be read, nothing is ever said to be open.
#[cfg(not(any(windows, target_os = "linux")))]
#[derive(Debug, Default)]
pub struct ProcessWatch;

#[cfg(not(any(windows, target_os = "linux")))]
impl ProcessWatch {
    pub fn new() -> Self {
        Self
    }

    pub fn open(&mut self, _wanted: &[RunsAs]) -> Option<Vec<Option<Open>>> {
        None
    }
}

impl ProcessWatch {
    /// For each of `wanted`, since when a process of it has been there, in
    /// milliseconds since 1970; none inside: it is not open. None at all: the
    /// processes cannot be read, so nothing is known.
    pub fn open_since(&mut self, wanted: &[RunsAs]) -> Option<Vec<Option<u64>>> {
        Some(
            self.open(wanted)?
                .into_iter()
                .map(|open| open.map(|open| open.since_ms))
                .collect(),
        )
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::HashMap;
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use super::super::running::{self, Process};
    use super::{Open, RunsAs};

    /// How long after a process is first seen all of it is read again: a
    /// starter script becomes the program it starts.
    const STILL_CHANGING: Duration = Duration::from_secs(5);
    /// The most bytes read of a process's `stat`, and of the system's.
    const STAT_BYTES: u64 = 4096;
    const BOOT_BYTES: u64 = 1024 * 1024;

    /// The unit in which the system says when a process started.
    pub fn ticks_per_second() -> u64 {
        // SAFETY: `sysconf` only reads a setting of the system.
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        u64::try_from(ticks).ok().filter(|t| *t > 0).unwrap_or(100)
    }

    #[derive(Debug)]
    struct Kept {
        comm: String,
        first_seen: Instant,
        process: Process,
    }

    /// The processes of the user who runs this app, read again and again.
    #[derive(Debug)]
    pub struct ProcessWatch {
        proc: PathBuf,
        /// When the system started, in seconds since 1970.
        booted: Option<u64>,
        kept: HashMap<u32, Kept>,
    }

    impl Default for ProcessWatch {
        fn default() -> Self {
            Self::new()
        }
    }

    fn read(path: &Path, limit: u64) -> Option<String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(limit)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    impl ProcessWatch {
        pub fn new() -> Self {
            Self::at(Path::new("/proc"))
        }

        pub fn at(proc: &Path) -> Self {
            Self {
                proc: proc.to_path_buf(),
                booted: None,
                kept: HashMap::new(),
            }
        }

        /// For each of `wanted`, its open processes with the time they started
        /// and their ids; none inside: it is not open. None at all: the
        /// processes cannot be read, so nothing is known.
        pub fn open(&mut self, wanted: &[RunsAs]) -> Option<Vec<Option<Open>>> {
            if self.booted.is_none() {
                self.booted = read(&self.proc.join("stat"), BOOT_BYTES)?
                    .lines()
                    .find_map(|line| line.strip_prefix("btime "))
                    .and_then(|seconds| seconds.trim().parse().ok());
            }
            let booted = self.booted?;
            self.look()?;
            let ticks = ticks_per_second();
            Some(
                wanted
                    .iter()
                    .map(|runs_as| {
                        let mut pids: Vec<u32> = self
                            .kept
                            .iter()
                            .filter(|(_, kept)| running::is_of(runs_as, &kept.process))
                            .map(|(pid, _)| *pid)
                            .collect();
                        let started = self
                            .kept
                            .values()
                            .filter(|kept| running::is_of(runs_as, &kept.process))
                            .map(|kept| kept.process.started)
                            .min()?;
                        pids.sort_unstable();
                        Some(Open {
                            since_ms: booted * 1000 + started * 1000 / ticks,
                            pids,
                        })
                    })
                    .collect(),
            )
        }

        /// Brings what is kept up to the processes that are there now.
        fn look(&mut self) -> Option<()> {
            let own = std::fs::metadata(self.proc.join("self")).ok()?.uid();
            let mut kept = HashMap::with_capacity(self.kept.len());
            for entry in std::fs::read_dir(&self.proc).ok()?.flatten() {
                let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                    continue;
                };
                if entry.metadata().map_or(true, |m| m.uid() != own) {
                    continue;
                }
                let folder = entry.path();
                let Some(stat) = read(&folder.join("stat"), STAT_BYTES) else {
                    continue;
                };
                // The name stands in brackets and may hold anything.
                let Some((head, rest)) = stat.rsplit_once(')') else {
                    continue;
                };
                let comm = head.split_once('(').map_or("", |(_, comm)| comm);
                let mut fields = rest.split_whitespace();
                // One that has ended and waits to be collected is not running.
                if matches!(fields.next(), Some("Z" | "X" | "x") | None) {
                    continue;
                }
                let started: u64 = fields.nth(18).and_then(|f| f.parse().ok()).unwrap_or(0);
                let before = self
                    .kept
                    .remove(&pid)
                    .filter(|k| k.process.started == started && k.comm == comm);
                let now = match before {
                    Some(before) if before.first_seen.elapsed() >= STILL_CHANGING => before,
                    before => {
                        let Some(process) = super::super::linux::process(&folder) else {
                            continue;
                        };
                        Kept {
                            comm: comm.to_string(),
                            first_seen: before.map_or_else(Instant::now, |b| b.first_seen),
                            process,
                        }
                    }
                };
                kept.insert(pid, now);
            }
            self.kept = kept;
            Some(())
        }
    }
}

#[cfg(windows)]
mod windows {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    use super::{Open, RunsAs};

    /// The processes of this PC, read again and again.
    #[derive(Default)]
    pub struct ProcessWatch {
        system: System,
    }

    /// A name as a program file carries it: small letters, no spaces, no `.exe`.
    fn short(name: &str) -> String {
        let name = name.to_lowercase().replace(' ', "");
        name.strip_suffix(".exe")
            .map_or(name.clone(), str::to_string)
    }

    impl ProcessWatch {
        pub fn new() -> Self {
            Self::default()
        }

        /// For each of `wanted`, its open processes with the time they started
        /// and their ids; none inside: it is not open.
        pub fn open(&mut self, wanted: &[RunsAs]) -> Option<Vec<Option<Open>>> {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let processes: Vec<(String, u64, u32)> = self
                .system
                .processes()
                .values()
                .map(|p| {
                    (
                        short(&p.name().to_string_lossy()),
                        p.start_time(),
                        p.pid().as_u32(),
                    )
                })
                .collect();
            if processes.is_empty() {
                return None;
            }
            Some(
                wanted
                    .iter()
                    .map(|runs_as| {
                        let names: Vec<String> =
                            runs_as.names.iter().map(|name| short(name)).collect();
                        let mine: Vec<(u64, u32)> = processes
                            .iter()
                            .filter(|(name, _, _)| names.contains(name))
                            .map(|(_, started, pid)| (*started, *pid))
                            .collect();
                        let since = mine.iter().map(|(started, _)| *started).min()?;
                        let mut pids: Vec<u32> = mine.iter().map(|(_, pid)| *pid).collect();
                        pids.sort_unstable();
                        Some(Open {
                            since_ms: since * 1000,
                            pids,
                        })
                    })
                    .collect(),
            )
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn program(command: &str, args: &[&str]) -> Program {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Program {
            runs_as: super::super::running::runs_as(command, &args, None),
            command: command.into(),
            args,
            ..Program::default()
        }
    }

    fn words(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    /// A process as `proc` shows it. `started` is in clock ticks after the boot.
    fn process(proc: &Path, pid: u32, comm: &str, cmdline: &str, state: char, started: u64) {
        let folder = proc.join(pid.to_string());
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("comm"), format!("{comm}\n")).expect("comm");
        std::fs::write(folder.join("cmdline"), cmdline.replace(' ', "\0")).expect("cmdline");
        let rest = "0 ".repeat(18);
        let stat = format!("{pid} ({comm}) {state} {rest}{started} 0 0\n");
        std::fs::write(folder.join("stat"), stat).expect("stat");
    }

    fn pc() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let proc = dir.path().join("proc");
        std::fs::create_dir_all(proc.join("self")).expect("self");
        std::fs::write(proc.join("stat"), "cpu 1 2 3\nbtime 1000\n").expect("stat");
        (dir, proc)
    }

    #[test]
    fn a_shortcut_and_a_desktop_entry_are_known_by_what_they_start() {
        let dir = tempfile::tempdir().expect("a folder");
        let entry = dir.path().join("x.desktop");
        std::fs::write(&entry, "[Desktop Entry]\nExec=/opt/invented/player %U\n").expect("written");
        let known = known_as(&[], &entry.display().to_string(), &[]);
        assert_eq!(known.names, ["player"]);
        let itself = dir.path().join("loop.desktop");
        std::fs::write(
            &itself,
            format!("[Desktop Entry]\nExec={}\n", itself.display()),
        )
        .expect("written");
        known_as(&[], &itself.display().to_string(), &[]);
        // A shortcut that cannot be read is known by its own name.
        let link = dir.path().join("My Tool.lnk");
        let known = known_as(&[], &link.display().to_string(), &[]);
        assert_eq!(known.names, ["mytool"]);
    }

    #[test]
    fn a_program_is_open_since_its_oldest_process_started() {
        let (_dir, proc) = pc();
        let tick = ticks_per_second();
        process(&proc, 10, "player", "player", 'S', 50 * tick);
        process(&proc, 11, "player", "player --child", 'S', 20 * tick);
        process(&proc, 12, "notes", "/usr/bin/notes", 'R', 70 * tick);
        let mut watch = ProcessWatch::at(&proc);
        let wanted = [
            program("player", &[]).runs_as,
            program("notes", &[]).runs_as,
            program("closed", &[]).runs_as,
        ];
        assert_eq!(
            watch.open_since(&wanted),
            Some(vec![Some(1_020_000), Some(1_070_000), None])
        );
    }

    #[test]
    fn an_open_program_gives_the_ids_of_its_processes_with_its_time() {
        let (_dir, proc) = pc();
        let tick = ticks_per_second();
        process(&proc, 10, "player", "player", 'S', 50 * tick);
        process(&proc, 11, "player", "player --child", 'S', 20 * tick);
        process(&proc, 12, "notes", "/usr/bin/notes", 'R', 70 * tick);
        let mut watch = ProcessWatch::at(&proc);
        let open = watch
            .open(&[
                program("player", &[]).runs_as,
                program("closed", &[]).runs_as,
            ])
            .expect("read");
        assert_eq!(
            open,
            [
                Some(Open {
                    since_ms: 1_020_000,
                    pids: vec![10, 11],
                }),
                None,
            ]
        );
    }

    #[test]
    fn a_process_that_has_ended_and_only_waits_to_be_collected_is_not_an_open_program() {
        let (_dir, proc) = pc();
        process(&proc, 10, "player", "", 'Z', 100);
        process(&proc, 11, "player", "", 'X', 100);
        let mut watch = ProcessWatch::at(&proc);
        assert_eq!(
            watch.open_since(&[program("player", &[]).runs_as]),
            Some(vec![None])
        );
    }

    #[test]
    fn what_is_kept_of_a_process_is_let_go_when_it_ends_or_becomes_another() {
        let (_dir, proc) = pc();
        process(&proc, 10, "starter", "starter", 'S', 100);
        let mut watch = ProcessWatch::at(&proc);
        let wanted = [program("player", &[]).runs_as];
        assert_eq!(watch.open_since(&wanted), Some(vec![None]));
        // The same number now runs the program.
        process(&proc, 10, "player", "player", 'S', 100);
        assert!(watch.open_since(&wanted).expect("read")[0].is_some());
        std::fs::remove_dir_all(proc.join("10")).expect("ends");
        assert_eq!(watch.open_since(&wanted), Some(vec![None]));
    }

    #[test]
    fn where_the_processes_cannot_be_read_nothing_is_said() {
        let mut watch = ProcessWatch::at(Path::new("/nothing/here"));
        assert_eq!(watch.open_since(&[program("player", &[]).runs_as]), None);
    }

    #[test]
    fn a_button_is_known_by_the_program_of_the_list_it_starts() {
        let mut flatpak = program("/usr/bin/flatpak", &["run", "org.example.Notes"]);
        flatpak.runs_as.sandbox = Some("org.example.Notes".into());
        let list = [
            program("/opt/thing/start.sh", &["--profile", "one"]),
            program("player", &[]),
            flatpak,
        ];
        // The program's own arguments are its own.
        let known = known_as(&list, "/opt/thing/start.sh", &words(&["--profile", "one"]));
        assert_eq!(known.needs, ["--profile", "one"]);
        // A file or an address it opens with says nothing about whether it is open.
        for extra in ["/home/a/song.mp3", "https://example.com"] {
            let known = known_as(&list, "player", &words(&[extra]));
            assert_eq!(known, list[1].runs_as, "{extra}");
            let folders = known_as(&list, "/usr/bin/player", &words(&[extra]));
            assert_eq!(folders, list[1].runs_as, "{extra}");
        }
        // An option makes it something else: only a process with it counts.
        let known = known_as(&list, "player", &words(&["--app=https://x", "y"]));
        assert_eq!(known.needs, ["--app=https://x", "y"]);
        assert_eq!(known.names, ["player"]);
        let known = known_as(
            &list,
            "/usr/bin/flatpak",
            &words(&["run", "org.example.Notes"]),
        );
        assert_eq!(known.sandbox.as_deref(), Some("org.example.Notes"));
    }

    #[test]
    fn a_program_that_is_not_in_the_list_is_known_by_its_file() {
        let known = known_as(&[], "/home/a/Sketch.AppImage", &[]);
        assert_eq!(known.names, ["Sketch.AppImage"]);
        let known = known_as(&[], "tool", &words(&["/home/a/drawing"]));
        assert!(known.needs.is_empty(), "a file it opens does not count");
        // What only runs other things is told by all it is given.
        let known = known_as(&[], "python3", &words(&["/home/a/tool.py"]));
        assert_eq!(known.needs, ["/home/a/tool.py"]);
        let known = known_as(&[], "konsole", &words(&["-e", "top"]));
        assert_eq!(known.needs, ["-e", "top"]);
        assert!(known_as(&[], "sh", &[]).names.is_empty());
    }

    #[test]
    fn what_only_hands_over_to_the_desktop_is_no_program_of_a_button() {
        for command in [
            "xdg-open",
            "/usr/bin/xdg-open",
            "gio",
            "gtk-launch",
            "kde-open5",
        ] {
            assert!(!is_program(command, &words(&["/home/a"])), "{command}");
        }
        assert!(is_program("player", &[]));
        assert!(is_program("/usr/bin/player", &words(&["/home/a/song"])));
        assert!(!is_program("", &[]));
    }
}
