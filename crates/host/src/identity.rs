use crate::error::HostError;
use rcgen::{CertificateParams, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Display name used when no name is configured and no computer name is set.
pub const DEFAULT_HOST_NAME: &str = "Open Deck";
/// Names written by earlier builds. A stored name equal to one of these is
/// migrated to `DEFAULT_HOST_NAME` when the identity loads.
const LEGACY_HOST_NAMES: [&str; 2] = ["Deck Host", "Open Deck Host"];
const MAX_HOST_NAME_CHARS: usize = 40;

/// Persisted host identity: a generated id, display name, and self-signed
/// ECDSA P-256 certificate/key pair in PEM form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostIdentity {
    pub host_id: String,
    pub host_name: String,
    pub cert_pem: String,
    pub key_pem: String,
}

impl HostIdentity {
    /// Load `identity/host.json` under `data_dir`, creating a new identity if
    /// none exists yet. An existing identity keeps its original host name,
    /// except that a legacy default name is migrated and saved.
    pub fn load_or_create(data_dir: &Path, host_name: Option<&str>) -> Result<Self, HostError> {
        let identity_dir = data_dir.join("identity");
        let path = identity_path(data_dir);

        match read_identity(&path)? {
            Some(mut identity) => {
                if LEGACY_HOST_NAMES.contains(&identity.host_name.as_str()) {
                    identity.host_name = DEFAULT_HOST_NAME.to_string();
                    save_identity(&path, &identity)?;
                }
                Ok(identity)
            }
            None => {
                create_private_dir(&identity_dir)?;
                let identity = Self::generate(host_name)?;
                save_identity(&path, &identity)?;
                Ok(identity)
            }
        }
    }

    /// Rename this PC. The trimmed name must be 1 to 40 characters with no
    /// control characters. The host id, key, and certificate are kept as they are.
    pub fn set_host_name(data_dir: &Path, name: &str) -> Result<Self, HostError> {
        let path = identity_path(data_dir);
        let mut identity = read_identity(&path)?
            .ok_or_else(|| HostError::NotFound("host identity has not been created".into()))?;
        identity.host_name = validate_host_name(name)?;
        save_identity(&path, &identity)?;
        Ok(identity)
    }

    fn generate(host_name: Option<&str>) -> Result<Self, HostError> {
        let host_id = Uuid::new_v4().to_string();
        let host_name = host_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(default_host_name);

        let now = time::OffsetDateTime::now_utc();
        let mut params = CertificateParams::new(Vec::<String>::new())
            .map_err(|e| HostError::Crypto(format!("certificate parameters failed: {e}")))?;
        params
            .distinguished_name
            .push(DnType::CommonName, host_name.clone());
        params.not_before = now - time::Duration::days(1);
        params.not_after = now + time::Duration::days(3650);

        let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)
            .map_err(|e| HostError::Crypto(format!("key generation failed: {e}")))?;
        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| HostError::Crypto(format!("certificate signing failed: {e}")))?;

        Ok(Self {
            host_id,
            host_name,
            cert_pem: cert.pem(),
            key_pem: key_pair.serialize_pem(),
        })
    }

    /// Lower-case hex SHA-256 of the certificate DER.
    pub fn fingerprint(&self) -> Result<String, HostError> {
        let der = self.cert_der()?;
        Ok(hex::encode(Sha256::digest(&der)))
    }

    /// Certificate bytes in DER form. The PEM must contain exactly one
    /// certificate.
    pub fn cert_der(&self) -> Result<Vec<u8>, HostError> {
        let certs: Vec<_> =
            rustls_pemfile::certs(&mut self.cert_pem.as_bytes()).collect::<Result<_, _>>()?;
        if certs.len() != 1 {
            return Err(HostError::Crypto(
                "certificate PEM must contain exactly one certificate".into(),
            ));
        }
        Ok(certs[0].as_ref().to_vec())
    }

    /// Build a rustls server configuration for this host's TLS 1.3 endpoint.
    pub fn tls_server_config(&self) -> Result<ServerConfig, HostError> {
        let certs: Vec<_> =
            rustls_pemfile::certs(&mut self.cert_pem.as_bytes()).collect::<Result<_, _>>()?;
        if certs.is_empty() {
            return Err(HostError::Crypto(
                "certificate PEM contains no certificates".into(),
            ));
        }
        let key = rustls_pemfile::private_key(&mut self.key_pem.as_bytes())?
            .ok_or_else(|| HostError::Crypto("private key PEM contains no key".into()))?;

        let provider = std::sync::Arc::new(ring_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| HostError::Crypto(format!("TLS configuration failed: {e}")))?
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(|e| HostError::Crypto(format!("invalid TLS certificate or key: {e}")))?;
        Ok(config)
    }
}

// The brief calls for rustls with the ring provider to keep builds light. ring's
// provider constructor is marked deprecated upstream for lacking PQ algorithms,
// which is acceptable for this pinned-device prototype.
#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

fn identity_path(data_dir: &Path) -> PathBuf {
    data_dir.join("identity").join("host.json")
}

fn read_identity(path: &Path) -> Result<Option<HostIdentity>, HostError> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let identity = serde_json::from_str(&text)
                .map_err(|e| HostError::Config(format!("invalid identity file: {e}")))?;
            Ok(Some(identity))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(HostError::Io(e)),
    }
}

