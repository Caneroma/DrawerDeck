use crate::error::HostError;
use crate::pairing::{normalize_name, validate_scope_numbers};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use deck_protocol::Scope;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// A paired device as exposed by the host library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRecord {
    pub device_id: String,
    pub name: String,
    pub public_key_der: Vec<u8>,
    pub scope_numbers: Vec<i32>,
    pub paired_at_ms: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredDevice {
    device_id: String,
    name: String,
    public_key_der: String,
    scope_numbers: Vec<i32>,
    paired_at_ms: u64,
}

/// Persistent store of paired devices backed by `devices.json` under the
/// host's data directory.
#[derive(Debug)]
pub struct DeviceStore {
    path: PathBuf,
    records: Vec<DeviceRecord>,
}

impl DeviceStore {
    /// Load paired devices from `data_dir/devices.json`. A missing file yields
    /// an empty store.
    pub fn load(data_dir: &Path) -> Result<Self, HostError> {
        let path = data_dir.join("devices.json");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self {
                    path,
                    records: Vec::new(),
                });
            }
            Err(e) => return Err(HostError::Io(e)),
        };

        let stored: Vec<StoredDevice> = serde_json::from_str(&text)
            .map_err(|e| HostError::Config(format!("invalid devices file: {e}")))?;
        let mut records: Vec<DeviceRecord> = Vec::with_capacity(stored.len());
        for entry in stored {
            let public_key_der = STANDARD
                .decode(&entry.public_key_der)
                .map_err(|e| HostError::Config(format!("invalid device public key: {e}")))?;
            if records
                .iter()
                .any(|record| record.device_id == entry.device_id)
            {
                return Err(HostError::Config(format!(
                    "duplicate device id in devices file: {}",
                    entry.device_id
                )));
            }
            records.push(DeviceRecord {
                device_id: entry.device_id,
                name: entry.name,
                public_key_der,
                scope_numbers: entry.scope_numbers,
                paired_at_ms: entry.paired_at_ms,
            });
        }
        Ok(Self { path, records })
    }

    /// Add a paired device, persisting the updated store atomically before
    /// returning the new record.
    pub fn add(
        &mut self,
        name: String,
        public_key_der: Vec<u8>,
        scopes: &[Scope],
    ) -> Result<DeviceRecord, HostError> {
        let name = normalize_name(&name).map_err(|e| HostError::Invalid(e.to_string()))?;
        let scope_numbers: Vec<i32> = scopes.iter().map(|scope| *scope as i32).collect();
        let validated = validate_scope_numbers(&scope_numbers)
            .map_err(|e| HostError::Invalid(e.to_string()))?;
        let scope_numbers: Vec<i32> = validated.into_iter().map(|scope| scope as i32).collect();

        let device_id = loop {
            let candidate = Uuid::new_v4().to_string();
            if !self
                .records
                .iter()
                .any(|record| record.device_id == candidate)
            {
                break candidate;
            }
        };
        let record = DeviceRecord {
            device_id,
            name,
            public_key_der,
            scope_numbers,
            paired_at_ms: now_unix_ms(),
        };

        let mut updated = self.records.clone();
        updated.push(record.clone());
        self.persist(&updated)?;
        self.records = updated;
        Ok(record)
    }

    /// Remove a paired device, persisting the updated store atomically. Returns
    /// `false` when no device has that id, in which case nothing is written.
    pub fn remove(&mut self, device_id: &str) -> Result<bool, HostError> {
        if !self
            .records
            .iter()
            .any(|record| record.device_id == device_id)
        {
            return Ok(false);
        }
        let updated: Vec<DeviceRecord> = self
            .records
            .iter()
            .filter(|record| record.device_id != device_id)
            .cloned()
            .collect();
        self.persist(&updated)?;
        self.records = updated;
        Ok(true)
    }

    /// Remove every paired device, persisting the empty store atomically.
    /// Returns the removed device ids, or an empty vector when none were paired
    /// (nothing is written in that case).
    pub fn remove_all(&mut self) -> Result<Vec<String>, HostError> {
        if self.records.is_empty() {
            return Ok(Vec::new());
        }
        let removed: Vec<String> = self
            .records
            .iter()
            .map(|record| record.device_id.clone())
            .collect();
        self.persist(&[])?;
        self.records.clear();
        Ok(removed)
    }

    pub fn get(&self, device_id: &str) -> Option<&DeviceRecord> {
        self.records
            .iter()
            .find(|record| record.device_id == device_id)
    }

    pub fn list(&self) -> Vec<DeviceRecord> {
        self.records.clone()
    }

    fn persist(&self, records: &[DeviceRecord]) -> Result<(), HostError> {
        let stored: Vec<StoredDevice> = records
            .iter()
            .map(|record| StoredDevice {
                device_id: record.device_id.clone(),
                name: record.name.clone(),
                public_key_der: STANDARD.encode(&record.public_key_der),
                scope_numbers: record.scope_numbers.clone(),
                paired_at_ms: record.paired_at_ms,
            })
            .collect();
        let json = serde_json::to_string_pretty(&stored)
            .map_err(|e| HostError::Internal(format!("serialize devices: {e}")))?;

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut temp_name = self
            .path
            .file_name()
            .map(|name| name.to_os_string())
            .unwrap_or_default();
        temp_name.push(".tmp");
        let temp_path = self.path.with_file_name(temp_name);

        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        {
            let mut file = options.open(&temp_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o600))?;
        }
        fs::rename(&temp_path, &self.path)?;
        Ok(())
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_drops_only_the_named_device_and_persists_across_reload() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let keep = store
            .add("Pixel 9".into(), vec![1, 2, 3], &[Scope::UsageRead])
            .expect("add keep");
        let gone = store
            .add("Old Tablet".into(), vec![4, 5, 6], &[Scope::SystemRead])
            .expect("add gone");

        assert!(store.remove(&gone.device_id).expect("remove present"));
        assert!(store.get(&gone.device_id).is_none());
        assert_eq!(store.list(), vec![keep.clone()]);

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(reloaded.list(), vec![keep]);
    }

    #[test]
    fn remove_of_absent_device_returns_false_and_leaves_file_untouched() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        assert!(!store.remove("missing").expect("remove absent"));
        assert!(!dir.path().join("devices.json").exists());

        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        let before = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert!(!store.remove("missing").expect("remove absent"));
        let after = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert_eq!(before, after);
        assert!(store.get(&record.device_id).is_some());
    }

    #[test]
    fn removing_the_last_device_leaves_an_empty_store_on_disk() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        assert!(store.remove(&record.device_id).expect("remove"));
        assert!(
            DeviceStore::load(dir.path())
                .expect("reload")
                .list()
                .is_empty()
        );
        assert!(!store.remove(&record.device_id).expect("second remove"));
    }

    #[test]
    fn remove_all_with_no_devices_returns_empty_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        assert!(store.remove_all().expect("remove all").is_empty());
        assert!(!dir.path().join("devices.json").exists());
    }

    #[test]
    fn remove_all_with_one_device_returns_its_id() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        assert_eq!(
            store.remove_all().expect("remove all"),
            vec![record.device_id.clone()]
        );
        assert!(store.get(&record.device_id).is_none());
        assert!(store.list().is_empty());
    }

    #[test]
    fn remove_all_returns_every_id_and_persists_the_empty_store_across_reload() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let ids: Vec<String> = (0..3)
            .map(|n| {
                store
                    .add(format!("Phone {n}"), vec![n as u8 + 1], &[Scope::UsageRead])
                    .expect("add")
                    .device_id
            })
            .collect();

        let mut removed = store.remove_all().expect("remove all");
        removed.sort();
        let mut expected = ids.clone();
        expected.sort();
        assert_eq!(removed, expected);

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert!(reloaded.list().is_empty());
        assert!(!store.remove(&ids[0]).expect("removed id is gone"));
    }

    #[test]
    fn remove_all_leaves_a_valid_empty_json_array_on_disk() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        store.remove_all().expect("remove all");

        let text = std::fs::read_to_string(dir.path().join("devices.json")).expect("read file");
        let parsed: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(parsed, serde_json::json!([]));
        assert!(
            DeviceStore::load(dir.path())
                .expect("reload empty file")
                .list()
                .is_empty()
        );
    }

    #[test]
    fn remove_all_returns_forty_ids_when_the_store_holds_forty_devices() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let mut ids = Vec::new();
        for n in 0..40u8 {
            let record = store
                .add(format!("Phone {n}"), vec![n + 1], &[Scope::SystemRead])
                .expect("add");
            ids.push(record.device_id);
        }

        let removed = store.remove_all().expect("remove all");
        assert_eq!(removed.len(), 40);
        let mut removed_sorted = removed.clone();
        removed_sorted.sort();
        ids.sort();
        assert_eq!(removed_sorted, ids);
        assert!(
            DeviceStore::load(dir.path())
                .expect("reload")
                .list()
                .is_empty()
        );
    }
}
