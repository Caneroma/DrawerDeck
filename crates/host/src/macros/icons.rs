//! Site icons for web macros. The window asks the site while a website button is made and on "Use its logo", the PC converts what it keeps to PNG, and stores those bytes. Phones
//! only ever receive stored PNG bytes.
//!
//! Fetch rules: only http and https; 10 second total limit; at most 3 redirects;
//! HTML is read up to 256 KiB and an icon up to 64 KiB; the image type comes from
//! its magic bytes, never from the declared type; no cookies; a plain
//! `User-Agent`. Addresses on the local network or loopback are refused unless the
//! the link's own URL already pointed there, both for redirects and for icon links.

use std::error::Error as StdError;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::Url;
use reqwest::header::{ACCEPT, CONTENT_LENGTH};
use sha2::{Digest, Sha256};
use thiserror::Error;

use super::icon_html::icon_candidates;
use crate::programs::logo::{Logo, logo_of_bytes};

pub const MAX_ICON_BYTES: usize = 64 * 1024;
/// The longest edge an icon may have after conversion. Anything larger is
/// downscaled (preserving aspect ratio) before it is re-encoded as PNG.
pub const MAX_ICON_DIMENSION: u32 = 256;
const MAX_PAGE_BYTES: usize = 256 * 1024;
const MAX_REDIRECTS: usize = 3;
const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ICON_TRIES: usize = 4;
const USER_AGENT: &str = concat!("DrawerDeck/", env!("CARGO_PKG_VERSION"));
const PAGE_ACCEPT: &str = "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5";
const ICON_ACCEPT: &str = "image/*";

/// Why a site icon could not be fetched. The messages are shown to the person at the PC.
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

/// Converts an icon's bytes to a PNG no larger than `MAX_ICON_DIMENSION` on its
/// long edge. A PNG that already fits is kept byte-for-byte; every other
/// accepted type (JPEG, GIF, WebP, ICO) is decoded and re-encoded as PNG. For an
/// ICO the best frame (highest colour depth, then largest) is used. Returns
/// `None` for anything that is not a supported image, cannot be decoded, or
/// whose result would exceed `MAX_ICON_BYTES`.
pub fn convert_icon_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mime = sniff_icon_mime(bytes)?;
    let image = image::load_from_memory(bytes).ok()?;
    let (width, height) = (image.width(), image.height());
    let long_edge = width.max(height);

    // A PNG that already fits stays exactly as fetched, so it does not lose
    // anything to a second encode.
    if mime == "image/png" && long_edge <= MAX_ICON_DIMENSION && bytes.len() <= MAX_ICON_BYTES {
        return Some(bytes.to_vec());
    }

    let rgba = image.to_rgba8();
    let rgba = if long_edge > MAX_ICON_DIMENSION {
        let (new_width, new_height) = scaled_to_fit(width, height, MAX_ICON_DIMENSION);
        image::imageops::resize(
            &rgba,
            new_width,
            new_height,
            image::imageops::FilterType::Triangle,
        )
    } else {
        rgba
    };

    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(rgba)
        .write_with_encoder(image::codecs::png::PngEncoder::new(&mut out))
        .ok()?;
    if out.len() > MAX_ICON_BYTES {
        return None;
    }
    Some(out)
}

/// New dimensions that fit `width` x `height` inside `max` on the long edge,
/// preserving aspect ratio and never dropping below one pixel.
fn scaled_to_fit(width: u32, height: u32, max: u32) -> (u32, u32) {
    let (width, height) = (u64::from(width), u64::from(height));
    if width >= height {
        (max, ((height * u64::from(max)) / width).max(1) as u32)
    } else {
        (((width * u64::from(max)) / height).max(1) as u32, max)
    }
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
    on_site(url, resolve, |bytes| {
        convert_icon_to_png(bytes).map(|data| SiteIcon {
            mime_type: "image/png",
            data,
        })
    })
    .await
}

