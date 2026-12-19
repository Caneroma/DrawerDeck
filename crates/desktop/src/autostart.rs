//! Start Open Deck Host when the user signs in.
//!
//! Pure builders produce the desktop entry text and the `reg.exe` argument
//! lists. The appliers at the bottom do the file and process I/O. Tests only
//! call the appliers with temporary directories, never the real autostart
//! folder or the real registry.

use std::path::{Path, PathBuf};

#[cfg(any(not(windows), test))]
use std::fs;

/// Name of the Windows sign-in value. Kept as "Deck Host" so existing installs
/// keep their entry.
#[cfg(any(windows, test))]
pub const ENTRY_NAME: &str = "Deck Host";
/// `Name=` of the Linux autostart entry written by this version.
#[cfg(any(not(windows), test))]
pub const LINUX_DISPLAY_NAME: &str = "Open Deck Host";
/// Autostart file name under `<config dir>/autostart`.
#[cfg(any(not(windows), test))]
pub const LINUX_FILE_NAME: &str = "deck-host.desktop";
/// Per-user run key that Windows reads at sign-in.
#[cfg(any(windows, test))]
pub const REG_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
/// Starts the window minimised so a sign-in launch stays out of the way.
pub const MINIMIZED_ARG: &str = "--minimized";

/// The program to launch at sign-in. An AppImage runs from a temporary mount,
/// so the AppImage path from `$APPIMAGE` is preferred whenever it is set.
pub fn launch_path(appimage: Option<&str>, current_exe: &Path) -> PathBuf {
    match appimage.filter(|value| !value.trim().is_empty()) {
        Some(path) => PathBuf::from(path),
        None => current_exe.to_path_buf(),
    }
}

/// Quote one `Exec=` argument for a Desktop Entry file.
///
/// Three layers apply, in order: `%` is doubled because it starts a field
/// code, `"`, `` ` ``, `$` and `\` are backslash-escaped inside double quotes,
/// and finally every backslash is doubled because `Exec` is a string value.
#[cfg(any(not(windows), test))]
pub fn quote_exec_arg(arg: &str) -> String {
    let field_safe = arg.replace('%', "%%");
    let mut quoted = String::with_capacity(field_safe.len() + 2);
    quoted.push('"');
    for ch in field_safe.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\")
}

/// Text of `deck-host.desktop` for the given program.
#[cfg(any(not(windows), test))]
pub fn desktop_entry(exec_path: &Path) -> String {
    let exec = format!(
        "{} {MINIMIZED_ARG}",
        quote_exec_arg(&exec_path.to_string_lossy())
    );
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={LINUX_DISPLAY_NAME}\n\
         Exec={exec}\n\
         Icon=deck-host\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

/// Where the Linux autostart entry lives under a config directory.
#[cfg(any(not(windows), test))]
pub fn desktop_file_path(config_dir: &Path) -> PathBuf {
    config_dir.join("autostart").join(LINUX_FILE_NAME)
}

/// `reg.exe` arguments that add or replace the sign-in entry.
#[cfg(any(windows, test))]
pub fn reg_add_args(exec_path: &Path) -> Vec<String> {
    vec![
        "add".to_string(),
        REG_RUN_KEY.to_string(),
        "/v".to_string(),
        ENTRY_NAME.to_string(),
        "/t".to_string(),
        "REG_SZ".to_string(),
        "/d".to_string(),
        format!("\"{}\" {MINIMIZED_ARG}", exec_path.display()),
        "/f".to_string(),
    ]
}

/// `reg.exe` arguments that remove the sign-in entry.
#[cfg(any(windows, test))]
pub fn reg_delete_args() -> Vec<String> {
    vec![
        "delete".to_string(),
        REG_RUN_KEY.to_string(),
        "/v".to_string(),
        ENTRY_NAME.to_string(),
        "/f".to_string(),
    ]
}

/// `reg.exe` arguments that check whether the sign-in entry exists.
#[cfg(any(windows, test))]
pub fn reg_query_args() -> Vec<String> {
    vec![
        "query".to_string(),
        REG_RUN_KEY.to_string(),
        "/v".to_string(),
        ENTRY_NAME.to_string(),
    ]
}

#[cfg(not(windows))]
fn config_dir() -> Result<PathBuf, String> {
    dirs::config_dir().ok_or_else(|| "couldn't find your config folder".to_string())
}

fn current_launch_path() -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|error| format!("couldn't find the Open Deck Host program: {error}"))?;
    Ok(launch_path(
        std::env::var("APPIMAGE").ok().as_deref(),
        &current,
    ))
}

/// Turn start-at-login on or off for the current user.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enabled {
            let exe = current_launch_path()?;
            run_reg(&reg_add_args(&exe))
        } else if is_enabled()? {
            run_reg(&reg_delete_args())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        if enabled {
            let exe = current_launch_path()?;
            apply_linux(&config_dir()?, Some(&exe))
        } else {
            apply_linux(&config_dir()?, None)
        }
    }
}

/// Whether start-at-login is currently set for the current user.
pub fn is_enabled() -> Result<bool, String> {
    #[cfg(windows)]
    {
        let output = run_reg_raw(&reg_query_args())?;
        Ok(output.status.success())
    }
    #[cfg(not(windows))]
    {
        Ok(linux_entry_exists(&config_dir()?))
    }
}

