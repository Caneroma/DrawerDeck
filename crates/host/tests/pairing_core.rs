use deck_host::devices::DeviceStore;
use deck_host::identity::HostIdentity;
use deck_host::pairing::{
    APPROVAL_TIMEOUT, ApprovalRequest, ClientKind, DepartureFlag, PairingApprover, PairingError,
    PairingManager, auth_signing_bytes, pairing_signing_bytes, verify_device_signature,
};
use deck_host::qr::{PairingInfo, render_terminal_qr};
use deck_protocol::{PairRequest, Scope};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use url::Url;
use uuid::Uuid;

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

fn device_key() -> (SigningKey, Vec<u8>) {
    let key = random_signing_key();
    let spki = key
        .verifying_key()
        .to_public_key_der()
        .expect("encode public key")
        .as_bytes()
        .to_vec();
    (key, spki)
}

fn sign(key: &SigningKey, message: &[u8]) -> Vec<u8> {
    let signature: Signature = key.sign(message);
    signature.to_der().as_bytes().to_vec()
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}

fn pair_request(
    token: &str,
    name: &str,
    spki: &[u8],
    scopes: &[Scope],
    key: &SigningKey,
    server_nonce: &[u8; 32],
) -> PairRequest {
    let message = pairing_signing_bytes(token, server_nonce, spki);
    PairRequest {
        token: token.to_owned(),
        device_name: name.to_owned(),
        device_public_key: spki.to_vec(),
        signature: sign(key, &message),
        requested_scopes: scopes.iter().map(|scope| *scope as i32).collect(),
    }
}

struct AlwaysApprove;

impl PairingApprover for AlwaysApprove {
    fn approve(&self, _request: &ApprovalRequest) -> bool {
        true
    }
}

#[test]
fn identity_create_reload_and_fingerprint() {
    let dir = tempfile::tempdir().unwrap();
    let identity = HostIdentity::load_or_create(dir.path(), Some("Deck Workstation")).unwrap();
    assert_eq!(identity.host_name, "Deck Workstation");
    assert_eq!(
        Uuid::parse_str(&identity.host_id)
            .unwrap()
            .get_version_num(),
        4
    );
    assert_eq!(
        identity
            .cert_pem
            .matches("-----BEGIN CERTIFICATE-----")
            .count(),
        1
    );
    assert_eq!(
        identity
            .cert_pem
            .matches("-----END CERTIFICATE-----")
            .count(),
        1
    );
    assert!(identity.key_pem.contains("-----BEGIN PRIVATE KEY-----"));

    let der = identity.cert_der().unwrap();
    let fingerprint = identity.fingerprint().unwrap();
    assert_eq!(fingerprint, hex::encode(Sha256::digest(&der)));
    assert_eq!(fingerprint.len(), 64);
    assert_eq!(fingerprint, fingerprint.to_lowercase());

    let reloaded = HostIdentity::load_or_create(dir.path(), Some("Ignored Name")).unwrap();
    assert_eq!(reloaded.host_id, identity.host_id);
    assert_eq!(reloaded.host_name, identity.host_name);
    assert_eq!(reloaded.cert_pem, identity.cert_pem);
    assert_eq!(reloaded.key_pem, identity.key_pem);
    assert_eq!(reloaded.fingerprint().unwrap(), fingerprint);
    assert_eq!(reloaded.cert_der().unwrap(), der);

    let _tls = reloaded.tls_server_config().unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let host_json = dir.path().join("identity").join("host.json");
        let mode = std::fs::metadata(&host_json).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = std::fs::metadata(dir.path().join("identity"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
    }
}

#[test]
fn pairing_link_roundtrips_through_url() {
    let host_name = "Cane's PC & Deck 100%";
    let addr1 = "192.168.1.20:47653";
    let addr2 = "[fe80::1]:47653";
    let fp = "ab".repeat(32);
    let token = "cd".repeat(32);
    let addresses = [addr1.to_owned(), addr2.to_owned()];
    let info = PairingInfo {
        host_id: "host-123",
        host_name,
        addresses: &addresses,
        fingerprint_hex: &fp,
        token_hex: &token,
    };
    let link = info.browser_url().unwrap();

    let parsed = Url::parse(&link).unwrap();
    assert_eq!(parsed.scheme(), "https");
    assert_eq!(parsed.host_str(), Some("192.168.1.20"));
    let fragment = parsed.fragment().unwrap();
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(fragment.as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("pair".to_owned(), token.clone()),
            ("fp".to_owned(), fp.clone()),
            ("host".to_owned(), "host-123".to_owned()),
            ("name".to_owned(), host_name.to_owned()),
            ("addr".to_owned(), addr1.to_owned()),
            ("addr".to_owned(), addr2.to_owned()),
        ]
    );

    let qr = render_terminal_qr(&link).unwrap();
    assert!(!qr.trim().is_empty());
    assert!(qr.lines().count() > 10);
    assert!(qr.chars().any(|c| matches!(c, '█' | '▀' | '▄')));
}

