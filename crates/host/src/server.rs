//! TLS WebSocket server, connection handshake, pairing/authentication, and
//! authenticated session plumbing.

use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::{
    AuthResult, ClientAuth, Envelope, PairDecision, PairPending, PairRequest, Scope, ServerHello,
    envelope,
};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use prost::Message as _;
use rand::RngCore;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, broadcast, mpsc};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{WebSocketStream, accept_async_with_config};

use crate::devices::{DeviceStore, DeviceSummary};
use crate::error::HostError;
pub use crate::error::ServerError;
use crate::identity::HostIdentity;
use crate::input::InputController;
use crate::layout::LayoutStore;
use crate::macros::MacroService;
use crate::media::MediaService;
use crate::pairing::{
    ApprovalRequest, ClientKind, PairingApprover, PairingManager, auth_signing_bytes,
    verify_device_signature,
};
use crate::power::PowerBackend;
use crate::router::{Router, RouterServices};
use crate::system::SystemService;
use crate::usage::UsageService;
use crate::web::{self, PrefixedStream, Route, WebConfig};

const PROTOCOL_VERSION: u32 = deck_protocol::PROTOCOL_VERSION;
const TLS_ACCEPT_TIMEOUT: Duration = Duration::from_secs(5);
const WS_UPGRADE_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_WEBSOCKET_SIZE: usize = 128 * 1024;
const OUTBOUND_CAPACITY: usize = 128;
const REVOCATION_CAPACITY: usize = 32;
const WRITER_FLUSH_TIMEOUT: Duration = Duration::from_millis(250);

/// Services and persistent state the server needs. `Server::new` takes
/// ownership and shares what connection tasks need.
pub struct ServerDeps {
    pub identity: HostIdentity,
    pub devices: DeviceStore,
    pub pairing: PairingManager,
    pub approver: Arc<dyn PairingApprover>,
    pub usage: UsageService,
    pub system: Arc<SystemService>,
    pub macros: MacroService,
    pub media: MediaService,
    pub input: InputController,
    pub layout: Arc<LayoutStore>,
    pub power: Arc<dyn PowerBackend>,
    /// Browser client files and the `web.enabled` switch.
    pub web: WebConfig,
}

/// Handle for managing paired devices while the server runs. Removing a
/// device takes it out of the shared store, so it can no longer authenticate,
/// and every live connection that belongs to it is closed.
#[derive(Clone)]
pub struct DeviceAdmin {
    devices: Arc<std::sync::Mutex<DeviceStore>>,
    revoked: broadcast::Sender<String>,
}

impl DeviceAdmin {
    /// Remove a paired device. Returns `Ok(false)` when no device has that id.
    pub fn remove_device(&self, device_id: &str) -> Result<bool, HostError> {
        let removed = lock_devices(&self.devices).remove(device_id)?;
        if removed {
            // With no connection open there is no receiver, which is fine.
            let _ = self.revoked.send(device_id.to_string());
        }
        Ok(removed)
    }

    /// Remove every paired device. Each removed id is announced on the
    /// revocation channel, so its live connection closes. A burst larger than
    /// the channel capacity makes the receivers re-check the store, which is
    /// empty by then. Returns how many devices were removed.
    pub fn remove_all_devices(&self) -> Result<usize, HostError> {
        let removed = lock_devices(&self.devices).remove_all()?;
        let count = removed.len();
        for device_id in removed {
            // With no connection open there is no receiver, which is fine.
            let _ = self.revoked.send(device_id);
        }
        Ok(count)
    }

