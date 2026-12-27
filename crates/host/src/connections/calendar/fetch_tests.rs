//! The fetch of the calendar against a server on 127.0.0.1 with invented data: what each
//! answer means, the validators sent back, the redirects, the 5 MB limit and a closed port.
//! Nothing reaches the internet.

use std::net::SocketAddr;

use tokio::net::TcpListener;

use crate::connections::calendar::test_server::{Canned, canned, serve};

use super::{Fetched, MAX_BODY, Problem, Validators, client, fetch};
use crate::connections::calendar::address::{Address, parse_address};

const CALENDAR: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n";

fn address(addr: SocketAddr, path: &str) -> Address {
    parse_address(&format!("http://{addr}{path}"), true).expect("a loopback test address")
}

async fn run(
    answers: Vec<Canned>,
    validators: &Validators,
) -> (Result<Fetched, Problem>, Vec<String>) {
    let (addr, heads) = serve(answers).await;
    let result = fetch(
        &client(),
        &address(addr, "/ical/private-token-7f3a/basic.ics"),
        validators,
    )
    .await;
    let heads = heads.lock().unwrap().clone();
    (result, heads)
}

#[tokio::test]
async fn a_calendar_is_read_with_its_validators() {
    let answer = canned(
        "200 OK",
        "ETag: \"v1\"\r\nLast-Modified: Sat, 26 Dec 2026 10:00:00 GMT\r\n",
        CALENDAR.as_bytes(),
    );
    let (result, _) = run(vec![answer], &Validators::default()).await;
    match result {
        Ok(Fetched::Body { bytes, validators }) => {
            assert_eq!(bytes, CALENDAR.as_bytes());
            assert_eq!(validators.etag.as_deref(), Some("\"v1\""));
            assert_eq!(
                validators.last_modified.as_deref(),
                Some("Sat, 26 Dec 2026 10:00:00 GMT")
            );
        }
        other => panic!("a calendar, got {:?}", other.map(|_| ())),
    }
}

#[tokio::test]
async fn the_validators_of_the_last_read_are_sent_back() {
    let validators = Validators {
        etag: Some("\"v1\"".into()),
        last_modified: Some("Sat, 26 Dec 2026 10:00:00 GMT".into()),
    };
    let (result, heads) = run(vec![canned("304 Not Modified", "", b"")], &validators).await;
    assert_eq!(result.unwrap(), Fetched::NotChanged);
    let head = heads[0].to_ascii_lowercase();
    assert!(head.contains("if-none-match: \"v1\""), "{head}");
    assert!(
        head.contains("if-modified-since: sat, 26 dec 2026 10:00:00 gmt"),
        "{head}"
    );
}

#[tokio::test]
async fn a_page_that_is_not_a_calendar_is_the_wrong_address() {
    let page = canned(
        "200 OK",
        "Content-Type: text/html\r\n",
        b"<html>sign in</html>",
    );
    assert_eq!(
        run(vec![page], &Validators::default()).await.0.unwrap_err(),
        Problem::WrongAddress
    );
}

#[tokio::test]
async fn an_address_that_is_not_there_or_not_allowed_is_the_wrong_address() {
    for status in ["404 Not Found", "403 Forbidden", "401 Unauthorized"] {
        let answer = canned(status, "", b"");
        assert_eq!(
            run(vec![answer], &Validators::default())
                .await
                .0
                .unwrap_err(),
            Problem::WrongAddress,
            "{status}"
        );
    }
}

#[tokio::test]
async fn too_many_asks_are_too_often_and_a_server_error_is_failed() {
    assert_eq!(
        run(
            vec![canned("429 Too Many Requests", "Retry-After: 600\r\n", b"")],
            &Validators::default()
        )
        .await
        .0
        .unwrap_err(),
        Problem::TooOften
    );
    assert_eq!(
        run(
            vec![canned("503 Service Unavailable", "", b"")],
            &Validators::default()
        )
        .await
        .0
        .unwrap_err(),
        Problem::Failed
    );
}

#[tokio::test]
async fn a_redirect_to_another_host_is_not_followed_and_is_the_wrong_address() {
    let (other, _) = serve(vec![canned("200 OK", "", CALENDAR.as_bytes())]).await;
    let redirect = canned(
        "302 Found",
        &format!("Location: http://localhost:{}/x.ics\r\n", other.port()),
        b"",
    );
    assert_eq!(
        run(vec![redirect], &Validators::default())
            .await
            .0
            .unwrap_err(),
        Problem::WrongAddress
    );
}

#[tokio::test]
async fn a_calendar_bigger_than_five_megabytes_is_read_up_to_five() {
    let mut big = CALENDAR.as_bytes().to_vec();
    big.extend(std::iter::repeat_n(b'x', MAX_BODY + 1000));
    let (result, _) = run(vec![canned("200 OK", "", &big)], &Validators::default()).await;
    match result {
        Ok(Fetched::Body { bytes, .. }) => assert_eq!(bytes.len(), MAX_BODY),
        other => panic!("a body, got {:?}", other.map(|_| ())),
    }
}

#[tokio::test]
async fn a_closed_port_is_no_internet() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let addr = listener.local_addr().expect("the address");
    drop(listener);
    let result = fetch(&client(), &address(addr, "/x.ics"), &Validators::default()).await;
    assert_eq!(result.unwrap_err(), Problem::NoInternet);
}

#[test]
fn a_problem_has_no_words_that_could_show_an_address() {
    let debug = format!("{:?}", Problem::WrongAddress);
    assert!(!debug.contains("http"));
}
