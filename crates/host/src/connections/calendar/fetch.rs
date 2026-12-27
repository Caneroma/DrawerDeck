//! The fetch of a calendar's secret address (`docs/features/connections.md`): one GET every
//! 10 minutes while it is watched, with the validators of the last read when there are
//! some. It reads at most 5 MB; a redirect to another host is not followed (Google answers
//! directly). Every answer is one of a few words, never the address and never the text of
//! an error, because the address is in the URL of each error the client makes.

use std::time::Duration;

use reqwest::header::{ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED};
use reqwest::{Client, Response, StatusCode, Url};

use super::address::Address;

/// How long one fetch may take.
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
/// The most bytes of a calendar that are read; a calendar that is bigger is read as far as this.
pub const MAX_BODY: usize = 5 * 1024 * 1024;
/// The most redirects followed, all to the same host.
const MAX_REDIRECTS: usize = 3;

/// What the last read was, to ask again only for a change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// What one fetch brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// The calendar is the same as the last read.
    NotChanged,
    /// The calendar's text and the validators to ask with next time.
    Body {
        bytes: Vec<u8>,
        validators: Validators,
    },
}

/// Why a fetch brought no calendar. Each one is a word for the window, nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The address does not open a calendar: a missing or refused page, or not a calendar.
    WrongAddress,
    /// Google asks to wait a while.
    TooOften,
    /// No connection, no name for the server, or it does not answer in time.
    NoInternet,
    /// Something else went wrong.
    Failed,
}

/// The client of the calendar: 15 seconds, and redirects only to the same host.
pub fn client() -> Client {
    Client::builder()
        .timeout(FETCH_TIMEOUT)
        .user_agent(concat!("deck-host/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let same_host = attempt.previous().last().is_some_and(|previous| {
                previous.scheme() == attempt.url().scheme()
                    && previous.host_str() == attempt.url().host_str()
            });
            if same_host && attempt.previous().len() < MAX_REDIRECTS {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .expect("valid HTTP client configuration")
}

/// One read of the calendar at `address`, asking again only for a change when there are
/// validators.
pub async fn fetch(
    client: &Client,
    address: &Address,
    validators: &Validators,
) -> Result<Fetched, Problem> {
    let url = Url::parse(address.as_str()).map_err(|_| Problem::WrongAddress)?;
    let mut request = client.get(url);
    if let Some(etag) = &validators.etag {
        request = request.header(IF_NONE_MATCH, etag.as_str());
    }
    if let Some(modified) = &validators.last_modified {
        request = request.header(IF_MODIFIED_SINCE, modified.as_str());
    }
    let mut response = request.send().await.map_err(transport)?;
    let status = response.status();
    if status == StatusCode::NOT_MODIFIED {
        return Ok(Fetched::NotChanged);
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(Problem::TooOften);
    }
    if status.is_redirection() || status.is_client_error() {
        return Err(Problem::WrongAddress);
    }
    if !status.is_success() {
        return Err(Problem::Failed);
    }
    let validators = validators_of(&response);
    let bytes = read_capped(&mut response).await?;
    if !is_calendar(&bytes) {
        return Err(Problem::WrongAddress);
    }
    Ok(Fetched::Body { bytes, validators })
}

fn validators_of(response: &Response) -> Validators {
    let text = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    Validators {
        etag: text(ETAG),
        last_modified: text(LAST_MODIFIED),
    }
}

/// The body, up to `MAX_BODY` bytes.
async fn read_capped(response: &mut Response) -> Result<Vec<u8>, Problem> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        let room = MAX_BODY - bytes.len();
        if chunk.len() >= room {
            bytes.extend_from_slice(&chunk[..room]);
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Whether the text begins as a calendar does (a byte order mark and spaces are skipped).
fn is_calendar(bytes: &[u8]) -> bool {
    let mut rest = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    while let Some((first, after)) = rest.split_first() {
        if !first.is_ascii_whitespace() {
            break;
        }
        rest = after;
    }
    rest.starts_with(b"BEGIN:VCALENDAR")
}

/// What a failed request means, without its text: the client's text names the address.
fn transport(error: reqwest::Error) -> Problem {
    if error.is_timeout() || error.is_connect() {
        Problem::NoInternet
    } else if error.is_redirect() {
        Problem::WrongAddress
    } else {
        Problem::Failed
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