    /// Turn power controls on or off for one paired device. A grant or a
    /// revoke that changes the scope is announced on the revocation channel, so
    /// the live connection closes at once. The browser client reconnects and
    /// authenticates again with the new scope. Returns `Ok(false)` when no
    /// device has that id.
    pub fn set_power_control(&self, device_id: &str, enabled: bool) -> Result<bool, HostError> {
        let mut devices = lock_devices(&self.devices);
        let had_power = devices
            .get(device_id)
            .is_some_and(|record| record.scope_numbers.contains(&(Scope::SystemPower as i32)));
        let found = devices.set_scope(device_id, Scope::SystemPower, enabled)?;
        drop(devices);
        let granted = enabled && !had_power;
        let revoked = !enabled && had_power;
        if found && (granted || revoked) {
            // With no connection open there is no receiver, which is fine.
            let _ = self.revoked.send(device_id.to_string());
        }
        Ok(found)
    }

    /// Groups of two or more paired devices that share a name. Each group lists
    /// the newest sighting first.
    pub fn duplicates(&self) -> Vec<Vec<DeviceSummary>> {
        lock_devices(&self.devices)
            .duplicate_groups()
            .iter()
            .map(|group| group.iter().map(DeviceSummary::from).collect())
            .collect()
    }

    /// Remove every device that is not the newest sighting of its name. The
    /// live connections of removed devices close. Returns how many were removed.
    pub fn remove_older_duplicates(&self) -> Result<usize, HostError> {
        let removed = lock_devices(&self.devices).remove_older_duplicates()?;
        let count = removed.len();
        for device_id in removed {
            // With no connection open there is no receiver, which is fine.
            let _ = self.revoked.send(device_id);
        }
        Ok(count)
    }
}

/// Deck TLS WebSocket server.
pub struct Server {
    identity: HostIdentity,
    devices: Arc<std::sync::Mutex<DeviceStore>>,
    revoked: broadcast::Sender<String>,
    pairing: Arc<PairingManager>,
    approver: Arc<dyn PairingApprover>,
    usage: UsageService,
    system: Arc<SystemService>,
    macros: MacroService,
    media: MediaService,
    input: InputController,
    layout: Arc<LayoutStore>,
    power: Arc<dyn PowerBackend>,
    web: WebConfig,
    /// Serializes pairing verification, host approval, device persistence, and
    /// token consumption so a single-use token can never admit two devices.
    pairing_gate: Mutex<()>,
}

impl Server {
    pub fn new(deps: ServerDeps) -> Self {
        let (revoked, _) = broadcast::channel(REVOCATION_CAPACITY);
        Self {
            identity: deps.identity,
            devices: Arc::new(std::sync::Mutex::new(deps.devices)),
            revoked,
            pairing: Arc::new(deps.pairing),
            approver: deps.approver,
            usage: deps.usage,
            system: deps.system,
            macros: deps.macros,
            media: deps.media,
            input: deps.input,
            layout: deps.layout,
            power: deps.power,
            web: deps.web,
            pairing_gate: Mutex::new(()),
        }
    }

    /// Shared pairing manager for printing and rotating QR tokens.
    pub fn pairing(&self) -> Arc<PairingManager> {
        Arc::clone(&self.pairing)
    }

    /// Handle for removing paired devices. Take it before `serve` consumes the server.
    pub fn device_admin(&self) -> DeviceAdmin {
        DeviceAdmin {
            devices: Arc::clone(&self.devices),
            revoked: self.revoked.clone(),
        }
    }

    fn device_exists(&self, device_id: &str) -> bool {
        lock_devices(&self.devices).get(device_id).is_some()
    }

    /// Build the TLS acceptor for the host identity.
    pub fn tls_acceptor(&self) -> Result<TlsAcceptor, HostError> {
        ensure_crypto_provider();
        let config = self.identity.tls_server_config()?;
        Ok(TlsAcceptor::from(Arc::new(config)))
    }

    /// Accept TLS WebSocket connections on `listener` until the task is
    /// aborted or the listener fails.
    pub async fn serve(self, listener: TcpListener) -> Result<(), ServerError> {
        let acceptor = self
            .tls_acceptor()
            .map_err(|error| ServerError::Tls(error.to_string()))?;
        let server = Arc::new(self);
        loop {
            let (stream, peer_addr) = listener.accept().await?;
            let server = Arc::clone(&server);
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                if let Err(error) = handle_connection(server, acceptor, stream, peer_addr).await {
                    tracing::debug!(%peer_addr, error = %error, "connection closed");
                }
            });
        }
    }
}

