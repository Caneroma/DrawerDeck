//! Which programs of the list are open now: each one's processes are known by
//! the names its program file goes by, or, for a sandboxed program, by the
//! sandbox it runs in. No program has a rule of its own.

#[cfg(any(target_os = "linux", test))]
use super::Program;

/// How the running processes of a program are known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunsAs {
    /// File names a process of it may have.
    pub names: Vec<String>,
    /// Arguments it is started with, which tell it from others of the same file.
    pub needs: Vec<String>,
    /// The id of its Flatpak sandbox.
    pub sandbox: Option<String>,
}

/// One running process, as far as it is looked at.
#[cfg(any(target_os = "linux", windows, test))]
#[derive(Debug, Default)]
pub struct Process {
    /// The file it runs, its short name, and the name it was started by.
    pub names: Vec<String>,
    pub args: Vec<String>,
    pub cgroup: String,
    /// When it started, in any count that only grows. Only the Linux check of
    /// which programs are open reads it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub started: u64,
}

/// Programs that run other things: their name alone says nothing.
const RUNNERS: [&str; 24] = [
    "sh",
    "bash",
    "zsh",
    "dash",
    "fish",
    "env",
    "python",
    "python3",
    "perl",
    "ruby",
    "java",
    "node",
    "electron",
    "wine",
    "wine64",
    "flatpak",
    "snap",
    "xdg-open",
    "gtk-launch",
    "gio",
    "sudo",
    "pkexec",
    "nohup",
    "setsid",
];
/// Whether `name` is the file of a program that runs other things.
pub fn is_runner(name: &str) -> bool {
    RUNNERS.contains(&name)
}

fn file_name(path: &str) -> &str {
    #[cfg(windows)]
    let parts = path.rsplit(['/', '\\']);
    #[cfg(not(windows))]
    let parts = path.rsplit('/');
    parts.into_iter().next().unwrap_or(path)
}

/// How the processes of `command` with `args` are known. `resolved` is the file
/// the command leads to when it is a link.
pub fn runs_as(command: &str, args: &[String], resolved: Option<&str>) -> RunsAs {
    let mut command = command;
    let mut args = args;
    // `env NAME=value program` runs the program.
    if file_name(command) == "env" {
        let skipped = args.iter().take_while(|a| a.contains('=')).count();
        if let Some(program) = args.get(skipped) {
            command = program;
            args = &args[skipped + 1..];
        }
    }
    if file_name(command) == "flatpak" && args.first().is_some_and(|a| a == "run") {
        let app = args[1..]
            .iter()
            .find(|a| !a.starts_with('-') && !a.starts_with('@'));
        return RunsAs {
            sandbox: app.cloned(),
            ..RunsAs::default()
        };
    }
    let mut needs: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with("@@"))
        .cloned()
        .collect();
    // A `--` at the end only introduces what is opened, so a program started
    // without those options is the same program.
    if !is_runner(file_name(command)) && needs.last().is_some_and(|a| a == "--") {
        needs.pop();
        if needs
            .last()
            .is_some_and(|a| a.starts_with("--") && !a.contains('='))
        {
            needs.pop();
        }
    }
    let mut names: Vec<String> = Vec::new();
    for name in [Some(file_name(command)), resolved.map(file_name)]
        .into_iter()
        .flatten()
    {
        // A runner is only this program's with the arguments it is given.
        let says_nothing = RUNNERS.contains(&name) && needs.is_empty();
        if !name.is_empty() && !says_nothing && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    RunsAs {
        names,
        needs,
        sandbox: None,
    }
}

#[cfg(any(target_os = "linux", windows, test))]
pub fn is_of(runs_as: &RunsAs, process: &Process) -> bool {
    if let Some(app) = &runs_as.sandbox {
        return process.cgroup.contains(&format!("app-flatpak-{app}-"));
    }
    // Without case: a command written `discord` runs a process called `Discord`.
    let named = runs_as.names.iter().any(|name| {
        process
            .names
            .iter()
            .any(|seen| super::records::same_name(name, seen))
    });
    named && runs_as.needs.iter().all(|need| process.args.contains(need))
}

/// The places in `programs` of those that have a process, the last started
/// first. A program counts from its oldest process, so a helper that is started
/// again does not move it.
#[cfg(any(target_os = "linux", test))]
pub fn open_now(programs: &[Program], processes: &[Process]) -> Vec<usize> {
    let mut open: Vec<(u64, usize)> = programs
        .iter()
        .enumerate()
        .filter_map(|(index, program)| {
            processes
                .iter()
                .filter(|process| is_of(&program.runs_as, process))
                .map(|process| process.started)
                .min()
                .map(|started| (started, index))
        })
        .collect();
    open.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    open.into_iter().map(|(_, index)| index).collect()
}

