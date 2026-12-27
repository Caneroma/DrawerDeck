//! A server on 127.0.0.1 for the calendar's tests: it answers with canned answers, in order,
//! and keeps the heads of the requests. Nothing reaches the internet.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// One canned answer: status line, extra headers and the body.
#[derive(Clone)]
pub struct Canned {
    pub status: &'static str,
    pub headers: String,
    pub body: Vec<u8>,
    /// How long the answer waits before it is sent.
    pub delay: Duration,
}

pub fn canned(status: &'static str, headers: &str, body: &[u8]) -> Canned {
    Canned {
        status,
        headers: headers.to_string(),
        body: body.to_vec(),
        delay: Duration::ZERO,
    }
}

/// The same answer, sent after `delay`.
pub fn delayed(answer: Canned, delay: Duration) -> Canned {
    Canned { delay, ..answer }
}

/// A server on 127.0.0.1 that answers each connection with the next canned answer (the last
/// one again after them), and keeps the request heads it was sent.
pub async fn serve(answers: Vec<Canned>) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let addr = listener.local_addr().expect("the address");
    let heads = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&heads);
    tokio::spawn(async move {
        let mut index = 0;
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if socket.read(&mut byte).await.unwrap_or(0) == 0 {
                    break;
                }
                head.push(byte[0]);
            }
            seen.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&head).to_string());
            let answer = answers[index.min(answers.len() - 1)].clone();
            index += 1;
            let mut out = format!(
                "HTTP/1.1 {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
                answer.status,
                answer.headers,
                answer.body.len()
            )
            .into_bytes();
            out.extend_from_slice(&answer.body);
            tokio::time::sleep(answer.delay).await;
            let _ = socket.write_all(&out).await;
            let _ = socket.shutdown().await;
        }
    });
    (addr, heads)
}