/// Install rustls's ring provider once per process; later calls are harmless.
pub fn ensure_crypto_provider() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

fn lock_devices(devices: &std::sync::Mutex<DeviceStore>) -> MutexGuard<'_, DeviceStore> {
    devices.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn encode_message(envelope: &Envelope) -> Message {
    Message::Binary(envelope.encode_to_vec().into())
}

fn decode_envelope(bytes: &[u8]) -> Result<Envelope, ServerError> {
    Envelope::decode(bytes)
        .map_err(|error| ServerError::Protocol(format!("malformed envelope: {error}")))
}

/// The accepted TLS stream, with the request head bytes read ahead of the handshake.
type TlsIo = PrefixedStream<tokio_rustls::server::TlsStream<TcpStream>>;
type Sink = SplitSink<WebSocketStream<TlsIo>, Message>;
type Stream = SplitStream<WebSocketStream<TlsIo>>;

async fn handle_connection(
    server: Arc<Server>,
    acceptor: TlsAcceptor,
    tcp: TcpStream,
    peer_addr: std::net::SocketAddr,
) -> Result<(), ServerError> {
    let _ = tcp.set_nodelay(true);
    let mut tls = tokio::time::timeout(TLS_ACCEPT_TIMEOUT, acceptor.accept(tcp))
        .await
        .map_err(|_| ServerError::Tls("TLS accept timed out".into()))?
        .map_err(|error| ServerError::Tls(error.to_string()))?;

    let request = match tokio::time::timeout(WS_UPGRADE_TIMEOUT, web::read_request(&mut tls)).await
    {
        Ok(Ok(request)) => request,
        Ok(Err(error)) => {
            if let Some(response) = error.response() {
                let _ = web::write_response(&mut tls, &response, false).await;
            }
            tracing::debug!(%peer_addr, error = ?error, "request head rejected");
            return Ok(());
        }
        Err(_) => {
            tracing::debug!(%peer_addr, "request head timed out");
            return Ok(());
        }
    };
    let client_kind = match web::route(&request.head, &server.web) {
        Route::Respond(response) => {
            let head_only = request.head.method == "HEAD";
            let _ = web::write_response(&mut tls, &response, head_only).await;
            return Ok(());
        }
        Route::WebSocket(kind) => kind,
    };

    let websocket = accept_websocket(
        PrefixedStream::new(request.buffered, tls),
        WS_UPGRADE_TIMEOUT,
    )
    .await?;
    let (mut ws_sink, mut ws_stream) = websocket.split();

    let mut server_nonce = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut server_nonce);
    let hello = Envelope {
        protocol_version: PROTOCOL_VERSION,
        body: Some(envelope::Body::ServerHello(ServerHello {
            protocol_version: PROTOCOL_VERSION,
            host_id: server.identity.host_id.clone(),
            host_name: server.identity.host_name.clone(),
            server_nonce: server_nonce.to_vec(),
            server_time_ms: now_ms(),
        })),
    };
    ws_sink
        .send(encode_message(&hello))
        .await
        .map_err(|error| ServerError::WebSocket(error.to_string()))?;

    let first_bytes =
        match tokio::time::timeout(HANDSHAKE_TIMEOUT, read_binary(&mut ws_stream)).await {
            Ok(Ok(Some(bytes))) => bytes,
            Ok(Ok(None)) => return Ok(()),
            Ok(Err(error)) => return Err(error),
            Err(_) => {
                tracing::debug!(%peer_addr, "handshake timed out");
                let _ = ws_sink.close().await;
                return Ok(());
            }
        };
    let first = match decode_envelope(&first_bytes) {
        Ok(envelope) => envelope,
        Err(error) => {
            let _ = ws_sink.close().await;
            return Err(error);
        }
    };
    if first.protocol_version != PROTOCOL_VERSION {
        let _ = ws_sink.close().await;
        return Err(ServerError::Protocol(
            "unsupported envelope protocol version".into(),
        ));
    }

    match first.body {
        Some(envelope::Body::PairRequest(request)) => {
            handle_pair(
                &server,
                &mut ws_sink,
                peer_addr,
                request,
                &server_nonce,
                client_kind,
            )
            .await?;
            let _ = ws_sink.close().await;
            Ok(())
        }
        Some(envelope::Body::ClientAuth(auth)) => {
            // Subscribe before the store check so a removal that lands after
            // the check is still seen by this connection.
            let revoked = server.revoked.subscribe();
            let device_id = auth.device_id.clone();
            let Some(scopes) = handle_auth(&server, &mut ws_sink, auth, &server_nonce).await?
            else {
                let _ = ws_sink.close().await;
                return Ok(());
            };
            run_authenticated(
                server,
                ws_sink,
                ws_stream,
                scopes,
                Revocation {
                    device_id,
                    events: revoked,
                },
            )
            .await
        }
        _ => {
            let _ = ws_sink.close().await;
            Err(ServerError::Protocol(
                "unexpected first handshake envelope".into(),
            ))
        }
    }
}

