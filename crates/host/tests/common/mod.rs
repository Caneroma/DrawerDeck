#![allow(dead_code)]

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use deck_host::devices::DeviceStore;
use deck_host::identity::HostIdentity;
use deck_host::input::{InputController, MockInputSink};
use deck_host::layout::LayoutStore;
use deck_host::macros::{MacroRegistry, MacroService, MacroSettings, SystemMacroActions};
use deck_host::media::{MediaBackend, MediaService, MediaSettings, MockMediaBackend};
use deck_host::pairing::{
    ApprovalRequest, PairingApprover, PairingManager, auth_signing_bytes, pairing_signing_bytes,
};
use deck_host::power::{PowerBackend, RefusingPowerBackend};
use deck_host::server::{Server, ServerDeps, ensure_crypto_provider};
use deck_host::system::{MockSystemSource, SystemService};
use deck_host::usage::{MockUsageAdapter, UsageAdapter, UsageService, UsageSettings};
use deck_host::web::WebConfig;
use deck_protocol::{
    AuthResult, ClientAuth, Envelope, Event, InputEvent, PairDecision, PairPending, PairRequest,
    Request, Response, Scope, ServerHello, UsageGroup, UsageWindow, WindowKind, WindowStatus,
    envelope, input_event, request,
};
use futures_util::{SinkExt, StreamExt};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey;
use prost::Message as _;
use rand::RngCore;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{WebSocketStream, client_async};

pub const IO_TIMEOUT: Duration = Duration::from_secs(2);

pub type ClientWs = WebSocketStream<TlsStream<TcpStream>>;

#[derive(Debug)]
struct PinnedCertVerifier {
    expected_der: Vec<u8>,
    supported: rustls::crypto::WebPkiSupportedAlgorithms,
}

#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

fn client_tls_config(expected_der: Vec<u8>) -> rustls::ClientConfig {
    ensure_crypto_provider();
    let supported = ring_provider().signature_verification_algorithms;
    let verifier = Arc::new(PinnedCertVerifier {
        expected_der,
        supported,
    });
    rustls::ClientConfig::builder_with_provider(Arc::new(ring_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 supported")
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth()
}

impl ServerCertVerifier for PinnedCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() == self.expected_der.as_slice() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.supported)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.supported)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported.supported_schemes()
    }
}

#[derive(Debug, Clone)]
pub struct DeviceCreds {
    pub key: SigningKey,
    pub public_key_der: Vec<u8>,
    /// Sign with the 64-byte raw `r||s` form (WebCrypto) instead of ASN.1 DER.
    pub raw: bool,
}