/// The site's picture as a logo with its colour, fetched by the same rules as
/// its icon. An SVG counts where it can be drawn (Linux). Use from async code.
pub async fn fetch_logo(url: &str) -> Result<Logo, IconError> {
    fetch_logo_resolving(url, &[]).await
}

/// Like `fetch_logo`, with the mappings of `fetch_site_icon_resolving`.
pub async fn fetch_logo_resolving(
    url: &str,
    resolve: &[(&str, SocketAddr)],
) -> Result<Logo, IconError> {
    on_site(url, resolve, logo_of_bytes).await
}

/// What `make` gives of the first icon of the site that it can use.
async fn on_site<T: Send + 'static>(
    url: &str,
    resolve: &[(&str, SocketAddr)],
    make: fn(&[u8]) -> Option<T>,
) -> Result<T, IconError> {
    let page_url = parse_web_url(url)?;
    let allow_private = is_private_target(&page_url);
    let client = build_client(allow_private, resolve)?;
    let found = find_icon(&client, page_url, allow_private, make);
    match tokio::time::timeout(TOTAL_TIMEOUT, found).await {
        Ok(result) => result,
        Err(_) => Err(IconError::Unavailable),
    }
}

async fn find_icon<T: Send + 'static>(
    client: &reqwest::Client,
    page_url: Url,
    allow_private: bool,
    make: fn(&[u8]) -> Option<T>,
) -> Result<T, IconError> {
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
        // Decoding and drawing can take a while.
        if let Ok(Some(made)) = tokio::task::spawn_blocking(move || make(&image.body)).await {
            return Ok(made);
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
    use image::{ImageEncoder, Rgba, RgbaImage};

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    /// A small, deterministic RGBA image whose pixels vary so a PNG of it is a
    /// real, non-trivial image.
    fn pattern_rgba(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([
                (x.wrapping_mul(7) % 256) as u8,
                (y.wrapping_mul(11) % 256) as u8,
                (x.wrapping_add(y).wrapping_mul(13) % 256) as u8,
                255,
            ])
        })
    }

    /// High-entropy RGBA noise, deterministic, so its PNG re-encode stays over
    /// `MAX_ICON_BYTES`.
    fn noisy_rgba(width: u32, height: u32) -> RgbaImage {
        let mut data = vec![0u8; (width * height * 4) as usize];
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for chunk in data.as_chunks_mut::<4>().0 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            chunk[0] = (state >> 56) as u8;
            chunk[1] = (state >> 48) as u8;
            chunk[2] = (state >> 40) as u8;
            chunk[3] = 0xff;
        }
        RgbaImage::from_raw(width, height, data).expect("rgba buffer")
    }

    fn encode_png(img: &RgbaImage) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(
                img.as_raw(),
                img.width(),
                img.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("png encode");
        out
    }

    fn encode_jpeg(img: &RgbaImage) -> Vec<u8> {
        let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut out)
            .write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .expect("jpeg encode");
        out
    }

    fn encode_gif(img: &RgbaImage) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::gif::GifEncoder::new(&mut out)
            .write_image(
                img.as_raw(),
                img.width(),
                img.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("gif encode");
        out
    }

    fn encode_ico_png_frame(img: &RgbaImage) -> Vec<u8> {
        let frame = image::codecs::ico::IcoFrame::as_png(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("ico png frame");
        let mut out = Vec::new();
        image::codecs::ico::IcoEncoder::new(&mut out)
            .encode_images(&[frame])
            .expect("ico encode");
        out
    }

    /// A raw 32-bit bottom-up BGRA DIB (BITMAPINFOHEADER, no AND mask) for an
    /// ICO frame, the form the image crate decodes as a BMP inside an ICO.
    fn bmp_dib(img: &RgbaImage) -> Vec<u8> {
        let (width, height) = (img.width(), img.height());
        let mut dib = Vec::with_capacity(40 + (width * height * 4) as usize);
        dib.extend_from_slice(&40u32.to_le_bytes()); // header size
        dib.extend_from_slice(&(width as i32).to_le_bytes()); // width
        dib.extend_from_slice(&((height * 2) as i32).to_le_bytes()); // doubled height
        dib.extend_from_slice(&1u16.to_le_bytes()); // planes
        dib.extend_from_slice(&32u16.to_le_bytes()); // 32 bits per pixel
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&0u32.to_le_bytes()); // image size (ignored)
        dib.extend_from_slice(&0u32.to_le_bytes()); // x ppm
        dib.extend_from_slice(&0u32.to_le_bytes()); // y ppm
        dib.extend_from_slice(&0u32.to_le_bytes()); // colors used
        dib.extend_from_slice(&0u32.to_le_bytes()); // colors important
        for y in (0..height).rev() {
            for x in 0..width {
                let p = img.get_pixel(x, y);
                dib.push(p[2]); // blue
                dib.push(p[1]); // green
                dib.push(p[0]); // red
                dib.push(p[3]); // alpha
            }
        }
        dib
    }

    fn encode_ico_bmp_frame(img: &RgbaImage) -> Vec<u8> {
        let frame = image::codecs::ico::IcoFrame::with_encoded(
            bmp_dib(img),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("ico bmp frame");
        let mut out = Vec::new();
        image::codecs::ico::IcoEncoder::new(&mut out)
            .encode_images(&[frame])
            .expect("ico encode");
        out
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

    #[test]
    fn png_passthrough_is_unchanged() {
        let png = encode_png(&pattern_rgba(32, 32));
        let converted = convert_icon_to_png(&png).expect("png converts");
        assert_eq!(converted, png);
    }

    #[test]
    fn jpeg_becomes_png() {
        let jpeg = encode_jpeg(&pattern_rgba(24, 24));
        let converted = convert_icon_to_png(&jpeg).expect("jpeg converts");
        assert_eq!(sniff_icon_mime(&converted), Some("image/png"));
    }

    #[test]
    fn gif_becomes_png() {
        let gif = encode_gif(&pattern_rgba(24, 24));
        let converted = convert_icon_to_png(&gif).expect("gif converts");
        assert_eq!(sniff_icon_mime(&converted), Some("image/png"));
    }

    #[test]
    fn ico_with_png_frame_becomes_png() {
        let ico = encode_ico_png_frame(&pattern_rgba(32, 32));
        let converted = convert_icon_to_png(&ico).expect("ico png frame converts");
        assert_eq!(sniff_icon_mime(&converted), Some("image/png"));
    }

    #[test]
    fn ico_with_only_bmp_frames_becomes_png() {
        let ico = encode_ico_bmp_frame(&pattern_rgba(32, 32));
        let converted = convert_icon_to_png(&ico).expect("ico bmp frame converts");
        assert_eq!(sniff_icon_mime(&converted), Some("image/png"));
    }

    #[test]
    fn oversized_input_is_downscaled_to_256() {
        // A smooth image keeps its re-encoded PNG well under the byte budget,
        // so the downscale is what this test observes.
        let img = RgbaImage::from_fn(600, 400, |x, y| {
            Rgba([(x / 3) as u8, (y / 2) as u8, 128, 255])
        });
        let jpeg = encode_jpeg(&img);
        let converted = convert_icon_to_png(&jpeg).expect("oversized converts");
        let decoded = image::load_from_memory(&converted).expect("result decodes");
        assert_eq!(decoded.width(), MAX_ICON_DIMENSION);
        assert_eq!(decoded.height(), 170);
    }

    #[test]
    fn result_over_max_bytes_is_rejected() {
        let png = encode_png(&noisy_rgba(256, 256));
        assert!(
            png.len() > MAX_ICON_BYTES,
            "fixture should be over the budget"
        );
        assert_eq!(convert_icon_to_png(&png), None);
    }

    #[test]
    fn garbage_is_rejected() {
        assert_eq!(convert_icon_to_png(b"not an image"), None);
        assert_eq!(convert_icon_to_png(b""), None);
    }
}
