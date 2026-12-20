//! Script macros. The script text is written to an owner-only file in the temp
//! directory, run with an explicit interpreter argv, and the file is removed when
//! the run ends. No shell is involved.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Largest script text accepted, in bytes.
pub const MAX_SCRIPT_BYTES: usize = 16384;

/// Interpreters a script macro may name, in the order the editor lists them.
pub const INTERPRETERS: [Interpreter; 6] = [
    Interpreter::Sh,
    Interpreter::Bash,
    Interpreter::Python,
    Interpreter::Powershell,
    Interpreter::Cmd,
    Interpreter::Autohotkey,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Interpreter {
    Sh,
    Bash,
    Python,
    Powershell,
    Cmd,
    Autohotkey,
}

impl Interpreter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sh => "sh",
            Self::Bash => "bash",
            Self::Python => "python",
            Self::Powershell => "powershell",
            Self::Cmd => "cmd",
            Self::Autohotkey => "autohotkey",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        INTERPRETERS
            .into_iter()
            .find(|interpreter| interpreter.as_str() == value)
    }

    /// File extension for the script file, so the interpreter can recognise it.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Sh | Self::Bash => "sh",
            Self::Python => "py",
            Self::Powershell => "ps1",
            Self::Cmd => "bat",
            Self::Autohotkey => "ahk",
        }
    }
}

/// Program and arguments that run `file` with `interpreter`, or `None` when the
/// interpreter does not exist on this PC. `windows` picks the Windows spelling of
/// each interpreter, and `found` reports whether a program name is on the PC.
pub(super) fn script_command(
    interpreter: Interpreter,
    windows: bool,
    file: &str,
    found: &dyn Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let parts: Vec<&str> = match interpreter {
        Interpreter::Sh => vec!["sh", file],
        Interpreter::Bash => vec!["bash", file],
        Interpreter::Python => vec![if windows { "python" } else { "python3" }, file],
        Interpreter::Powershell if windows => vec![
            "powershell",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            file,
        ],
        Interpreter::Powershell => vec!["pwsh", "-NoProfile", "-File", file],
        Interpreter::Cmd if windows => vec!["cmd", "/D", "/C", file],
        Interpreter::Cmd => return None,
        Interpreter::Autohotkey if windows => {
            let program = ["AutoHotkey64.exe", "AutoHotkey.exe", "autohotkey"]
                .into_iter()
                .find(|name| found(name))?;
            vec![program, file]
        }
        Interpreter::Autohotkey => return None,
    };
    if !found(parts[0]) {
        return None;
    }
    Some(parts.into_iter().map(str::to_string).collect())
}

/// Whether `interpreter` can run on this PC, looked up on PATH.
pub fn interpreter_available(interpreter: Interpreter) -> bool {
    script_command(interpreter, cfg!(windows), "", &find_on_path).is_some()
}

/// Every interpreter with whether it is found on this PC.
pub fn available_interpreters() -> Vec<(Interpreter, bool)> {
    INTERPRETERS
        .into_iter()
        .map(|interpreter| (interpreter, interpreter_available(interpreter)))
        .collect()
}

/// Whether a program named `name` is a file in one of the PATH directories.
pub(super) fn find_on_path(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        dir.join(name).is_file() || (cfg!(windows) && dir.join(format!("{name}.exe")).is_file())
    })
}

/// Where the script for one run is written: `<temp dir>/<run id>.<extension>`.
pub fn script_path(dir: &Path, run_id: &str, interpreter: Interpreter) -> PathBuf {
    dir.join(format!("{run_id}.{}", interpreter.extension()))
}

/// Script text on disk for one run. The file is removed when this value drops,
/// whether the run succeeded, failed, timed out, or was cut short.
#[derive(Debug)]
pub struct ScriptFile {
    path: PathBuf,
}

