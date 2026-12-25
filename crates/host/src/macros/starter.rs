//! Starter `macros.toml` written the first time a live host runs.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

/// Comment-only header for a new `macros.toml`. Macros are made in DrawerDeck on
/// this PC, so the file starts with no `[[macros]]` tables.
pub const STARTER_TEMPLATE: &str = r##"# DrawerDeck macros.
#
# Make macros in DrawerDeck on this PC. DrawerDeck saves them to this file, and
# every connected phone or tablet pulls the list from this PC. Phones see a
# macro's label, description, group, icon, and color, never its keys, URL,
# command, arguments, working directory, or environment.
#
# Hand edits to this file take effect on the next start of DrawerDeck.
# DrawerDeck keeps the previous version of this file as macros.toml.bak.
#
# Hotkeys need mouse and keyboard access on this PC. On Linux, the Checks card
# in the DrawerDeck window offers a fix.
#
# See examples/macros.example.toml for a file with every macro kind.
"##;

/// Writes `contents` to `path` only when no file exists there yet. Unix files
/// are created owner-only. An existing file is left untouched.
pub fn create_macros_file_if_missing(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => {
            file.write_all(contents.as_bytes())?;
            file.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}
