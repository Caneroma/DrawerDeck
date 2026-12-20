//! Site icons for web macros. The PC asks the site once, when the owner saves
//! the macro, and keeps the image. Phones only ever receive stored bytes.
//!
//! Fetch rules: only http and https; 10 second total limit; at most 3 redirects;
//! HTML is read up to 256 KiB and an icon up to 64 KiB; the image type comes from
//! its magic bytes, never from the declared type; no cookies; a plain
//! `User-Agent`. Addresses on the local network or loopback are refused unless the
//! owner's own URL already pointed there, both for redirects and for icon links.

use std::error::Error as StdError;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::Url;
use reqwest::header::{ACCEPT, CONTENT_LENGTH};
use sha2::{Digest, Sha256};
use thiserror::Error;

use super::icon_html::icon_candidates;

pub const MAX_ICON_BYTES: usize = 64 * 1024;
const MAX_PAGE_BYTES: usize = 256 * 1024;
const MAX_REDIRECTS: usize = 3;
const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ICON_TRIES: usize = 4;
const USER_AGENT: &str = concat!("OpenDeck/", env!("CARGO_PKG_VERSION"));
const PAGE_ACCEPT: &str = "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5";
const ICON_ACCEPT: &str = "image/*";

/// Why a site icon could not be fetched. The messages are shown to the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IconError {
    #[error("Enter a web address that starts with http:// or https://.")]
    InvalidUrl,
    #[error("The site sent the icon to an address on this network, so it was skipped.")]
    PrivateAddress,
    #[error("No small image was found on that site.")]
    NotFound,
    #[error("The site could not be read. Check the address and try again.")]
    Unavailable,
}

/// A stored icon: its image type and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteIcon {
    pub mime_type: &'static str,
    pub data: Vec<u8>,
}

/// Stable id for icon bytes: the first 16 hex characters of their SHA-256.
pub fn icon_hash(bytes: &[u8]) -> String {
    hex::encode(&Sha256::digest(bytes)[..8])
}

/// True when `value` is the 16 hex character form that `icon_hash` returns.
pub fn is_icon_hash(value: &str) -> bool {
    value.len() == 16 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Image type from the first bytes: PNG, JPEG, GIF, WebP or ICO.
pub fn sniff_icon_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return Some("image/x-icon");
    }
    None
}

/// Fetches the site icon for `url`. Use this from async code.
pub async fn fetch_site_icon(url: &str) -> Result<SiteIcon, IconError> {
    fetch_site_icon_resolving(url, &[]).await
}

/// Blocking form of `fetch_site_icon`, for the desktop UI's worker threads.
pub fn fetch_site_icon_blocking(url: &str) -> Result<SiteIcon, IconError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| IconError::Unavailable)?;
    runtime.block_on(fetch_site_icon(url))
}

/// Like `fetch_site_icon`, with extra host name to address mappings. Tests use
/// this to serve a public-looking host name from a local server. The mappings
/// are applied before the network is used, so production code passes none.
pub async fn fetch_site_icon_resolving(
    url: &str,
    resolve: &[(&str, SocketAddr)],
) -> Result<SiteIcon, IconError> {
    let page_url = parse_web_url(url)?;
    let allow_private = is_private_target(&page_url);
    let client = build_client(allow_private, resolve)?;
    match tokio::time::timeout(TOTAL_TIMEOUT, find_icon(&client, page_url, allow_private)).await {
        Ok(result) => result,
        Err(_) => Err(IconError::Unavailable),
    }
}

async fn find_icon(
    client: &reqwest::Client,
    page_url: Url,
    allow_private: bool,
) -> Result<SiteIcon, IconError> {
    let page = fetch_bytes(client, page_url, PAGE_ACCEPT, MAX_PAGE_BYTES, true).await?;
    let html = String::from_utf8_lossy(&page.body);
    let mut candidates = icon_candidates(&html, &page.url);
    if let Ok(favicon) = page.url.join("/favicon.ico") {
        candidates.push(favicon);
    }

    let mut refused_as_private = false;
    for candidate in candidates.into_iter().take(MAX_ICON_TRIES) {
        if !allow_private && is_private_target(&candidate) {
            refused_as_private = true;
            continue;
        }
        let image = match fetch_bytes(client, candidate, ICON_ACCEPT, MAX_ICON_BYTES, false).await {
            Ok(image) => image,
            Err(IconError::PrivateAddress) => {
                refused_as_private = true;
                continue;
            }
            Err(_) => continue,
        };
        if let Some(mime_type) = sniff_icon_mime(&image.body) {
            return Ok(SiteIcon {
                mime_type,
                data: image.body,
            });
        }
    }
    if refused_as_private {
        Err(IconError::PrivateAddress)
    } else {
        Err(IconError::NotFound)
    }
}

/// Only http and https URLs with a host name or address are accepted.
fn parse_web_url(url: &str) -> Result<Url, IconError> {
    let parsed = Url::parse(url.trim()).map_err(|_| IconError::InvalidUrl)?;
    if !is_web_scheme(&parsed) || parsed.host_str().is_none() {
        return Err(IconError::InvalidUrl);
    }
    Ok(parsed)
}