pub fn random_signing_key() -> SigningKey {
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

impl DeviceCreds {
    pub fn generate() -> Self {
        let key = random_signing_key();
        let public_key_der = key
            .verifying_key()
            .to_public_key_der()
            .expect("encode device public key")
            .as_bytes()
            .to_vec();
        Self {
            key,
            public_key_der,
            raw: false,
        }
    }

    /// The same device, signing with raw `r||s` signatures.
    pub fn raw_signatures(mut self) -> Self {
        self.raw = true;
        self
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        let signature: Signature = self.key.sign(message);
        if self.raw {
            signature.to_bytes().to_vec()
        } else {
            signature.to_der().as_bytes().to_vec()
        }
    }

    pub fn pair_request(
        &self,
        token: &str,
        device_name: &str,
        server_nonce: &[u8; 32],
        scopes: &[Scope],
    ) -> PairRequest {
        let message = pairing_signing_bytes(token, server_nonce, &self.public_key_der);
        PairRequest {
            token: token.to_string(),
            device_name: device_name.to_string(),
            device_public_key: self.public_key_der.clone(),
            signature: self.sign(&message),
            requested_scopes: scopes.iter().map(|scope| *scope as i32).collect(),
        }
    }

    pub fn client_auth(
        &self,
        device_id: &str,
        server_nonce: &[u8; 32],
        client_nonce: &[u8; 32],
    ) -> ClientAuth {
        let message = auth_signing_bytes(device_id, server_nonce, client_nonce);
        ClientAuth {
            device_id: device_id.to_string(),
            client_nonce: client_nonce.to_vec(),
            signature: self.sign(&message),
        }
    }
}

pub fn random_nonce() -> [u8; 32] {
    let mut nonce = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    nonce
}

pub fn envelope(body: envelope::Body) -> Envelope {
    Envelope {
        protocol_version: 1,
        body: Some(body),
    }
}

pub fn all_scopes() -> Vec<Scope> {
    vec![
        Scope::UsageRead,
        Scope::SystemRead,
        Scope::MacrosRead,
        Scope::MacrosRun,
        Scope::InputControl,
    ]
}

pub fn scope_numbers(scopes: &[Scope]) -> Vec<i32> {
    scopes.iter().map(|scope| *scope as i32).collect()
}

pub async fn read_envelope(ws: &mut ClientWs) -> Envelope {
    let deadline = tokio::time::Instant::now() + IO_TIMEOUT;
    read_envelope_until(ws, deadline).await
}

async fn read_envelope_until(ws: &mut ClientWs, deadline: tokio::time::Instant) -> Envelope {
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let next = tokio::time::timeout(remaining, ws.next())
            .await
            .unwrap_or_else(|_| panic!("timed out waiting for envelope"));
        let message = next
            .unwrap_or_else(|| panic!("connection closed while waiting for envelope"))
            .unwrap_or_else(|error| panic!("websocket receive error: {error}"));
        match message {
            Message::Binary(data) => {
                return Envelope::decode(data.as_ref()).expect("valid envelope protobuf");
            }
            Message::Close(_) => panic!("connection closed while waiting for envelope"),
            Message::Ping(_) | Message::Pong(_) => continue,
            other => panic!("unexpected websocket message: {other:?}"),
        }
    }
}

pub struct TestClient {
    ws: ClientWs,
    pub hello: ServerHello,
    pub local_addr: SocketAddr,
    pending_events: VecDeque<Event>,
}

impl TestClient {
    pub async fn connect(addr: SocketAddr, identity: &HostIdentity) -> Self {
        let cert_der = identity.cert_der().expect("host certificate DER");
        Self::connect_pinned(addr, cert_der).await
    }

    pub async fn connect_pinned(addr: SocketAddr, cert_der: Vec<u8>) -> Self {
        Self::connect_with_origin(addr, cert_der, None).await
    }

    /// Connect as a browser would: the upgrade carries `Origin: https://deck.test:<port>`.
    pub async fn connect_browser(addr: SocketAddr, cert_der: Vec<u8>) -> Self {
        let origin = format!("https://deck.test:{}", addr.port());
        Self::connect_with_origin(addr, cert_der, Some(origin)).await
    }

    async fn connect_with_origin(
        addr: SocketAddr,
        cert_der: Vec<u8>,
        origin: Option<String>,
    ) -> Self {
        let config = client_tls_config(cert_der);
        let connector = TlsConnector::from(Arc::new(config));
        let tcp = TcpStream::connect(addr).await.expect("connect TCP");
        let local_addr = tcp.local_addr().expect("client local address");
        let _ = tcp.set_nodelay(true);
        let server_name = ServerName::try_from("deck.test").expect("valid server name");
        let tls = connector
            .connect(server_name, tcp)
            .await
            .expect("TLS handshake with pinned certificate");
        let mut request = format!("wss://deck.test:{}/", addr.port())
            .into_client_request()
            .expect("websocket request");
        if let Some(origin) = origin {
            request
                .headers_mut()
                .insert("Origin", origin.parse().expect("origin header"));
        }
        let (mut ws, _response) = client_async(request, tls).await.expect("websocket upgrade");

        let hello_envelope = read_envelope(&mut ws).await;
        assert_eq!(hello_envelope.protocol_version, 1, "envelope version");
        let Some(envelope::Body::ServerHello(hello)) = hello_envelope.body else {
            panic!("first server envelope was not ServerHello");
        };
        assert_eq!(hello.protocol_version, 1, "ServerHello version");
        assert_eq!(hello.server_nonce.len(), 32, "server nonce length");

        Self {
            ws,
            hello,
            local_addr,
            pending_events: VecDeque::new(),
        }
    }