/// Write the entry when `exec` is `Some`, otherwise remove it. Removing an
/// entry that is already gone is not an error.
#[cfg(any(not(windows), test))]
fn apply_linux(config_dir: &Path, exec: Option<&Path>) -> Result<(), String> {
    let path = desktop_file_path(config_dir);
    match exec {
        Some(exec) => {
            let describe =
                |error: std::io::Error| format!("couldn't write {}: {error}", path.display());
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(describe)?;
            }
            fs::write(&path, desktop_entry(exec)).map_err(describe)
        }
        None => match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("couldn't remove {}: {error}", path.display())),
        },
    }
}

#[cfg(any(not(windows), test))]
fn linux_entry_exists(config_dir: &Path) -> bool {
    desktop_file_path(config_dir).is_file()
}

#[cfg(windows)]
fn run_reg_raw(args: &[String]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("couldn't run reg.exe: {error}"))
}

#[cfg(windows)]
fn run_reg(args: &[String]) -> Result<(), String> {
    let output = run_reg_raw(args)?;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stderr);
    let detail = detail.trim();
    if detail.is_empty() {
        Err("Windows didn't accept the sign-in change.".to_string())
    } else {
        Err(format!(
            "Windows didn't accept the sign-in change: {detail}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_wraps_plain_paths_and_doubles_percent_signs() {
        assert_eq!(
            quote_exec_arg("/opt/Deck Host/deck.AppImage"),
            "\"/opt/Deck Host/deck.AppImage\""
        );
        assert_eq!(quote_exec_arg("/tmp/50%/deck"), "\"/tmp/50%%/deck\"");
    }

    #[test]
    fn quoting_escapes_quotes_backslashes_and_dollars_for_both_layers() {
        // Quoting level gives "/home/u/a\"b\\c\$d"; the string level doubles each backslash.
        assert_eq!(
            quote_exec_arg("/home/u/a\"b\\c$d"),
            r#""/home/u/a\\"b\\\\c\\$d""#
        );
        assert_eq!(quote_exec_arg("x`y"), r#""x\\`y""#);
    }

    #[test]
    fn desktop_entry_has_the_required_keys_in_order() {
        let text = desktop_entry(Path::new("/opt/Deck Host/deck.AppImage"));
        assert_eq!(
            text,
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Open Deck Host\n\
             Exec=\"/opt/Deck Host/deck.AppImage\" --minimized\n\
             Icon=deck-host\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );
    }

    #[test]
    fn desktop_entry_quotes_a_path_with_spaces_quotes_and_percent() {
        let text = desktop_entry(Path::new("/home/u/My \"Apps\"/100%/deck.AppImage"));
        let exec = text
            .lines()
            .find_map(|line| line.strip_prefix("Exec="))
            .expect("Exec line present");
        assert_eq!(
            exec,
            r#""/home/u/My \\"Apps\\"/100%%/deck.AppImage" --minimized"#
        );
        assert!(text.contains("Terminal=false\n"));
    }

    #[test]
    fn appimage_env_value_wins_over_the_running_binary() {
        let current = Path::new("/tmp/.mount_deck/usr/bin/deck-desktop");
        assert_eq!(
            launch_path(Some("/home/u/Apps/Deck-x86_64.AppImage"), current),
            PathBuf::from("/home/u/Apps/Deck-x86_64.AppImage")
        );
        assert_eq!(launch_path(None, current), current.to_path_buf());
        assert_eq!(launch_path(Some(""), current), current.to_path_buf());
        assert_eq!(launch_path(Some("   "), current), current.to_path_buf());
    }

    #[test]
    fn desktop_file_lives_in_the_autostart_folder_of_the_config_dir() {
        assert_eq!(
            desktop_file_path(Path::new("/home/u/.config")),
            PathBuf::from("/home/u/.config/autostart/deck-host.desktop")
        );
    }

    #[test]
    fn reg_add_argv_uses_the_run_key_and_quoted_exe_with_minimized_flag() {
        let args = reg_add_args(Path::new(r"C:\Program Files\Deck\deck-desktop.exe"));
        assert_eq!(
            args,
            vec![
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Deck Host",
                "/t",
                "REG_SZ",
                "/d",
                r#""C:\Program Files\Deck\deck-desktop.exe" --minimized"#,
                "/f",
            ]
        );
    }

    #[test]
    fn reg_delete_and_query_argv_target_the_same_value() {
        assert_eq!(
            reg_delete_args(),
            vec![
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Deck Host",
                "/f",
            ]
        );
        assert_eq!(
            reg_query_args(),
            vec![
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Deck Host",
            ]
        );
    }

    #[test]
    fn applier_writes_and_removes_the_entry_inside_a_temp_config_dir() {
        let dir = tempfile::tempdir().expect("temp dir");
        let exec = Path::new("/opt/Deck Host/deck.AppImage");
        assert!(!linux_entry_exists(dir.path()));

        apply_linux(dir.path(), Some(exec)).expect("enable");
        assert!(linux_entry_exists(dir.path()));
        let written = fs::read_to_string(desktop_file_path(dir.path())).expect("read entry");
        assert_eq!(written, desktop_entry(exec));

        apply_linux(dir.path(), Some(exec)).expect("enable again replaces the entry");
        apply_linux(dir.path(), None).expect("disable");
        assert!(!linux_entry_exists(dir.path()));
        apply_linux(dir.path(), None).expect("disable when already gone is fine");
    }
}