async fn accept_websocket<S>(
    stream: S,
    timeout: Duration,
) -> Result<WebSocketStream<S>, ServerError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(MAX_WEBSOCKET_SIZE);
    config.max_frame_size = Some(MAX_WEBSOCKET_SIZE);
    match tokio::time::timeout(timeout, accept_async_with_config(stream, Some(config))).await {
        Ok(Ok(websocket)) => Ok(websocket),
        Ok(Err(error)) => Err(ServerError::Handshake(error.to_string())),
        Err(_) => Err(ServerError::Handshake("WebSocket upgrade timed out".into())),
    }
}

async fn read_binary(stream: &mut Stream) -> Result<Option<Vec<u8>>, ServerError> {
    loop {
        match stream.next().await {
            None => return Ok(None),
            Some(Err(error)) => return Err(ServerError::WebSocket(error.to_string())),
            Some(Ok(Message::Binary(data))) => return Ok(Some(data.to_vec())),
            Some(Ok(Message::Close(_))) => return Ok(None),
            Some(Ok(Message::Ping(_))) | Some(Ok(Message::Pong(_))) => continue,
            Some(Ok(Message::Text(_))) => {
                return Err(ServerError::Protocol("text frames are not accepted".into()));
            }
            Some(Ok(_)) => {
                return Err(ServerError::Protocol("unsupported websocket frame".into()));
            }
        }
    }
}

async fn send_envelope_sink(sink: &mut Sink, envelope: &Envelope) -> Result<(), ServerError> {
    sink.send(encode_message(envelope))
        .await
        .map_err(|error| ServerError::WebSocket(error.to_string()))
}

