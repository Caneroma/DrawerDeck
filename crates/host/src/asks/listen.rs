//! The local listener of Claude Code's hook: an HTTP address on this PC's loopback only, one
//! path, by POST only. A request needs the secret in its header (compared in constant time), no
//! `Origin`, and the `Host` of this listener; a body is at most 1 MB; at most 16 run at once.
//! What the asker answers goes back as its JSON; no answer is an empty 200, which Claude Code
//! reads as "ask on the PC". A panic or a closed connection is no answer either.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, oneshot};
use tokio::task::JoinHandle;

use crate::pairing::constant_time_eq;
use crate::web::{self, Response, Status};

/// The one path the hook calls.
pub const PATH: &str = "/claude/ask";
/// The header that carries the secret.
pub const KEY_HEADER: &str = "X-DrawerDeck-Key";
/// The largest body accepted.
pub const MAX_BODY: usize = 1024 * 1024;
/// How many requests run at once.
pub const MAX_AT_ONCE: usize = 16;
/// How long a body may take to arrive.
const BODY_LIMIT: Duration = Duration::from_secs(10);

/// What the asker answers: the JSON for Claude Code, or None for silence.
pub type Reply = Option<String>;

/// Answers one request: the body, and a signal that the connection was closed meanwhile.
pub type AskFn = Arc<
    dyn Fn(Vec<u8>, oneshot::Receiver<()>) -> Pin<Box<dyn Future<Output = Reply> + Send>>
        + Send
        + Sync,
>;

/// A running listener. Dropping it stops it.
pub struct Listener {
    pub addr: SocketAddr,
    task: JoinHandle<()>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Starts the listener on loopback. The port is the one kept in `port_file` when that can be
/// used, so that it stays the same; otherwise a free one, which is then kept there.
pub async fn start(port_file: Option<PathBuf>, secret: String, ask: AskFn) -> io::Result<Listener> {
    start_path(PATH, port_file, secret, ask).await
}

/// The same for another path of the same listener, as Codex's hook has (`codex_hook::PATH`).
pub async fn start_path(
    path: &'static str,
    port_file: Option<PathBuf>,
    secret: String,
    ask: AskFn,
) -> io::Result<Listener> {
    let wanted = port_file.as_deref().and_then(read_port).unwrap_or(0);
    let listener = match bind_kept(wanted).await {
        Some(listener) => listener,
        None => TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let addr = listener.local_addr()?;
    if let Some(file) = &port_file {
        write_port(file, addr.port())?;
    }
    running(listener, path, secret, ask)
}

/// Starts the listener on loopback at exactly `port`, for a switch that stays on after a restart.
/// Fails when that port cannot be had; no other port is taken.
pub async fn start_at(port: u16, secret: String, ask: AskFn) -> io::Result<Listener> {
    let listener = bind_kept(port)
        .await
        .ok_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "the port is taken"))?;
    running(listener, PATH, secret, ask)
}

fn running(
    listener: TcpListener,
    path: &'static str,
    secret: String,
    ask: AskFn,
) -> io::Result<Listener> {
    let addr = listener.local_addr()?;
    let permits = Arc::new(Semaphore::new(MAX_AT_ONCE));
    let task = tokio::spawn(accept_loop(
        listener,
        addr.port(),
        path,
        secret,
        ask,
        permits,
    ));
    Ok(Listener { addr, task })
}

/// Binds the kept port. A listener that was just stopped may still hold it for a moment, so
/// the port is tried a few times before another one is taken.
async fn bind_kept(port: u16) -> Option<TcpListener> {
    if port == 0 {
        return None;
    }
    for _ in 0..40 {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)).await {
            return Some(listener);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    None
}

async fn accept_loop(
    listener: TcpListener,
    port: u16,
    path: &'static str,
    secret: String,
    ask: AskFn,
    permits: Arc<Semaphore>,
) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let (secret, ask, permits) = (secret.clone(), Arc::clone(&ask), Arc::clone(&permits));
        tokio::spawn(async move {
            serve(stream, port, path, &secret, ask, permits).await;
        });
    }
}

