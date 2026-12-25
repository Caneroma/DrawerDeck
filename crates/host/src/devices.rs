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

/// Smallest gap between two persisted `last_seen_ms` values for one device.
pub const LAST_SEEN_INTERVAL_MS: u64 = 60_000;

/// A paired device as exposed by the host library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRecord {
    pub device_id: String,
    pub name: String,
    pub public_key_der: Vec<u8>,
    pub scope_numbers: Vec<i32>,
    pub paired_at_ms: u64,
    /// Last authenticated connection, stored at most once a minute. `None` for
    /// devices saved before this field existed that have not connected since.
    pub last_seen_ms: Option<u64>,
}

/// The parts of a paired device that the desktop shows for a replaced or
/// duplicate device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSummary {
    pub device_id: String,
    pub name: String,
    pub last_seen_ms: Option<u64>,
    pub paired_at_ms: u64,
}

impl From<&DeviceRecord> for DeviceSummary {
    fn from(record: &DeviceRecord) -> Self {
        Self {
            device_id: record.device_id.clone(),
            name: record.name.clone(),
            last_seen_ms: record.last_seen_ms,
            paired_at_ms: record.paired_at_ms,
        }
    }
}

/// Outcome of pairing a device whose name matched existing devices. `removed`
/// lists the older records that were dropped in the same write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedDevices {
    pub record: DeviceRecord,
    pub removed: Vec<DeviceRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredDevice {
    device_id: String,
    name: String,
    public_key_der: String,
    scope_numbers: Vec<i32>,
    paired_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_seen_ms: Option<u64>,
}

/// Device names match when they are equal after trimming and ignoring case. When both end in a browser's suffix
/// (" (xxxx)", four hex digits), the same suffix is the same device, whatever stands in front of it.
pub fn same_device_name(left: &str, right: &str) -> bool {
    match (split_device_suffix(left), split_device_suffix(right)) {
        (Some((_, a)), Some((_, b))) => a.eq_ignore_ascii_case(b),
        _ => left.trim().to_lowercase() == right.trim().to_lowercase(),
    }
}

/// The name in front of a browser's suffix and the suffix itself, when the name ends in " (xxxx)".
pub fn split_device_suffix(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_suffix(')')?;
    let open = rest.rfind(" (")?;
    let digits = &rest[open + 2..];
    let is_suffix = digits.len() == 4 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_suffix.then(|| (&rest[..open], digits))
}

/// The name a device is shown with: without its suffix, unless another device in `all` has the same name in front
/// of it (`all` holds this device once). Two iPhones then show their suffixes, and one iPhone shows "iPhone".
pub fn shown_device_name(name: &str, all: &[&str]) -> String {
    let Some((front, _)) = split_device_suffix(name) else {
        return name.to_string();
    };
    let front_key = front.trim().to_lowercase();
    let same_front = all
        .iter()
        .filter(|other| {
            let other_front = split_device_suffix(other).map_or(**other, |(front, _)| front);
            other_front.trim().to_lowercase() == front_key
        })
        .count();
    if same_front > 1 {
        name.to_string()
    } else {
        front.to_string()
    }
}

