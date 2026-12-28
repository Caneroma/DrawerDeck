//! The password of OBS' remote control: one owner-only file in the data folder. The window
//! can set it, forget it and ask whether one is stored; nothing returns it to a caller but
//! the handshake, and nothing logs it.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::layout::write_atomic;

/// The file's name in the data folder.
pub const FILE_NAME: &str = "obs-password";
/// The most characters a password may have.
pub const MAX_CHARS: usize = 256;

/// The password could not be set or forgotten; nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("the password is empty, too long or has a control character")]
    Invalid,
    #[error("couldn't save the password")]
    Unwritable,
}

/// Stores `text` as the password, replacing any before. Empty, too long or with a control
/// character is refused.
pub fn set_password(dir: &Path, text: &str) -> Result<(), SettingsError> {
    if text.is_empty() || text.chars().count() > MAX_CHARS || text.chars().any(char::is_control) {
        return Err(SettingsError::Invalid);
    }
    write_atomic(&dir.join(FILE_NAME), text).map_err(|_| SettingsError::Unwritable)
}

/// Removes the stored password. Nothing stored is not an error.
pub fn forget_password(dir: &Path) -> Result<(), SettingsError> {
    match fs::remove_file(dir.join(FILE_NAME)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(SettingsError::Unwritable),
    }
}

/// Whether a password is stored. The password itself is not read for this.
pub fn password_stored(dir: &Path) -> bool {
    dir.join(FILE_NAME).is_file()
}

/// The stored password, for the handshake only.
pub(super) fn read_password(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join(FILE_NAME)).ok()
}
