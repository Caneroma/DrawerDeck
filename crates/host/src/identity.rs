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
pub const DEFAULT_HOST_NAME: &str = "DrawerDeck";
/// Default names written by earlier builds. A stored name equal to one of these
/// is replaced by the computer's name when the identity loads.
const LEGACY_HOST_NAMES: [&str; 3] = ["Deck Host", "Open Deck Host", "Open Deck"];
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
    /// except that a legacy default name is replaced by the computer's name
    /// and saved.
    pub fn load_or_create(data_dir: &Path, host_name: Option<&str>) -> Result<Self, HostError> {
        Self::load_or_create_with(data_dir, host_name, default_host_name)
    }

    /// Same as [`Self::load_or_create`], with the computer name supplied by the
    /// caller. The closure runs only when a name is needed, so a stored custom
    /// name never reads the machine's name.
    fn load_or_create_with(
        data_dir: &Path,
        host_name: Option<&str>,
        computer_name: impl Fn() -> String,
    ) -> Result<Self, HostError> {
        let identity_dir = data_dir.join("identity");
        let path = identity_path(data_dir);

        match read_identity(&path)? {
            Some(mut identity) => {
                if LEGACY_HOST_NAMES.contains(&identity.host_name.as_str()) {
                    let migrated = computer_name();
                    if migrated != identity.host_name {
                        identity.host_name = migrated;
                        save_identity(&path, &identity)?;
                    }
                }
                Ok(identity)
            }
            None => {
                create_private_dir(&identity_dir)?;
                let identity = Self::generate(host_name, computer_name)?;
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

    fn generate(
        host_name: Option<&str>,
        computer_name: impl Fn() -> String,
    ) -> Result<Self, HostError> {
        let host_id = Uuid::new_v4().to_string();
        let host_name = host_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(computer_name);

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

/// Files that hold the Linux machine name, in lookup order.
const UNIX_HOSTNAME_FILES: [&str; 2] = ["/proc/sys/kernel/hostname", "/etc/hostname"];
/// Environment variables that hold the machine name on Unix, after the files.
const UNIX_HOSTNAME_ENV: [&str; 2] = ["HOSTNAME", "HOST"];

fn default_host_name() -> String {
    default_host_name_from(
        cfg!(windows),
        |var| std::env::var(var).ok(),
        |path| fs::read_to_string(path).ok(),
    )
}

/// The computer's name: `COMPUTERNAME` on Windows; on Unix the first usable
/// value from the hostname files, then `HOSTNAME` and `HOST`. The value is
/// trimmed, stripped of control characters and cut to 40 characters. An empty
/// value or `localhost` gives `DEFAULT_HOST_NAME`.
fn default_host_name_from(
    windows: bool,
    lookup: impl Fn(&str) -> Option<String>,
    read_file: impl Fn(&Path) -> Option<String>,
) -> String {
    let raw: Vec<Option<String>> = if windows {
        vec![lookup("COMPUTERNAME")]
    } else {
        UNIX_HOSTNAME_FILES
            .iter()
            .map(|path| read_file(Path::new(path)))
            .chain(UNIX_HOSTNAME_ENV.iter().map(|var| lookup(var)))
            .collect()
    };
    raw.into_iter()
        .flatten()
        .find_map(|value| sanitise_computer_name(&value))
        .filter(|name| !name.eq_ignore_ascii_case("localhost"))
        .unwrap_or_else(|| DEFAULT_HOST_NAME.to_string())
}

/// Trimmed, control-free and at most 40 characters. `None` when nothing is left.
fn sanitise_computer_name(value: &str) -> Option<String> {
    let cleaned: String = value.chars().filter(|ch| !ch.is_control()).collect();
    let cut: String = cleaned.trim().chars().take(MAX_HOST_NAME_CHARS).collect();
    let cut = cut.trim_end().to_string();
    (!cut.is_empty()).then_some(cut)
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

    /// Fake Unix environment: `files` maps a path to its contents, `env` maps a variable.
    fn unix_name(files: &[(&str, &str)], env: &[(&str, &str)]) -> String {
        default_host_name_from(
            false,
            |var| {
                env.iter()
                    .find(|(name, _)| *name == var)
                    .map(|(_, value)| value.to_string())
            },
            |path| {
                files
                    .iter()
                    .find(|(name, _)| Path::new(name) == path)
                    .map(|(_, value)| value.to_string())
            },
        )
    }

    fn windows_name(env: &[(&str, &str)]) -> String {
        default_host_name_from(
            true,
            |var| {
                env.iter()
                    .find(|(name, _)| *name == var)
                    .map(|(_, value)| value.to_string())
            },
            |_| Some("should not be read on Windows".to_string()),
        )
    }

    #[test]
    fn unix_name_prefers_proc_hostname_then_etc_hostname_then_env() {
        let proc = "/proc/sys/kernel/hostname";
        let etc = "/etc/hostname";
        assert_eq!(
            unix_name(
                &[(proc, "kernel-name\n"), (etc, "etc-name")],
                &[("HOSTNAME", "env")]
            ),
            "kernel-name"
        );
        assert_eq!(
            unix_name(&[(etc, " etc-name\n")], &[("HOSTNAME", "env")]),
            "etc-name"
        );
        assert_eq!(unix_name(&[], &[("HOSTNAME", " desk ")]), "desk");
        assert_eq!(unix_name(&[], &[("HOST", "laptop")]), "laptop");
        assert_eq!(
            unix_name(&[], &[("HOSTNAME", "first"), ("HOST", "second")]),
            "first"
        );
    }

    #[test]
    fn unix_name_skips_empty_sources_before_a_real_name() {
        let proc = "/proc/sys/kernel/hostname";
        assert_eq!(
            unix_name(&[(proc, "  \n")], &[("HOST", "laptop")]),
            "laptop"
        );
    }

    #[test]
    fn windows_name_reads_only_computername() {
        assert_eq!(
            windows_name(&[("COMPUTERNAME", " STUDIO-PC ")]),
            "STUDIO-PC"
        );
        assert_eq!(windows_name(&[("HOSTNAME", "desk")]), "DrawerDeck");
        assert_eq!(windows_name(&[]), "DrawerDeck");
    }

    #[test]
    fn computer_name_strips_control_characters_and_cuts_to_forty_characters() {
        assert_eq!(unix_name(&[], &[("HOST", "Desk\tTop\u{7}")]), "DeskTop");
        let long = "é".repeat(50);
        let cut = unix_name(&[], &[("HOST", long.as_str())]);
        assert_eq!(cut.chars().count(), 40);
        assert_eq!(cut, "é".repeat(40));
    }

    #[test]
    fn empty_localhost_or_missing_computer_name_falls_back_to_open_deck() {
        assert_eq!(unix_name(&[], &[]), "DrawerDeck");
        assert_eq!(unix_name(&[("/etc/hostname", "   \t")], &[]), "DrawerDeck");
        assert_eq!(unix_name(&[], &[("HOSTNAME", "\u{1}\u{2}")]), "DrawerDeck");
        assert_eq!(unix_name(&[], &[("HOSTNAME", "localhost")]), "DrawerDeck");
        assert_eq!(unix_name(&[], &[("HOSTNAME", "LocalHost")]), "DrawerDeck");
    }

    #[test]
    fn stored_custom_name_does_not_read_the_computer_name() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());
        let loaded = HostIdentity::load_or_create_with(dir.path(), Some("Other"), || {
            panic!("computer name must not be read")
        })
        .expect("loads");
        assert_eq!(loaded.host_name, "Studio PC");
    }

    #[test]
    fn stored_legacy_names_migrate_to_the_computer_name_and_persist() {
        for legacy in ["Deck Host", "Open Deck Host", "Open Deck"] {
            let dir = tempfile::tempdir().expect("temp dir");
            let before = create(dir.path());
            rewrite_name(dir.path(), legacy);

            let loaded =
                HostIdentity::load_or_create_with(dir.path(), None, || "Studio-PC".to_string())
                    .expect("loads");
            assert_eq!(loaded.host_name, "Studio-PC", "from {legacy:?}");
            let saved = read_file(dir.path());
            assert_eq!(saved.host_name, "Studio-PC", "persisted from {legacy:?}");
            assert_eq!(saved.host_id, before.host_id);
            assert_eq!(saved.cert_pem, before.cert_pem);
            assert_eq!(saved.key_pem, before.key_pem);
        }
    }

    #[test]
    fn legacy_name_without_a_computer_name_becomes_open_deck() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());
        rewrite_name(dir.path(), "Deck Host");
        let loaded =
            HostIdentity::load_or_create_with(dir.path(), None, || DEFAULT_HOST_NAME.to_string())
                .expect("loads");
        assert_eq!(loaded.host_name, "DrawerDeck");
        assert_eq!(read_file(dir.path()).host_name, "DrawerDeck");
    }

    #[test]
    fn new_identity_uses_the_computer_name_when_no_config_name_is_set() {
        let dir = tempfile::tempdir().expect("temp dir");
        let created =
            HostIdentity::load_or_create_with(dir.path(), None, || "Studio-PC".to_string())
                .expect("created");
        assert_eq!(created.host_name, "Studio-PC");
        assert_eq!(read_file(dir.path()).host_name, "Studio-PC");
    }

    #[test]
    fn other_stored_names_are_kept_and_not_rewritten() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());
        let before = fs::read(identity_file(dir.path())).expect("read");
        let loaded = HostIdentity::load_or_create_with(dir.path(), Some("Other"), || {
            "Studio-PC".to_string()
        })
        .expect("loads");
        assert_eq!(loaded.host_name, "Studio PC");
        assert_eq!(fs::read(identity_file(dir.path())).expect("read"), before);
    }

    #[test]
    fn a_renamed_legacy_looking_name_is_kept_when_it_was_set_by_hand() {
        let dir = tempfile::tempdir().expect("temp dir");
        create(dir.path());
        HostIdentity::set_host_name(dir.path(), "Open Deck Pro").expect("renamed");
        let loaded =
            HostIdentity::load_or_create_with(dir.path(), None, || "Studio-PC".to_string())
                .expect("loads");
        assert_eq!(loaded.host_name, "Open Deck Pro");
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
