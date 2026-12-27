use crate::devices::DeviceSummary;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use deck_protocol::{PairRequest, Scope};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use p256::pkcs8::DecodePublicKey;
use rand::RngCore;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use thiserror::Error;
use tokio::sync::Notify;

/// How long a pairing request may wait for an answer on the PC.
pub const APPROVAL_TIMEOUT: Duration = Duration::from_secs(120);

/// Errors produced by pairing and device-signature verification. Messages are
/// deliberately generic and never include tokens, keys, or nonces.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PairingError {
    #[error("pairing token expired")]
    ExpiredToken,

    #[error("invalid pairing token")]
    InvalidToken,

    #[error("invalid scopes")]
    InvalidScopes,

    #[error("invalid device name")]
    InvalidName,

    #[error("invalid device public key")]
    InvalidPublicKey,

    #[error("invalid device signature")]
    InvalidSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingToken {
    pub token: String,
    pub expires_at: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPairing {
    pub device_name: String,
    pub public_key_der: Vec<u8>,
    pub scopes: Vec<Scope>,
}

/// Which kind of client is asking. A browser always sends an Origin header on
/// its upgrade; native clients never do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientKind {
    Native,
    Browser,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub device_name: String,
    pub scopes: Vec<Scope>,
    pub remote_addr: Option<String>,
    pub kind: ClientKind,
    /// The newest stored device with the same name, which approval replaces.
    /// Its record and its live connections go when the pairing is accepted.
    pub replaces: Option<DeviceSummary>,
    /// When the server stops waiting. A later answer is ignored, so `approve`
    /// should give up and return by then.
    pub deadline: Instant,
    /// Set once the device has left while the PC is asked about it. The
    /// approver should give up then; the server no longer waits for it.
    pub departed: DepartureFlag,
}

/// Shared between the server and the approver: whether the device that asked
/// has left.
#[derive(Clone, Debug, Default)]
pub struct DepartureFlag(Arc<AtomicBool>);