    pub fn server_nonce(&self) -> [u8; 32] {
        self.hello
            .server_nonce
            .as_slice()
            .try_into()
            .expect("server nonce is 32 bytes")
    }

    pub async fn send_envelope(&mut self, envelope: &Envelope) {
        let bytes = envelope.encode_to_vec();
        self.ws
            .send(Message::Binary(bytes.into()))
            .await
            .expect("send websocket envelope");
    }

    pub async fn send_raw_binary(&mut self, bytes: Vec<u8>) {
        self.ws
            .send(Message::Binary(bytes.into()))
            .await
            .expect("send raw binary frame");
    }

    pub async fn send_raw_text(&mut self, text: &str) {
        self.ws
            .send(Message::Text(text.to_string().into()))
            .await
            .expect("send raw text frame");
    }

    pub async fn recv_envelope(&mut self) -> Envelope {
        read_envelope(&mut self.ws).await
    }

    pub async fn send_request(&mut self, id: u64, body: request::Body) -> Response {
        let request = Request {
            id,
            body: Some(body),
        };
        self.send_envelope(&envelope(envelope::Body::Request(request)))
            .await;
        self.recv_response(id).await
    }

    pub async fn recv_response(&mut self, id: u64) -> Response {
        loop {
            let envelope = self.recv_envelope().await;
            match envelope.body {
                Some(envelope::Body::Response(response)) if response.id == id => {
                    return response;
                }
                Some(envelope::Body::Event(event)) => {
                    self.pending_events.push_back(event);
                }
                other => panic!("expected response id {id}, got {other:?}"),
            }
        }
    }

    pub async fn recv_event(&mut self) -> Event {
        if let Some(event) = self.pending_events.pop_front() {
            return event;
        }
        let envelope = self.recv_envelope().await;
        match envelope.body {
            Some(envelope::Body::Event(event)) => event,
            other => panic!("expected event, got {other:?}"),
        }
    }

    pub async fn send_input(&mut self, body: input_event::Body) {
        let event = InputEvent { body: Some(body) };
        self.send_envelope(&envelope(envelope::Body::Input(event)))
            .await;
    }

    pub fn clear_pending_events(&mut self) {
        self.pending_events.clear();
    }

    pub async fn expect_closed(&mut self) {
        self.expect_closed_within(IO_TIMEOUT).await;
    }

    pub async fn expect_closed_within(&mut self, timeout: Duration) {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(remaining, self.ws.next()).await {
                Err(_) => panic!("connection stayed open"),
                Ok(None) => return,
                Ok(Some(Ok(Message::Close(_)))) => return,
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
                Ok(Some(Ok(Message::Binary(_)))) => {
                    panic!("unexpected envelope before connection close")
                }
                Ok(Some(Ok(other))) => panic!("unexpected message before close: {other:?}"),
                Ok(Some(Err(_))) => return,
            }
        }
    }

    pub async fn expect_no_event(&mut self, duration: Duration) {
        if let Some(event) = self.pending_events.pop_front() {
            panic!("unexpected pending event: {event:?}");
        }
        let deadline = tokio::time::Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return;
            }
            match tokio::time::timeout(remaining, self.ws.next()).await {
                Err(_) => return,
                Ok(None) => panic!("connection closed while expecting no event"),
                Ok(Some(Err(error))) => {
                    panic!("websocket error while expecting no event: {error}")
                }
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
                Ok(Some(Ok(Message::Binary(data)))) => {
                    let envelope = Envelope::decode(data.as_ref()).expect("valid envelope");
                    panic!("unexpected envelope while expecting no event: {envelope:?}");
                }
                Ok(Some(Ok(other))) => panic!("unexpected message: {other:?}"),
            }
        }
    }
}

