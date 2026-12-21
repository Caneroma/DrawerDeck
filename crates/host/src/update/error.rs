//! Update errors. Every message is one plain sentence with no URLs, paths or
//! tokens, so it can be shown to the person as it is.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UpdateError {
    #[error("Updates can't be verified in this build yet, so nothing was installed.")]
    NotConfigured,
    #[error("Couldn't reach the update server. Check the connection and try again.")]
    Network,
    #[error("GitHub is limiting update checks for now. Try again later.")]
    RateLimited,
    #[error("Couldn't check for updates. Try again later.")]
    Unavailable,
    #[error("Couldn't download the update. Try again later.")]
    DownloadUnavailable,
    #[error("The release information could not be read.")]
    BadRelease,
    #[error("The update source is not allowed.")]
    DisallowedSource,
    #[error("This release has no signed checksum list, so nothing was installed.")]
    NoSignedChecksums,
    #[error("This release does not include that file, so nothing was installed.")]
    NotListed,
    #[error("The signed checksum list could not be read, so nothing was installed.")]
    BadChecksumList,
    #[error("The release signature could not be verified, so nothing was installed.")]
    BadSignature,
    #[error("The download is larger than allowed, so nothing was installed.")]
    TooLarge,
    #[error("The download was cut short, so nothing was installed. Try again.")]
    Truncated,
    #[error("The download does not match the signed checksum, so nothing was installed.")]
    ChecksumMismatch,
    #[error("The update could not be saved. Check that the folder is writable.")]
    Save,
    #[error("This file is not the update for this install, so nothing was changed.")]
    WrongAsset,
    #[error("The new version could not be put in place, so the current version was kept.")]
    Replace,
    #[error("Something went wrong while checking for updates. Try again later.")]
    Internal,
}
