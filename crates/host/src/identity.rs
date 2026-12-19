use crate::error::HostError;
use rcgen::{CertificateParams, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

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
    /// none exists yet. An existing identity keeps its original host name.
    pub fn load_or_create(data_dir: &Path, host_name: Option<&str>) -> Result<Self, HostError> {
        let identity_dir = data_dir.join("identity");
        let path = identity_dir.join("host.json");

        match fs::read_to_string(&path) {
            Ok(text) => {
                let identity: HostIdentity = serde_json::from_str(&text)
                    .map_err(|e| HostError::Config(format!("invalid identity file: {e}")))?;
                Ok(identity)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                create_private_dir(&identity_dir)?;
                let identity = Self::generate(host_name)?;
                let json = serde_json::to_string_pretty(&identity)
                    .map_err(|e| HostError::Internal(format!("serialize identity: {e}")))?;
                write_private_atomic(&path, json.as_bytes())?;
                Ok(identity)
            }
            Err(e) => Err(HostError::Io(e)),
        }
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

fn default_host_name() -> String {
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(value) = std::env::var(var) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
    }
    "Deck Host".into()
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