async fn handle_pair(
    server: &Arc<Server>,
    sink: &mut Sink,
    peer_addr: std::net::SocketAddr,
    request: PairRequest,
    server_nonce: &[u8; 32],
    kind: ClientKind,
) -> Result<(), ServerError> {
    let _gate = server.pairing_gate.lock().await;
    let verified = match server
        .pairing
        .verify_request(&request, server_nonce, SystemTime::now())
    {
        Ok(verified) => verified,
        Err(error) => {
            tracing::warn!(%peer_addr, reason = ?error, "pairing request rejected");
            send_pair_decision(
                sink,
                false,
                "",
                Vec::new(),
                "Pairing code invalid or expired",
            )
            .await?;
            return Ok(());
        }
    };

    let pending = Envelope {
        protocol_version: PROTOCOL_VERSION,
        body: Some(envelope::Body::PairPending(PairPending {})),
    };
    send_envelope_sink(sink, &pending).await?;

    let approver = Arc::clone(&server.approver);
    let replaces = lock_devices(&server.devices)
        .find_by_name(&verified.device_name)
        .first()
        .map(DeviceSummary::from);
    let approval_request = ApprovalRequest {
        device_name: verified.device_name.clone(),
        scopes: verified.scopes.clone(),
        remote_addr: Some(peer_addr.to_string()),
        kind,
        replaces,
    };
    let approved = tokio::task::spawn_blocking(move || approver.approve(&approval_request))
        .await
        .unwrap_or(false);
    if !approved {
        tracing::info!(device_name = ?verified.device_name, "pairing denied on host");
        send_pair_decision(sink, false, "", Vec::new(), "Denied on host").await?;
        return Ok(());
    }

    let added = lock_devices(&server.devices).add_replacing_name(
        verified.device_name.clone(),
        verified.public_key_der.clone(),
        &verified.scopes,
    );
    let record = match added {
        Ok(outcome) => {
            for old in &outcome.removed {
                // With no connection open there is no receiver, which is fine.
                let _ = server.revoked.send(old.device_id.clone());
            }
            outcome.record
        }
        Err(error) => {
            tracing::error!(
                device_name = ?verified.device_name,
                error = %error,
                "failed to persist paired device"
            );
            send_pair_decision(sink, false, "", Vec::new(), "Pairing failed").await?;
            return Ok(());
        }
    };

    server.pairing.consume_token(&request.token);
    tracing::info!(
        device_name = ?record.name,
        device_id = ?record.device_id,
        "pairing accepted"
    );
    send_pair_decision(
        sink,
        true,
        &record.device_id,
        record.scope_numbers.clone(),
        "",
    )
    .await?;
    Ok(())
}

async fn send_pair_decision(
    sink: &mut Sink,
    accepted: bool,
    device_id: &str,
    granted_scopes: Vec<i32>,
    reason: &str,
) -> Result<(), ServerError> {
    let envelope = Envelope {
        protocol_version: PROTOCOL_VERSION,
        body: Some(envelope::Body::PairDecision(PairDecision {
            accepted,
            device_id: device_id.to_string(),
            granted_scopes,
            reason: reason.to_string(),
        })),
    };
    send_envelope_sink(sink, &envelope).await
}

async fn handle_auth(
    server: &Arc<Server>,
    sink: &mut Sink,
    auth: ClientAuth,
    server_nonce: &[u8; 32],
) -> Result<Option<Vec<i32>>, ServerError> {
    let record = { lock_devices(&server.devices).get(&auth.device_id).cloned() };
    let Some(record) = record else {
        tracing::warn!(device_id = ?auth.device_id, reason = "unknown device", "authentication failed");
        send_auth_failure(sink).await?;
        return Ok(None);
    };

    let client_nonce: [u8; 32] = match auth.client_nonce.as_slice().try_into() {
        Ok(nonce) => nonce,
        Err(_) => {
            tracing::warn!(device_id = ?auth.device_id, reason = "invalid nonce length", "authentication failed");
            send_auth_failure(sink).await?;
            return Ok(None);
        }
    };
    if !(8..=128).contains(&auth.signature.len()) {
        tracing::warn!(device_id = ?auth.device_id, reason = "invalid signature length", "authentication failed");
        send_auth_failure(sink).await?;
        return Ok(None);
    }

    let message = auth_signing_bytes(&auth.device_id, server_nonce, &client_nonce);
    if let Err(error) = verify_device_signature(&record.public_key_der, &message, &auth.signature) {
        tracing::warn!(device_id = ?auth.device_id, reason = ?error, "authentication failed");
        send_auth_failure(sink).await?;
        return Ok(None);
    }

    // Recording the sighting is best effort: a failed write must not block the phone.
    if let Err(error) = lock_devices(&server.devices).touch_last_seen(&auth.device_id, now_ms()) {
        tracing::warn!(device_id = ?auth.device_id, error = %error, "could not record last seen");
    }

    let result = Envelope {
        protocol_version: PROTOCOL_VERSION,
        body: Some(envelope::Body::AuthResult(AuthResult {
            ok: true,
            granted_scopes: record.scope_numbers.clone(),
            reason: String::new(),
            server_time_ms: now_ms(),
        })),
    };
    send_envelope_sink(sink, &result).await?;
    Ok(Some(record.scope_numbers))
}

