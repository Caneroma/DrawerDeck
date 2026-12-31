//! What a double click on the file of an "Open" button does. No command line is ever put together
//! from text: a file is started by an argv, or given to the system's own call for opening it.

use std::path::Path;

use deck_protocol::RunFault;

use super::script::{Interpreter, script_command};
use super::service::plain_absolute_path;
use crate::programs::{OPENER, first_bytes};

/// How much of a file is read to know what it is.
const HEAD_BYTES: u64 = 256;

const NOT_OPENED: &str = "Couldn't open it on this PC";
const NOT_QUIET: &str = "This file cannot run quietly.";
const NOT_ALLOWED: &str = "This file is not allowed to run on this PC.";
const NO_TERMINAL: &str = "No terminal program on this PC.";
const NO_INTERPRETER: &str = "Interpreter not found on this PC";

/// The terminals that are looked for, the best first, each with what stands before the command.
const TERMINALS: [(&str, &[&str]); 11] = [
    ("xdg-terminal-exec", &[]),
    ("konsole", &["-e"]),
    ("gnome-terminal", &["--"]),
    ("kgx", &["--"]),
    ("xfce4-terminal", &["-x"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("wezterm", &["start", "--"]),
    ("ghostty", &["-e"]),
    ("xterm", &["-e"]),
];

/// Whether `file` is an absolute path of a Windows PC, or of a Linux PC. A deck is shared between
/// both, so a path of the other system is a file that is not there, and is never looked at.
pub fn absolute_here(file: &str, windows: bool) -> bool {
    if !windows {
        return file.starts_with('/');
    }
    let bytes = file.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive || file.starts_with(r"\\") || file.starts_with("//")
}

/// Whether "Run it quietly" can be asked for this file, as `how` would answer on a PC that has
/// every program. It reads the file's beginning.
pub fn quiet_fits(file: &Path, windows: bool) -> bool {
    let head = first_bytes(file, HEAD_BYTES).unwrap_or_default();
    let kind = FileKind {
        folder: file.is_dir(),
        executable: true,
    };
    matches!(
        how(file, &head, kind, true, windows, &|_| true),
        How::Quiet(_)
    )
}

/// Whether a double click runs this file, if it is a script. Windows opens most kinds of script
/// in an editor, or not at all.
pub fn double_click_runs(file: &Path, windows: bool) -> bool {
    !(windows
        && matches!(
            ending_of(file).as_str(),
            "ps1"
                | "js"
                | "mjs"
                | "cjs"
                | "sh"
                | "bash"
                | "zsh"
                | "fish"
                | "rb"
                | "pl"
                | "lua"
                | "php"
        ))
}

/// What the file system says of a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileKind {
    pub folder: bool,
    pub executable: bool,
}

/// Why a file is not opened. No word of it comes from the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    pub fault: RunFault,
    pub needs: &'static str,
    pub words: &'static str,
}

/// How a file opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// Given to the system, as it is.
    Hand,
    /// The file is a program: it is started itself.
    Program,
    /// A desktop entry: its command is run.
    Entry,
    /// A script, run in a terminal window of its own.
    Terminal(Vec<String>),
    /// Run without a window: with a time limit, its last lines and Stop.
    Quiet(Vec<String>),
    No(Refused),
}

/// How `file`, which begins with `head`, opens on a Windows or a Linux PC. `found` says whether a
/// program is on the PC.
pub fn how(
    file: &Path,
    head: &[u8],
    kind: FileKind,
    quiet: bool,
    windows: bool,
    found: &dyn Fn(&str) -> bool,
) -> How {
    let text = file.to_string_lossy().into_owned();
    let ending = ending_of(file);
    let cannot = How::No(Refused {
        fault: RunFault::Unspecified,
        needs: "",
        words: NOT_QUIET,
    });
    if kind.folder {
        return if quiet { cannot } else { How::Hand };
    }
    if windows {
        if !quiet {
            return How::Hand;
        }
        // The standard library quotes a batch file the way `cmd` reads it.
        if matches!(ending.as_str(), "exe" | "bat" | "cmd") {
            return How::Quiet(vec![text]);
        }
    } else {
        // Before the first line: an entry may begin with `#!` too.
        if ending == "desktop" {
            return if quiet { cannot } else { How::Entry };
        }
        if ending == "appimage" || head.starts_with(b"\x7fELF") {
            return match (kind.executable, quiet) {
                (false, _) => How::No(Refused {
                    fault: RunFault::NotAllowed,
                    needs: "",
                    words: NOT_ALLOWED,
                }),
                (true, false) => How::Program,
                (true, true) => How::Quiet(vec![text]),
            };
        }
    }
    match script_argv(&text, &ending, head, windows, found) {
        None if quiet => cannot,
        None => How::Hand,
        Some(Err(refused)) => How::No(refused),
        Some(Ok(argv)) if quiet => How::Quiet(argv),
        Some(Ok(argv)) => match in_terminal(argv, found) {
            Ok(argv) => How::Terminal(argv),
            Err(refused) => How::No(refused),
        },
    }
}

