//! Local stand-in for GitHub used by the update tests. Plain HTTP on 127.0.0.1
//! only; the production checker never talks to it.

#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::{EncodePublicKey, LineEnding};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// One canned HTTP response.
#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Content-Length to advertise. A value larger than `body.len()` makes the
    /// server close the connection early (a truncated download).
    pub declared_len: Option<usize>,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
            declared_len: None,
        }
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: b"nope".to_vec(),
            declared_len: None,
        }
    }

    pub fn redirect(location: &str) -> Self {
        Self {
            status: 302,
            headers: vec![("Location".into(), location.into())],
            body: Vec::new(),
            declared_len: None,
        }
    }
}

/// A running fake server. `paths` records every request path in order.
pub struct FakeGitHub {
    pub base: String,
    pub paths: Arc<Mutex<Vec<String>>>,
}

impl FakeGitHub {
    pub fn requests(&self) -> Vec<String> {
        self.paths.lock().unwrap().clone()
    }

    pub fn count(&self, prefix: &str) -> usize {
        self.requests()
            .iter()
            .filter(|path| path.starts_with(prefix))
            .count()
    }
}

/// Starts the server on a random loopback port. `route` maps a request path
/// (without host) to a reply.
pub async fn serve<F>(route: F) -> FakeGitHub
where
    F: Fn(&str) -> Reply + Send + Sync + 'static,
{
    serve_at(move |_| route).await
}

/// Like `serve`, but the routes are built from the server's own base URL, so
/// release JSON can point its asset URLs back at this server.
pub async fn serve_at<B, F>(build: B) -> FakeGitHub
where
    B: FnOnce(&str) -> F,
    F: Fn(&str) -> Reply + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr: SocketAddr = listener.local_addr().expect("addr");
    let base = format!("http://{addr}");
    let route = Arc::new(build(&base));
    let paths = Arc::new(Mutex::new(Vec::new()));
    let recorded = paths.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let route = route.clone();
            let recorded = recorded.clone();
            tokio::spawn(async move {
                let path = read_request_path(&mut socket).await;
                recorded.lock().unwrap().push(path.clone());
                let reply = route(&path);
                write_reply(&mut socket, &reply).await;
            });
        }
    });
    FakeGitHub { base, paths }
}

async fn read_request_path(socket: &mut tokio::net::TcpStream) -> String {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = socket.read(&mut chunk).await.unwrap_or(0);
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") || buffer.len() > 16 * 1024 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buffer);
    text.lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_owned()
}

async fn write_reply(socket: &mut tokio::net::TcpStream, reply: &Reply) {
    let declared = reply.declared_len.unwrap_or(reply.body.len());
    let mut head = format!(
        "HTTP/1.1 {} Test\r\nContent-Length: {declared}\r\nConnection: close\r\n",
        reply.status
    );
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let _ = socket.write_all(head.as_bytes()).await;
    let _ = socket.write_all(&reply.body).await;
    let _ = socket.shutdown().await;
}

/// Deterministic throwaway release key. Never a real key.
pub fn test_signing_key() -> SigningKey {
    SigningKey::from_slice(&[7u8; 32]).expect("valid scalar")
}

/// A different throwaway key, for bad-signature tests.
pub fn other_signing_key() -> SigningKey {
    SigningKey::from_slice(&[9u8; 32]).expect("valid scalar")
}

pub fn public_pem(key: &SigningKey) -> String {
    key.verifying_key()
        .to_public_key_pem(LineEnding::LF)
        .expect("pem")
}

/// DER-encoded ECDSA signature, as `openssl dgst -sign` writes it.
pub fn sign_der(key: &SigningKey, message: &[u8]) -> Vec<u8> {
    let signature: Signature = key.sign(message);
    signature.to_der().as_bytes().to_vec()
}

pub fn sign_raw(key: &SigningKey, message: &[u8]) -> Vec<u8> {
    let signature: Signature = key.sign(message);
    signature.to_bytes().to_vec()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// A `SHA256SUMS` file listing `(name, bytes)` pairs.
pub fn sums_file(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut text = String::new();
    for (name, bytes) in entries {
        text.push_str(&format!("{}  {name}\n", sha256_hex(bytes)));
    }
    text.into_bytes()
}

/// The JSON GitHub returns from `GET /repos/<repo>/releases/latest`.
/// `asset_base` is the URL prefix the browser_download_url values use.
pub fn release_json(tag: &str, body: &str, asset_base: &str, assets: &[(&str, u64)]) -> Vec<u8> {
    let assets: Vec<serde_json::Value> = assets
        .iter()
        .map(|(name, size)| {
            serde_json::json!({
                "name": name,
                "size": size,
                "browser_download_url": format!("{asset_base}/{name}"),
            })
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({
        "tag_name": tag,
        "name": tag,
        "body": body,
        "html_url": "https://github.com/Caneroma/DrawerDeck/releases/tag/x",
        "draft": false,
        "prerelease": false,
        "assets": assets,
    }))
    .expect("json")
}
