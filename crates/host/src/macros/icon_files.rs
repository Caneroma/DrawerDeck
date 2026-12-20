//! Site icon files under `<data dir>/macro-icons`. Each icon is `<hash>.bin`,
//! where the hash is `icons::icon_hash` of the bytes. Its image type is sniffed
//! from the bytes when it is read, so no side file is needed. Reads are cached
//! in memory, one entry per icon.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::MacroError;
use super::icons::{MAX_ICON_BYTES, SiteIcon, icon_hash, is_icon_hash, sniff_icon_mime};

const ICON_EXTENSION: &str = "bin";
const TEMP_EXTENSION: &str = "tmp";

pub struct MacroIcons {
    dir: PathBuf,
    cache: Mutex<HashMap<String, Arc<SiteIcon>>>,
}

impl MacroIcons {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// The stored icon with this hash. Anything that is not a valid stored icon
    /// is reported as not found.
    pub fn read(&self, hash: &str) -> Result<Arc<SiteIcon>, MacroError> {
        if !is_icon_hash(hash) {
            return Err(MacroError::NotFound(hash.to_string()));
        }
        if let Some(icon) = self.lock_cache().get(hash) {
            return Ok(Arc::clone(icon));
        }
        let path = self.path_for(hash);
        let file = fs::File::open(&path).map_err(|_| MacroError::NotFound(hash.to_string()))?;
        let mut data = Vec::new();
        file.take(MAX_ICON_BYTES as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|error| MacroError::Internal(error.to_string()))?;
        if data.len() > MAX_ICON_BYTES || icon_hash(&data) != hash {
            return Err(MacroError::NotFound(hash.to_string()));
        }
        let mime_type =
            sniff_icon_mime(&data).ok_or_else(|| MacroError::NotFound(hash.to_string()))?;
        let icon = Arc::new(SiteIcon { mime_type, data });
        self.lock_cache()
            .insert(hash.to_string(), Arc::clone(&icon));
        Ok(icon)
    }

    /// Stores the bytes and returns their hash. The bytes must be a supported
    /// image of at most 64 KiB.
    pub fn write(&self, bytes: &[u8]) -> Result<String, MacroError> {
        if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
            return Err(MacroError::InvalidConfig(
                "site icon must be between 1 byte and 64 KiB".to_string(),
            ));
        }
        if sniff_icon_mime(bytes).is_none() {
            return Err(MacroError::InvalidConfig(
                "site icon must be a PNG, JPEG, GIF, WebP or ICO image".to_string(),
            ));
        }
        let hash = icon_hash(bytes);
        let path = self.path_for(&hash);
        if !path.exists() {
            write_file(&self.dir, &path, bytes).map_err(|_| {
                MacroError::InvalidConfig("couldn't save the site icon".to_string())
            })?;
        }
        Ok(hash)
    }

    /// Deletes every stored icon whose hash is not in `referenced`, plus any
    /// leftover temp files. Failures are ignored: a leftover file is harmless
    /// and the next sweep tries again.
    pub fn sweep(&self, referenced: &HashSet<String>) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let keep = match path.extension().and_then(|ext| ext.to_str()) {
                Some(ICON_EXTENSION) => path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| referenced.contains(stem)),
                _ => false,
            };
            if !keep {
                let _ = fs::remove_file(&path);
            }
        }
        self.lock_cache()
            .retain(|hash, _| referenced.contains(hash));
    }

    fn path_for(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}.{ICON_EXTENSION}"))
    }

    fn lock_cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<SiteIcon>>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Writes through a temp file and a rename so a reader never sees half an icon.
fn write_file(dir: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = path.with_extension(TEMP_EXTENSION);
    fs::write(&temp, bytes)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x01];

    #[test]
    fn written_icons_read_back_with_their_sniffed_type() {
        let dir = tempfile::tempdir().unwrap();
        let icons = MacroIcons::new(dir.path().join("macro-icons"));
        let hash = icons.write(PNG).unwrap();
        assert_eq!(hash, icon_hash(PNG));
        let fresh = MacroIcons::new(dir.path().join("macro-icons"));
        let icon = fresh.read(&hash).unwrap();
        assert_eq!(icon.mime_type, "image/png");
        assert_eq!(icon.data, PNG);
    }

    #[test]
    fn write_rejects_non_images_and_oversized_data() {
        let dir = tempfile::tempdir().unwrap();
        let icons = MacroIcons::new(dir.path().to_path_buf());
        assert!(icons.write(b"<html>not an image</html>").is_err());
        assert!(icons.write(b"").is_err());
        let mut big = PNG.to_vec();
        big.resize(MAX_ICON_BYTES + 1, 0);
        assert!(icons.write(&big).is_err());
    }

    #[test]
    fn read_refuses_bad_hashes_and_tampered_files() {
        let dir = tempfile::tempdir().unwrap();
        let icons = MacroIcons::new(dir.path().to_path_buf());
        assert!(icons.read("../../etc/passwd").is_err());
        let hash = icons.write(PNG).unwrap();
        fs::write(dir.path().join(format!("{hash}.bin")), b"changed bytes").unwrap();
        assert!(
            MacroIcons::new(dir.path().to_path_buf())
                .read(&hash)
                .is_err()
        );
    }

    #[test]
    fn sweep_keeps_referenced_icons_and_removes_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let icons = MacroIcons::new(dir.path().to_path_buf());
        let kept = icons.write(PNG).unwrap();
        let other = icons.write(&[0xff, 0xd8, 0xff, 0x00]).unwrap();
        fs::write(dir.path().join("stale.tmp"), b"partial").unwrap();
        icons.read(&other).unwrap();
        icons.sweep(&HashSet::from([kept.clone()]));
        assert!(dir.path().join(format!("{kept}.bin")).exists());
        assert!(!dir.path().join(format!("{other}.bin")).exists());
        assert!(!dir.path().join("stale.tmp").exists());
        assert!(icons.read(&other).is_err());
    }
}