async fn send_auth_failure(sink: &mut Sink) -> Result<(), ServerError> {
    let result = Envelope {
        protocol_version: PROTOCOL_VERSION,
        body: Some(envelope::Body::AuthResult(AuthResult {
            ok: false,
            granted_scopes: Vec::new(),
            reason: "Authentication failed".to_string(),
            server_time_ms: now_ms(),
        })),
    };
    send_envelope_sink(sink, &result).await
}

/// The device an authenticated connection belongs to, and the stream of
/// device removals it listens to.
struct Revocation {
    device_id: String,
    events: broadcast::Receiver<String>,
}

async fn run_authenticated(
    server: Arc<Server>,
    ws_sink: Sink,
    mut ws_stream: Stream,
    scopes: Vec<i32>,
    mut revocation: Revocation,
) -> Result<(), ServerError> {
    let (out_tx, mut out_rx) = mpsc::channel::<Message>(OUTBOUND_CAPACITY);
    let mut ws_sink = ws_sink;
    let mut writer = tokio::spawn(async move {
        while let Some(message) = out_rx.recv().await {
            if ws_sink.send(message).await.is_err() {
                break;
            }
        }
        let _ = ws_sink.close().await;
    });

    let mut router = Router::new(
        RouterServices {
            usage: server.usage.clone(),
            system: Arc::clone(&server.system),
            macros: server.macros.clone(),
            media: server.media.clone(),
            input: server.input.clone(),
            layout: Arc::clone(&server.layout),
            power: Arc::clone(&server.power),
        },
        scopes,
        out_tx.clone(),
    );

    let result = loop {
        let next = tokio::select! {
            () = wait_for_revocation(&server, &mut revocation) => None,
            next = ws_stream.next() => Some(next),
        };
        let Some(next) = next else {
            tracing::info!(device_id = ?revocation.device_id, "paired device removed; closing connection");
            break Ok(());
        };
        let message = match next {
            None => break Ok(()),
            Some(Err(error)) => break Err(ServerError::WebSocket(error.to_string())),
            Some(Ok(message)) => message,
        };

        match message {
            Message::Binary(data) => {
                let envelope = match decode_envelope(&data) {
                    Ok(envelope) => envelope,
                    Err(error) => break Err(error),
                };
                if let Err(error) = router.handle(envelope).await {
                    break Err(ServerError::Protocol(error.to_string()));
                }
            }
            Message::Close(_) => break Ok(()),
            Message::Ping(payload) => {
                if out_tx.send(Message::Pong(payload)).await.is_err() {
                    break Ok(());
                }
            }
            Message::Pong(_) => {}
            Message::Text(_) => {
                break Err(ServerError::Protocol("text frames are not accepted".into()));
            }
            _ => {
                break Err(ServerError::Protocol("unsupported websocket frame".into()));
            }
        }
    };

    drop(router);
    drop(out_tx);
    // Give the writer a moment to send a close frame, then stop it.
    if tokio::time::timeout(WRITER_FLUSH_TIMEOUT, &mut writer)
        .await
        .is_err()
    {
        writer.abort();
    }
    let _ = writer.await;
    result
}

