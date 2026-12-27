//! The secret address of a Google calendar (`docs/features/connections.md`): read from the
//! person's paste, checked, and kept in its own owner-only file in the data folder. The
//! address is a password: it is never printed (`Debug` hides it, there is no `Display`), and
//! no error says it. The window only learns that there is one. Pure apart from the file.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The file's name in the data folder.
pub const FILE_NAME: &str = "calendar-address";
/// The longest address that is taken.
pub const MAX_CHARS: usize = 2000;

/// A checked address. It has no `Display` and its `Debug` hides it.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    text: String,
}

impl Address {
    /// The address itself, for the fetch only.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Debug for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Address(hidden)")
    }
}

/// Why an address is not taken. Each one has a fixed line; none of them says the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressError {
    Empty,
    TooLong,
    NotHttps,
    HasUser,
    Broken,
}

impl AddressError {
    /// The line the window shows.
    pub fn line(self) -> &'static str {
        match self {
            Self::Empty => "Paste the secret address first.",
            Self::TooLong => "This is not the secret address: it is far too long.",
            Self::NotHttps => {
                "The secret address starts with https://. Copy it again from Google Calendar."
            }
            Self::HasUser => {
                "The address has a user or a password in it. Copy the secret address again."
            }
            Self::Broken => {
                "This is not an address. Copy the secret address again from Google Calendar."
            }
        }
    }
}

/// Checks a pasted address. `webcal://` is read as `https://`. Plain `http://127.0.0.1` is
/// taken only when `plain_loopback` is set, which only tests do.
pub fn parse_address(raw: &str, plain_loopback: bool) -> Result<Address, AddressError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AddressError::Empty);
    }
    if trimmed.chars().count() > MAX_CHARS {
        return Err(AddressError::TooLong);
    }
    let text = match trimmed.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => trimmed.to_string(),
    };
    let url = reqwest::Url::parse(&text).map_err(|_| AddressError::Broken)?;
    let loopback = plain_loopback && url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
    if url.scheme() != "https" && !loopback {
        return Err(AddressError::NotHttps);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AddressError::HasUser);
    }
    if url.host_str().is_none() {
        return Err(AddressError::Broken);
    }
    Ok(Address { text })
}

/// The address of this PC: in memory, and in its file when there is a path.
pub struct AddressStore {
    path: Option<PathBuf>,
    current: Mutex<Option<Address>>,
}

impl std::fmt::Debug for AddressStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddressStore")
            .field("has", &self.has())
            .finish_non_exhaustive()
    }
}

/// The file could not be written; nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveFailed;

impl AddressStore {
    /// Reads the address at `path`. A file that holds no valid address counts as none.
    pub fn load(path: Option<PathBuf>, plain_loopback: bool) -> Self {
        let current = path
            .as_ref()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| parse_address(&text, plain_loopback).ok());
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    /// Whether an address is kept.
    pub fn has(&self) -> bool {
        lock(&self.current).is_some()
    }

    /// The address kept, for the fetch.
    pub fn current(&self) -> Option<Address> {
        lock(&self.current).clone()
    }

    /// Keeps the address, in its file when there is one. Nothing changes when the file cannot
    /// be written.
    pub fn save(&self, address: &Address) -> Result<(), SaveFailed> {
        if let Some(path) = &self.path {
            crate::layout::write_atomic(path, address.as_str()).map_err(|_| SaveFailed)?;
        }
        *lock(&self.current) = Some(address.clone());
        Ok(())
    }

    /// Forgets the address and deletes its file.
    pub fn delete(&self) {
        if let Some(path) = &self.path {
            let _ = fs::remove_file(path);
        }
        *lock(&self.current) = None;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;
