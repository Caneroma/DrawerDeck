//! Authenticated request routing, scope enforcement, error mapping, and
//! per-connection watch forwarders.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use deck_protocol::{
    Ack, Envelope, Event, HostConfig, MacroIcon, MacroList, MacroRunAck, PingRequest, Pong,
    ProtocolError, Request, Response, Scope, Stream, SystemPowerResult, SystemSnapshot,
    UnwatchRequest, UsageSnapshot, WatchRequest, envelope, event, request, response,
};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

use crate::input::InputController;
use crate::layout::LayoutStore;
use crate::macros::{MacroError, MacroService};
use crate::media::{MediaCommand, MediaError, MediaService, MediaSnapshotData};
use crate::power::{PowerAction, PowerBackend, PowerError};
use crate::server::encode_message;
use crate::system::SystemService;
use crate::usage::{UsageError, UsageService, WatcherGuard};

/// Media control requests allowed per connection: a burst of 20, refilled at 20 per second.
const MEDIA_CONTROL_BURST: f64 = 20.0;
const MEDIA_CONTROL_PER_SECOND: f64 = 20.0;

/// Fatal protocol violations that end an authenticated connection.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RouterError {
    #[error("protocol violation: {0}")]
    Protocol(&'static str),
}

/// Services a connection's router reads from. Shared by every connection.
#[derive(Clone)]
pub struct RouterServices {
    pub usage: UsageService,
    pub system: Arc<SystemService>,
    pub macros: MacroService,
    pub media: MediaService,
    pub input: InputController,
    pub layout: Arc<LayoutStore>,
    pub power: Arc<dyn PowerBackend>,
}

/// Per-connection router owning the set of active watch forwarders.
pub struct Router {
    usage: UsageService,
    system: Arc<SystemService>,
    macros: MacroService,
    media: MediaService,
    input: InputController,
    layout: Arc<LayoutStore>,
    power: Arc<dyn PowerBackend>,
    scopes: Vec<i32>,
    out_tx: mpsc::Sender<Message>,
    watches: HashMap<Stream, oneshot::Sender<()>>,
    /// Held while this connection watches usage; dropping it releases the count.
    usage_watch: Option<WatcherGuard>,
    /// Held while this connection watches media; dropping it releases the count.
    media_watch: Option<WatcherGuard>,
    media_limiter: ControlRateLimiter,
}

impl Router {
    pub fn new(services: RouterServices, scopes: Vec<i32>, out_tx: mpsc::Sender<Message>) -> Self {
        Self {
            usage: services.usage,
            system: services.system,
            macros: services.macros,
            media: services.media,
            input: services.input,
            layout: services.layout,
            power: services.power,
            scopes,
            out_tx,
            watches: HashMap::new(),
            usage_watch: None,
            media_watch: None,
            media_limiter: ControlRateLimiter::new(),
        }
    }

    /// Handle one decoded envelope from an authenticated client.
    pub async fn handle(&mut self, envelope: Envelope) -> Result<(), RouterError> {
        if envelope.protocol_version != deck_protocol::PROTOCOL_VERSION {
            return Err(RouterError::Protocol("unsupported protocol version"));
        }
        match envelope.body {
            Some(envelope::Body::Request(request)) => self.handle_request(request).await,
            Some(envelope::Body::Input(input)) => {
                self.handle_input(input);
                Ok(())
            }
            Some(_) => Err(RouterError::Protocol(
                "unexpected envelope after authentication",
            )),
            None => Err(RouterError::Protocol("missing envelope body")),
        }
    }

    fn handle_input(&self, input: deck_protocol::InputEvent) {
        if !self.has_scope(Scope::InputControl) {
            self.log_permission_denied(Scope::InputControl);
            return;
        }
        // Input is fire-and-forget: validation and backend failures are dropped
        // silently and never echoed or logged with event contents.
        let _ = self.input.handle(&input);
    }

    async fn handle_request(&mut self, request: Request) -> Result<(), RouterError> {
        let id = request.id;
        let Some(body) = request.body else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid request"))
                .await;
        };

