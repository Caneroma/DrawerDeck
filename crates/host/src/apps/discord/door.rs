//! The door of Discord's app on this PC: the local socket (Linux) or named pipe (Windows) where
//! its RPC answers. A frame is an opcode and a length (both 32 bit little-endian), then JSON.
//! The first door that answers the handshake is the one used. Nothing here reads a token.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// The most bytes one frame's JSON may have; a bigger one loses the connection.
pub const MAX_FRAME: usize = 1 << 20;
/// Each try to reach a door, and each answer that is waited for.
pub const WAIT: Duration = Duration::from_secs(5);
/// The most doors tried in each folder (`discord-ipc-0` to `discord-ipc-9`).
const SLOTS: usize = 10;

/// What a connection to the door is: a socket or a pipe.
pub trait Conn: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Conn for T {}

/// One open connection to Discord's RPC. A task of its own reads the frames, so that
/// `recv` can sit in a `select!` without losing bytes.
pub struct Door {
    frames: mpsc::UnboundedReceiver<Result<Frame, Lost>>,
    writer: Box<dyn AsyncWrite + Unpin + Send>,
    reader: JoinHandle<()>,
    /// The account's name from READY, when Discord sent one.
    pub user: Option<String>,
}

impl Drop for Door {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

/// One frame as it came: the opcode and the JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub op: u32,
    pub body: Value,
}

/// The connection is gone or broken: a frame too big, bad JSON, a closed door or a failed read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lost;

/// Opcodes of a frame.
pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

/// The folders where Discord's door may be on Linux: the runtime folder, then the Flatpak's and
/// the Snap's folders inside it. Empty when the runtime folder is not set.
pub fn places() -> Vec<PathBuf> {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        runtime.clone(),
        runtime.join("app/com.discordapp.Discord"),
        runtime.join("snap.discord"),
    ]
}

/// Encodes one frame.
pub fn encode(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

/// Reads one frame. A frame over `MAX_FRAME`, bad JSON or a failed read is `Lost`.
pub async fn read_frame<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Frame, Lost> {
    let mut head = [0u8; 8];
    reader.read_exact(&mut head).await.map_err(|_| Lost)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > MAX_FRAME {
        return Err(Lost);
    }
    let mut text = vec![0u8; len];
    reader.read_exact(&mut text).await.map_err(|_| Lost)?;
    let body = serde_json::from_slice(&text).map_err(|_| Lost)?;
    Ok(Frame { op, body })
}

impl Door {
    /// Wraps an open connection (a socket, a pipe, or a test's stream).
    pub fn new(conn: Box<dyn Conn>) -> Self {
        let (mut read, write) = tokio::io::split(conn);
        let (tx, frames) = mpsc::unbounded_channel();
        let reader = tokio::spawn(async move {
            loop {
                let next = read_frame(&mut read).await;
                let stop = next.is_err();
                if tx.send(next).is_err() || stop {
                    break;
                }
            }
        });
        Self {
            frames,
            writer: Box::new(write),
            reader,
            user: None,
        }
    }

    /// Sends one frame.
    pub async fn send(&mut self, op: u32, body: &Value) -> Result<(), Lost> {
        let bytes = encode(op, body);
        self.writer.write_all(&bytes).await.map_err(|_| Lost)?;
        self.writer.flush().await.map_err(|_| Lost)
    }

    /// The next frame, pings included. Cancel-safe: nothing is lost when a `select!` drops it.
    pub async fn recv(&mut self) -> Result<Frame, Lost> {
        match self.frames.recv().await {
            Some(Ok(frame)) if frame.op != CLOSE => Ok(frame),
            _ => Err(Lost),
        }
    }

    /// The handshake: `{"v": 1, "client_id"}`. True when the door answers `READY`; its user's
    /// name is kept in `user`.
    pub async fn shake(&mut self, client_id: &str) -> bool {
        let hello = json!({"v": 1, "client_id": client_id});
        if self.send(HANDSHAKE, &hello).await.is_err() {
            return false;
        }
        loop {
            match timeout(WAIT, self.recv()).await {
                Ok(Ok(frame)) if frame.op == FRAME => {
                    if frame.body["evt"] != "READY" {
                        return false;
                    }
                    self.user = frame.body["data"]["user"]["username"]
                        .as_str()
                        .map(str::to_string);
                    return true;
                }
                Ok(Ok(_)) => {}
                _ => return false,
            }
        }
    }
}

/// Opens the first door that answers the handshake: each folder's `discord-ipc-0..9` in
/// order, then Windows' named pipes. None when no Discord answers.
pub async fn open(folders: &[PathBuf], client_id: &str) -> Option<Door> {
    for folder in folders {
        for slot in 0..SLOTS {
            let path = folder.join(format!("discord-ipc-{slot}"));
            if let Some(door) = try_path(&path, client_id).await {
                return Some(door);
            }
        }
    }
    for slot in 0..SLOTS {
        if let Some(door) = try_pipe(slot, client_id).await {
            return Some(door);
        }
    }
    None
}

async fn try_path(path: &std::path::Path, client_id: &str) -> Option<Door> {
    #[cfg(unix)]
    {
        let stream = timeout(WAIT, tokio::net::UnixStream::connect(path))
            .await
            .ok()?
            .ok()?;
        answer_or_drop(Door::new(Box::new(stream)), client_id).await
    }
    #[cfg(not(unix))]
    {
        let _ = (path, client_id);
        None
    }
}

#[cfg(windows)]
async fn try_pipe(slot: usize, client_id: &str) -> Option<Door> {
    use tokio::net::windows::named_pipe::ClientOptions;
    let name = format!(r"\\.\pipe\discord-ipc-{slot}");
    let pipe = ClientOptions::new().open(&name).ok()?;
    answer_or_drop(Door::new(Box::new(pipe)), client_id).await
}

#[cfg(not(windows))]
async fn try_pipe(_slot: usize, _client_id: &str) -> Option<Door> {
    None
}

async fn answer_or_drop(mut door: Door, client_id: &str) -> Option<Door> {
    if door.shake(client_id).await {
        Some(door)
    } else {
        None
    }
}

/// The reply to a command: its data, or the error's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Data(Value),
    /// Discord answered with an error: its code and its text.
    Error(i64, String),
}

/// Sends one command and waits for the reply with its nonce, skipping events and answering
/// pings. `wait` is how long the answer may take.
pub async fn call(
    door: &mut Door,
    cmd: &str,
    args: Value,
    nonce: &str,
    wait: Duration,
) -> Result<Reply, Lost> {
    call_timed(door, cmd, args, nonce, wait).await?.ok_or(Lost)
}

/// Like `call`, but `None` when no answer came within `wait` (the door is still open).
pub async fn call_timed(
    door: &mut Door,
    cmd: &str,
    args: Value,
    nonce: &str,
    wait: Duration,
) -> Result<Option<Reply>, Lost> {
    door.send(FRAME, &json!({"cmd": cmd, "args": args, "nonce": nonce}))
        .await?;
    let answer = async {
        loop {
            let got = door.recv().await?;
            match got.op {
                PING => door.send(PONG, &got.body).await?,
                FRAME if got.body["nonce"] == nonce => {
                    return Ok(if got.body["evt"] == "ERROR" {
                        Reply::Error(
                            got.body["data"]["code"].as_i64().unwrap_or_default(),
                            got.body["data"]["message"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string(),
                        )
                    } else {
                        Reply::Data(got.body["data"].clone())
                    });
                }
                _ => {}
            }
        }
    };
    timeout(wait, answer).await.ok().transpose()
}
