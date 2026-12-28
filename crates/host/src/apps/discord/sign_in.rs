//! The owner's Discord app settings and tokens: `discord.json` in the data folder, owner-only,
//! and the three web calls to Discord's token address (exchange, renew, revoke). Redirects are
//! off, each call has 15 s, and an answer is read to 64 KB at most. No secret, code or token
//! reaches a log, an error text or `Debug`.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::alerts::service::unix_ms;
use crate::layout::write_atomic;

/// The file's name in the data folder.
pub const FILE_NAME: &str = "discord.json";
/// The rights the app asks for, as Discord names them.
pub const SCOPES: [&str; 5] = [
    "rpc",
    "rpc.voice.read",
    "rpc.voice.write",
    "rpc.notifications.read",
    "identify",
];
/// The redirect the code is exchanged with: Discord's own rule for a registered app.
pub const REDIRECT: &str = "http://127.0.0.1";
/// Discord's web address; a test gives a loopback address instead.
pub const WEB: &str = "https://discord.com";
const WEB_WAIT: Duration = Duration::from_secs(15);
const MAX_ANSWER: usize = 64 * 1024;
/// A token with less than this left is renewed before it is used.
const RENEW_BELOW_MS: u64 = 24 * 60 * 60 * 1000;
/// The most channels remembered as last used.
pub const MAX_LAST: usize = 25;

/// What is kept between runs. The secret and tokens stay in this file only.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stored {
    pub client_id: String,
    pub secret: String,
    #[serde(default)]
    pub access: String,
    #[serde(default)]
    pub refresh: String,
    /// When the access token ends (the PC's clock, ms).
    #[serde(default)]
    pub ends_ms: u64,
    /// Random, to make the ids the devices see; set once on first use.
    #[serde(default)]
    pub salt: String,
    /// The voice channels last joined, most recent first (Discord's ids).
    #[serde(default)]
    pub last_channels: Vec<String>,
}

impl fmt::Debug for Stored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stored")
            .field("client_id", &"<kept>")
            .field("secret", &"<hidden>")
            .field("tokens", &!self.access.is_empty())
            .finish()
    }
}

impl Stored {
    /// Whether the access token must be renewed before use.
    pub fn renew_due(&self, now_ms: u64) -> bool {
        self.ends_ms < now_ms.saturating_add(RENEW_BELOW_MS)
    }

    /// Whether the access token is kept at all.
    pub fn has_tokens(&self) -> bool {
        !self.access.is_empty()
    }
}

/// The tokens a web call brought.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub ends_ms: u64,
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tokens(<hidden>)")
    }
}

/// A web call failed: Discord refused it (HTTP 400 or 401: the code, the token or the secret is
/// not good), or it did not answer at all. One word each, nothing of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WebError {
    #[error("Discord refused it")]
    Refused,
    #[error("Discord did not answer")]
    NoAnswer,
}

/// The file could not be read as settings (missing, broken or unreadable): nothing kept.
pub fn load(dir: &Path) -> Option<Stored> {
    let text = fs::read_to_string(dir.join(FILE_NAME)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keeps `stored` in the owner-only file, replacing what was there.
pub fn save(dir: &Path, stored: &Stored) -> std::io::Result<()> {
    let text = serde_json::to_string(stored).map_err(std::io::Error::other)?;
    write_atomic(&dir.join(FILE_NAME), &text)
}

/// Deletes the file. Nothing there is not an error.
pub fn remove(dir: &Path) -> std::io::Result<()> {
    match fs::remove_file(dir.join(FILE_NAME)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// A client id: 17 to 20 digits.
pub fn valid_client_id(text: &str) -> bool {
    (17..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// A secret: 1 to 256 characters, none of them a control character.
pub fn valid_secret(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= 256 && !text.chars().any(char::is_control)
}

/// The random salt of the ids the devices see; made once and kept.
pub fn salt_of(stored: &mut Stored) -> String {
    if stored.salt.is_empty() {
        use rand::RngCore;
        let mut bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut bytes);
        stored.salt = hex::encode(bytes);
    }
    stored.salt.clone()
}

/// The web calls to Discord's token address.
pub struct Web {
    client: Client,
    base: String,
}

impl Web {
    /// The calls go to `base` (Discord's address, or a test's loopback one).
    pub fn new(base: &str) -> Self {
        let client = Client::builder()
            .timeout(WEB_WAIT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("deck-host/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("valid HTTP client configuration");
        Self {
            client,
            base: base.trim_end_matches('/').to_string(),
        }
    }

    /// Exchanges the code of AUTHORIZE for tokens.
    pub async fn exchange(
        &self,
        client_id: &str,
        secret: &str,
        code: &str,
    ) -> Result<Tokens, WebError> {
        let answer = self
            .post(
                "token",
                &[
                    ("client_id", client_id),
                    ("client_secret", secret),
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", REDIRECT),
                ],
            )
            .await?;
        tokens_of(&answer, unix_ms())
    }

    /// Renews the access token with its refresh token.
    pub async fn renew(
        &self,
        client_id: &str,
        secret: &str,
        refresh: &str,
    ) -> Result<Tokens, WebError> {
        let answer = self
            .post(
                "token",
                &[
                    ("client_id", client_id),
                    ("client_secret", secret),
                    ("grant_type", "refresh_token"),
                    ("refresh_token", refresh),
                ],
            )
            .await?;
        tokens_of(&answer, unix_ms())
    }

    /// Revokes the access token.
    pub async fn revoke(
        &self,
        client_id: &str,
        secret: &str,
        access: &str,
    ) -> Result<(), WebError> {
        self.post(
            "token/revoke",
            &[
                ("client_id", client_id),
                ("client_secret", secret),
                ("token", access),
            ],
        )
        .await
        .map(|_| ())
    }

    async fn post(&self, path: &str, pairs: &[(&str, &str)]) -> Result<Vec<u8>, WebError> {
        let url = Url::parse_with_params(&format!("{}/api/oauth2/{path}", self.base), pairs)
            .map_err(|_| WebError::NoAnswer)?;
        let body = url.query().unwrap_or_default().to_string();
        let mut answer = self
            .client
            .post(format!("{}/api/oauth2/{path}", self.base))
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|_| WebError::NoAnswer)?;
        let status = answer.status();
        if !status.is_success() {
            return Err(match status.as_u16() {
                400 | 401 => WebError::Refused,
                _ => WebError::NoAnswer,
            });
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|_| WebError::NoAnswer)? {
            if bytes.len() + chunk.len() > MAX_ANSWER {
                return Err(WebError::NoAnswer);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

/// The tokens of a token answer, the access token's end counted from `now_ms`.
pub fn tokens_of(answer: &[u8], now_ms: u64) -> Result<Tokens, WebError> {
    let value: Value = serde_json::from_slice(answer).map_err(|_| WebError::NoAnswer)?;
    let access = value["access_token"]
        .as_str()
        .ok_or(WebError::NoAnswer)?
        .to_string();
    let refresh = value["refresh_token"]
        .as_str()
        .ok_or(WebError::NoAnswer)?
        .to_string();
    let seconds = value["expires_in"].as_u64().ok_or(WebError::NoAnswer)?;
    if access.is_empty() || refresh.is_empty() {
        return Err(WebError::NoAnswer);
    }
    Ok(Tokens {
        access,
        refresh,
        ends_ms: now_ms.saturating_add(seconds.saturating_mul(1000)),
    })
}