fn ending_of(file: &Path) -> String {
    file.extension()
        .map(|ending| ending.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The command that runs a script: what its first line names, else what its ending does. None:
/// the file is not a script.
fn script_argv(
    file: &str,
    ending: &str,
    head: &[u8],
    windows: bool,
    found: &dyn Fn(&str) -> bool,
) -> Option<Result<Vec<String>, Refused>> {
    let Some(mut words) = first_line(head) else {
        return by_ending(file, ending, windows, found);
    };
    let program = words.remove(0);
    let name = program.rsplit('/').next().unwrap_or_default().to_string();
    // Windows has a `python3` that only opens the shop: its own launcher comes first.
    if windows && name.starts_with("python") {
        return by_ending(file, "py", windows, found);
    }
    let chosen = [program, name.clone()]
        .into_iter()
        .find(|program| !program.is_empty() && found(program));
    if let Some(chosen) = chosen {
        words.insert(0, chosen);
        words.push(file.to_string());
        return Some(Ok(words));
    }
    by_ending(file, ending, windows, found).or_else(|| Some(Err(missing(plain_name(&name)))))
}

/// The words of a `#!` line: the program, then what it is given.
fn first_line(head: &[u8]) -> Option<Vec<String>> {
    let line = head
        .strip_prefix(b"#!")?
        .split(|&byte| byte == b'\n')
        .next()?;
    let line = std::str::from_utf8(line).ok()?.trim();
    let (program, rest) = line
        .split_once(char::is_whitespace)
        .map_or((line, ""), |(program, rest)| (program, rest.trim()));
    let words: Vec<String> = if program.rsplit('/').next() == Some("env") {
        // `env`'s own switches and `NAME=value` words are passed over.
        rest.split_whitespace()
            .skip_while(|word| word.starts_with('-') || word.contains('='))
            .map(str::to_string)
            .collect()
    } else {
        // The rest is one word, as the system itself reads it.
        [program, rest]
            .into_iter()
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    (!words.is_empty()).then_some(words)
}

fn by_ending(
    file: &str,
    ending: &str,
    windows: bool,
    found: &dyn Fn(&str) -> bool,
) -> Option<Result<Vec<String>, Refused>> {
    let known = |interpreter: Interpreter| {
        script_command(interpreter, windows, file, found)
            .ok_or_else(|| missing(interpreter.plain_name()))
    };
    let one_of = |names: &[&str], plain: &'static str| {
        names
            .iter()
            .find(|name| found(name))
            .map(|name| vec![name.to_string(), file.to_string()])
            .ok_or_else(|| missing(plain))
    };
    Some(match ending {
        "sh" => known(Interpreter::Sh),
        "bash" => known(Interpreter::Bash),
        "ps1" => known(Interpreter::Powershell),
        "bat" | "cmd" => known(Interpreter::Cmd),
        "ahk" => known(Interpreter::Autohotkey),
        "py" | "pyw" if windows => one_of(&["py", "python"], "Python"),
        "py" | "pyw" => one_of(&["python3"], "Python"),
        "zsh" => one_of(&["zsh"], "Zsh"),
        "fish" => one_of(&["fish"], "fish"),
        "js" | "mjs" | "cjs" => one_of(&["node"], "Node.js"),
        "rb" => one_of(&["ruby"], "Ruby"),
        "pl" => one_of(&["perl"], "Perl"),
        "lua" => one_of(&["lua"], "Lua"),
        "php" => one_of(&["php"], "PHP"),
        _ => return None,
    })
}

/// The name people know a program of a first line by; empty for one not known here, so that no
/// word of a file is told to a device.
fn plain_name(program: &str) -> &'static str {
    match program {
        "sh" => "Shell",
        "bash" => "Bash",
        "zsh" => "Zsh",
        "fish" => "fish",
        "python" | "python3" => "Python",
        "node" => "Node.js",
        "ruby" => "Ruby",
        "perl" => "Perl",
        "lua" => "Lua",
        "php" => "PHP",
        "pwsh" | "powershell" => "PowerShell",
        _ => "",
    }
}

fn missing(needs: &'static str) -> Refused {
    Refused {
        fault: RunFault::NoInterpreter,
        needs,
        words: NO_INTERPRETER,
    }
}

fn in_terminal(argv: Vec<String>, found: &dyn Fn(&str) -> bool) -> Result<Vec<String>, Refused> {
    let (terminal, before) = TERMINALS
        .iter()
        .find(|(name, _)| found(name))
        .ok_or(Refused {
            fault: RunFault::NoProgram,
            needs: "",
            words: NO_TERMINAL,
        })?;
    Ok(std::iter::once(terminal)
        .chain(before.iter())
        .map(|word| word.to_string())
        .chain(argv)
        .collect())
}

/// What is to be done for a file that is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Started and left open, as a program's button does.
    Start {
        command: String,
        args: Vec<String>,
    },
    /// Windows' own call for opening a file.
    System,
    Quiet(Vec<String>),
    No(Refused),
}

