//! Starter `macros.toml` written the first time a live host runs.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

/// Six media hotkeys plus commented command, hotkey, and url examples.
pub const STARTER_TEMPLATE: &str = r##"# Deck host macros.
#
# Each [[macros]] table is one button on the phone. Macros run only on this PC.
# Phones see a macro's label, description, group, icon, and color, never its
# keys, URL, command, arguments, working directory, or environment.
#
# The six media macros below press keys on this PC. Edit or delete them freely.
# This file is created once and is never overwritten.
#
# Hotkeys need mouse and keyboard access on this PC. On Linux, the Checks card
# in the Deck window offers a fix.

[[macros]]
id = "media-play-pause"
label = "Play / Pause"
description = "Start or pause media playback"
group = "Media"
icon = ">||"
color = "#DAFA9C"
kind = "hotkey"
keys = ["play_pause"]

[[macros]]
id = "media-next"
label = "Next"
description = "Skip to the next track"
group = "Media"
icon = ">>"
color = "#A3A599"
kind = "hotkey"
keys = ["next_track"]

[[macros]]
id = "media-previous"
label = "Previous"
description = "Go back to the previous track"
group = "Media"
icon = "<<"
color = "#A3A599"
kind = "hotkey"
keys = ["prev_track"]

[[macros]]
id = "volume-up"
label = "Volume up"
description = "Raise the volume one step"
group = "Media"
icon = "+"
color = "#A3A599"
kind = "hotkey"
keys = ["volume_up"]

[[macros]]
id = "volume-down"
label = "Volume down"
description = "Lower the volume one step"
group = "Media"
icon = "-"
color = "#A3A599"
kind = "hotkey"
keys = ["volume_down"]

[[macros]]
id = "volume-mute"
label = "Mute"
description = "Mute or unmute the output"
group = "Media"
icon = "x"
color = "#A3A599"
kind = "hotkey"
keys = ["mute"]

# Command macro (Windows example). Runs a program with an argument list.
# No shell is involved.
# [[macros]]
# id = "open-notepad"
# label = "Notepad"
# group = "Apps"
# icon = "N"
# color = "#60A5FA"
# command = "notepad.exe"
# args = []
# timeout_secs = 30
#
# Hotkey macro. Presses the keys in order: modifiers first, then one key.
# [[macros]]
# id = "task-manager"
# label = "Task Manager"
# group = "Apps"
# kind = "hotkey"
# keys = ["ctrl", "shift", "escape"]
#
# URL macro. Opens an http or https link in the default browser.
# [[macros]]
# id = "open-docs"
# label = "Docs"
# group = "Apps"
# kind = "url"
# url = "https://example.com/"
#
# See examples/macros.example.toml for a complete file.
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