fn save_identity(path: &Path, identity: &HostIdentity) -> Result<(), HostError> {
    let json = serde_json::to_string_pretty(identity)
        .map_err(|e| HostError::Internal(format!("serialize identity: {e}")))?;
    write_private_atomic(path, json.as_bytes())
}

fn validate_host_name(name: &str) -> Result<String, HostError> {
    let trimmed = name.trim();
    let length = trimmed.chars().count();
    if length == 0 || length > MAX_HOST_NAME_CHARS || trimmed.chars().any(char::is_control) {
        return Err(HostError::Invalid(format!(
            "host name must be 1 to {MAX_HOST_NAME_CHARS} characters with no control characters"
        )));
    }
    Ok(trimmed.to_owned())
}

fn default_host_name() -> String {
    default_host_name_from(|var| std::env::var(var).ok())
}

/// The computer name from the first variable that has one, else the default name.
fn default_host_name_from(lookup: impl Fn(&str) -> Option<String>) -> String {
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Some(value) = lookup(var) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
    }
    DEFAULT_HOST_NAME.into()
}

fn create_private_dir(path: &Path) -> Result<(), HostError> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), HostError> {
    let parent = path
        .parent()
        .ok_or_else(|| HostError::Config("path has no parent directory".into()))?;
    fs::create_dir_all(parent)?;
    let tmp_path = temp_path(path);

    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    {
        let mut file = options.open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(dir: &Path) -> HostIdentity {
        HostIdentity::load_or_create(dir, Some("Studio PC")).expect("identity created")
    }

    fn identity_file(dir: &Path) -> PathBuf {
        dir.join("identity").join("host.json")
    }

    fn read_file(dir: &Path) -> HostIdentity {
        let text = fs::read_to_string(identity_file(dir)).expect("identity file");
        serde_json::from_str(&text).expect("identity parses")
    }

    fn rewrite_name(dir: &Path, name: &str) {
        let mut identity = read_file(dir);
        identity.host_name = name.to_string();
        let json = serde_json::to_string_pretty(&identity).expect("serialize");
        fs::write(identity_file(dir), json).expect("write identity");
    }

    #[test]
    fn fallback_name_is_open_deck_when_no_host_name_is_set() {
        assert_eq!(default_host_name_from(|_| None), "Open Deck");
        assert_eq!(
            default_host_name_from(|_| Some("   \t".to_string())),
            "Open Deck"
        );
        assert_eq!(
            default_host_name_from(|name| (name == "HOSTNAME").then(|| " desk ".to_string())),
            "desk"
        );
    }

    #[test]
    fn stored_deck_host_names_migrate_to_open_deck_and_persist() {
        for legacy in ["Deck Host", "Open Deck Host"] {
            let dir = tempfile::tempdir().expect("temp dir");
            let before = create(dir.path());
            rewrite_name(dir.path(), legacy);

            let loaded = HostIdentity::load_or_create(dir.path(), None).expect("loads");
            assert_eq!(loaded.host_name, "Open Deck", "from {legacy:?}");
            let saved = read_file(dir.path());
            assert_eq!(saved.host_name, "Open Deck", "persisted from {legacy:?}");
            assert_eq!(saved.host_id, before.host_id);
            assert_eq!(saved.cert_pem, before.cert_pem);
            assert_eq!(saved.key_pem, before.key_pem);
        }
    }

    #[test]
    fn other_stored_names_are_kept_and_not_rewritten() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());
        let before = fs::read(identity_file(dir.path())).expect("read");
        let loaded = HostIdentity::load_or_create(dir.path(), Some("Other")).expect("loads");
        assert_eq!(loaded.host_name, "Studio PC");
        assert_eq!(fs::read(identity_file(dir.path())).expect("read"), before);
    }

    #[test]
    fn set_host_name_trims_persists_and_keeps_key_and_certificate() {
        let dir = tempfile::tempdir().expect("temp dir");
        let before = create(dir.path());

        let renamed = HostIdentity::set_host_name(dir.path(), "  Living Room  ").expect("renamed");
        assert_eq!(renamed.host_name, "Living Room");
        assert_eq!(renamed.host_id, before.host_id);
        assert_eq!(renamed.cert_pem, before.cert_pem);
        assert_eq!(renamed.key_pem, before.key_pem);

        let reloaded = HostIdentity::load_or_create(dir.path(), None).expect("reloads");
        assert_eq!(reloaded, renamed);
    }

    #[test]
    fn set_host_name_counts_characters_and_refuses_bad_names_without_writing() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());

        let forty = "é".repeat(40);
        assert_eq!(
            HostIdentity::set_host_name(dir.path(), &forty)
                .expect("40 characters allowed")
                .host_name,
            forty
        );

        let before = fs::read(identity_file(dir.path())).expect("read");
        let too_long = "a".repeat(41);
        for bad in [
            "",
            "   ",
            too_long.as_str(),
            "Bad\nName",
            "Tab\tName",
            "bell\u{7}",
        ] {
            assert!(
                matches!(
                    HostIdentity::set_host_name(dir.path(), bad),
                    Err(HostError::Invalid(_))
                ),
                "{bad:?} should be refused"
            );
            assert_eq!(fs::read(identity_file(dir.path())).expect("read"), before);
        }
    }

    #[test]
    fn set_host_name_without_an_identity_is_not_found() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(matches!(
            HostIdentity::set_host_name(dir.path(), "Name"),
            Err(HostError::NotFound(_))
        ));
        assert!(!identity_file(dir.path()).exists());
    }
}
