//! Site icon fetching against a local tokio TCP server on a random port. The
//! public-looking host names used here are mapped to that server with `resolve`,
//! so no test touches the real network.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use deck_host::macros::icons::{
    IconError, MAX_ICON_BYTES, convert_icon_to_png, fetch_logo_resolving, fetch_site_icon,
    fetch_site_icon_blocking, fetch_site_icon_resolving,
};
use image::ImageEncoder;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PNG_SIGNATURE: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const SITE: &str = "site.example.test";

/// A real, small PNG, so the host's icon conversion can decode what it keeps.
fn png_fixture() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 120, 200, 255]));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), 16, 16, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

/// A real ICO (with a PNG frame), decoded by the host and converted to PNG.
fn ico_fixture() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 120, 200, 255]));
    let frame =
        image::codecs::ico::IcoFrame::as_png(img.as_raw(), 16, 16, image::ExtendedColorType::Rgba8)
            .unwrap();
    let mut out = Vec::new();
    image::codecs::ico::IcoEncoder::new(&mut out)
        .encode_images(&[frame])
        .unwrap();
    out
}

/// A real JPEG, decoded by the host and converted to PNG.
fn jpeg_fixture() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 120, 200, 255]));
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut out)
        .write_image(rgb.as_raw(), 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

/// A deterministic noisy JPEG that passes the 64 KiB fetch cap but whose PNG
/// re-encode exceeds it, so the host must skip it.
fn noisy_jpeg_fixture() -> Vec<u8> {
    let (width, height) = (200u32, 200u32);
    let mut rgb = vec![0u8; (width * height * 3) as usize];
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for chunk in rgb.as_chunks_mut::<3>().0 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        chunk[0] = (state >> 56) as u8;
        chunk[1] = (state >> 48) as u8;
        chunk[2] = (state >> 40) as u8;
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 50)
        .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

#[derive(Clone)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn html(body: &str) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
            body: body.as_bytes().to_vec(),
        }
    }

    fn image(body: &[u8]) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type".into(), "image/png".into())],
            body: body.to_vec(),
        }
    }

    fn redirect(location: &str) -> Self {
        Self {
            status: 302,
            headers: vec![("Location".into(), location.into())],
            body: Vec::new(),
        }
    }

    fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: b"nope".to_vec(),
        }
    }
}

struct Site {
    addr: SocketAddr,
    hits: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn url(&self, path: &str) -> String {
        format!("http://{SITE}:{}{path}", self.addr.port())
    }

    fn hit(&self, path: &str) -> bool {
        self.hits.lock().unwrap().iter().any(|hit| hit == path)
    }

    fn pins(&self) -> Vec<(&'static str, SocketAddr)> {
        vec![(SITE, self.addr), ("cdn.example.test", self.addr)]
    }
}

/// Serves `routes` on 127.0.0.1 with a random port. Unknown paths get a 404.
/// `{PORT}` in a body is replaced with the server's port.
async fn serve(routes: Vec<(&str, Reply)>) -> Site {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let port = addr.port().to_string();
    let routes: HashMap<String, Reply> = routes
        .into_iter()
        .map(|(path, mut reply)| {
            if let Ok(text) = String::from_utf8(reply.body.clone()) {
                reply.body = text.replace("{PORT}", &port).into_bytes();
            }
            (path.to_string(), reply)
        })
        .collect();
    let hits = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&hits);
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let routes = routes.clone();
            let log = Arc::clone(&log);
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut chunk = [0u8; 1024];
                while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < 16384 {
                    match socket.read(&mut chunk).await {
                        Ok(0) | Err(_) => break,
                        Ok(read) => head.extend_from_slice(&chunk[..read]),
                    }
                }
                let text = String::from_utf8_lossy(&head);
                let path = text
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                log.lock().unwrap().push(path.clone());
                let reply = routes
                    .get(&path)
                    .cloned()
                    .unwrap_or_else(|| Reply::status(404));
                let mut out = format!(
                    "HTTP/1.1 {} Test\r\nContent-Length: {}\r\nConnection: close\r\n",
                    reply.status,
                    reply.body.len()
                );
                for (name, value) in &reply.headers {
                    out.push_str(&format!("{name}: {value}\r\n"));
                }
                out.push_str("\r\n");
                let _ = socket.write_all(out.as_bytes()).await;
                let _ = socket.write_all(&reply.body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    Site { addr, hits }
}

fn page(links: &str) -> String {
    format!("<!doctype html><html><head>{links}</head><body>hi</body></html>")
}

