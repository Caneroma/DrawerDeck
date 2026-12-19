//! Artwork helpers shared by the media backends: stable ids, MIME sniffing,
//! and the `file://` and `https://` loaders with their size and path rules.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;

use super::{Artwork, MediaError};

/// Largest artwork the host sends or caches.
pub const MAX_ARTWORK_BYTES: usize = 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
const ALLOWED_MIME_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];

/// Stable id for an artwork source: the first 16 hex characters of its SHA-256.
pub fn artwork_id(source: &str) -> String {
    let digest = Sha256::digest(source.as_bytes());
    hex::encode(&digest[..8])
}

/// Identify an image from its first bytes. Returns `None` for anything that is
/// not PNG, JPEG, WebP or GIF.
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

/// Fetches an `https://` artwork URL. Returns the declared Content-Type and
/// the body. Implementations must enforce the size cap while reading.
#[async_trait]
pub trait ArtworkFetcher: Send + Sync {
    async fn fetch_https(&self, url: &str) -> Result<(String, Vec<u8>), MediaError>;
}

/// Production fetcher: shared `reqwest` client with no redirects, a 5 second
/// timeout, and a 1 MiB cap read in chunks.
pub struct ReqwestArtworkFetcher {
    client: reqwest::Client,
}

/// One client for every artwork fetch in the process.
fn shared_client() -> reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(FETCH_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap_or_else(|_| reqwest::Client::new())
        })
        .clone()
}

impl ReqwestArtworkFetcher {
    pub fn new() -> Self {
        Self {
            client: shared_client(),
        }
    }
}

impl Default for ReqwestArtworkFetcher {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ArtworkFetcher for ReqwestArtworkFetcher {
    async fn fetch_https(&self, url: &str) -> Result<(String, Vec<u8>), MediaError> {
        let mut response = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "image/*")
            .send()
            .await
            .map_err(|error| MediaError::Unavailable(format!("artwork request failed: {error}")))?;
        if !response.status().is_success() {
            return Err(MediaError::Unavailable(format!(
                "artwork HTTP status {}",
                response.status()
            )));
        }
        let declared = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| {
                value
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        if !ALLOWED_MIME_TYPES.contains(&declared.as_str()) {
            return Err(MediaError::Unavailable(format!(
                "artwork content type {declared} is not allowed"
            )));
        }
        if let Some(length) = response.content_length()
            && length > MAX_ARTWORK_BYTES as u64
        {
            return Err(MediaError::Unavailable(
                "artwork is larger than 1 MiB".into(),
            ));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| MediaError::Unavailable(format!("artwork read failed: {error}")))?
        {
            if body.len() + chunk.len() > MAX_ARTWORK_BYTES {
                return Err(MediaError::Unavailable(
                    "artwork is larger than 1 MiB".into(),
                ));
            }
            body.extend_from_slice(&chunk);
        }
        Ok((declared, body))
    }
}

/// Directories a `file://` artwork may be read from. Each root is canonicalised
/// before use, and roots that do not exist are ignored.
#[derive(Debug, Clone)]
pub struct ArtworkRoots {
    roots: Vec<PathBuf>,
}

impl ArtworkRoots {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        let roots = roots
            .into_iter()
            .filter_map(|root| std::fs::canonicalize(root).ok())
            .collect();
        Self { roots }
    }

    /// The system temp directory, `$XDG_CACHE_HOME` or `~/.cache`,
    /// `~/.local/share`, and `$XDG_RUNTIME_DIR`.
    pub fn default_roots() -> Self {
        let mut roots = vec![std::env::temp_dir()];
        roots.extend(dirs::cache_dir());
        roots.extend(dirs::data_local_dir());
        if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
            roots.push(PathBuf::from(runtime));
        }
        Self::new(roots)
    }

    /// Canonicalise `path` and return it when it lies under one of the roots.
    pub fn check(&self, path: &Path) -> Result<PathBuf, MediaError> {
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(MediaError::InvalidArgument);
        }
        let canonical = std::fs::canonicalize(path)
            .map_err(|_| MediaError::Unavailable("artwork file is missing".into()))?;
        if self.roots.iter().any(|root| canonical.starts_with(root)) {
            Ok(canonical)
        } else {
            Err(MediaError::InvalidArgument)
        }
    }
}