#[test]
fn device_store_add_reload_list_and_permissions() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = DeviceStore::load(dir.path()).unwrap();
    assert!(store.list().is_empty());

    let record = store
        .add(
            "  My Phone  ".into(),
            vec![1, 2, 3, 4],
            &[Scope::UsageRead, Scope::SystemRead, Scope::UsageRead],
        )
        .unwrap();
    assert_eq!(record.name, "My Phone");
    assert_eq!(record.public_key_der, vec![1, 2, 3, 4]);
    assert_eq!(
        record.scope_numbers,
        vec![Scope::UsageRead as i32, Scope::SystemRead as i32]
    );
    assert!(record.paired_at_ms > 0);
    assert_eq!(
        Uuid::parse_str(&record.device_id)
            .unwrap()
            .get_version_num(),
        4
    );

    let raw = std::fs::read_to_string(dir.path().join("devices.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(json.is_array());
    assert_eq!(json[0]["device_id"], record.device_id);
    assert_eq!(json[0]["name"], "My Phone");
    assert_eq!(json[0]["public_key_der"], "AQIDBA==");
    assert_eq!(json[0]["scope_numbers"], serde_json::json!([1, 2]));
    assert!(json[0]["paired_at_ms"].is_u64());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("devices.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    let reloaded = DeviceStore::load(dir.path()).unwrap();
    assert_eq!(reloaded.list(), vec![record.clone()]);
    assert_eq!(reloaded.get(&record.device_id), Some(&record));
    assert!(reloaded.get("missing").is_none());

    let second = store
        .add("Tablet".into(), vec![9, 8], &[Scope::MacrosRead])
        .unwrap();
    assert_ne!(second.device_id, record.device_id);
    let reloaded_two = DeviceStore::load(dir.path()).unwrap();
    assert_eq!(reloaded_two.list().len(), 2);
    assert_eq!(reloaded_two.get(&second.device_id), Some(&second));

    let err = store
        .add("Bad".into(), vec![1], &[Scope::Unspecified])
        .unwrap_err();
    assert!(matches!(err, deck_host::error::HostError::Invalid(_)));
    let err = store
        .add("   ".into(), vec![1], &[Scope::UsageRead])
        .unwrap_err();
    assert!(matches!(err, deck_host::error::HostError::Invalid(_)));
}

#[test]
fn pairing_accepts_valid_signature_and_returns_scopes() {
    let manager = PairingManager::new(Duration::from_secs(300), now());
    let token = manager.active_token(now());
    assert_eq!(token.token.len(), 64);
    assert!(token.token.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(token.token, token.token.to_lowercase());
    assert_eq!(token.expires_at, now() + Duration::from_secs(300));

    let nonce = [7u8; 32];
    let (key, spki) = device_key();
    let request = pair_request(
        &token.token,
        "  Phone  ",
        &spki,
        &[Scope::UsageRead, Scope::SystemRead, Scope::UsageRead],
        &key,
        &nonce,
    );
    let verified = manager
        .verify_request(&request, &nonce, now() + Duration::from_secs(5))
        .unwrap();
    assert_eq!(verified.device_name, "Phone");
    assert_eq!(verified.public_key_der, spki);
    assert_eq!(verified.scopes, vec![Scope::UsageRead, Scope::SystemRead]);

    let approver = AlwaysApprove;
    assert!(approver.approve(&ApprovalRequest {
        device_name: verified.device_name,
        scopes: verified.scopes,
        remote_addr: Some("192.168.1.5:50000".into()),
        kind: ClientKind::Native,
        replaces: None,
        deadline: Instant::now() + APPROVAL_TIMEOUT,
        departed: DepartureFlag::default(),
    }));
}

#[test]
fn pairing_rejects_expired_token() {
    let manager = PairingManager::new(Duration::from_secs(300), now());
    let token = manager.active_token(now());
    let nonce = [1u8; 32];
    let (key, spki) = device_key();
    let request = pair_request(
        &token.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&request, &nonce, now() + Duration::from_secs(300)),
        Err(PairingError::ExpiredToken)
    );
    assert_eq!(
        manager.verify_request(&request, &nonce, now() + Duration::from_secs(301)),
        Err(PairingError::ExpiredToken)
    );
}

#[test]
fn pairing_rejects_wrong_token_nonce_signature_key_and_inputs() {
    let manager = PairingManager::new(Duration::from_secs(300), now());
    let token = manager.active_token(now());
    let nonce = [3u8; 32];
    let (key, spki) = device_key();

    let wrong_token = pair_request(
        &"00".repeat(32),
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&wrong_token, &nonce, now()),
        Err(PairingError::InvalidToken)
    );

    let valid = pair_request(
        &token.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    let tampered_nonce = [4u8; 32];
    assert_eq!(
        manager.verify_request(&valid, &tampered_nonce, now()),
        Err(PairingError::InvalidSignature)
    );

    let (other_key, _other_spki) = device_key();
    let mut wrong_signature = valid.clone();
    wrong_signature.signature = sign(
        &other_key,
        &pairing_signing_bytes(&token.token, &nonce, &spki),
    );
    assert_eq!(
        manager.verify_request(&wrong_signature, &nonce, now()),
        Err(PairingError::InvalidSignature)
    );

    let mut malformed_key = valid.clone();
    malformed_key.device_public_key = vec![0, 1, 2, 3];
    assert_eq!(
        manager.verify_request(&malformed_key, &nonce, now()),
        Err(PairingError::InvalidPublicKey)
    );

    let empty_scopes = pair_request(&token.token, "Phone", &spki, &[], &key, &nonce);
    assert_eq!(
        manager.verify_request(&empty_scopes, &nonce, now()),
        Err(PairingError::InvalidScopes)
    );

    let unspecified_scope = pair_request(
        &token.token,
        "Phone",
        &spki,
        &[Scope::Unspecified],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&unspecified_scope, &nonce, now()),
        Err(PairingError::InvalidScopes)
    );

    let blank_name = pair_request(
        &token.token,
        "   ",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&blank_name, &nonce, now()),
        Err(PairingError::InvalidName)
    );

    let too_long_name = pair_request(
        &token.token,
        &"a".repeat(65),
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&too_long_name, &nonce, now()),
        Err(PairingError::InvalidName)
    );
}

