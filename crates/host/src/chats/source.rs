//! What one chat program gives the PC for a read, and where the programs and their
//! data are looked for. A test gives its own folders; only `Locations::system` looks
//! at this PC's PATH and home folder.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use deck_protocol::ChatState;

/// One chat as a program's read shows it. `key` tells the chats of one program
/// apart between reads; it never leaves the PC. `state` is None when the chat has
/// nothing to show now (it is idle, or its state is not understood).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub key: String,
    pub title: String,
    pub state: Option<ChatState>,
}

#[async_trait]
pub trait ChatSource: Send + Sync {
    /// The program's name as a device shows it.
    fn program(&self) -> &'static str;

    /// Whether the program is on this PC: its command or its folder is there. No chat is read.
    fn installed(&self) -> bool;

    /// What the program shows now. None when it cannot be read, is missing, or its
    /// answer is not understood; the chats of that program are then not shown.
    async fn read(&self) -> Option<Vec<Seen>>;

    /// False for a pretended program of a dev host, true for one that reads this PC.
    fn reads_this_pc(&self) -> bool {
        true
    }
}

/// The folders a program is looked for in. The command is searched in each of
/// `command_dirs` in order; a program's data is read from under `home`.
#[derive(Debug, Clone, Default)]
pub struct Locations {
    pub command_dirs: Vec<PathBuf>,
    pub home: Option<PathBuf>,
    /// `OPENCODE_DB` as the PC has it, when it is set.
    pub opencode_db: Option<OsString>,
    /// `XDG_DATA_HOME` as the PC has it, when it is set.
    pub xdg_data_home: Option<OsString>,
}

impl Locations {
    /// This PC's: the PATH, then the per-user folders of the usual installs, and the home folder.
    pub fn system() -> Self {
        let mut command_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        // An empty PATH entry means the current folder: never searched.
        command_dirs.retain(|dir| !dir.as_os_str().is_empty());
        let home = dirs::home_dir();
        if let Some(home) = &home {
            command_dirs.push(home.join(".local").join("bin"));
            command_dirs.push(home.join(".opencode").join("bin"));
        }
        Self {
            command_dirs,
            home,
            opencode_db: std::env::var_os("OPENCODE_DB"),
            xdg_data_home: std::env::var_os("XDG_DATA_HOME"),
        }
    }

    /// The file of the command `name` in the first folder that has it.
    pub fn find_command(&self, name: &str) -> Option<PathBuf> {
        for dir in &self.command_dirs {
            let plain = dir.join(name);
            if plain.is_file() {
                return Some(plain);
            }
            if cfg!(windows) {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
        None
    }

    /// A path under the home folder; None when there is no home folder.
    pub fn under_home(&self, parts: &[&str]) -> Option<PathBuf> {
        let mut path = self.home.clone()?;
        for part in parts {
            path.push(part);
        }
        Some(path)
    }
}

/// Whether `path` is a folder that exists.
pub fn is_folder(path: Option<&Path>) -> bool {
    path.is_some_and(Path::is_dir)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_command_is_found_in_the_first_folder_that_has_it_and_empty_entries_are_ignored() {
        let dir = tempfile::tempdir().expect("temp folder");
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        fs::create_dir_all(&first).expect("first");
        fs::create_dir_all(&second).expect("second");
        fs::write(second.join("made-up-tool"), b"").expect("tool");
        fs::write(first.join("made-up-tool"), b"").expect("tool");
        let locations = Locations {
            command_dirs: vec![PathBuf::new(), first.clone(), second],
            home: None,
            opencode_db: None,
            xdg_data_home: None,
        };
        assert_eq!(
            locations.find_command("made-up-tool"),
            Some(first.join("made-up-tool"))
        );
        assert_eq!(locations.find_command("missing-tool"), None);
    }

    #[test]
    fn a_folder_under_home_is_found_only_when_there_is_a_home() {
        let dir = tempfile::tempdir().expect("temp folder");
        let locations = Locations {
            command_dirs: Vec::new(),
            home: Some(dir.path().to_path_buf()),
            opencode_db: None,
            xdg_data_home: None,
        };
        assert_eq!(
            locations.under_home(&[".a", "b"]),
            Some(dir.path().join(".a").join("b"))
        );
        assert_eq!(Locations::default().under_home(&[".a"]), None);
    }
}
