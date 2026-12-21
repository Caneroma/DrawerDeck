//! Release trust: the embedded ECDSA P-256 public key, the signature over
//! `SHA256SUMS`, and the lookup of an asset's signed SHA-256.

use p256::ecdsa::VerifyingKey;
use p256::pkcs8::{DecodePublicKey, EncodePublicKey};

use super::error::UpdateError;
use crate::pairing::verify_device_signature;

/// A parsed public key, kept as DER SubjectPublicKeyInfo.
#[derive(Clone, Debug)]
pub struct TrustAnchor {
    spki_der: Vec<u8>,
}

impl TrustAnchor {
    /// Parses a public key PEM. A placeholder or malformed file is
    /// `NotConfigured`, so verification fails closed.
    pub fn from_pem(pem: &str) -> Result<Self, UpdateError> {
        let key = VerifyingKey::from_public_key_pem(pem).map_err(|_| UpdateError::NotConfigured)?;
        let der = key
            .to_public_key_der()
            .map_err(|_| UpdateError::NotConfigured)?;
        Ok(Self {
            spki_der: der.as_bytes().to_vec(),
        })
    }

    /// Checks an ECDSA P-256 SHA-256 signature (DER or raw r||s) over `message`.
    pub fn verify(&self, message: &[u8], signature: &[u8]) -> Result<(), UpdateError> {
        verify_device_signature(&self.spki_der, message, signature)
            .map_err(|_| UpdateError::BadSignature)
    }
}

/// Finds `name` in a `sha256sum`-format list (`<hex>  <name>` or `<hex> *<name>`)
/// and returns its lowercase hex digest. Call only after the list is verified.
pub fn expected_hash(sums: &[u8], name: &str) -> Result<String, UpdateError> {
    let text = std::str::from_utf8(sums).map_err(|_| UpdateError::BadChecksumList)?;
    let mut found: Option<String> = None;
    let mut seen: Vec<&str> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (hash, rest) = line
            .split_at_checked(64)
            .ok_or(UpdateError::BadChecksumList)?;
        if !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(UpdateError::BadChecksumList);
        }
        let listed = rest
            .strip_prefix("  ")
            .or_else(|| rest.strip_prefix(" *"))
            .ok_or(UpdateError::BadChecksumList)?;
        if listed.is_empty() || listed.contains(['/', '\\']) || listed.chars().any(char::is_control)
        {
            return Err(UpdateError::BadChecksumList);
        }
        if seen.contains(&listed) {
            return Err(UpdateError::BadChecksumList);
        }
        seen.push(listed);
        if listed == name {
            found = Some(hash.to_ascii_lowercase());
        }
    }
    found.ok_or(UpdateError::NotListed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HASH_B: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";

    #[test]
    fn finds_names_in_both_sha256sum_styles() {
        let sums = format!("{HASH_A}  one.exe\n{HASH_B} *two.apk\r\n");
        assert_eq!(expected_hash(sums.as_bytes(), "one.exe").unwrap(), HASH_A);
        assert_eq!(
            expected_hash(sums.as_bytes(), "two.apk").unwrap(),
            HASH_B.to_ascii_lowercase()
        );
        assert_eq!(
            expected_hash(sums.as_bytes(), "three.exe"),
            Err(UpdateError::NotListed)
        );
    }

    #[test]
    fn rejects_damaged_lists() {
        for bad in [
            format!("{HASH_A}one.exe\n"),
            format!("{HASH_A} one.exe\n"),
            format!("{}  one.exe\n", &HASH_A[..60]),
            format!("{}zz  one.exe\n", &HASH_A[..62]),
            format!("{HASH_A}  ../one.exe\n"),
            format!("{HASH_A}  one.exe\n{HASH_B}  one.exe\n"),
        ] {
            assert_eq!(
                expected_hash(bad.as_bytes(), "one.exe"),
                Err(UpdateError::BadChecksumList),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn placeholder_pem_fails_closed() {
        let placeholder = "# PLACEHOLDER. Not a key.\n";
        assert!(matches!(
            TrustAnchor::from_pem(placeholder),
            Err(UpdateError::NotConfigured)
        ));
        assert!(matches!(
            TrustAnchor::from_pem(""),
            Err(UpdateError::NotConfigured)
        ));
    }

    #[test]
    fn embedded_trust_anchor_is_a_real_public_key() {
        assert!(TrustAnchor::from_pem(include_str!("../update_key.pem")).is_ok());
    }
}