#[test]
fn pairing_accepts_the_five_pairing_scopes_and_rejects_system_power() {
    let manager = PairingManager::new(Duration::from_secs(300), now());
    let token = manager.active_token(now());
    let nonce = [6u8; 32];
    let (key, spki) = device_key();

    let pairing_scopes = [
        Scope::UsageRead,
        Scope::SystemRead,
        Scope::MacrosRead,
        Scope::MacrosRun,
        Scope::InputControl,
    ];
    let request = pair_request(&token.token, "Phone", &spki, &pairing_scopes, &key, &nonce);
    let verified = manager.verify_request(&request, &nonce, now()).unwrap();
    assert_eq!(verified.scopes, pairing_scopes);

    let power_only = pair_request(
        &token.token,
        "Phone",
        &spki,
        &[Scope::SystemPower],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&power_only, &nonce, now()),
        Err(PairingError::InvalidScopes)
    );

    let mut with_power = pairing_scopes.to_vec();
    with_power.push(Scope::SystemPower);
    let mixed = pair_request(&token.token, "Phone", &spki, &with_power, &key, &nonce);
    assert_eq!(
        manager.verify_request(&mixed, &nonce, now()),
        Err(PairingError::InvalidScopes)
    );

    // Answering the AI chats is granted per device from the PC, never at pairing.
    let mut with_answer = pairing_scopes.to_vec();
    with_answer.push(Scope::ChatsAnswer);
    let answering = pair_request(&token.token, "Phone", &spki, &with_answer, &key, &nonce);
    assert_eq!(
        manager.verify_request(&answering, &nonce, now()),
        Err(PairingError::InvalidScopes)
    );
}