pub struct AlwaysApprove;

impl PairingApprover for AlwaysApprove {
    fn approve(&self, _request: &ApprovalRequest) -> bool {
        true
    }
}

pub struct DenyAll;

impl PairingApprover for DenyAll {
    fn approve(&self, _request: &ApprovalRequest) -> bool {
        false
    }
}

/// Approver that records requests and blocks until the test sends a decision.
pub struct ScriptedApprover {
    seen: Mutex<Vec<ApprovalRequest>>,
    decisions: Mutex<std::sync::mpsc::Receiver<bool>>,
}

impl ScriptedApprover {
    pub fn new() -> (Arc<Self>, std::sync::mpsc::Sender<bool>) {
        let (decision_tx, decision_rx) = std::sync::mpsc::channel();
        let approver = Arc::new(Self {
            seen: Mutex::new(Vec::new()),
            decisions: Mutex::new(decision_rx),
        });
        (approver, decision_tx)
    }

    pub fn seen(&self) -> Vec<ApprovalRequest> {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl PairingApprover for ScriptedApprover {
    fn approve(&self, request: &ApprovalRequest) -> bool {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(request.clone());
        let receiver = self
            .decisions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        receiver.recv().unwrap_or(false)
    }
}

pub struct PrePairedDevice {
    pub name: String,
    pub public_key_der: Vec<u8>,
    pub scopes: Vec<Scope>,
}

pub struct HostOptions {
    pub approver: Arc<dyn PairingApprover>,
    pub ttl: Duration,
    pub adapters: Option<Vec<Box<dyn UsageAdapter>>>,
    pub usage_settings: UsageSettings,
    pub macros: Option<MacroRegistry>,
    pub system_interval: Duration,
    pub pre_paired: Option<PrePairedDevice>,
    /// Media backend for the test host. `None` uses the simulated backend.
    pub media: Option<Arc<dyn MediaBackend>>,
    /// Power backend for the test host. `None` uses the refusing backend.
    pub power: Option<Arc<dyn PowerBackend>>,
    /// Browser client files and switch. `None` serves the embedded client, enabled.
    pub web: Option<WebConfig>,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            approver: Arc::new(AlwaysApprove),
            ttl: Duration::from_secs(300),
            adapters: None,
            usage_settings: UsageSettings {
                manual_cooldown: Duration::from_millis(200),
                idle_retry: Duration::from_secs(2),
                max_backoff: Duration::from_secs(2),
                jitter: || 0.0,
            },
            macros: None,
            system_interval: Duration::from_millis(25),
            pre_paired: None,
            media: None,
            power: None,
            web: None,
        }
    }
}

