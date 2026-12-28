//! What the small commands of the PC share with the running app: the address file in the data
//! folder (port and secret, owner-only) and one POST over loopback. Codex's hook and the
//! script door both use it.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::asks::listen::KEY_HEADER;

/// The largest answer read back.
pub const MAX_ANSWER: usize = 64 * 1024;
const ADDRESS_LIMIT: u64 = 4096;
/// How long a connection to the app may take.
pub const CONNECT_WAIT: Duration = Duration::from_secs(1);

/// The port and the secret from an address file. None when it is missing or not right.
pub fn read_address(path: &Path) -> Option<(u16, String)> {
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    file.take(ADDRESS_LIMIT).read_to_string(&mut text).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let port = u16::try_from(value.get("port")?.as_u64()?).ok()?;
    let secret = value.get("secret")?.as_str()?.to_string();
    (port != 0 && !secret.is_empty()).then_some((port, secret))
}

/// The address file, owner-only where the system has owners.
pub fn write_address(path: &Path, port: u16, secret: &str) -> std::io::Result<()> {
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
    let text = json!({"port": port, "secret": secret}).to_string();
    options.open(path)?.write_all(text.as_bytes())
}

pub fn random_secret() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// One POST of `body` to `path` on the app: the answer's body, when the status is 200. None on
/// any failure.
pub fn ask(path: &str, port: u16, secret: &str, body: &[u8], wait: Duration) -> Option<Vec<u8>> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, CONNECT_WAIT).ok()?;
    stream.set_write_timeout(Some(wait)).ok()?;
    stream.set_read_timeout(Some(wait)).ok()?;
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{KEY_HEADER}: {secret}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body).ok()?;
    let mut reply = Vec::new();
    let deadline = Instant::now() + wait;
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => reply.extend_from_slice(&chunk[..read]),
            Err(_) => return None,
        }
        if reply.len() > MAX_ANSWER || Instant::now() > deadline {
            return None;
        }
    }
    let split = reply.windows(4).position(|window| window == b"\r\n\r\n")?;
    let status_line = reply.split(|byte| *byte == b'\r').next()?;
    if !status_line.starts_with(b"HTTP/1.1 200") {
        return None;
    }
    Some(reply[split + 4..].to_vec())
}
