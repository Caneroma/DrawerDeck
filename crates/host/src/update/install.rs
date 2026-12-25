//! Putting a verified download to use. Nothing here touches the network. The
//! only file this module replaces is the AppImage the window runs from, and the
//! caller asks for that only after a click. The old file is kept beside it as
//! `<name>.previous`.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::download::Verified;
use super::error::UpdateError;

pub const APPIMAGE_ASSET: &str = "DrawerDeck-x86_64.AppImage";
pub const SETUP_ASSET: &str = "DrawerDeck-Setup.exe";
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// How this install takes a verified file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Install {
    /// Linux AppImage: the file replaces the AppImage at `path`, then the app restarts.
    ReplaceAppImage { path: PathBuf },
    /// Windows: the setup program runs after the person's second click.
    RunInstaller,
    /// Linux package or tarball, or a dev run: the file is only saved.
    SaveOnly,
}

impl Install {
    /// The release asset this install needs, for release `version` (no leading `v`).
    pub fn asset_name(&self, version: &str) -> String {
        match self {
            Install::ReplaceAppImage { .. } => APPIMAGE_ASSET.to_owned(),
            Install::RunInstaller => SETUP_ASSET.to_owned(),
            Install::SaveOnly => format!("drawerdeck-{version}-linux-x86_64.tar.gz"),
        }
    }
}

/// Picks the install for this build. `windows` is the build target; `appimage`
/// is the `APPIMAGE` variable the AppImage runtime sets, when it is running.
pub fn detect(windows: bool, appimage: Option<&Path>) -> Install {
    if windows {
        return Install::RunInstaller;
    }
    match appimage {
        Some(path) if !path.as_os_str().is_empty() => Install::ReplaceAppImage {
            path: path.to_path_buf(),
        },
        _ => Install::SaveOnly,
    }
}

/// Hashes `path` and compares the digest with `expected` (hex, any case).
pub fn check_hash(path: &Path, expected: &str) -> Result<(), UpdateError> {
    let mut file = std::fs::File::open(path).map_err(|_| UpdateError::Save)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; HASH_BUFFER_BYTES];
    loop {
        let read = file.read(&mut buffer).map_err(|_| UpdateError::Save)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(UpdateError::ChecksumMismatch)
    }
}

/// Runs the checks again before a verified file is used: it must be the file
/// the release listed for this install, and its bytes must still match the hash
/// that the signed list gave.
pub fn recheck(verified: &Verified, expected_asset: &str) -> Result<(), UpdateError> {
    let name = verified.path.file_name().and_then(|name| name.to_str());
    if name != Some(expected_asset) {
        return Err(UpdateError::WrongAsset);
    }
    check_hash(&verified.path, &verified.sha256)
}

/// Puts the verified AppImage in place of `appimage` and returns the path of the
/// previous file, kept as `<name>.previous`. The new bytes are copied into the
/// same folder first and checked there, so the final rename stays on one
/// filesystem and replaces the path in one step. On any failure the current file
/// is left as it was.
pub fn replace_appimage(verified: &Verified, appimage: &Path) -> Result<PathBuf, UpdateError> {
    recheck(verified, APPIMAGE_ASSET)?;
    let target = std::fs::canonicalize(appimage).map_err(|_| UpdateError::Replace)?;
    if !target.is_file() {
        return Err(UpdateError::Replace);
    }
    let dir = target.parent().ok_or(UpdateError::Replace)?;
    let name = target
        .file_name()
        .ok_or(UpdateError::Replace)?
        .to_string_lossy()
        .into_owned();
    let suffix: u64 = rand::random();
    let staged = dir.join(format!(".{name}.{suffix:016x}.new"));
    let previous = dir.join(format!("{name}.previous"));

    let result = stage_and_swap(verified, &target, &staged, &previous);
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result.map(|()| previous)
}