/// Newest sighting first, by last seen and then by pairing time.
fn recency_key(record: &DeviceRecord) -> (u64, u64) {
    (record.last_seen_ms.unwrap_or(0), record.paired_at_ms)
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
                last_seen_ms: entry.last_seen_ms,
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
        let record = self.new_record(name, public_key_der, scopes)?;
        let mut updated = self.records.clone();
        updated.push(record.clone());
        self.persist(&updated)?;
        self.records = updated;
        Ok(record)
    }

    /// Add a paired device and drop every stored device with the same name in
    /// the same write. The caller closes the connections of the removed ids.
    pub fn add_replacing_name(
        &mut self,
        name: String,
        public_key_der: Vec<u8>,
        scopes: &[Scope],
    ) -> Result<ReplacedDevices, HostError> {
        let record = self.new_record(name, public_key_der, scopes)?;
        let (removed, mut updated): (Vec<DeviceRecord>, Vec<DeviceRecord>) = self
            .records
            .iter()
            .cloned()
            .partition(|existing| same_device_name(&existing.name, &record.name));
        updated.push(record.clone());
        self.persist(&updated)?;
        self.records = updated;
        Ok(ReplacedDevices { record, removed })
    }

    /// Stored devices whose name matches `name`, newest sighting first.
    pub fn find_by_name(&self, name: &str) -> Vec<DeviceRecord> {
        let mut found: Vec<DeviceRecord> = self
            .records
            .iter()
            .filter(|record| same_device_name(&record.name, name))
            .cloned()
            .collect();
        found.sort_by_key(|record| std::cmp::Reverse(recency_key(record)));
        found
    }

    /// Groups of two or more devices that share a name. Each group lists the
    /// newest sighting first.
    pub fn duplicate_groups(&self) -> Vec<Vec<DeviceRecord>> {
        let mut groups: Vec<Vec<DeviceRecord>> = Vec::new();
        for record in &self.records {
            match groups
                .iter_mut()
                .find(|group| same_device_name(&group[0].name, &record.name))
            {
                Some(group) => group.push(record.clone()),
                None => groups.push(vec![record.clone()]),
            }
        }
        groups.retain(|group| group.len() > 1);
        for group in &mut groups {
            group.sort_by_key(|record| std::cmp::Reverse(recency_key(record)));
        }
        groups
    }

    /// Remove every device that is not the newest sighting of its name,
    /// persisting once. Returns the removed ids, or none (nothing written).
    pub fn remove_older_duplicates(&mut self) -> Result<Vec<String>, HostError> {
        let removed: Vec<String> = self
            .duplicate_groups()
            .into_iter()
            .flat_map(|group| group.into_iter().skip(1).map(|record| record.device_id))
            .collect();
        if removed.is_empty() {
            return Ok(removed);
        }
        let updated: Vec<DeviceRecord> = self
            .records
            .iter()
            .filter(|record| !removed.contains(&record.device_id))
            .cloned()
            .collect();
        self.persist(&updated)?;
        self.records = updated;
        Ok(removed)
    }

    /// Note that a device authenticated at `now_ms`. Writes only when the
    /// stored sighting is missing or at least a minute away, so a busy device
    /// does not rewrite the file on every connection. Returns whether it wrote.
    pub fn touch_last_seen(&mut self, device_id: &str, now_ms: u64) -> Result<bool, HostError> {
        let Some(index) = self
            .records
            .iter()
            .position(|record| record.device_id == device_id)
        else {
            return Ok(false);
        };
        let due = match self.records[index].last_seen_ms {
            Some(seen) => now_ms.abs_diff(seen) >= LAST_SEEN_INTERVAL_MS,
            None => true,
        };
        if !due {
            return Ok(false);
        }
        let mut updated = self.records.clone();
        updated[index].last_seen_ms = Some(now_ms);
        self.persist(&updated)?;
        self.records = updated;
        Ok(true)
    }

    /// Validate the inputs and build a record with a fresh id. The first
    /// sighting is the pairing itself.
    fn new_record(
        &self,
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
        let paired_at_ms = now_unix_ms();
        Ok(DeviceRecord {
            device_id,
            name,
            public_key_der,
            scope_numbers,
            paired_at_ms,
            last_seen_ms: Some(paired_at_ms),
        })
    }

    /// Turn one stored scope on or off for a paired device, persisting the
    /// updated store atomically. Uses the stored-scope validation, so the
    /// later-granted `SYSTEM_POWER` scope is allowed. Returns `false` when no
    /// device has that id, in which case nothing is written.
    pub fn set_scope(
        &mut self,
        device_id: &str,
        scope: Scope,
        enabled: bool,
    ) -> Result<bool, HostError> {
        let Some(index) = self
            .records
            .iter()
            .position(|record| record.device_id == device_id)
        else {
            return Ok(false);
        };
        let number = scope as i32;
        let mut scope_numbers = self.records[index].scope_numbers.clone();
        if enabled {
            if !scope_numbers.contains(&number) {
                scope_numbers.push(number);
            }
        } else {
            scope_numbers.retain(|&stored| stored != number);
        }
        if scope_numbers == self.records[index].scope_numbers {
            return Ok(true);
        }
        let validated = validate_scope_numbers(&scope_numbers)
            .map_err(|error| HostError::Invalid(error.to_string()))?;
        let scope_numbers: Vec<i32> = validated.into_iter().map(|scope| scope as i32).collect();
        let mut updated = self.records.clone();
        updated[index].scope_numbers = scope_numbers;
        self.persist(&updated)?;
        self.records = updated;
        Ok(true)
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
                last_seen_ms: record.last_seen_ms,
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

    fn write_devices_file(dir: &Path, json: &str) {
        std::fs::write(dir.join("devices.json"), json).expect("write devices file");
    }

    fn key_b64(byte: u8) -> String {
        STANDARD.encode([byte])
    }

    fn device_json(id: &str, name: &str, paired_at_ms: u64, last_seen: Option<u64>) -> String {
        let last = last_seen
            .map(|ms| format!(r#","last_seen_ms":{ms}"#))
            .unwrap_or_default();
        format!(
            r#"{{"device_id":"{id}","name":"{name}","public_key_der":"{}","scope_numbers":[1],"paired_at_ms":{paired_at_ms}{last}}}"#,
            key_b64(9)
        )
    }

    fn ids(records: &[DeviceRecord]) -> Vec<String> {
        records.iter().map(|r| r.device_id.clone()).collect()
    }

    #[test]
    fn devices_file_without_last_seen_loads_with_unknown_last_seen() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!("[{}]", device_json("old-1", "OnePlus CPH2649", 1000, None)),
        );
        let store = DeviceStore::load(dir.path()).expect("old file loads");
        let record = store.get("old-1").expect("record present");
        assert_eq!(record.last_seen_ms, None);
        assert_eq!(record.paired_at_ms, 1000);
        assert_eq!(record.name, "OnePlus CPH2649");
    }

    #[test]
    fn adding_a_device_counts_its_pairing_as_the_first_sighting() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        assert_eq!(record.last_seen_ms, Some(record.paired_at_ms));
        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(
            reloaded.get(&record.device_id).and_then(|r| r.last_seen_ms),
            Some(record.paired_at_ms)
        );
    }

    #[test]
    fn touch_last_seen_persists_at_most_once_a_minute() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        let t0 = record.paired_at_ms;
        let id = record.device_id.clone();

        let before = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert!(!store.touch_last_seen(&id, t0 + 30_000).expect("touch"));
        let after = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert_eq!(before, after, "a touch inside the minute writes nothing");

        assert!(store.touch_last_seen(&id, t0 + 60_000).expect("touch"));
        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(
            reloaded.get(&id).and_then(|r| r.last_seen_ms),
            Some(t0 + 60_000)
        );

        assert!(!store.touch_last_seen(&id, t0 + 90_000).expect("touch"));
        assert!(store.touch_last_seen(&id, t0 + 120_000).expect("touch"));
        assert_eq!(
            store.get(&id).and_then(|r| r.last_seen_ms),
            Some(t0 + 120_000)
        );
        assert!(!store.touch_last_seen("missing", t0).expect("touch absent"));
    }

    #[test]
    fn touch_last_seen_records_a_device_that_has_never_been_seen() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!("[{}]", device_json("old-1", "Old Phone", 1000, None)),
        );
        let mut store = DeviceStore::load(dir.path()).expect("load");
        assert!(store.touch_last_seen("old-1", 5_000).expect("touch"));
        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        let record = reloaded.get("old-1").expect("record");
        assert_eq!(record.last_seen_ms, Some(5_000));
        assert_eq!(record.paired_at_ms, 1000);
    }

    #[test]
    fn touch_last_seen_recovers_when_the_clock_moves_backwards() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!(
                "[{}]",
                device_json("old-1", "Old Phone", 1000, Some(10_000_000))
            ),
        );
        let mut store = DeviceStore::load(dir.path()).expect("load");
        assert!(store.touch_last_seen("old-1", 1_000_000).expect("touch"));
        assert_eq!(
            store.get("old-1").and_then(|r| r.last_seen_ms),
            Some(1_000_000)
        );
    }

    #[test]
    fn add_replacing_name_drops_same_name_devices_ignoring_case_and_spaces() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let old = store
            .add("OnePlus CPH2649".into(), vec![1], &[Scope::UsageRead])
            .expect("add old");
        let keep = store
            .add("Pixel 9".into(), vec![2], &[Scope::UsageRead])
            .expect("add keep");

        let outcome = store
            .add_replacing_name("  onePLUS cph2649 ".into(), vec![3], &[Scope::SystemRead])
            .expect("replace");
        assert_eq!(outcome.record.name, "onePLUS cph2649");
        assert_eq!(ids(&outcome.removed), vec![old.device_id.clone()]);
        assert!(store.get(&old.device_id).is_none());
        assert!(store.get(&keep.device_id).is_some());
        assert_eq!(store.list().len(), 2);

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        let mut stored = ids(&reloaded.list());
        stored.sort();
        let mut expected = vec![keep.device_id.clone(), outcome.record.device_id.clone()];
        expected.sort();
        assert_eq!(stored, expected);
        assert_eq!(
            reloaded
                .get(&outcome.record.device_id)
                .map(|r| r.public_key_der.clone()),
            Some(vec![3])
        );
    }

    #[test]
    fn add_replacing_name_without_a_match_removes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let outcome = store
            .add_replacing_name("Fresh Phone".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        assert!(outcome.removed.is_empty());
        assert_eq!(store.list(), vec![outcome.record]);
    }

    #[test]
    fn find_by_name_lists_matches_most_recently_seen_first() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!(
                "[{},{},{}]",
                device_json("a", "Pixel 9", 1000, Some(4000)),
                device_json("b", "Pixel 9", 2000, None),
                device_json("c", "Tablet", 3000, Some(9000)),
            ),
        );
        let store = DeviceStore::load(dir.path()).expect("load");
        assert_eq!(ids(&store.find_by_name(" pixel 9 ")), vec!["a", "b"]);
        assert!(store.find_by_name("Nope").is_empty());
    }

    #[test]
    fn duplicate_groups_hold_only_same_name_devices_newest_first() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!(
                "[{},{},{},{}]",
                device_json("pixel-old", "Pixel 9", 1000, Some(4000)),
                device_json("tablet", "Tablet", 1000, Some(1000)),
                device_json("pixel-new", "pixel 9", 1000, Some(9000)),
                device_json("phone", "Phone", 1000, Some(500)),
            ),
        );
        let store = DeviceStore::load(dir.path()).expect("load");
        let groups = store.duplicate_groups();
        assert_eq!(groups.len(), 1, "singletons are not duplicates");
        assert_eq!(ids(&groups[0]), vec!["pixel-new", "pixel-old"]);
    }

    #[test]
    fn remove_older_duplicates_keeps_the_most_recently_seen_of_each_name() {
        let dir = tempfile::tempdir().expect("temp dir");
        write_devices_file(
            dir.path(),
            &format!(
                "[{},{},{},{},{}]",
                device_json("pixel-old", "Pixel 9", 1000, Some(4000)),
                device_json("pixel-new", "Pixel 9", 1000, Some(9000)),
                device_json("tablet-seen", "Tablet", 1000, Some(1000)),
                device_json("tablet-unknown", "tablet", 5000, None),
                device_json("phone", "Phone", 1000, Some(1)),
            ),
        );
        let mut store = DeviceStore::load(dir.path()).expect("load");
        let mut removed = store.remove_older_duplicates().expect("prune");
        removed.sort();
        assert_eq!(removed, vec!["pixel-old", "tablet-unknown"]);

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(
            ids(&reloaded.list()),
            vec!["pixel-new", "tablet-seen", "phone"]
        );
        assert!(store.duplicate_groups().is_empty());
    }

    #[test]
    fn remove_older_duplicates_without_duplicates_writes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        let before = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert!(store.remove_older_duplicates().expect("prune").is_empty());
        let after = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert_eq!(before, after);
    }

    #[test]
    fn set_scope_grants_power_and_persists_without_touching_other_scopes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add(
                "Pixel 9".into(),
                vec![1],
                &[
                    Scope::UsageRead,
                    Scope::SystemRead,
                    Scope::MacrosRead,
                    Scope::MacrosRun,
                    Scope::InputControl,
                ],
            )
            .expect("add");

        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, true)
                .expect("grant")
        );
        let granted = store.get(&record.device_id).expect("record");
        assert_eq!(
            granted.scope_numbers,
            vec![1, 2, 3, 4, 5, Scope::SystemPower as i32]
        );

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(
            reloaded
                .get(&record.device_id)
                .map(|stored| stored.scope_numbers.clone()),
            Some(vec![1, 2, 3, 4, 5, Scope::SystemPower as i32])
        );
    }

    #[test]
    fn set_scope_revokes_power_and_persists() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add(
                "Pixel 9".into(),
                vec![1],
                &[Scope::UsageRead, Scope::SystemPower],
            )
            .expect("add");

        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, false)
                .expect("revoke")
        );
        assert_eq!(
            store
                .get(&record.device_id)
                .map(|stored| stored.scope_numbers.clone()),
            Some(vec![Scope::UsageRead as i32])
        );
        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        assert_eq!(
            reloaded
                .get(&record.device_id)
                .map(|stored| stored.scope_numbers.clone()),
            Some(vec![Scope::UsageRead as i32])
        );
    }

    #[test]
    fn set_scope_never_stores_duplicates_on_repeated_changes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");

        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, true)
                .expect("first grant")
        );
        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, true)
                .expect("second grant")
        );
        let scopes = store
            .get(&record.device_id)
            .expect("record")
            .scope_numbers
            .clone();
        assert_eq!(
            scopes
                .iter()
                .filter(|&&scope| scope == Scope::SystemPower as i32)
                .count(),
            1
        );

        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, false)
                .expect("first revoke")
        );
        assert!(
            store
                .set_scope(&record.device_id, Scope::SystemPower, false)
                .expect("second revoke")
        );
        assert_eq!(
            store
                .get(&record.device_id)
                .map(|stored| stored.scope_numbers.clone()),
            Some(vec![Scope::UsageRead as i32])
        );
    }

    #[test]
    fn set_scope_of_absent_device_returns_false_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("load empty");
        assert!(
            !store
                .set_scope("missing", Scope::SystemPower, true)
                .expect("grant absent")
        );
        assert!(!dir.path().join("devices.json").exists());

        let record = store
            .add("Pixel 9".into(), vec![1], &[Scope::UsageRead])
            .expect("add");
        let before = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert!(
            !store
                .set_scope("missing", Scope::SystemPower, true)
                .expect("grant absent")
        );
        let after = std::fs::read_to_string(dir.path().join("devices.json")).expect("read");
        assert_eq!(before, after);
        assert_eq!(
            store
                .get(&record.device_id)
                .map(|stored| stored.scope_numbers.clone()),
            Some(vec![Scope::UsageRead as i32])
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

    #[test]
    fn names_with_a_browser_suffix_are_the_same_device_when_the_suffix_is() {
        assert!(same_device_name(
            "CPH2649 (f8bd)",
            "Browser on Android (f8bd)"
        ));
        assert!(same_device_name("iPhone (3FA9)", "iPad (3fa9)"));
        assert!(!same_device_name("iPhone (3fa9)", "iPhone (71c0)"));
        // names without a suffix compare as before: trimmed and ignoring case
        assert!(same_device_name(" Pixel 9 ", "pixel 9"));
        assert!(!same_device_name("Pixel 9", "Pixel 9 (3fa9)"));
    }

    #[test]
    fn the_suffix_is_four_hex_digits_at_the_end_of_the_name() {
        assert_eq!(
            split_device_suffix("iPhone (3fa9)"),
            Some(("iPhone", "3fa9"))
        );
        assert_eq!(split_device_suffix("Odd (name) (12)"), None);
        assert_eq!(split_device_suffix("iPhone (3fa9) more"), None);
        assert_eq!(split_device_suffix("iPhone 3fa9"), None);
        assert_eq!(split_device_suffix("(3fa9)"), None);
    }

    #[test]
    fn a_name_shows_without_its_suffix_unless_another_device_has_the_same_name_in_front() {
        let alone = ["iPhone (3fa9)", "Pixel 9 (71c0)"];
        assert_eq!(shown_device_name("iPhone (3fa9)", &alone), "iPhone");
        assert_eq!(shown_device_name("Pixel 9", &["Pixel 9"]), "Pixel 9");
        let two = ["iPhone (3fa9)", "iPhone (71c0)"];
        assert_eq!(shown_device_name("iPhone (3fa9)", &two), "iPhone (3fa9)");
        assert_eq!(shown_device_name("iPhone (71c0)", &two), "iPhone (71c0)");
        // a plain name next to a suffixed one of the same front: both keep the suffix
        assert_eq!(
            shown_device_name("Pixel 9 (71c0)", &["Pixel 9", "Pixel 9 (71c0)"]),
            "Pixel 9 (71c0)"
        );
    }

    #[test]
    fn a_browser_that_connects_again_replaces_its_own_entry() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut store = DeviceStore::load(dir.path()).expect("empty store");
        let key = vec![1u8, 2, 3];
        let scopes = [Scope::UsageRead];
        let first = store
            .add_replacing_name("Browser on Android (f8bd)".into(), key.clone(), &scopes)
            .expect("first");
        assert!(first.removed.is_empty());
        let again = store
            .add_replacing_name("CPH2649 (f8bd)".into(), key.clone(), &scopes)
            .expect("again");
        assert_eq!(
            again.removed.len(),
            1,
            "the same suffix replaces the old entry"
        );
        let other = store
            .add_replacing_name("iPhone (3fa9)".into(), key.clone(), &scopes)
            .expect("iphone");
        assert!(other.removed.is_empty());
        let iphone_two = store
            .add_replacing_name("iPhone (71c0)".into(), key, &scopes)
            .expect("second iphone");
        assert!(
            iphone_two.removed.is_empty(),
            "two iPhones stand side by side"
        );
        assert_eq!(store.list().len(), 3);
    }
}