/// Completes once this connection's device has been removed. Lagged
/// notifications re-check the store, so a dropped message cannot leave a
/// removed device connected.
async fn wait_for_revocation(server: &Server, revocation: &mut Revocation) {
    loop {
        match revocation.events.recv().await {
            Ok(removed) if removed == revocation.device_id => return,
            Ok(_) => {}
            Err(broadcast::error::RecvError::Lagged(_)) => {
                if !server.device_exists(&revocation.device_id) {
                    return;
                }
            }
            Err(broadcast::error::RecvError::Closed) => {
                std::future::pending::<()>().await;
            }
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    #[test]
    fn device_admin_lists_duplicates_and_announces_pruned_ids() {
        let dir = tempfile::tempdir().expect("temp dir");
        let key = STANDARD.encode([9u8]);
        let json = format!(
            r#"[{{"device_id":"older","name":"Pixel 9","public_key_der":"{key}","scope_numbers":[1],"paired_at_ms":1000,"last_seen_ms":2000}},{{"device_id":"newer","name":"pixel 9","public_key_der":"{key}","scope_numbers":[1],"paired_at_ms":1500,"last_seen_ms":9000}},{{"device_id":"solo","name":"Tablet","public_key_der":"{key}","scope_numbers":[1],"paired_at_ms":1500}}]"#
        );
        std::fs::write(dir.path().join("devices.json"), json).expect("write devices file");
        let store = DeviceStore::load(dir.path()).expect("load");
        let (revoked, mut revocations) = broadcast::channel(8);
        let admin = DeviceAdmin {
            devices: Arc::new(std::sync::Mutex::new(store)),
            revoked,
        };

        let groups = admin.duplicates();
        assert_eq!(groups.len(), 1);
        let ids: Vec<&str> = groups[0].iter().map(|d| d.device_id.as_str()).collect();
        assert_eq!(ids, vec!["newer", "older"]);
        assert_eq!(groups[0][1].last_seen_ms, Some(2000));

        assert_eq!(admin.remove_older_duplicates().expect("prune"), 1);
        assert_eq!(revocations.try_recv().expect("older announced"), "older");
        assert!(
            revocations.try_recv().is_err(),
            "only the pruned id is announced"
        );
        assert!(admin.duplicates().is_empty());

        let reloaded = DeviceStore::load(dir.path()).expect("reload");
        let mut left: Vec<String> = reloaded.list().into_iter().map(|d| d.device_id).collect();
        left.sort();
        assert_eq!(left, vec!["newer".to_string(), "solo".to_string()]);
    }

    #[test]
    fn set_power_control_announces_grants_and_revokes_that_change_the_scope() {
        let dir = tempfile::tempdir().expect("temp dir");
        let key = STANDARD.encode([9u8]);
        let json = format!(
            r#"[{{"device_id":"phone","name":"Pixel 9","public_key_der":"{key}","scope_numbers":[1],"paired_at_ms":1000}}]"#
        );
        std::fs::write(dir.path().join("devices.json"), json).expect("write devices file");
        let store = DeviceStore::load(dir.path()).expect("load");
        let (revoked, mut revocations) = broadcast::channel(8);
        let admin = DeviceAdmin {
            devices: Arc::new(std::sync::Mutex::new(store)),
            revoked,
        };

        assert!(!admin.set_power_control("missing", true).expect("grant"));
        assert!(
            revocations.try_recv().is_err(),
            "absent device announces nothing"
        );

        assert!(admin.set_power_control("phone", true).expect("grant"));
        assert_eq!(revocations.try_recv().expect("grant announced"), "phone");

        assert!(
            admin
                .set_power_control("phone", true)
                .expect("repeat grant")
        );
        assert!(
            revocations.try_recv().is_err(),
            "unchanged grant announces nothing"
        );

        assert!(admin.set_power_control("phone", false).expect("revoke"));
        assert_eq!(revocations.try_recv().expect("revoke announced"), "phone");

        assert!(
            admin
                .set_power_control("phone", false)
                .expect("repeat revoke")
        );
        assert!(
            revocations.try_recv().is_err(),
            "unchanged revoke announces nothing"
        );
    }

    #[tokio::test]
    async fn websocket_upgrade_times_out_when_http_request_never_arrives() {
        let (server_side, _client_side) = tokio::io::duplex(1024);
        let started = std::time::Instant::now();
        let result = accept_websocket(server_side, Duration::from_millis(25)).await;
        let error = match result {
            Ok(_) => panic!("upgrade without an HTTP request must time out"),
            Err(error) => error,
        };
        match error {
            ServerError::Handshake(message) => assert!(message.contains("timed out")),
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