#[tokio::test]
async fn apple_touch_icon_is_preferred_over_rel_icon() {
    let png = png_fixture();
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(
                r#"<link rel="icon" href="/small.png" sizes="32x32">
                   <link rel="apple-touch-icon" href="/touch.png">"#,
            )),
        ),
        ("/touch.png", Reply::image(&png)),
        ("/small.png", Reply::image(&ico_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert_eq!(icon.data, png);
    assert!(!site.hit("/small.png"));
}

#[tokio::test]
async fn relative_and_absolute_hrefs_are_fetched() {
    let site = serve(vec![
        (
            "/blog/post",
            Reply::html(&page(r#"<link rel="icon" href="../assets/icon.ico">"#)),
        ),
        ("/assets/icon.ico", Reply::image(&ico_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/blog/post"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");

    let cdn = serve(vec![
        (
            "/",
            Reply::html(&page(
                r#"<link rel="icon" href="http://cdn.example.test:{PORT}/cdn.png">"#,
            )),
        ),
        ("/cdn.png", Reply::image(&png_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&cdn.url("/"), &cdn.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
}

#[tokio::test]
async fn falls_back_to_favicon_ico_when_the_page_has_no_icon_links() {
    let site = serve(vec![
        ("/", Reply::html(&page(""))),
        ("/favicon.ico", Reply::image(&ico_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert!(icon.data.starts_with(PNG_SIGNATURE));
}

#[tokio::test]
async fn a_jpeg_candidate_is_converted_and_stored_as_png() {
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(
                r#"<link rel="icon" href="/icon.jpg">
                   <link rel="icon" href="/icon.png">"#,
            )),
        ),
        ("/icon.jpg", Reply::image(&jpeg_fixture())),
        ("/icon.png", Reply::image(&png_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert!(icon.data.starts_with(PNG_SIGNATURE));
    // The JPEG candidate is converted and stored; the later PNG is never fetched.
    assert!(site.hit("/icon.jpg"));
    assert!(!site.hit("/icon.png"));
}

#[tokio::test]
async fn a_missing_candidate_falls_through_to_the_next_one() {
    let png = png_fixture();
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(
                r#"<link rel="apple-touch-icon" href="/gone.png">
                   <link rel="icon" href="/ok.png">"#,
            )),
        ),
        ("/ok.png", Reply::image(&png)),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.data, png);
    assert!(site.hit("/gone.png"));
}

#[tokio::test]
async fn redirects_are_followed_to_the_final_page() {
    let png = png_fixture();
    let site = serve(vec![
        ("/start", Reply::redirect("/middle")),
        ("/middle", Reply::redirect("/home")),
        (
            "/home",
            Reply::html(&page(r#"<link rel="icon" href="home-icon.png">"#)),
        ),
        ("/home-icon.png", Reply::image(&png)),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/start"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.data, png);
}

#[tokio::test]
async fn a_fourth_redirect_is_refused() {
    let site = serve(vec![
        ("/a", Reply::redirect("/b")),
        ("/b", Reply::redirect("/c")),
        ("/c", Reply::redirect("/d")),
        ("/d", Reply::redirect("/home")),
        (
            "/home",
            Reply::html(&page(r#"<link rel="icon" href="/i.png">"#)),
        ),
        ("/i.png", Reply::image(&png_fixture())),
    ])
    .await;
    let error = fetch_site_icon_resolving(&site.url("/a"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::Unavailable);
    assert!(!site.hit("/home"));
}

#[tokio::test]
async fn html_beyond_256_kib_is_cut_before_its_icon_links() {
    let padding = "x".repeat(256 * 1024);
    let body = format!("<html><head>{padding}<link rel=\"icon\" href=\"/late.png\"></head></html>");
    let site = serve(vec![
        ("/", Reply::html(&body)),
        ("/late.png", Reply::image(&png_fixture())),
    ])
    .await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::NotFound);
    assert!(!site.hit("/late.png"));
}

#[tokio::test]
async fn an_icon_over_64_kib_is_refused_and_the_next_candidate_is_used() {
    let big = vec![0u8; MAX_ICON_BYTES + 1];
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(r#"<link rel="icon" href="/big.png">"#)),
        ),
        ("/big.png", Reply::image(&big)),
        ("/favicon.ico", Reply::image(&ico_fixture())),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert!(icon.data.starts_with(PNG_SIGNATURE));
}

#[tokio::test]
async fn a_reencode_over_the_budget_falls_through_to_the_next_candidate() {
    let jpeg = noisy_jpeg_fixture();
    assert!(
        jpeg.len() < MAX_ICON_BYTES,
        "the JPEG fixture must pass the fetch cap"
    );
    assert_eq!(
        convert_icon_to_png(&jpeg),
        None,
        "the PNG re-encode must exceed the budget"
    );
    let png = png_fixture();
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(
                r#"<link rel="icon" href="/heavy.jpg">
                   <link rel="icon" href="/ok.png">"#,
            )),
        ),
        ("/heavy.jpg", Reply::image(&jpeg)),
        ("/ok.png", Reply::image(&png)),
    ])
    .await;
    let icon = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert_eq!(icon.data, png);
    assert!(site.hit("/heavy.jpg"));
    assert!(site.hit("/ok.png"));
}

#[tokio::test]
async fn bytes_without_an_image_signature_are_rejected() {
    let site = serve(vec![
        (
            "/",
            Reply::html(&page(r#"<link rel="icon" href="/fake.png">"#)),
        ),
        ("/fake.png", Reply::image(b"<html>not really a png</html>")),
    ])
    .await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::NotFound);
}

#[tokio::test]
async fn a_redirect_from_a_public_site_to_a_private_address_is_refused() {
    let site = serve(vec![(
        "/",
        Reply::redirect("http://127.0.0.1:1/private-target"),
    )])
    .await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::PrivateAddress);
}

#[tokio::test]
async fn an_icon_link_to_a_private_address_is_skipped() {
    let lan = serve(vec![("/icon.png", Reply::image(&png_fixture()))]).await;
    let site = serve(vec![(
        "/",
        Reply::html(&page(&format!(
            r#"<link rel="icon" href="http://127.0.0.1:{}/icon.png">"#,
            lan.addr.port()
        ))),
    )])
    .await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::PrivateAddress);
    assert!(!lan.hit("/icon.png"));
}

#[tokio::test]
async fn an_address_entered_for_a_link_may_point_at_loopback() {
    let png = png_fixture();
    let site = serve(vec![
        ("/start", Reply::redirect("/home")),
        (
            "/home",
            Reply::html(&page(r#"<link rel="icon" href="/i.png">"#)),
        ),
        ("/i.png", Reply::image(&png)),
    ])
    .await;
    let icon = fetch_site_icon(&format!("http://127.0.0.1:{}/start", site.addr.port()))
        .await
        .unwrap();
    assert_eq!(icon.data, png);
}

#[tokio::test]
async fn a_redirect_to_a_non_web_scheme_is_refused() {
    let site = serve(vec![("/", Reply::redirect("file:///etc/passwd"))]).await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::Unavailable);
}

#[tokio::test]
async fn a_failed_page_is_reported_as_unavailable() {
    let site = serve(vec![("/", Reply::status(500))]).await;
    let error = fetch_site_icon_resolving(&site.url("/"), &site.pins())
        .await
        .unwrap_err();
    assert_eq!(error, IconError::Unavailable);
}

#[tokio::test]
async fn non_web_addresses_are_refused_before_any_connection() {
    let site = serve(vec![("/", Reply::html(&page("")))]).await;
    for url in [
        "file:///etc/passwd",
        "ftp://127.0.0.1/",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "not a url",
    ] {
        assert_eq!(
            fetch_site_icon(url).await.unwrap_err(),
            IconError::InvalidUrl,
            "{url}"
        );
    }
    assert!(site.hits.lock().unwrap().is_empty());
}

#[test]
fn the_blocking_helper_refuses_bad_addresses_without_a_network() {
    assert_eq!(
        fetch_site_icon_blocking("file:///etc/passwd"),
        Err(IconError::InvalidUrl)
    );
}

#[tokio::test]
async fn a_site_logo_has_its_colour_and_an_icon_that_shows_nothing_is_passed_over() {
    let mut clear = Vec::new();
    image::codecs::png::PngEncoder::new(&mut clear)
        .write_image(&[0; 4], 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let links = r#"<link rel="apple-touch-icon" href="/clear.png">
        <link rel="icon" href="/blue.png">"#;
    let site = serve(vec![
        ("/", Reply::html(&page(links))),
        ("/clear.png", Reply::image(&clear)),
        ("/blue.png", Reply::image(&png_fixture())),
    ])
    .await;
    let logo = fetch_logo_resolving(&site.url("/"), &site.pins())
        .await
        .expect("a logo");
    assert_eq!(logo.colour, "#74A8FF");
    assert!(logo.png.starts_with(PNG_SIGNATURE));
    assert!(site.hit("/clear.png"));
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn an_svg_site_icon_is_drawn() {
    let drawing = br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
        <rect width="8" height="8" fill="#ff2814"/></svg>"##;
    let links = r#"<link rel="icon" href="/logo.svg">"#;
    let site = serve(vec![
        ("/", Reply::html(&page(links))),
        ("/logo.svg", Reply::image(drawing)),
    ])
    .await;
    let logo = fetch_logo_resolving(&site.url("/"), &site.pins())
        .await
        .expect("a logo");
    assert_eq!(logo.colour, "#FF7A66");
}