#[test]
fn token_rotation_invalidates_old_token_and_consume_only_matches() {
    let manager = PairingManager::new(Duration::from_secs(300), now());
    let old = manager.active_token(now());
    let rotated = manager.rotate_token(now() + Duration::from_secs(10));
    assert_ne!(old.token, rotated.token);
    assert_eq!(rotated.expires_at, now() + Duration::from_secs(310));

    let nonce = [5u8; 32];
    let (key, spki) = device_key();
    let old_request = pair_request(
        &old.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&old_request, &nonce, now() + Duration::from_secs(11)),
        Err(PairingError::InvalidToken)
    );
    let current = manager.active_token(now() + Duration::from_secs(11));
    assert_eq!(current.token, rotated.token);

    let new_request = pair_request(
        &rotated.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    manager
        .verify_request(&new_request, &nonce, now() + Duration::from_secs(11))
        .unwrap();

    manager.consume_token("not-the-token");
    assert_eq!(
        manager.active_token(now() + Duration::from_secs(12)).token,
        rotated.token
    );

    manager.consume_token(&rotated.token);
    let fresh = manager.active_token(now() + Duration::from_secs(13));
    assert_ne!(fresh.token, rotated.token);
    assert_eq!(
        manager.verify_request(&new_request, &nonce, now() + Duration::from_secs(13)),
        Err(PairingError::InvalidToken)
    );
}

#[test]
fn expiry_rotates_active_token() {
    let manager = PairingManager::new(Duration::from_secs(60), now());
    let first = manager.active_token(now());
    let still = manager.active_token(now() + Duration::from_secs(59));
    assert_eq!(still, first);
    let refreshed = manager.active_token(now() + Duration::from_secs(60));
    assert_ne!(refreshed.token, first.token);
    assert_eq!(refreshed.expires_at, now() + Duration::from_secs(120));
}

#[test]
fn auth_transcript_verifies_only_for_matching_key() {
    let server_nonce = [0x11; 32];
    let client_nonce = [0x22; 32];
    let (key, spki) = device_key();
    let message = auth_signing_bytes("device-123", &server_nonce, &client_nonce);
    let signature = sign(&key, &message);
    verify_device_signature(&spki, &message, &signature).unwrap();

    let (other_key, other_spki) = device_key();
    let other_signature = sign(&other_key, &message);
    assert_eq!(
        verify_device_signature(&spki, &message, &other_signature),
        Err(PairingError::InvalidSignature)
    );
    assert_eq!(
        verify_device_signature(&other_spki, &message, &signature),
        Err(PairingError::InvalidSignature)
    );

    let tampered = auth_signing_bytes("device-124", &server_nonce, &client_nonce);
    assert_eq!(
        verify_device_signature(&spki, &tampered, &signature),
        Err(PairingError::InvalidSignature)
    );
    assert_eq!(
        verify_device_signature(&spki, &message, &[0, 1, 2]),
        Err(PairingError::InvalidSignature)
    );
    assert_eq!(
        verify_device_signature(&[0, 1, 2], &message, &signature),
        Err(PairingError::InvalidPublicKey)
    );
}

#[test]
fn transcripts_match_exact_literal_bytes() {
    let server_nonce = [0u8; 32];
    let client_nonce = [0xffu8; 32];

    let pairing = pairing_signing_bytes("tok123", &server_nonce, b"hello");
    let expected_pairing = "deck-pair-v1\ntok123\n0000000000000000000000000000000000000000000000000000000000000000\naGVsbG8";
    assert_eq!(pairing, expected_pairing.as_bytes());

    let auth = auth_signing_bytes("dev-123", &server_nonce, &client_nonce);
    let expected_auth = "deck-auth-v1\ndev-123\n0000000000000000000000000000000000000000000000000000000000000000\nffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
    assert_eq!(auth, expected_auth.as_bytes());
}