/// Looks at `file` and says what opens it. It reads the file system: not for a task's own thread.
pub fn plan(file: &Path, quiet: bool, windows: bool, found: &dyn Fn(&str) -> bool) -> Plan {
    let kind = std::fs::metadata(file).map_or_else(
        |_| FileKind::default(),
        |meta| FileKind {
            folder: meta.is_dir(),
            executable: is_executable(&meta),
        },
    );
    let head = first_bytes(file, HEAD_BYTES).unwrap_or_default();
    let text = file.to_string_lossy().into_owned();
    let start = |mut argv: Vec<String>| Plan::Start {
        command: argv.remove(0),
        args: argv,
    };
    match how(file, &head, kind, quiet, windows, found) {
        How::Hand if windows => Plan::System,
        How::Hand => start(vec![OPENER.to_string(), text]),
        How::Program => start(vec![text]),
        How::Terminal(argv) => start(argv),
        How::Quiet(argv) => Plan::Quiet(argv),
        How::No(refused) => Plan::No(refused),
        How::Entry => {
            let no_command = Refused {
                fault: RunFault::Unspecified,
                needs: "",
                words: NOT_OPENED,
            };
            match entry_words(file) {
                None => Plan::No(no_command),
                Some((words, false)) => start(words),
                Some((words, true)) => match in_terminal(words, found) {
                    Ok(argv) => start(argv),
                    Err(refused) => Plan::No(refused),
                },
            }
        }
    }
}

/// The words of a desktop entry's command, and whether it asks for a terminal.
#[cfg(any(target_os = "linux", test))]
fn entry_words(file: &Path) -> Option<(Vec<String>, bool)> {
    use crate::programs::entry::{ENTRY_BYTES, Entry, exec_words};

    let entry = Entry::parse(&String::from_utf8_lossy(&first_bytes(file, ENTRY_BYTES)?));
    let words = exec_words(&entry.string("Exec")?)?;
    let terminal = entry.string("Terminal").as_deref() == Some("true");
    (!words.is_empty()).then_some((words, terminal))
}

#[cfg(not(any(target_os = "linux", test)))]
fn entry_words(_file: &Path) -> Option<(Vec<String>, bool)> {
    None
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &std::fs::Metadata) -> bool {
    true
}

/// Gives `file` to the system's own call for opening it. Only Windows has one that is used:
/// `how` never asks for it elsewhere.
#[cfg(not(windows))]
pub(super) fn system_open(_file: &str, _folder: &Path) -> Result<(), RunFault> {
    Err(RunFault::Unspecified)
}

#[cfg(windows)]
pub(super) fn system_open(file: &str, folder: &Path) -> Result<(), RunFault> {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR};

    let file = HSTRING::from(file);
    let folder = HSTRING::from(folder.as_os_str());
    // SAFETY: both strings live past the call, no verb and no arguments are given, and COM, which
    // the call may need, is set up on this thread as the media threads do it (a second time on a
    // reused thread is harmless). The last error is read at once, on the same thread.
    let (answer, last_error) = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let answer = ShellExecuteW(
            None,
            PCWSTR::null(),
            &file,
            PCWSTR::null(),
            &folder,
            SW_SHOWNORMAL,
        );
        (answer.0 as usize, GetLastError().0)
    };
    shell_fault(answer, last_error).map_or(Ok(()), Err)
}

/// What Windows' answer means: over 32, the file was opened. A question for an administrator
/// that the person declined is told by the last error (1223) only.
#[cfg_attr(not(windows), allow(dead_code))]
fn shell_fault(answer: usize, last_error: u32) -> Option<RunFault> {
    if answer > 32 {
        return None;
    }
    Some(match (answer, last_error) {
        (_, 1223) | (5, _) => RunFault::NotAllowed,
        (2, _) => RunFault::FileGone,
        (3, _) => RunFault::FolderGone,
        (31, _) => RunFault::NoProgram,
        _ => RunFault::Unspecified,
    })
}

/// The file of a button made before "Open something" that Windows is to open as a double click
/// does: a script, a batch file or a shortcut, also one the file explorer was given.
pub(super) fn old_file<'a>(command: &'a str, args: &'a [String]) -> Option<&'a str> {
    let name = command.rsplit(['/', '\\']).next().unwrap_or_default();
    let explorer =
        name.eq_ignore_ascii_case("explorer.exe") || name.eq_ignore_ascii_case("explorer");
    let file = match args {
        [] => command,
        [file] if explorer => file,
        _ => return None,
    };
    let ending = ending_of(Path::new(file));
    // A comma means nothing to the system's call, as it does to the explorer.
    (matches!(ending.as_str(), "bat" | "cmd" | "lnk" | "ps1" | "url")
        && plain_absolute_path(&file.replace(',', ""), true))
    .then_some(file)
}

/// Whether the file of an "Open" button is a program, so that it can be told whether it is open.
pub(super) fn opens_program(file: &str, windows: bool) -> bool {
    if !absolute_here(file, windows) {
        return false;
    }
    let path = Path::new(file);
    if matches!(
        ending_of(path).as_str(),
        "exe" | "lnk" | "appimage" | "desktop"
    ) {
        return true;
    }
    // Only a file with the right to run is read: documents have none.
    !windows
        && std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && is_executable(&meta))
        && first_bytes(path, 4).is_some_and(|head| head == b"\x7fELF")
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