impl ScriptFile {
    /// Creates `path` with `text` and no overwrite. Unix files are owner-only.
    pub fn create(path: PathBuf, text: &str) -> std::io::Result<Self> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path)?;
        // The guard exists before the write so a failed write still removes the file.
        let guard = Self { path };
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok(guard)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScriptFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_found(_: &str) -> bool {
        true
    }

    fn only(name: &'static str) -> impl Fn(&str) -> bool {
        move |candidate| candidate == name
    }

    fn argv(parts: &[&str]) -> Option<Vec<String>> {
        Some(parts.iter().map(|part| part.to_string()).collect())
    }

    #[test]
    fn unix_argv_per_interpreter() {
        let file = "/tmp/run.sh";
        assert_eq!(
            script_command(Interpreter::Sh, false, file, &all_found),
            argv(&["sh", file])
        );
        assert_eq!(
            script_command(Interpreter::Bash, false, file, &all_found),
            argv(&["bash", file])
        );
        assert_eq!(
            script_command(Interpreter::Python, false, file, &all_found),
            argv(&["python3", file])
        );
        assert_eq!(
            script_command(Interpreter::Powershell, false, file, &all_found),
            argv(&["pwsh", "-NoProfile", "-File", file])
        );
        assert_eq!(
            script_command(Interpreter::Cmd, false, file, &all_found),
            None
        );
        assert_eq!(
            script_command(Interpreter::Autohotkey, false, file, &all_found),
            None
        );
    }

    #[test]
    fn windows_argv_per_interpreter() {
        let file = r"C:\Temp\run.ps1";
        assert_eq!(
            script_command(Interpreter::Python, true, file, &all_found),
            argv(&["python", file])
        );
        assert_eq!(
            script_command(Interpreter::Powershell, true, file, &all_found),
            argv(&[
                "powershell",
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                file
            ])
        );
        assert_eq!(
            script_command(Interpreter::Cmd, true, file, &all_found),
            argv(&["cmd", "/D", "/C", file])
        );
    }

    #[test]
    fn autohotkey_uses_the_first_found_program_name() {
        let file = r"C:\Temp\run.ahk";
        assert_eq!(
            script_command(Interpreter::Autohotkey, true, file, &all_found),
            argv(&["AutoHotkey64.exe", file])
        );
        assert_eq!(
            script_command(Interpreter::Autohotkey, true, file, &only("AutoHotkey.exe")),
            argv(&["AutoHotkey.exe", file])
        );
        assert_eq!(
            script_command(Interpreter::Autohotkey, true, file, &only("autohotkey")),
            argv(&["autohotkey", file])
        );
        assert_eq!(
            script_command(Interpreter::Autohotkey, true, file, &|_| false),
            None
        );
    }

    #[test]
    fn missing_program_gives_no_command() {
        for interpreter in INTERPRETERS {
            assert_eq!(
                script_command(interpreter, false, "x", &|_| false),
                None,
                "{interpreter:?}"
            );
        }
    }

    #[test]
    fn extensions_and_names_round_trip() {
        let extensions: Vec<&str> = INTERPRETERS
            .iter()
            .map(|interpreter| interpreter.extension())
            .collect();
        assert_eq!(extensions, ["sh", "sh", "py", "ps1", "bat", "ahk"]);
        for interpreter in INTERPRETERS {
            assert_eq!(Interpreter::parse(interpreter.as_str()), Some(interpreter));
        }
        assert_eq!(Interpreter::parse("zsh"), None);
        assert_eq!(Interpreter::parse("Sh"), None);
    }

    #[test]
    fn script_path_is_named_by_run_id_and_extension() {
        let path = script_path(Path::new("/tmp"), "run-1", Interpreter::Python);
        assert_eq!(path, Path::new("/tmp/run-1.py"));
    }

    #[test]
    fn available_interpreters_covers_every_interpreter() {
        let listed = available_interpreters();
        assert_eq!(listed.len(), INTERPRETERS.len());
        for (position, (interpreter, _)) in listed.iter().enumerate() {
            assert_eq!(*interpreter, INTERPRETERS[position]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn script_file_is_owner_only_and_removed_on_drop() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("run-7.sh");
        let file = ScriptFile::create(path.clone(), "echo hello\n").expect("created");
        let mode = fs::metadata(&path).expect("metadata").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(fs::read_to_string(&path).expect("read"), "echo hello\n");
        drop(file);
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn script_file_never_overwrites_an_existing_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("taken.sh");
        fs::write(&path, "keep me").expect("seed file");
        assert!(ScriptFile::create(path.clone(), "new").is_err());
        assert_eq!(fs::read_to_string(&path).expect("read"), "keep me");
    }
}
