//! HTTP client and the host allow list. Only https to the GitHub hosts is
//! followed, for the API and for downloads. Plain http to 127.0.0.1 is allowed
//! only when a test builds the checker with `with_test_endpoints`.

use std::time::Duration;

use reqwest::Url;

use super::error::UpdateError;

pub const API_TIMEOUT: Duration = Duration::from_secs(10);
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(900);
const MAX_REDIRECTS: usize = 5;
const ALLOWED_HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// True when `url` may be requested. `plain_loopback` is set only by tests.
pub fn url_allowed(url: &Url, plain_loopback: bool) -> bool {
    match (url.scheme(), url.host_str()) {
        ("https", Some(host)) => {
            url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && ALLOWED_HOSTS.contains(&host)
        }
        ("http", Some("127.0.0.1")) => plain_loopback,
        _ => false,
    }
}

pub fn client(plain_loopback: bool) -> Result<reqwest::Client, UpdateError> {
    reqwest::Client::builder()
        .timeout(API_TIMEOUT)
        .user_agent(concat!("deck-host/", env!("CARGO_PKG_VERSION")))
        .redirect(redirect_policy(plain_loopback))
        .build()
        .map_err(|_| UpdateError::Internal)
}

/// Follows redirects only to allowed hosts. A refused redirect stops with the
/// 3xx response, which the callers report as unavailable.
fn redirect_policy(plain_loopback: bool) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS || !url_allowed(attempt.url(), plain_loopback)
        {
            attempt.stop()
        } else {
            attempt.follow()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn production_allows_only_https_github_hosts() {
        for ok in [
            "https://api.github.com/repos/a/b/releases/latest",
            "https://github.com/a/b/releases/download/v1/x",
            "https://objects.githubusercontent.com/x",
            "https://release-assets.githubusercontent.com/x",
        ] {
            assert!(url_allowed(&url(ok), false), "{ok}");
        }
        for bad in [
            "http://github.com/a",
            "https://evil.example.com/x",
            "https://github.com.evil.example/x",
            "https://github.com:8443/x",
            "https://user@github.com/x",
            "ftp://github.com/x",
            "http://127.0.0.1/x",
        ] {
            assert!(!url_allowed(&url(bad), false), "{bad}");
        }
    }

    #[test]
    fn plain_loopback_is_allowed_only_in_test_mode() {
        assert!(url_allowed(&url("http://127.0.0.1:9000/x"), true));
        assert!(!url_allowed(&url("http://localhost:9000/x"), true));
        assert!(!url_allowed(&url("http://example.com/x"), true));
    }
}