pub struct Harness {
    pub addr: SocketAddr,
    pub identity: HostIdentity,
    pub pairing: Arc<PairingManager>,
    pub usage: UsageService,
    pub system: Arc<SystemService>,
    pub macros: MacroService,
    pub media: MediaService,
    pub layout: Arc<LayoutStore>,
    pub input_sink: Arc<MockInputSink>,
    pub data_dir: tempfile::TempDir,
    pub pre_paired: Option<deck_host::devices::DeviceRecord>,
    pub admin: deck_host::server::DeviceAdmin,
    task: JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Harness {
    pub async fn connect(&self) -> TestClient {
        TestClient::connect(self.addr, &self.identity).await
    }

    /// A connection whose upgrade carries a browser Origin header.
    pub async fn connect_browser(&self) -> TestClient {
        let cert_der = self.identity.cert_der().expect("host certificate DER");
        TestClient::connect_browser(self.addr, cert_der).await
    }

    pub fn pairing_token(&self) -> String {
        self.pairing.active_token(SystemTime::now()).token
    }

    pub fn devices(&self) -> Vec<deck_host::devices::DeviceRecord> {
        DeviceStore::load(self.data_dir.path())
            .expect("load devices")
            .list()
    }

    /// Remove a paired device the way the desktop window does. Returns whether
    /// a device with that id existed.
    pub fn remove_device(&self, device_id: &str) -> bool {
        self.admin
            .remove_device(device_id)
            .expect("remove paired device")
    }

    /// Grant or revoke power controls the way the desktop window does. Returns
    /// whether a device with that id existed.
    pub fn set_power_control(&self, device_id: &str, enabled: bool) -> bool {
        self.admin
            .set_power_control(device_id, enabled)
            .expect("set power control")
    }

    /// Remove every paired device the way the desktop window does. Returns how
    /// many devices were removed.
    pub fn remove_all_devices(&self) -> usize {
        self.admin
            .remove_all_devices()
            .expect("remove all paired devices")
    }
}

pub async fn start_harness(options: HostOptions) -> Harness {
    let data_dir = tempfile::tempdir().expect("temp data dir");
    let identity = HostIdentity::load_or_create(data_dir.path(), Some("Test Deck Host"))
        .expect("test identity");
    let mut devices = DeviceStore::load(data_dir.path()).expect("load device store");
    let pre_paired = options.pre_paired.map(|device| {
        devices
            .add(device.name, device.public_key_der, &device.scopes)
            .expect("add pre-paired device")
    });

    let system = SystemService::start(Box::new(MockSystemSource::new()), options.system_interval);
    let adapters = options.adapters.unwrap_or_else(mock_usage_adapters);
    let usage = UsageService::start(
        adapters,
        Some(data_dir.path().join("cache").join("usage.bin")),
        options.usage_settings,
    )
    .await;
    let macros = MacroService::with_icon_dir(
        options.macros.unwrap_or_else(MacroRegistry::empty),
        MacroSettings::default(),
        Arc::new(SystemMacroActions::without_input()),
        data_dir.path().join("macro-icons"),
    );
    let input_sink = Arc::new(MockInputSink::new());
    let input = InputController::new(input_sink.clone());
    let media_backend = options
        .media
        .unwrap_or_else(|| Arc::new(MockMediaBackend::new()));
    let media = MediaService::start(media_backend, MediaSettings::default());

    let layout = Arc::new(LayoutStore::load(data_dir.path().join("layout.toml")));
    let pairing = PairingManager::new(options.ttl, SystemTime::now());
    let server = Server::new(ServerDeps {
        identity: identity.clone(),
        devices,
        pairing,
        approver: options.approver,
        usage: usage.clone(),
        system: system.clone(),
        macros: macros.clone(),
        media: media.clone(),
        input,
        layout: Arc::clone(&layout),
        power: options
            .power
            .unwrap_or_else(|| Arc::new(RefusingPowerBackend)),
        web: options.web.unwrap_or_default(),
    });
    let pairing = server.pairing();
    let admin = server.device_admin();
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test server");
    let addr = listener.local_addr().expect("test server address");
    let task = tokio::spawn(async move {
        let _ = server.serve(listener).await;
    });

    Harness {
        addr,
        identity,
        pairing,
        usage,
        system,
        macros,
        media,
        layout,
        input_sink,
        data_dir,
        pre_paired,
        admin,
        task,
    }
}

pub fn mock_usage_adapters() -> Vec<Box<dyn UsageAdapter>> {
    vec![
        Box::new(MockUsageAdapter::new(
            "claude",
            "Claude",
            "Test mock",
            vec![mock_group("claude", "Claude", 18.0)],
            Duration::from_millis(50),
        )),
        Box::new(MockUsageAdapter::new(
            "opencode",
            "OpenCode Go",
            "Test mock",
            vec![mock_group("opencode", "OpenCode Go", 25.0)],
            Duration::from_millis(50),
        )),
        Box::new(MockUsageAdapter::new(
            "antigravity",
            "Antigravity",
            "Test mock",
            vec![mock_group("antigravity", "Antigravity", 12.0)],
            Duration::from_millis(50),
        )),
    ]
}

fn mock_group(id: &str, label: &str, used_percent: f64) -> UsageGroup {
    UsageGroup {
        id: id.to_string(),
        label: label.to_string(),
        windows: vec![UsageWindow {
            id: "five_hour".to_string(),
            label: "5-hour".to_string(),
            kind: WindowKind::FiveHour as i32,
            used_percent,
            resets_at_ms: 1_800_000_000_000,
            status: WindowStatus::Ok as i32,
        }],
    }
}

/// Open a TLS connection to `addr` that trusts only `cert_der`, for raw HTTP.
pub async fn raw_tls(addr: SocketAddr, cert_der: Vec<u8>) -> TlsStream<TcpStream> {
    let connector = TlsConnector::from(Arc::new(client_tls_config(cert_der)));
    let tcp = TcpStream::connect(addr).await.expect("connect TCP");
    let server_name = ServerName::try_from("deck.test").expect("valid server name");
    connector
        .connect(server_name, tcp)
        .await
        .expect("TLS handshake with pinned certificate")
}

/// Send raw request bytes over a fresh TLS connection and return everything the
/// server wrote before it closed.
pub async fn raw_exchange(harness: &Harness, request: &[u8]) -> Vec<u8> {
    let cert_der = harness.identity.cert_der().expect("host certificate DER");
    let mut tls = raw_tls(harness.addr, cert_der).await;
    tls.write_all(request).await.expect("write raw request");
    let mut out = Vec::new();
    let _ = tokio::time::timeout(IO_TIMEOUT, tls.read_to_end(&mut out))
        .await
        .expect("server closes the raw connection in time");
    out
}

/// A minimal GET or other request head for `path` on the harness host.
pub fn http_head(harness: &Harness, method: &str, path: &str, extra: &str) -> Vec<u8> {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: deck.test:{}\r\n{extra}\r\n",
        harness.addr.port()
    )
    .into_bytes()
}