/// Load artwork from a `file://` or `https://` URL using the default roots and
/// the production fetcher.
pub async fn load_artwork_url(url: &str) -> Result<Artwork, MediaError> {
    load_artwork_url_with(
        url,
        &ReqwestArtworkFetcher::new(),
        &ArtworkRoots::default_roots(),
    )
    .await
}

/// Load artwork with an injected fetcher and roots, so tests stay off the network.
pub async fn load_artwork_url_with(
    url: &str,
    fetcher: &dyn ArtworkFetcher,
    roots: &ArtworkRoots,
) -> Result<Artwork, MediaError> {
    let parsed = reqwest::Url::parse(url).map_err(|_| MediaError::InvalidArgument)?;
    match parsed.scheme() {
        "file" => {
            let path = parsed
                .to_file_path()
                .map_err(|_| MediaError::InvalidArgument)?;
            let canonical = roots.check(&path)?;
            let file = tokio::fs::File::open(&canonical)
                .await
                .map_err(|_| MediaError::Unavailable("artwork file cannot be read".into()))?;
            let mut bytes = Vec::new();
            let mut limited = file.take(MAX_ARTWORK_BYTES as u64 + 1);
            limited
                .read_to_end(&mut bytes)
                .await
                .map_err(|_| MediaError::Unavailable("artwork file cannot be read".into()))?;
            validate(url, None, bytes)
        }
        "https" => {
            let (declared, bytes) = fetcher.fetch_https(url).await?;
            validate(url, Some(&declared), bytes)
        }
        _ => Err(MediaError::InvalidArgument),
    }
}

/// Check size and type, then build the artwork. The id is derived from the
/// source URL. A declared type must match the sniffed type.
fn validate(source: &str, declared: Option<&str>, bytes: Vec<u8>) -> Result<Artwork, MediaError> {
    if bytes.is_empty() {
        return Err(MediaError::Unavailable("artwork is empty".into()));
    }
    if bytes.len() > MAX_ARTWORK_BYTES {
        return Err(MediaError::Unavailable(
            "artwork is larger than 1 MiB".into(),
        ));
    }
    let sniffed = sniff_mime(&bytes)
        .ok_or_else(|| MediaError::Unavailable("artwork is not a supported image".into()))?;
    if let Some(declared) = declared
        && declared != sniffed
    {
        return Err(MediaError::Unavailable(
            "artwork type does not match its content".into(),
        ));
    }
    Ok(Artwork {
        artwork_id: artwork_id(source),
        mime_type: sniffed.to_string(),
        data: bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_id_is_sixteen_hex_characters_and_stable() {
        let id = artwork_id("Song title");
        assert_eq!(id.len(), 16);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(id, artwork_id("Song title"));
        assert_ne!(id, artwork_id("Other title"));
    }

    #[test]
    fn sniffs_each_supported_type() {
        assert_eq!(
            sniff_mime(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some("image/png")
        );
        assert_eq!(sniff_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff_mime(b"GIF87a...."), Some("image/gif"));
        assert_eq!(sniff_mime(b"GIF89a...."), Some("image/gif"));
        assert_eq!(
            sniff_mime(b"RIFF\x00\x00\x00\x00WEBPVP8 "),
            Some("image/webp")
        );
    }

    #[test]
    fn rejects_unknown_and_truncated_signatures() {
        assert_eq!(sniff_mime(b""), None);
        assert_eq!(sniff_mime(b"<html>"), None);
        assert_eq!(sniff_mime(&[0x89, 0x50, 0x4E, 0x47]), None);
        assert_eq!(sniff_mime(b"RIFF\x00\x00\x00\x00WAVE"), None);
        assert_eq!(sniff_mime(b"RIFF\x00\x00"), None);
    }

    #[test]
    fn validate_rejects_empty_oversized_and_mismatched_data() {
        let png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00];
        assert!(validate("file:///a.png", None, Vec::new()).is_err());
        assert!(validate("file:///a.png", Some("image/png"), png.clone()).is_ok());
        assert!(validate("file:///a.png", Some("image/jpeg"), png.clone()).is_err());
        let mut oversized = png;
        oversized.resize(MAX_ARTWORK_BYTES + 1, 0);
        assert!(validate("file:///a.png", None, oversized).is_err());
    }
}