impl DepartureFlag {
    pub fn set_left(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn has_left(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

impl PartialEq for DepartureFlag {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for DepartureFlag {}

pub trait PairingApprover: Send + Sync {
    fn approve(&self, request: &ApprovalRequest) -> bool;
}

/// Manages the single active pairing token, its rotation and expiry, and
/// verifies incoming pairing requests against it.
#[derive(Debug)]
pub struct PairingManager {
    ttl: Duration,
    active: Mutex<Option<PairingToken>>,
    /// Signalled when a request uses the active code, so the window and the
    /// terminal can show the next code at once.
    used: Notify,
}

impl PairingManager {
    pub fn new(ttl: Duration, now: SystemTime) -> Self {
        let token = new_token(ttl, now);
        Self {
            ttl,
            active: Mutex::new(Some(token)),
            used: Notify::new(),
        }
    }

    /// Generate and activate a fresh random token, invalidating the old one.
    pub fn rotate_token(&self, now: SystemTime) -> PairingToken {
        let token = new_token(self.ttl, now);
        let mut active = self.lock_active();
        *active = Some(token.clone());
        token
    }

    /// Wait for the next tick or for a used code, then rotate. A used code
    /// restarts the interval, so the next timed code comes a full interval later.
    /// Cancel-safe: a code used while nobody waits stays signalled for the next call.
    pub async fn next_token(&self, ticker: &mut tokio::time::Interval) -> PairingToken {
        // Biased, so a used code and a tick that are ready together count as one
        // rotation, not two.
        let used = tokio::select! {
            biased;
            _ = self.used.notified() => true,
            _ = ticker.tick() => false,
        };
        if used {
            ticker.reset();
        }
        self.rotate_token(SystemTime::now())
    }

    /// Return the active token, rotating it if none exists or it has expired.
    pub fn active_token(&self, now: SystemTime) -> PairingToken {
        let mut active = self.lock_active();
        match active.as_ref() {
            Some(token) if now < token.expires_at => token.clone(),
            _ => {
                let token = new_token(self.ttl, now);
                *active = Some(token.clone());
                token
            }
        }
    }

    pub fn verify_request(
        &self,
        req: &PairRequest,
        server_nonce: &[u8; 32],
        now: SystemTime,
    ) -> Result<VerifiedPairing, PairingError> {
        let active = self
            .lock_active()
            .clone()
            .ok_or(PairingError::InvalidToken)?;
        if now >= active.expires_at {
            return Err(PairingError::ExpiredToken);
        }
        if !constant_time_eq(req.token.as_bytes(), active.token.as_bytes()) {
            return Err(PairingError::InvalidToken);
        }

        let scopes = validate_pairing_scope_numbers(&req.requested_scopes)?;
        let device_name = normalize_name(&req.device_name)?;
        let verifying_key = verifying_key_from_spki(&req.device_public_key)?;
        let message = pairing_signing_bytes(&req.token, server_nonce, &req.device_public_key);
        verify_with_key(&verifying_key, &message, &req.signature)?;

        Ok(VerifiedPairing {
            device_name,
            public_key_der: req.device_public_key.clone(),
            scopes,
        })
    }

    /// Clear the active token only when the supplied token matches it, and wake
    /// `next_token` in that case only.
    pub fn consume_token(&self, token: &str) {
        let mut active = self.lock_active();
        if let Some(current) = active.as_ref()
            && constant_time_eq(current.token.as_bytes(), token.as_bytes())
        {
            *active = None;
            self.used.notify_one();
        }
    }

    fn lock_active(&self) -> std::sync::MutexGuard<'_, Option<PairingToken>> {
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Canonical bytes signed by a device during pairing.
pub fn pairing_signing_bytes(
    token: &str,
    server_nonce: &[u8; 32],
    public_key_spki_der: &[u8],
) -> Vec<u8> {
    format!(
        "deck-pair-v1\n{token}\n{}\n{}",
        hex::encode(server_nonce),
        URL_SAFE_NO_PAD.encode(public_key_spki_der),
    )
    .into_bytes()
}

/// Canonical bytes signed by a paired device when authenticating a session.
pub fn auth_signing_bytes(
    device_id: &str,
    server_nonce: &[u8; 32],
    client_nonce: &[u8; 32],
) -> Vec<u8> {
    format!(
        "deck-auth-v1\n{device_id}\n{}\n{}",
        hex::encode(server_nonce),
        hex::encode(client_nonce),
    )
    .into_bytes()
}

/// Verify an ECDSA P-256 SHA-256 signature over `message` using an X.509
/// SubjectPublicKeyInfo DER public key. The signature is either the 64-byte raw
/// `r||s` form (WebCrypto) or ASN.1 DER (native clients).
pub fn verify_device_signature(
    public_key_spki_der: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), PairingError> {
    let verifying_key = verifying_key_from_spki(public_key_spki_der)?;
    verify_with_key(&verifying_key, message, signature)
}

pub(crate) fn normalize_name(name: &str) -> Result<String, PairingError> {
    let trimmed = name.trim();
    let length = trimmed.chars().count();
    if (1..=64).contains(&length) {
        Ok(trimmed.to_owned())
    } else {
        Err(PairingError::InvalidName)
    }
}

/// Validate a non-empty list of scope numbers, dropping duplicates while
/// preserving order. Used for stored device scopes, which may include the
/// per-device `SYSTEM_POWER` grant added later from the PC window.
pub(crate) fn validate_scope_numbers(numbers: &[i32]) -> Result<Vec<Scope>, PairingError> {
    if numbers.is_empty() {
        return Err(PairingError::InvalidScopes);
    }
    let mut scopes = Vec::with_capacity(numbers.len());
    for &number in numbers {
        let scope = Scope::try_from(number).map_err(|_| PairingError::InvalidScopes)?;
        if scope == Scope::Unspecified {
            return Err(PairingError::InvalidScopes);
        }
        if !scopes.contains(&scope) {
            scopes.push(scope);
        }
    }
    Ok(scopes)
}

/// Validate the scopes in a pairing request. Pairing is restricted to the five
/// pairing scopes (`USAGE_READ`, `SYSTEM_READ`, `MACROS_READ`, `MACROS_RUN`,
/// `INPUT_CONTROL`); `SYSTEM_POWER` and `CHATS_READ` are granted later per device
/// from the PC window, never at pairing, so they are rejected here.
pub(crate) fn validate_pairing_scope_numbers(numbers: &[i32]) -> Result<Vec<Scope>, PairingError> {
    let scopes = validate_scope_numbers(numbers)?;
    if scopes.contains(&Scope::SystemPower)
        || scopes.contains(&Scope::ChatsRead)
        || scopes.contains(&Scope::ChatsAnswer)
    {
        return Err(PairingError::InvalidScopes);
    }
    Ok(scopes)
}

fn new_token(ttl: Duration, now: SystemTime) -> PairingToken {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let expires_at = now.checked_add(ttl).unwrap_or(now);
    PairingToken {
        token: hex::encode(bytes),
        expires_at,
    }
}

fn verifying_key_from_spki(der: &[u8]) -> Result<VerifyingKey, PairingError> {
    VerifyingKey::from_public_key_der(der).map_err(|_| PairingError::InvalidPublicKey)
}

const RAW_SIGNATURE_LEN: usize = 64;

/// Accepts a 64-byte raw `r||s` signature or an ASN.1 DER signature. Anything
/// else, or a signature that does not verify, is the same generic error.
fn verify_with_key(
    key: &VerifyingKey,
    message: &[u8],
    signature: &[u8],
) -> Result<(), PairingError> {
    if signature.len() == RAW_SIGNATURE_LEN
        && let Ok(raw) = Signature::from_slice(signature)
        && key.verify(message, &raw).is_ok()
    {
        return Ok(());
    }
    let der = Signature::from_der(signature).map_err(|_| PairingError::InvalidSignature)?;
    key.verify(message, &der)
        .map_err(|_| PairingError::InvalidSignature)
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}