/// State, parent and session from `/proc/<pid>/stat`, whose second field is a
/// name that may hold anything.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_stat(stat: &[u8]) -> Option<(u8, u32, u32)> {
    let end = stat.iter().rposition(|&byte| byte == b')')?;
    let rest = std::str::from_utf8(&stat[end + 1..]).ok()?;
    let mut fields = rest.split_ascii_whitespace();
    let state = *fields.next()?.as_bytes().first()?;
    let parent = fields.next()?.parse().ok()?;
    let _group = fields.next()?;
    let session = fields.next()?.parse().ok()?;
    Some((state, parent, session))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_brackets_does_not_hide_the_session() {
        assert_eq!(parse_stat(b"12 (a) (b) S 3 4 5 0 -1"), Some((b'S', 3, 5)));
        assert_eq!(parse_stat(b"12"), None);
    }

    #[test]
    fn a_trailing_double_dash_and_the_option_before_it_are_not_needed() {
        let needs = |command: &str, args: &[&str]| program(command, args, None).runs_as.needs;
        assert!(needs("/usr/bin/discord", &["--url", "--"]).is_empty());
        assert_eq!(needs("app", &["--new-window", "x"]), ["--new-window", "x"]);
        assert_eq!(needs("app", &["--flag=1", "--"]), ["--flag=1"]);
    }

    fn program(command: &str, args: &[&str], resolved: Option<&str>) -> Program {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Program {
            runs_as: runs_as(command, &args, resolved),
            ..Program::default()
        }
    }

    fn process(names: &[&str], args: &[&str], cgroup: &str, started: u64) -> Process {
        Process {
            names: names.iter().map(|n| n.to_string()).collect(),
            args: args.iter().map(|a| a.to_string()).collect(),
            cgroup: cgroup.to_string(),
            started,
        }
    }

    #[test]
    fn a_program_is_known_by_its_file_and_by_what_its_link_leads_to() {
        let programs = [
            program(
                "/usr/bin/browser",
                &[],
                Some("/usr/lib/browser/browser-bin"),
            ),
            program("player", &[], None),
            program("closed", &[], None),
        ];
        let processes = [
            process(&["browser-bin"], &[], "", 20),
            process(&["player"], &[], "", 30),
            // A helper that started later does not move its program.
            process(&["browser-bin"], &[], "", 99),
        ];
        assert_eq!(open_now(&programs, &processes), [1, 0]);
    }

    #[test]
    fn a_program_run_by_another_is_known_by_its_arguments_and_never_by_the_runner_alone() {
        let programs = [
            program("python3", &["/usr/share/tool/main.py"], None),
            program("sh", &[], None),
            program("env", &["A=1", "games", "--fullscreen"], None),
            program("steam", &["steam://rungameid/7"], None),
        ];
        let processes = [
            process(&["python3"], &["/usr/share/other.py"], "", 1),
            process(&["sh"], &[], "", 2),
            process(&["games"], &["--fullscreen"], "", 3),
            process(&["steam"], &[], "", 4),
        ];
        assert_eq!(open_now(&programs, &processes), [2]);
        let tool = [process(&["python3"], &["/usr/share/tool/main.py"], "", 5)];
        assert_eq!(open_now(&programs, &tool), [0]);
    }

    #[test]
    fn a_sandboxed_program_is_known_by_its_sandbox() {
        let programs = [program(
            "/usr/bin/flatpak",
            &["run", "--branch=stable", "org.example.Notes", "@@u", "@@"],
            None,
        )];
        let processes = [process(
            &["bwrap"],
            &[],
            "0::/user.slice/app.slice/app-flatpak-org.example.Notes-4242.scope",
            1,
        )];
        assert_eq!(open_now(&programs, &processes), [0]);
        assert!(open_now(&programs, &[process(&["flatpak"], &["run"], "", 1)]).is_empty());
    }

    #[test]
    fn a_long_name_is_matched_by_the_short_name_the_system_keeps() {
        let programs = [program("a-very-long-program-name", &[], None)];
        let processes = [process(&["a-very-long-pro"], &[], "", 1)];
        assert_eq!(open_now(&programs, &processes), [0]);
        let other = [process(&["a-very"], &[], "", 1)];
        assert!(open_now(&programs, &other).is_empty());
    }
}