async fn serve(
    mut stream: TcpStream,
    port: u16,
    path: &'static str,
    secret: &str,
    ask: AskFn,
    permits: Arc<Semaphore>,
) {
    let Ok(permit) = permits.try_acquire_owned() else {
        let _ =
            web::write_response(&mut stream, &respond(Status::Unavailable, "Busy."), false).await;
        return;
    };
    let Ok(read) = web::read_request(&mut stream).await else {
        return;
    };
    let head = read.head;
    let key_ok = head
        .header(KEY_HEADER)
        .is_some_and(|key| constant_time_eq(key.as_bytes(), secret.as_bytes()));
    let foreign = head.header("Origin").is_some()
        || head.header("Host") != Some(format!("127.0.0.1:{port}").as_str())
        || !key_ok;
    let refused = if head.method != "POST" {
        Some(respond(Status::MethodNotAllowed, "Only POST."))
    } else if head.target != path {
        Some(respond(Status::NotFound, "Not here."))
    } else if foreign {
        Some(respond(Status::Forbidden, "Refused."))
    } else {
        None
    };
    if let Some(response) = refused {
        let _ = web::write_response(&mut stream, &response, false).await;
        return;
    }
    let length = head
        .header("Content-Length")
        .and_then(|value| value.trim().parse::<usize>().ok());
    let Some(length) = length.filter(|length| *length <= MAX_BODY) else {
        let _ = web::write_response(
            &mut stream,
            &respond(Status::BadRequest, "Bad length."),
            false,
        )
        .await;
        return;
    };
    let Some(body) = read_body(&mut stream, read.buffered, length).await else {
        let _ = web::write_response(
            &mut stream,
            &respond(Status::BadRequest, "Bad body."),
            false,
        )
        .await;
        return;
    };
    let (mut reader, mut writer) = tokio::io::split(stream);
    let (closed_tx, closed_rx) = oneshot::channel();
    let watcher = tokio::spawn(async move {
        let mut scratch = [0u8; 64];
        loop {
            match reader.read(&mut scratch).await {
                Ok(0) | Err(_) => {
                    let _ = closed_tx.send(());
                    return;
                }
                Ok(_) => {}
            }
        }
    });
    // A panic in the asker ends its task alone: that is no answer, so Claude Code asks on the PC.
    let answer = tokio::spawn(ask(body, closed_rx)).await.unwrap_or(None);
    watcher.abort();
    drop(permit);
    let response = match answer {
        Some(json) => Response {
            status: Status::Ok,
            content_type: "application/json",
            body: std::borrow::Cow::Owned(json.into_bytes()),
            allow: None,
        },
        None => respond_empty(),
    };
    let _ = web::write_response(&mut writer, &response, false).await;
}

/// The body that follows the head, read up to `length` bytes.
async fn read_body<S: AsyncRead + Unpin>(
    stream: &mut S,
    buffered: Vec<u8>,
    length: usize,
) -> Option<Vec<u8>> {
    let start = buffered
        .windows(4)
        .position(|window| window == b"\r\n\r\n")?
        + 4;
    let mut body = buffered[start..].to_vec();
    let read_all = async {
        let mut chunk = [0u8; 8192];
        while body.len() < length {
            let room = (length - body.len()).min(chunk.len());
            let read = stream.read(&mut chunk[..room]).await.ok()?;
            if read == 0 {
                return None;
            }
            body.extend_from_slice(&chunk[..read]);
        }
        Some(())
    };
    tokio::time::timeout(BODY_LIMIT, read_all).await.ok()??;
    body.truncate(length);
    Some(body)
}

fn respond(status: Status, message: &str) -> Response {
    Response::page(status, message)
}

fn respond_empty() -> Response {
    Response {
        status: Status::Ok,
        content_type: "application/json",
        body: std::borrow::Cow::Borrowed(&[]),
        allow: None,
    }
}

fn read_port(path: &Path) -> Option<u16> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn write_port(path: &Path, port: u16) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options.open(path)?.write_all(port.to_string().as_bytes())
}

#[cfg(test)]
#[path = "listen_tests.rs"]
mod tests;