fn is_web_scheme(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

fn build_client(
    allow_private: bool,
    resolve: &[(&str, SocketAddr)],
) -> Result<reqwest::Client, IconError> {
    let mut builder = reqwest::Client::builder()
        .timeout(TOTAL_TIMEOUT)
        .user_agent(USER_AGENT)
        .redirect(redirect_policy(allow_private));
    for (host, addr) in resolve {
        builder = builder.resolve(host, *addr);
    }
    builder.build().map_err(|_| IconError::Unavailable)
}

fn redirect_policy(allow_private: bool) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error(RedirectRefused::TooMany);
        }
        if !is_web_scheme(attempt.url()) {
            return attempt.error(RedirectRefused::Scheme);
        }
        if !allow_private && is_private_target(attempt.url()) {
            return attempt.error(RedirectRefused::Private);
        }
        attempt.follow()
    })
}

/// Why a redirect was not followed. Carried inside the reqwest error.
#[derive(Debug)]
enum RedirectRefused {
    TooMany,
    Scheme,
    Private,
}

impl fmt::Display for RedirectRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany => write!(f, "too many redirects"),
            Self::Scheme => write!(f, "redirect to a non-web address"),
            Self::Private => write!(f, "redirect to a private address"),
        }
    }
}

impl StdError for RedirectRefused {}

fn classify(error: &reqwest::Error) -> IconError {
    let mut source = StdError::source(error);
    while let Some(inner) = source {
        if let Some(refused) = inner.downcast_ref::<RedirectRefused>() {
            return match refused {
                RedirectRefused::Private => IconError::PrivateAddress,
                _ => IconError::Unavailable,
            };
        }
        source = inner.source();
    }
    IconError::Unavailable
}

struct Fetched {
    url: Url,
    body: Vec<u8>,
}

/// GET with a size limit. A page is cut at the limit; an image over the limit fails.
async fn fetch_bytes(
    client: &reqwest::Client,
    url: Url,
    accept: &str,
    limit: usize,
    cut_at_limit: bool,
) -> Result<Fetched, IconError> {
    let mut response = client
        .get(url)
        .header(ACCEPT, accept)
        .send()
        .await
        .map_err(|error| classify(&error))?;
    if !response.status().is_success() {
        return Err(IconError::Unavailable);
    }
    if !cut_at_limit
        && response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<usize>().ok())
            .is_some_and(|length| length > limit)
    {
        return Err(IconError::Unavailable);
    }
    let url = response.url().clone();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| classify(&error))? {
        let room = limit - body.len();
        if chunk.len() > room {
            if cut_at_limit {
                body.extend_from_slice(&chunk[..room]);
                break;
            }
            return Err(IconError::Unavailable);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Fetched { url, body })
}

/// True for loopback, private, link-local, unspecified and similar addresses,
/// and for host names that only make sense on this machine or its LAN. A host
/// name that resolves to such an address is not caught here.
pub fn is_private_target(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return true;
    };
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    match bare.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_private_ipv4(ip),
        Ok(IpAddr::V6(ip)) => is_private_ipv6(ip),
        Err(_) => {
            let name = bare.to_ascii_lowercase();
            name == "localhost"
                || name.ends_with(".localhost")
                || name.ends_with(".local")
                || name.ends_with(".internal")
                || !name.contains('.')
        }
    }
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || first == 0
        || (first == 100 && (second & 0xc0) == 64)
}

fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_private_ipv4(v4);
    }
    let first = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn hash_is_sixteen_hex_characters_and_checked() {
        let hash = icon_hash(b"icon bytes");
        assert_eq!(hash.len(), 16);
        assert!(is_icon_hash(&hash));
        assert_eq!(hash, icon_hash(b"icon bytes"));
        assert!(!is_icon_hash("../../etc/passwd"));
        assert!(!is_icon_hash("0123456789abcdeg"));
        assert!(!is_icon_hash("0123456789abcdef0"));
    }

    #[test]
    fn sniffs_the_five_accepted_types_and_nothing_else() {
        assert_eq!(
            sniff_icon_mime(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
            Some("image/png")
        );
        assert_eq!(
            sniff_icon_mime(&[0xff, 0xd8, 0xff, 0xe0]),
            Some("image/jpeg")
        );
        assert_eq!(sniff_icon_mime(b"GIF89a...."), Some("image/gif"));
        assert_eq!(
            sniff_icon_mime(b"RIFF\x00\x00\x00\x00WEBPVP8 "),
            Some("image/webp")
        );
        assert_eq!(sniff_icon_mime(&[0, 0, 1, 0, 1, 0]), Some("image/x-icon"));
        assert_eq!(sniff_icon_mime(b"<svg></svg>"), None);
        assert_eq!(sniff_icon_mime(b"<html>"), None);
        assert_eq!(sniff_icon_mime(b""), None);
    }

    #[test]
    fn only_http_and_https_are_accepted_as_site_addresses() {
        assert!(parse_web_url("https://example.test/").is_ok());
        assert!(parse_web_url("  http://example.test  ").is_ok());
        for bad in [
            "file:///etc/passwd",
            "ftp://example.test/",
            "javascript:alert(1)",
            "example.test",
            "",
        ] {
            assert_eq!(parse_web_url(bad), Err(IconError::InvalidUrl), "{bad}");
        }
    }

    #[test]
    fn loopback_and_lan_addresses_count_as_private() {
        for private in [
            "http://127.0.0.1/",
            "http://10.1.2.3/",
            "http://192.168.0.5:8080/",
            "http://172.16.9.9/",
            "http://169.254.1.1/",
            "http://100.64.0.1/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://localhost/",
            "http://printer.local/",
            "http://router/",
        ] {
            assert!(is_private_target(&url(private)), "{private}");
        }
        for public in [
            "https://example.com/",
            "http://93.184.216.34/",
            "http://[2606:4700::1111]/",
        ] {
            assert!(!is_private_target(&url(public)), "{public}");
        }
    }
}
