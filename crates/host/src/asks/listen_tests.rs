//! The listener that Claude Code's hook calls: loopback only, the secret in a header, no
//! `Origin`, the right `Host`, one path, a size limit, at most 16 at a time. Whatever is not an
//! answer gets an empty 200, which Claude Code reads as "ask on the PC". Nothing here allows.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{AskFn, Listener, MAX_AT_ONCE, MAX_BODY, PATH, Reply, start};

const SECRET: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn answering(reply: Reply) -> AskFn {
    Arc::new(move |_body, _closed| {
        let reply = reply.clone();
        Box::pin(async move { reply }) as Pin<Box<dyn Future<Output = Reply> + Send>>
    })
}

async fn listener(ask: AskFn) -> Listener {
    start(None, SECRET.to_string(), ask)
        .await
        .expect("listening")
}

/// Sends a raw request and returns the whole answer as text.
async fn send(port: u16, head: &str, body: &[u8]) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connected");
    stream.write_all(head.as_bytes()).await.expect("head");
    stream.write_all(body).await.expect("body");
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    String::from_utf8_lossy(&answer).into_owned()
}

fn request(port: u16, extra: &str, secret: &str, body: &[u8]) -> String {
    format!(
        "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         X-DrawerDeck-Key: {secret}\r\nContent-Length: {}\r\n{extra}\r\n",
        body.len()
    )
}

fn status(answer: &str) -> &str {
    answer.lines().next().unwrap_or_default()
}

fn body_of(answer: &str) -> &str {
    answer.split("\r\n\r\n").nth(1).unwrap_or_default()
}

#[tokio::test]
async fn the_listener_is_on_loopback_only_and_keeps_its_port() {
    let dir = tempfile::tempdir().expect("temp dir");
    let port_file = dir.path().join("asks-port");
    let first = start(Some(port_file.clone()), SECRET.to_string(), answering(None))
        .await
        .expect("listening");
    assert!(first.addr.ip().is_loopback());
    let port = first.addr.port();
    drop(first);
    let second = start(Some(port_file), SECRET.to_string(), answering(None))
        .await
        .expect("listening again");
    assert_eq!(second.addr.port(), port, "the same port as before");
}

#[tokio::test]
async fn a_request_without_the_right_secret_is_refused() {
    let l = listener(answering(Some("{}".to_string()))).await;
    let port = l.addr.port();
    let wrong = format!("{:0>64}", "1");
    let answer = send(port, &request(port, "", &wrong, b"{}"), b"{}").await;
    assert_eq!(status(&answer), "HTTP/1.1 403 Forbidden");
    let none = send(
        port,
        &format!("POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 2\r\n\r\n"),
        b"{}",
    )
    .await;
    assert_eq!(status(&none), "HTTP/1.1 403 Forbidden", "no secret at all");
}

#[tokio::test]
async fn an_origin_or_another_host_is_refused() {
    let l = listener(answering(Some("{}".to_string()))).await;
    let port = l.addr.port();
    let origin = send(
        port,
        &request(port, "Origin: https://example.org\r\n", SECRET, b"{}"),
        b"{}",
    )
    .await;
    assert_eq!(status(&origin), "HTTP/1.1 403 Forbidden");
    let other_host = format!(
        "POST {PATH} HTTP/1.1\r\nHost: localhost:{port}\r\nX-DrawerDeck-Key: {SECRET}\r\nContent-Length: 2\r\n\r\n"
    );
    let answer = send(port, &other_host, b"{}").await;
    assert_eq!(status(&answer), "HTTP/1.1 403 Forbidden");
}

#[tokio::test]
async fn only_the_one_path_by_post_is_answered_and_a_big_body_is_refused() {
    let l = listener(answering(None)).await;
    let port = l.addr.port();
    let other_path = format!(
        "POST /other HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-DrawerDeck-Key: {SECRET}\r\nContent-Length: 2\r\n\r\n"
    );
    assert_ne!(
        status(&send(port, &other_path, b"{}").await),
        "HTTP/1.1 200 OK"
    );
    let big = vec![b'a'; MAX_BODY + 1];
    let head = format!(
        "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-DrawerDeck-Key: {SECRET}\r\nContent-Length: {}\r\n\r\n",
        big.len()
    );
    assert_eq!(
        status(&send(port, &head, &big).await),
        "HTTP/1.1 400 Bad Request"
    );
}

#[tokio::test]
async fn no_decision_is_an_empty_200_and_a_decision_is_its_json() {
    let silent = listener(answering(None)).await;
    let port = silent.addr.port();
    let answer = send(port, &request(port, "", SECRET, b"{}"), b"{}").await;
    assert_eq!(status(&answer), "HTTP/1.1 200 OK");
    assert_eq!(body_of(&answer), "", "silence");

    let decided = r#"{"hookSpecificOutput":{"decision":{"behavior":"deny"}}}"#;
    let speaking = listener(answering(Some(decided.to_string()))).await;
    let port = speaking.addr.port();
    let answer = send(port, &request(port, "", SECRET, b"{}"), b"{}").await;
    assert_eq!(body_of(&answer), decided);
}

#[tokio::test]
async fn a_panic_in_the_worker_is_silence_and_never_an_allow() {
    let panicking: AskFn = Arc::new(|_body, _closed| {
        Box::pin(async move {
            let reply: Reply = None;
            if reply.is_none() {
                panic!("the worker fails");
            }
            reply
        }) as Pin<Box<dyn Future<Output = Reply> + Send>>
    });
    let l = listener(panicking).await;
    let port = l.addr.port();
    let answer = send(port, &request(port, "", SECRET, b"{}"), b"{}").await;
    assert_eq!(status(&answer), "HTTP/1.1 200 OK");
    assert!(!body_of(&answer).contains("allow"), "{answer}");
}

#[tokio::test]
async fn no_more_than_sixteen_are_at_once_and_the_rest_are_refused_at_once() {
    let (release_tx, release_rx) = tokio::sync::watch::channel(false);
    let waiting: AskFn = Arc::new(move |_body, _closed| {
        let mut release = release_rx.clone();
        Box::pin(async move {
            let _ = release.wait_for(|done| *done).await;
            None
        }) as Pin<Box<dyn Future<Output = Reply> + Send>>
    });
    let l = listener(waiting).await;
    let port = l.addr.port();
    let mut held = Vec::new();
    for _ in 0..MAX_AT_ONCE {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connected");
        stream
            .write_all(request(port, "", SECRET, b"{}").as_bytes())
            .await
            .expect("head");
        stream.write_all(b"{}").await.expect("body");
        held.push(stream);
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let refused = send(port, &request(port, "", SECRET, b"{}"), b"{}").await;
    assert_eq!(status(&refused), "HTTP/1.1 503 Service Unavailable");
    let _ = release_tx.send(true);
}
