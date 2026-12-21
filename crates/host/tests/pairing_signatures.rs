//! Raw 64-byte `r||s` and ASN.1 DER device signatures are both accepted for
//! pairing and authentication; anything else is refused with the same errors.

mod common;

use std::time::{Duration, SystemTime};

use common::{DeviceCreds, HostOptions, all_scopes, start_harness};
use deck_host::pairing::{
    PairingError, PairingManager, pairing_signing_bytes, verify_device_signature,
};
use deck_protocol::PairRequest;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;

fn random_signing_key() -> SigningKey {
    // p256 0.14 takes a rand_core 0.10 RNG, and the tests use rand 0.8 OsRng, so draw
    // 32 random bytes until they form a valid scalar (almost always the first try).
    loop {
        let mut bytes = [0u8; 32];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut bytes);
        if let Ok(key) = SigningKey::from_slice(&bytes) {
            return key;
        }
    }
}

fn key_and_spki() -> (SigningKey, Vec<u8>) {
    let key = random_signing_key();
    let spki = key
        .verifying_key()
        .to_public_key_der()
        .expect("encode public key")
        .as_bytes()
        .to_vec();
    (key, spki)
}

#[test]
fn raw_and_der_signatures_both_verify_over_the_same_message() {
    let (key, spki) = key_and_spki();
    let message = b"deck-auth-v1\nexample";
    let signature: Signature = key.sign(message);

    let der = signature.to_der().as_bytes().to_vec();
    let raw = signature.to_bytes().to_vec();
    assert_eq!(raw.len(), 64);
    assert_ne!(der.len(), 64);

    assert_eq!(verify_device_signature(&spki, message, &der), Ok(()));
    assert_eq!(verify_device_signature(&spki, message, &raw), Ok(()));
}

#[test]
fn raw_signature_over_another_message_or_key_is_refused() {
    let (key, spki) = key_and_spki();
    let (other_key, _) = key_and_spki();
    let signature: Signature = key.sign(b"message one");
    let raw = signature.to_bytes().to_vec();

    assert_eq!(
        verify_device_signature(&spki, b"message two", &raw),
        Err(PairingError::InvalidSignature)
    );
    let other: Signature = other_key.sign(b"message one");
    assert_eq!(
        verify_device_signature(&spki, b"message one", &other.to_bytes()),
        Err(PairingError::InvalidSignature)
    );
}

#[test]
fn signatures_of_other_lengths_are_refused_generically() {
    let (key, spki) = key_and_spki();
    let message = b"deck-auth-v1\nexample";
    let signature: Signature = key.sign(message);
    let raw = signature.to_bytes().to_vec();

    let mut short = raw.clone();
    short.pop();
    let mut long = raw.clone();
    long.push(0);
    for bad in [short, long, vec![0u8; 64], vec![], vec![0x30, 0x01, 0x02]] {
        assert_eq!(
            verify_device_signature(&spki, message, &bad),
            Err(PairingError::InvalidSignature),
            "length {}",
            bad.len()
        );
    }
}

#[test]
fn pairing_request_with_a_raw_signature_verifies() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::UNIX_EPOCH);
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    let token = manager.active_token(now);
    let nonce = [9u8; 32];
    let (key, spki) = key_and_spki();
    let message = pairing_signing_bytes(&token.token, &nonce, &spki);
    let signature: Signature = key.sign(&message);
    let request = PairRequest {
        token: token.token.clone(),
        device_name: "Raw Phone".to_string(),
        device_public_key: spki,
        signature: signature.to_bytes().to_vec(),
        requested_scopes: vec![deck_protocol::Scope::UsageRead as i32],
    };
    let verified = manager
        .verify_request(&request, &nonce, now)
        .expect("raw signature verifies");
    assert_eq!(verified.device_name, "Raw Phone");
}

#[tokio::test]
async fn raw_signature_device_pairs_and_authenticates_over_tls() {
    let harness = start_harness(HostOptions::default()).await;
    let creds = DeviceCreds::generate().raw_signatures();
    let (_client, _creds, device_id) =
        pair_and_authenticate_with(&harness, &creds, "Raw Browser Key", &all_scopes()).await;
    assert!(!device_id.is_empty());
    let stored = harness.devices();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].public_key_der, creds.public_key_der);
}

async fn pair_and_authenticate_with(
    harness: &common::Harness,
    creds: &DeviceCreds,
    name: &str,
    scopes: &[deck_protocol::Scope],
) -> (common::TestClient, DeviceCreds, String) {
    let token = harness.pairing_token();
    let mut pairing_client = harness.connect().await;
    let decision = common::pair_client(&mut pairing_client, creds, &token, name, scopes).await;
    assert!(decision.accepted, "pairing accepted: {}", decision.reason);
    let device_id = decision.device_id;
    pairing_client.expect_closed().await;

    let mut client = harness.connect().await;
    let auth = common::authenticate_client(&mut client, creds, &device_id).await;
    assert!(auth.ok, "raw signature authenticates: {}", auth.reason);
    (client, creds.clone(), device_id)
}