fn stage_and_swap(
    verified: &Verified,
    target: &Path,
    staged: &Path,
    previous: &Path,
) -> Result<(), UpdateError> {
    std::fs::copy(&verified.path, staged).map_err(|_| UpdateError::Replace)?;
    check_hash(staged, &verified.sha256)?;
    set_executable(staged)?;
    std::fs::File::open(staged)
        .and_then(|file| file.sync_all())
        .map_err(|_| UpdateError::Replace)?;

    let _ = std::fs::remove_file(previous);
    if std::fs::hard_link(target, previous).is_err() {
        std::fs::copy(target, previous).map_err(|_| UpdateError::Replace)?;
    }
    std::fs::rename(staged, target).map_err(|_| UpdateError::Replace)?;
    if let Some(dir) = target.parent() {
        // Best effort: makes the rename itself durable where the platform allows it.
        let _ = std::fs::File::open(dir).and_then(|folder| folder.sync_all());
    }
    Ok(())
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|_| UpdateError::Replace)
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &[u8] = b"old AppImage bytes";
    const NEW: &[u8] = b"new AppImage bytes, longer than the old ones";

    fn sha256_hex(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    /// Writes `bytes` as `dir/name` and returns it as a verified download whose
    /// hash is `hash`.
    fn verified_at(dir: &Path, name: &str, bytes: &[u8], hash: &str) -> Verified {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Verified {
            path,
            sha256: hash.to_owned(),
        }
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".new") || name.ends_with(".part"))
            .collect()
    }

    #[test]
    fn detect_picks_the_install_for_this_build() {
        assert_eq!(detect(true, None), Install::RunInstaller);
        assert_eq!(
            detect(true, Some(Path::new("/x/app.AppImage"))),
            Install::RunInstaller
        );
        assert_eq!(detect(false, None), Install::SaveOnly);
        assert_eq!(detect(false, Some(Path::new(""))), Install::SaveOnly);
        assert_eq!(
            detect(false, Some(Path::new("/opt/Deck/DrawerDeck.AppImage"))),
            Install::ReplaceAppImage {
                path: PathBuf::from("/opt/Deck/DrawerDeck.AppImage")
            }
        );
    }

    #[test]
    fn each_install_names_its_own_asset() {
        let appimage = Install::ReplaceAppImage {
            path: PathBuf::from("/x"),
        };
        assert_eq!(appimage.asset_name("0.2.0"), "DrawerDeck-x86_64.AppImage");
        assert_eq!(
            Install::RunInstaller.asset_name("0.2.0"),
            "DrawerDeck-Setup.exe"
        );
        assert_eq!(
            Install::SaveOnly.asset_name("0.2.0"),
            "drawerdeck-0.2.0-linux-x86_64.tar.gz"
        );
    }

    #[test]
    fn check_hash_accepts_either_case_and_rejects_other_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.bin");
        std::fs::write(&path, NEW).unwrap();
        let hash = sha256_hex(NEW);
        assert!(check_hash(&path, &hash).is_ok());
        assert!(check_hash(&path, &hash.to_ascii_uppercase()).is_ok());
        assert_eq!(
            check_hash(&path, &sha256_hex(OLD)),
            Err(UpdateError::ChecksumMismatch)
        );
        assert_eq!(
            check_hash(&dir.path().join("missing.bin"), &hash),
            Err(UpdateError::Save)
        );
    }

    #[test]
    fn recheck_refuses_a_wrong_name_and_changed_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let good = verified_at(dir.path(), "DrawerDeck-Setup.exe", NEW, &sha256_hex(NEW));
        assert!(recheck(&good, "DrawerDeck-Setup.exe").is_ok());
        assert_eq!(
            recheck(&good, "DrawerDeck-x86_64.AppImage"),
            Err(UpdateError::WrongAsset)
        );

        std::fs::write(&good.path, OLD).unwrap();
        assert_eq!(
            recheck(&good, "DrawerDeck-Setup.exe"),
            Err(UpdateError::ChecksumMismatch)
        );
    }

    #[test]
    fn replace_swaps_the_file_keeps_the_old_one_and_leaves_no_temp_files() {
        let work = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        let appimage = apps.path().join(APPIMAGE_ASSET);
        std::fs::write(&appimage, OLD).unwrap();
        let verified = verified_at(work.path(), APPIMAGE_ASSET, NEW, &sha256_hex(NEW));

        let previous = replace_appimage(&verified, &appimage).unwrap();

        assert_eq!(std::fs::read(&appimage).unwrap(), NEW);
        assert_eq!(
            previous,
            apps.path().join(format!("{APPIMAGE_ASSET}.previous"))
        );
        assert_eq!(std::fs::read(&previous).unwrap(), OLD);
        assert!(leftovers(apps.path()).is_empty());
        assert_eq!(std::fs::read(&verified.path).unwrap(), NEW);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&appimage).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
    }

    #[test]
    fn replace_refuses_changed_bytes_and_keeps_the_current_file() {
        let work = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        let appimage = apps.path().join(APPIMAGE_ASSET);
        std::fs::write(&appimage, OLD).unwrap();
        // The listed hash is for NEW, but the file on disk holds other bytes.
        let verified = verified_at(work.path(), APPIMAGE_ASSET, OLD, &sha256_hex(NEW));

        assert_eq!(
            replace_appimage(&verified, &appimage),
            Err(UpdateError::ChecksumMismatch)
        );
        assert_eq!(std::fs::read(&appimage).unwrap(), OLD);
        assert!(
            !apps
                .path()
                .join(format!("{APPIMAGE_ASSET}.previous"))
                .exists()
        );
        assert!(leftovers(apps.path()).is_empty());
    }

    #[test]
    fn replace_refuses_a_file_that_is_not_the_appimage_asset() {
        let work = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        let appimage = apps.path().join(APPIMAGE_ASSET);
        std::fs::write(&appimage, OLD).unwrap();
        let verified = verified_at(work.path(), SETUP_ASSET, NEW, &sha256_hex(NEW));

        assert_eq!(
            replace_appimage(&verified, &appimage),
            Err(UpdateError::WrongAsset)
        );
        assert_eq!(std::fs::read(&appimage).unwrap(), OLD);
    }

    #[test]
    fn replace_refuses_a_missing_or_folder_target() {
        let work = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        let verified = verified_at(work.path(), APPIMAGE_ASSET, NEW, &sha256_hex(NEW));

        assert_eq!(
            replace_appimage(&verified, &apps.path().join("gone.AppImage")),
            Err(UpdateError::Replace)
        );
        assert_eq!(
            replace_appimage(&verified, apps.path()),
            Err(UpdateError::Replace)
        );
        assert!(leftovers(apps.path()).is_empty());
    }

    #[test]
    fn replace_twice_keeps_only_the_latest_previous_file() {
        let work = tempfile::tempdir().unwrap();
        let apps = tempfile::tempdir().unwrap();
        let appimage = apps.path().join(APPIMAGE_ASSET);
        std::fs::write(&appimage, OLD).unwrap();
        let first = verified_at(work.path(), APPIMAGE_ASSET, NEW, &sha256_hex(NEW));
        replace_appimage(&first, &appimage).unwrap();

        let third = b"third build bytes";
        let second = verified_at(work.path(), APPIMAGE_ASSET, third, &sha256_hex(third));
        let previous = replace_appimage(&second, &appimage).unwrap();

        assert_eq!(std::fs::read(&appimage).unwrap(), third);
        assert_eq!(std::fs::read(&previous).unwrap(), NEW);
    }
}