        match body {
            request::Body::Watch(watch) => self.handle_watch(id, watch).await,
            request::Body::Unwatch(unwatch) => self.handle_unwatch(id, unwatch).await,
            request::Body::RefreshUsage(refresh) => {
                if !self.require_scope(id, Scope::UsageRead).await? {
                    return Ok(());
                }
                let usage = self.usage.clone();
                let out_tx = self.out_tx.clone();
                let provider_id = refresh.provider_id;
                tokio::spawn(async move {
                    let filter = if provider_id.is_empty() {
                        None
                    } else {
                        Some(provider_id.as_str())
                    };
                    match usage.refresh(filter).await {
                        Ok(()) => {
                            let _ = send_ack(&out_tx, id).await;
                        }
                        Err(UsageError::RateLimited { retry_after_secs }) => {
                            tracing::info!(
                                provider = ?provider_id,
                                "usage refresh rate limited"
                            );
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "RATE_LIMITED",
                                &rate_limited_message(retry_after_secs),
                                true,
                            )
                            .await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, usage_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::RunMacro(run) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                let macros = self.macros.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    match macros.run(&run.macro_id, run.confirm_acknowledged) {
                        Ok(ack) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::RunAck(MacroRunAck {
                                    run_id: ack.run_id,
                                })),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, macro_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::Ping(ping) => self.handle_ping(id, ping).await,
            request::Body::MediaControl(control) => {
                if !self.require_scope(id, Scope::InputControl).await? {
                    return Ok(());
                }
                if !self.media_limiter.allow() {
                    return self.send_error(id, ErrorSpec::media_rate_limited()).await;
                }
                let command = match MediaCommand::from_proto(&control) {
                    Ok(command) => command,
                    Err(error) => return self.send_error(id, media_error_spec(&error)).await,
                };
                // Awaited inline so controls reach the player in the order they were sent.
                match self.media.control(command).await {
                    Ok(()) => self.send_ack(id).await,
                    Err(error) => self.send_error(id, media_error_spec(&error)).await,
                }
            }
            request::Body::GetMacroIcon(icon) => {
                if !self.require_scope(id, Scope::MacrosRead).await? {
                    return Ok(());
                }
                if icon.macro_id.trim().is_empty() {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid macro id"))
                        .await;
                }
                let macros = self.macros.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    // The icon file is read from disk, so the read runs off the async workers.
                    let macro_id = icon.macro_id;
                    let read =
                        tokio::task::spawn_blocking(move || macros.site_icon(&macro_id)).await;
                    match read {
                        Ok(Ok(site_icon)) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::MacroIcon(MacroIcon {
                                    mime_type: site_icon.mime_type.to_string(),
                                    data: site_icon.data.clone(),
                                })),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Ok(Err(error)) => {
                            let _ = send_error_response(&out_tx, id, macro_icon_error_spec(&error))
                                .await;
                        }
                        Err(_) => {
                            let _ = send_error_response(
                                &out_tx,
                                id,
                                macro_icon_error_spec(&MacroError::Internal(String::new())),
                            )
                            .await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::SystemPower(power) => {
                if !self.require_scope(id, Scope::SystemPower).await? {
                    return Ok(());
                }
                let Some(action) = PowerAction::from_proto(power.action) else {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid power action"))
                        .await;
                };
                let backend = Arc::clone(&self.power);
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || backend.perform(action)).await;
                    match result {
                        Ok(Ok(())) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::SystemPowerResult(
                                    SystemPowerResult {
                                        action: action.to_proto(),
                                    },
                                )),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Ok(Err(error)) => {
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "INTERNAL",
                                &error.to_string(),
                                false,
                            )
                            .await;
                        }
                        Err(_) => {
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "INTERNAL",
                                &PowerError::Unavailable.to_string(),
                                false,
                            )
                            .await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::GetMediaArtwork(artwork) => {
                if !self.require_scope(id, Scope::SystemRead).await? {
                    return Ok(());
                }
                if artwork.artwork_id.trim().is_empty() {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid artwork id"))
                        .await;
                }
                let media = self.media.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    match media.artwork(&artwork.artwork_id).await {
                        Ok(bytes) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::MediaArtwork(bytes.to_proto())),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, artwork_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
        }
    }

    async fn handle_watch(&mut self, id: u64, watch: WatchRequest) -> Result<(), RouterError> {
        let Some(stream) = parse_stream(watch.stream) else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid stream"))
                .await;
        };
        if let Some(required) = scope_for_stream(stream)
            && !self.require_scope(id, required).await?
        {
            return Ok(());
        }

        self.send_ack(id).await?;
        if let Some(previous) = self.watches.remove(&stream) {
            let _ = previous.send(());
        }
        let (cancel_tx, cancel_rx) = oneshot::channel();
        self.watches.insert(stream, cancel_tx);
        let out_tx = self.out_tx.clone();
        match stream {
            Stream::Usage => {
                // Release the previous guard before taking a new one so a repeat
                // Watch counts once per connection.
                self.usage_watch = None;
                self.usage_watch = Some(self.usage.watcher_guard());
                let rx = self.usage.subscribe();
                tokio::spawn(forward_usage(rx, cancel_rx, out_tx));
            }
            Stream::System => {
                let rx = self.system.subscribe();
                tokio::spawn(forward_system(rx, cancel_rx, out_tx));
            }
            Stream::Macros => {
                let rx = self.macros.subscribe();
                tokio::spawn(forward_macros(rx, cancel_rx, out_tx));
            }
            Stream::Media => {
                // Same guard rule as usage: a repeat Watch counts once per connection.
                self.media_watch = None;
                self.media_watch = Some(self.media.watcher_guard());
                let rx = self.media.subscribe();
                tokio::spawn(forward_media(rx, cancel_rx, out_tx));
            }
            Stream::Config => {
                let rx = self.layout.subscribe();
                tokio::spawn(forward_config(rx, cancel_rx, out_tx));
            }
            Stream::Unspecified => {}
        }
        Ok(())
    }

    async fn handle_unwatch(
        &mut self,
        id: u64,
        unwatch: UnwatchRequest,
    ) -> Result<(), RouterError> {
        let Some(stream) = parse_stream(unwatch.stream) else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid stream"))
                .await;
        };
        if let Some(required) = scope_for_stream(stream)
            && !self.require_scope(id, required).await?
        {
            return Ok(());
        }
        if let Some(cancel) = self.watches.remove(&stream) {
            let _ = cancel.send(());
        }
        if stream == Stream::Usage {
            self.usage_watch = None;
        }
        if stream == Stream::Media {
            self.media_watch = None;
        }
        self.send_ack(id).await
    }

    async fn handle_ping(&mut self, id: u64, ping: PingRequest) -> Result<(), RouterError> {
        if !self.has_any_scope() {
            self.log_permission_denied(Scope::Unspecified);
            return self.send_error(id, ErrorSpec::permission_denied()).await;
        }
        let response = Response {
            id,
            ok: true,
            error: None,
            result: Some(response::Result::Pong(Pong {
                client_time_ms: ping.client_time_ms,
                server_time_ms: now_ms(),
            })),
        };
        send_response(&self.out_tx, response).await
    }

    async fn require_scope(&mut self, id: u64, scope: Scope) -> Result<bool, RouterError> {
        if self.has_scope(scope) {
            return Ok(true);
        }
        self.log_permission_denied(scope);
        self.send_error(id, ErrorSpec::permission_denied()).await?;
        Ok(false)
    }

    fn has_scope(&self, scope: Scope) -> bool {
        self.scopes.contains(&(scope as i32))
    }

    fn has_any_scope(&self) -> bool {
        self.scopes
            .iter()
            .any(|&number| number != Scope::Unspecified as i32)
    }

    fn log_permission_denied(&self, scope: Scope) {
        tracing::warn!(scope = ?scope, "permission denied");
    }

    async fn send_ack(&self, id: u64) -> Result<(), RouterError> {
        send_ack(&self.out_tx, id).await
    }

    async fn send_error(&self, id: u64, spec: ErrorSpec) -> Result<(), RouterError> {
        send_error_response(&self.out_tx, id, spec).await
    }
}

/// Token bucket that limits media control requests on one connection.
struct ControlRateLimiter {
    tokens: f64,
    updated: Instant,
}

impl ControlRateLimiter {
    fn new() -> Self {
        Self {
            tokens: MEDIA_CONTROL_BURST,
            updated: Instant::now(),
        }
    }

    fn allow(&mut self) -> bool {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.updated).as_secs_f64();
        self.updated = now;
        self.tokens = (self.tokens + elapsed * MEDIA_CONTROL_PER_SECOND).min(MEDIA_CONTROL_BURST);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ErrorSpec {
    code: &'static str,
    message: &'static str,
    retryable: bool,
}

impl ErrorSpec {
    fn permission_denied() -> Self {
        Self {
            code: "PERMISSION_DENIED",
            message: "Permission denied",
            retryable: false,
        }
    }

    fn invalid_argument(message: &'static str) -> Self {
        Self {
            code: "INVALID_ARGUMENT",
            message,
            retryable: false,
        }
    }

    fn media_rate_limited() -> Self {
        Self {
            code: "RATE_LIMITED",
            message: "Too many media controls. Slow down.",
            retryable: true,
        }
    }
}

/// Fixed phone-facing text for media control failures. Raw backend errors are never echoed.
fn media_error_spec(error: &MediaError) -> ErrorSpec {
    match error {
        MediaError::Unsupported => ErrorSpec {
            code: "INVALID_ARGUMENT",
            message: "This media action is not supported on this PC.",
            retryable: false,
        },
        MediaError::InvalidArgument => ErrorSpec::invalid_argument("Invalid media control."),
        MediaError::NotFound => ErrorSpec {
            code: "NOT_FOUND",
            message: "Media player not found.",
            retryable: false,
        },
        MediaError::Unavailable(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Media is not available right now.",
            retryable: true,
        },
    }
}

fn artwork_error_spec(error: &MediaError) -> ErrorSpec {
    match error {
        MediaError::NotFound => ErrorSpec {
            code: "NOT_FOUND",
            message: "Artwork not found.",
            retryable: false,
        },
        _ => ErrorSpec {
            code: "INTERNAL",
            message: "Artwork is not available right now.",
            retryable: true,
        },
    }
}

fn macro_icon_error_spec(error: &MacroError) -> ErrorSpec {
    match error {
        MacroError::NotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Icon not found.",
            retryable: false,
        },
        _ => ErrorSpec {
            code: "INTERNAL",
            message: "Icon is not available right now.",
            retryable: true,
        },
    }
}

fn usage_error_spec(error: &UsageError) -> ErrorSpec {
    match error {
        UsageError::ProviderNotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Provider not found",
            retryable: false,
        },
        UsageError::RateLimited { .. } => ErrorSpec {
            code: "RATE_LIMITED",
            message: "Refresh rate limited; try again shortly",
            retryable: true,
        },
        UsageError::FetchFailed(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Provider refresh failed",
            retryable: true,
        },
        UsageError::Internal(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Internal error",
            retryable: false,
        },
    }
}

fn macro_error_spec(error: &MacroError) -> ErrorSpec {
    match error {
        MacroError::NotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Macro not found",
            retryable: false,
        },
        MacroError::ConfirmRequired => ErrorSpec {
            code: "CONFIRM_REQUIRED",
            message: "Macro requires confirmation",
            retryable: false,
        },
        MacroError::Busy => ErrorSpec {
            code: "BUSY",
            message: "Macro is busy",
            retryable: true,
        },
        MacroError::Internal(_) | MacroError::InvalidConfig(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Internal error",
            retryable: false,
        },
    }
}

fn parse_stream(number: i32) -> Option<Stream> {
    match Stream::try_from(number) {
        Ok(Stream::Usage) => Some(Stream::Usage),
        Ok(Stream::System) => Some(Stream::System),
        Ok(Stream::Macros) => Some(Stream::Macros),
        Ok(Stream::Media) => Some(Stream::Media),
        Ok(Stream::Config) => Some(Stream::Config),
        _ => None,
    }
}

/// The scope a stream needs. `None` for streams that carry no secrets.
fn scope_for_stream(stream: Stream) -> Option<Scope> {
    match stream {
        Stream::Usage => Some(Scope::UsageRead),
        Stream::System => Some(Scope::SystemRead),
        Stream::Macros => Some(Scope::MacrosRead),
        Stream::Media => Some(Scope::SystemRead),
        Stream::Config => None,
        Stream::Unspecified => Some(Scope::Unspecified),
    }
}

async fn send_ack(out_tx: &mpsc::Sender<Message>, id: u64) -> Result<(), RouterError> {
    let response = Response {
        id,
        ok: true,
        error: None,
        result: Some(response::Result::Ack(Ack {})),
    };
    send_response(out_tx, response).await
}

async fn send_error_response(
    out_tx: &mpsc::Sender<Message>,
    id: u64,
    spec: ErrorSpec,
) -> Result<(), RouterError> {
    send_error_with_message(out_tx, id, spec.code, spec.message, spec.retryable).await
}

async fn send_error_with_message(
    out_tx: &mpsc::Sender<Message>,
    id: u64,
    code: &str,
    message: &str,
    retryable: bool,
) -> Result<(), RouterError> {
    let response = Response {
        id,
        ok: false,
        error: Some(ProtocolError {
            code: code.to_string(),
            message: message.to_string(),
            retryable,
        }),
        result: None,
    };
    send_response(out_tx, response).await
}

/// Text for a `RATE_LIMITED` refresh error. The phone reads the wait from it.
fn rate_limited_message(retry_after_secs: u64) -> String {
    format!("Refresh rate limited; try again in {retry_after_secs}s.")
}

async fn send_response(
    out_tx: &mpsc::Sender<Message>,
    response: Response,
) -> Result<(), RouterError> {
    let envelope = Envelope {
        protocol_version: deck_protocol::PROTOCOL_VERSION,
        body: Some(envelope::Body::Response(response)),
    };
    out_tx
        .send(encode_message(&envelope))
        .await
        .map_err(|_| RouterError::Protocol("connection writer stopped"))
}

async fn send_event(out_tx: &mpsc::Sender<Message>, body: event::Body) -> Result<(), ()> {
    let envelope = Envelope {
        protocol_version: deck_protocol::PROTOCOL_VERSION,
        body: Some(envelope::Body::Event(Event { body: Some(body) })),
    };
    out_tx.send(encode_message(&envelope)).await.map_err(|_| ())
}

async fn forward_usage(
    mut rx: watch::Receiver<UsageSnapshot>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if send_event(&out_tx, event::Body::Usage(initial))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let snapshot = rx.borrow_and_update().clone();
                if send_event(&out_tx, event::Body::Usage(snapshot)).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_system(
    mut rx: watch::Receiver<Option<SystemSnapshot>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if let Some(snapshot) = initial
        && send_event(&out_tx, event::Body::System(snapshot))
            .await
            .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                let Some(snapshot) = latest else {
                    continue;
                };
                if send_event(&out_tx, event::Body::System(snapshot)).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_macros(
    mut rx: watch::Receiver<MacroList>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if send_event(&out_tx, event::Body::MacroList(initial))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                if send_event(&out_tx, event::Body::MacroList(latest)).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_config(
    mut rx: watch::Receiver<HostConfig>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if send_event(&out_tx, event::Body::HostConfig(initial))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                if send_event(&out_tx, event::Body::HostConfig(latest)).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_media(
    mut rx: watch::Receiver<Option<MediaSnapshotData>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if let Some(snapshot) = initial
        && send_event(&out_tx, event::Body::Media(snapshot.to_proto()))
            .await
            .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                let Some(snapshot) = latest else {
                    continue;
                };
                if send_event(&out_tx, event::Body::Media(snapshot.to_proto())).await.is_err() {
                    return;
                }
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
