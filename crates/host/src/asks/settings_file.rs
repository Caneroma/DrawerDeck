//! The file of a hook's settings, written as the rules of Claude Code's settings and Codex's hooks
//! file ask: read as it is, changed in its own text, a copy kept beside it, and the new text
//! written beside it and moved over it only when the file still holds what it held when read. A
//! symbolic link is followed and stays a link. Owner-only where the system has such modes.

use std::fs;
use std::io::Write;
use std::path::Path;

/// Why a file could not be read, kept or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileError {
    Changed,
    Unreadable,
    Unwritable,
}

/// Reads a file's bytes: None when it does not exist. A symbolic link that points nowhere is
/// refused, so that no file is made where a link was.
pub(crate) fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, FileError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if fs::symlink_metadata(path).is_ok() {
                return Err(FileError::Unreadable);
            }
            Ok(None)
        }
        Err(_) => Err(FileError::Unreadable),
    }
}

/// Writes the new text beside the file and moves it over the file, when the file still holds
/// the text it held when it was read. Follows a symbolic link. Owner-only when new.
pub(crate) fn write_checked(
    path: &Path,
    original: Option<&[u8]>,
    new: &str,
    copy: Option<(&str, &str)>,
    before_rename: &mut impl FnMut(),
) -> Result<(), FileError> {
    let target = match fs::canonicalize(path) {
        Ok(target) => target,
        Err(_) if fs::symlink_metadata(path).is_ok() => return Err(FileError::Unwritable),
        Err(_) => path.to_path_buf(),
    };
    let dir = target.parent().ok_or(FileError::Unwritable)?.to_path_buf();
    if let Some((name, text)) = copy {
        keep_copy(&dir, name, text)?;
    }
    let mode = match fs::metadata(&target) {
        Ok(meta) => permissions_mode(&meta),
        Err(_) => 0o600,
    };
    let temp = dir.join(format!(".settings.json.drawerdeck-{}.tmp", random_hex()));
    write_new_file(&temp, new.as_bytes(), mode).map_err(|_| FileError::Unwritable)?;
    before_rename();
    let now = read_optional(&target).map_err(|_| {
        let _ = fs::remove_file(&temp);
        FileError::Unreadable
    })?;
    if now.as_deref() != original {
        let _ = fs::remove_file(&temp);
        return Err(FileError::Changed);
    }
    fs::rename(&temp, &target).map_err(|_| {
        let _ = fs::remove_file(&temp);
        FileError::Unwritable
    })
}

/// The copy beside the file, made at each switching on: the file as it is without our entry.
/// Written beside the copy's place and moved over it, owner-only.
pub(crate) fn keep_copy(dir: &Path, name: &str, text: &str) -> Result<(), FileError> {
    let copy = dir.join(name);
    let temp = dir.join(format!(".{name}-{}.tmp", random_hex()));
    write_new_file(&temp, text.as_bytes(), 0o600).map_err(|_| FileError::Unwritable)?;
    fs::rename(&temp, &copy).map_err(|_| {
        let _ = fs::remove_file(&temp);
        FileError::Unwritable
    })
}

fn write_new_file(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(unix)]
fn permissions_mode(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}

#[cfg(not(unix))]
fn permissions_mode(_: &fs::Metadata) -> u32 {
    0o600
}

pub(crate) fn random_hex() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}