// The next_token tests use tokio's paused clock, so the 240 s interval passes instantly.

#[tokio::test(start_paused = true)]
async fn a_used_code_brings_a_new_valid_code_at_once() {
    let manager = Arc::new(PairingManager::new(
        Duration::from_secs(300),
        SystemTime::now(),
    ));
    let old = manager.active_token(SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    let waiter = {
        let manager = Arc::clone(&manager);
        tokio::spawn(async move {
            let token = manager.next_token(&mut ticker).await;
            (token, tokio::time::Instant::now())
        })
    };
    tokio::task::yield_now().await;
    let used_at = tokio::time::Instant::now();
    manager.consume_token(&old.token);
    let (new, woke_at) = waiter.await.expect("waiter finished");
    assert_eq!(woke_at - used_at, Duration::ZERO);
    assert_ne!(new.token, old.token);

    let nonce = [3u8; 32];
    let (key, spki) = device_key();
    let old_request = pair_request(
        &old.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    assert_eq!(
        manager.verify_request(&old_request, &nonce, SystemTime::now()),
        Err(PairingError::InvalidToken)
    );
    let new_request = pair_request(
        &new.token,
        "Phone",
        &spki,
        &[Scope::UsageRead],
        &key,
        &nonce,
    );
    manager
        .verify_request(&new_request, &nonce, SystemTime::now())
        .expect("the new code is valid");
}

#[tokio::test(start_paused = true)]
async fn without_use_the_next_code_waits_for_the_interval() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    let started = tokio::time::Instant::now();
    let token = manager.next_token(&mut ticker).await;
    assert_eq!(started.elapsed(), Duration::from_secs(240));
    assert_eq!(manager.active_token(SystemTime::now()), token);
}

#[tokio::test(start_paused = true)]
async fn after_a_used_code_the_full_interval_runs_again() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    tokio::time::sleep(Duration::from_secs(100)).await;
    let used = manager.active_token(SystemTime::now());
    manager.consume_token(&used.token);
    let started = tokio::time::Instant::now();
    manager.next_token(&mut ticker).await;
    assert_eq!(started.elapsed(), Duration::ZERO);
    let after_used = tokio::time::Instant::now();
    manager.next_token(&mut ticker).await;
    assert_eq!(after_used.elapsed(), Duration::from_secs(240));
}

#[tokio::test(start_paused = true)]
async fn a_wrong_code_wakes_nothing() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::now());
    let active = manager.active_token(SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    let wrong = async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        manager.consume_token("not-the-token");
    };
    let waiting = tokio::time::timeout(Duration::from_secs(10), manager.next_token(&mut ticker));
    let (result, ()) = tokio::join!(waiting, wrong);
    assert!(result.is_err(), "a wrong code must not wake the loop");
    assert_eq!(manager.active_token(SystemTime::now()), active);
}

#[tokio::test(start_paused = true)]
async fn a_code_used_while_nobody_waits_is_not_missed() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::now());
    let old = manager.active_token(SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    manager.consume_token(&old.token);
    let started = tokio::time::Instant::now();
    let new = manager.next_token(&mut ticker).await;
    assert_eq!(started.elapsed(), Duration::ZERO);
    assert_ne!(new.token, old.token);
}

#[tokio::test(start_paused = true)]
async fn approving_a_code_the_timer_replaced_does_not_bring_another() {
    let manager = PairingManager::new(Duration::from_secs(300), SystemTime::now());
    let old = manager.active_token(SystemTime::now());
    let mut ticker = tokio::time::interval(Duration::from_secs(240));
    ticker.tick().await;
    // The timer replaces the code while a request holding it is still open.
    let replaced = manager.next_token(&mut ticker).await;
    assert_ne!(replaced.token, old.token);
    manager.consume_token(&old.token);
    let waiting =
        tokio::time::timeout(Duration::from_secs(10), manager.next_token(&mut ticker)).await;
    assert!(waiting.is_err(), "a stale approval must not wake the loop");
    assert_eq!(manager.active_token(SystemTime::now()), replaced);
}