pub async fn pair_client(
    client: &mut TestClient,
    creds: &DeviceCreds,
    token: &str,
    device_name: &str,
    scopes: &[Scope],
) -> PairDecision {
    let server_nonce = client.server_nonce();
    let request = creds.pair_request(token, device_name, &server_nonce, scopes);
    client
        .send_envelope(&envelope(envelope::Body::PairRequest(request)))
        .await;
    let pending = client.recv_envelope().await;
    assert!(
        matches!(
            pending.body,
            Some(envelope::Body::PairPending(PairPending {}))
        ),
        "expected PairPending, got {:?}",
        pending.body
    );
    let decision = client.recv_envelope().await;
    match decision.body {
        Some(envelope::Body::PairDecision(decision)) => decision,
        other => panic!("expected PairDecision, got {other:?}"),
    }
}

pub async fn authenticate_client(
    client: &mut TestClient,
    creds: &DeviceCreds,
    device_id: &str,
) -> AuthResult {
    let server_nonce = client.server_nonce();
    let client_nonce = random_nonce();
    let auth = creds.client_auth(device_id, &server_nonce, &client_nonce);
    client
        .send_envelope(&envelope(envelope::Body::ClientAuth(auth)))
        .await;
    let result = client.recv_envelope().await;
    match result.body {
        Some(envelope::Body::AuthResult(result)) => result,
        other => panic!("expected AuthResult, got {other:?}"),
    }
}

/// Pair a fresh device through the full flow and reconnect authenticated.
pub async fn pair_and_authenticate(
    harness: &Harness,
    device_name: &str,
    scopes: &[Scope],
) -> (TestClient, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let token = harness.pairing_token();
    let mut pairing_client = harness.connect().await;
    let decision = pair_client(&mut pairing_client, &creds, &token, device_name, scopes).await;
    assert!(decision.accepted, "pairing accepted: {}", decision.reason);
    let device_id = decision.device_id;
    pairing_client.expect_closed().await;

    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &creds, &device_id).await;
    assert!(auth.ok, "authentication ok: {}", auth.reason);
    (client, creds, device_id)
}
