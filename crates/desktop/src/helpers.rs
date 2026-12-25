//! Pure helpers shared by the desktop host GUI and its unit tests.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use deck_host::config::HostSection;
use deck_host::devices::{DeviceStore, same_device_name, shown_device_name};
use qrcode::{Color, EcLevel, QrCode};

/// Maximum characters shown for an untrusted device name in the approval card.
pub const APPROVAL_DEVICE_MAX_CHARS: usize = 64;

fn is_invisible_format(ch: char) -> bool {
    matches!(
        ch as u32,
        0x200B | 0x200E | 0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF
    )
}

/// Sanitize an untrusted display string: replace control and bidi/format
/// characters with spaces, collapse whitespace, and truncate to `max_chars`
/// characters with a trailing `...`.
pub fn sanitize_display(value: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(value.len());
    let mut pending_space = false;
    for ch in value.chars() {
        let ch = if ch.is_control() || is_invisible_format(ch) {
            ' '
        } else {
            ch
        };
        if ch.is_whitespace() {
            if !cleaned.is_empty() {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            cleaned.push(' ');
            pending_space = false;
        }
        cleaned.push(ch);
    }
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    let keep = max_chars.saturating_sub(3);
    let mut bounded: String = cleaned.chars().take(keep).collect();
    while bounded.ends_with(' ') {
        bounded.pop();
    }
    bounded.push_str("...");
    bounded
}

/// Display name for the pairing request card (never empty).
pub fn display_device_name(raw: &str) -> String {
    let cleaned = sanitize_display(raw, APPROVAL_DEVICE_MAX_CHARS);
    if cleaned.is_empty() {
        "(unnamed device)".to_string()
    } else {
        cleaned
    }
}

/// Warning under a phone's pairing request.
pub const PHONE_APPROVAL_WARNING: &str =
    "Only allow if you just scanned or pasted a pairing code from this PC.";
/// Warning under a browser's pairing request. Browsers cannot prove the PC's identity.
pub const BROWSER_APPROVAL_WARNING: &str = "Only allow it if this is you.";

/// Title and warning for a pairing request card, by kind of client. The title names the device, as shown.
pub fn approval_wording(shown_name: &str, browser: bool) -> (String, &'static str) {
    let title = format!("{shown_name} wants to connect");
    if browser {
        (title, BROWSER_APPROVAL_WARNING)
    } else {
        (title, PHONE_APPROVAL_WARNING)
    }
}

/// How often the pairing token rotates and the window QR refreshes.
pub fn refresh_interval(ttl_secs: u64) -> Duration {
    Duration::from_secs(ttl_secs.saturating_sub(60).max(30))
}

/// Standard per-user Deck data directory (`~/.local/share/deck` on Linux,
/// `%LOCALAPPDATA%\deck` on Windows).
pub fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("deck")
}

/// Addresses advertised to phones for the actual bound listener address.
/// Discovery is skipped when the bound IP is loopback, matching the CLI.
pub fn advertised_addresses(
    host: &HostSection,
    local_addr: SocketAddr,
    dev: bool,
    discovered_lan: &[String],
) -> Vec<String> {
    let bind_is_loopback = local_addr.ip().is_loopback();
    let loopback_addr = bind_is_loopback.then(|| local_addr.to_string());
    select_advertised_addresses(
        host,
        &[],
        local_addr.port(),
        dev,
        bind_is_loopback,
        loopback_addr.as_deref(),
        discovered_lan,
    )
}

/// Truthful advertised-address selection with injected LAN discovery.
///
/// Explicit addresses (config first, then CLI) are always kept. A loopback
/// bind keeps the loopback listener and skips LAN discovery. A non-loopback
/// bind adds discovered LAN addresses and, in dev mode, a loopback fallback.
/// If nothing was found, `127.0.0.1:<port>` is the final fallback.
pub fn select_advertised_addresses(
    host: &HostSection,
    cli_advertise: &[String],
    port: u16,
    dev: bool,
    bind_is_loopback: bool,
    loopback_addr: Option<&str>,
    discovered_lan: &[String],
) -> Vec<String> {
    let mut addresses = Vec::new();
    for address in host.advertised_addrs.iter().chain(cli_advertise.iter()) {
        push_unique(&mut addresses, address.trim());
    }
    if bind_is_loopback {
        if let Some(address) = loopback_addr {
            push_unique(&mut addresses, address.trim());
        }
    } else {
        for address in discovered_lan {
            push_unique(&mut addresses, address.trim());
        }
        if dev {
            push_unique(&mut addresses, &format!("127.0.0.1:{port}"));
        }
    }
    if addresses.is_empty() {
        addresses.push(format!("127.0.0.1:{port}"));
    }
    addresses
}

fn push_unique(addresses: &mut Vec<String>, candidate: &str) {
    if candidate.is_empty() || addresses.iter().any(|existing| existing == candidate) {
        return;
    }
    addresses.push(candidate.to_string());
}

/// A QR code module matrix. `true` means a dark module; module `(0, 0)` is the
/// top-left of the symbol without the quiet zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    size: usize,
    modules: Vec<bool>,
}

/// A horizontal run of dark modules in one QR row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QrRun {
    pub row: usize,
    pub col: usize,
    pub len: usize,
}

impl QrMatrix {
    /// Encode a pairing URI with medium error correction.
    pub fn from_uri(uri: &str) -> Result<Self, String> {
        let code = QrCode::with_error_correction_level(uri.as_bytes(), EcLevel::M)
            .map_err(|error| format!("could not encode the pairing link as a QR code: {error}"))?;
        let size = code.width();
        let mut modules = Vec::with_capacity(size * size);
        for y in 0..size {
            for x in 0..size {
                modules.push(code[(x, y)] == Color::Dark);
            }
        }
        Ok(Self { size, modules })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.modules[y * self.size + x]
    }

    /// Horizontal runs of dark modules, used to paint crisp row-aligned rects.
    pub fn row_runs(&self) -> Vec<QrRun> {
        let mut runs = Vec::new();
        for row in 0..self.size {
            let mut col = 0;
            while col < self.size {
                if !self.is_dark(col, row) {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < self.size && self.is_dark(col, row) {
                    col += 1;
                }
                runs.push(QrRun {
                    row,
                    col: start,
                    len: col - start,
                });
            }
        }
        runs
    }
}

/// Paired device row shown in the window (never includes keys or secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    /// The name the window shows: without the browser's suffix unless another device has the same name in front.
    pub shown: String,
    pub paired_at_ms: u64,
    /// `None` until the phone has connected since sightings were recorded.
    pub last_seen_ms: Option<u64>,
    /// Stored scope grant numbers, including the PC-granted power scope.
    pub scope_numbers: Vec<i32>,
}

/// Read paired device names from `devices.json` under `data_dir`.
pub fn load_paired_devices(data_dir: &Path) -> Result<Vec<PairedDevice>, String> {
    let store = DeviceStore::load(data_dir).map_err(|error| error.to_string())?;
    let mut devices: Vec<PairedDevice> = store
        .list()
        .into_iter()
        .map(|record| PairedDevice {
            id: record.device_id,
            name: sanitize_display(&record.name, 80),
            shown: String::new(),
            paired_at_ms: record.paired_at_ms,
            last_seen_ms: record.last_seen_ms,
            scope_numbers: record.scope_numbers,
        })
        .collect();
    let names: Vec<String> = devices.iter().map(|device| device.name.clone()).collect();
    let all: Vec<&str> = names.iter().map(String::as_str).collect();
    for device in &mut devices {
        device.shown = shown_device_name(&device.name, &all);
    }
    Ok(devices)
}

/// The name of a pairing request as the window shows it: a device it replaces is not another device, and the
/// request itself counts once, so a suffix is shown only when a paired device has the same name in front.
pub fn shown_request_name(name: &str, paired: &[PairedDevice]) -> String {
    let mut all: Vec<&str> = vec![name];
    all.extend(
        paired
            .iter()
            .filter(|device| !same_device_name(&device.name, name))
            .map(|device| device.name.as_str()),
    );
    shown_device_name(name, &all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::qr::PairingInfo;

    #[test]
    fn approval_wording_names_the_device_and_says_allow() {
        assert_eq!(
            approval_wording("Chrome on Pixel", true),
            (
                "Chrome on Pixel wants to connect".to_string(),
                "Only allow it if this is you."
            )
        );
        assert_eq!(
            approval_wording("Pixel 9", false),
            (
                "Pixel 9 wants to connect".to_string(),
                "Only allow if you just scanned or pasted a pairing code from this PC."
            )
        );
    }

    fn sample_long_uri() -> String {
        let addresses = [
            "192.168.100.200:47653".to_string(),
            "10.0.0.5:47653".to_string(),
            "172.16.0.5:47653".to_string(),
        ];
        PairingInfo {
            host_id: "00000000-0000-4000-8000-000000000001",
            host_name: "Studio PC — Living Room Desk",
            addresses: &addresses,
            fingerprint_hex: &"ab".repeat(32),
            token_hex: &"cd".repeat(32),
        }
        .browser_url()
        .expect("an address is advertised")
    }

    fn assert_finder(matrix: &QrMatrix, origin_x: usize, origin_y: usize) {
        for dy in 0..7 {
            for dx in 0..7 {
                let ring = dx == 0 || dx == 6 || dy == 0 || dy == 6;
                let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                assert_eq!(
                    matrix.is_dark(origin_x + dx, origin_y + dy),
                    ring || core,
                    "finder mismatch at (+{dx}, +{dy}) from ({origin_x}, {origin_y})"
                );
            }
        }
    }

    #[test]
    fn sanitize_display_removes_control_chars_and_collapses_whitespace() {
        assert_eq!(sanitize_display("  Pixel\n\t9  Pro  ", 64), "Pixel 9 Pro");
        assert_eq!(
            sanitize_display("Pixel\r\nApprove this phone?\u{1b}[31m\u{7}", 64),
            "Pixel Approve this phone? [31m"
        );
        assert_eq!(
            sanitize_display("\u{202E}evil\u{202C} name", 64),
            "evil name"
        );
        assert_eq!(sanitize_display("   \n\t ", 64), "");
        assert_eq!(sanitize_display("客厅 🚀 desk", 64), "客厅 🚀 desk");
    }

    #[test]
    fn sanitize_display_truncates_long_names_with_ellipsis() {
        let long = "A".repeat(200);
        let bounded = sanitize_display(&long, 64);
        assert_eq!(bounded.chars().count(), 64);
        assert!(bounded.ends_with("..."));
        assert_eq!(bounded, format!("{}...", "A".repeat(61)));
        assert!(!bounded.contains(&"A".repeat(62)));

        let unicode = "客厅".repeat(40);
        let bounded = sanitize_display(&unicode, 20);
        assert_eq!(bounded.chars().count(), 20);
        assert!(bounded.ends_with("..."));
    }

    #[test]
    fn refresh_interval_is_ttl_minus_sixty_but_at_least_thirty_seconds() {
        assert_eq!(refresh_interval(300), Duration::from_secs(240));
        assert_eq!(refresh_interval(100), Duration::from_secs(40));
        assert_eq!(refresh_interval(90), Duration::from_secs(30));
        assert_eq!(refresh_interval(60), Duration::from_secs(30));
        assert_eq!(refresh_interval(10), Duration::from_secs(30));
        assert_eq!(refresh_interval(0), Duration::from_secs(30));
    }

    #[test]
    fn qr_matrix_encodes_long_uri_with_finder_patterns() {
        let uri = sample_long_uri();
        let length = uri.chars().count();
        assert!(
            (320..=360).contains(&length),
            "sample URI length was {length}"
        );
        let matrix = QrMatrix::from_uri(&uri).expect("sample URI encodes");
        assert!(matrix.size() >= 21 && matrix.size() <= 177);
        assert_eq!(matrix.size() % 4, 1);
        assert!(matrix.size() >= 65, "long URI should use a dense QR symbol");
        let dark = (0..matrix.size())
            .flat_map(|y| (0..matrix.size()).map(move |x| (x, y)))
            .filter(|&(x, y)| matrix.is_dark(x, y))
            .count();
        assert!(dark > matrix.size() * matrix.size() / 4);
        assert!(dark < matrix.size() * matrix.size() * 3 / 4);
        assert!(!matrix.is_dark(matrix.size(), 0));
        assert!(!matrix.is_dark(0, matrix.size()));
    }

    #[test]
    fn qr_matrix_has_three_intact_finder_patterns() {
        let matrix = QrMatrix::from_uri(&sample_long_uri()).expect("encodes");
        let size = matrix.size();
        assert_finder(&matrix, 0, 0);
        assert_finder(&matrix, size - 7, 0);
        assert_finder(&matrix, 0, size - 7);
        // Separator ring around the top-left finder is light.
        for i in 0..8 {
            assert!(!matrix.is_dark(7, i));
            assert!(!matrix.is_dark(i, 7));
        }
    }

    #[test]
    fn qr_row_runs_reconstruct_the_matrix() {
        let matrix =
            QrMatrix::from_uri("https://192.168.1.9:47653/#pair=test&host=test").expect("encodes");
        let size = matrix.size();
        let runs = matrix.row_runs();
        assert!(!runs.is_empty());
        let mut reconstructed = vec![false; size * size];
        for run in &runs {
            assert!(run.len > 0);
            assert!(run.col + run.len <= size);
            for col in run.col..run.col + run.len {
                let slot = &mut reconstructed[run.row * size + col];
                assert!(!*slot, "overlapping run");
                *slot = true;
            }
        }
        for y in 0..size {
            for x in 0..size {
                assert_eq!(reconstructed[y * size + x], matrix.is_dark(x, y));
            }
        }
        let row_zero: Vec<QrRun> = runs.iter().copied().filter(|r| r.row == 0).collect();
        assert_eq!(
            row_zero.first(),
            Some(&QrRun {
                row: 0,
                col: 0,
                len: 7
            })
        );
        assert_eq!(
            row_zero.last(),
            Some(&QrRun {
                row: 0,
                col: size - 7,
                len: 7
            })
        );
    }

    #[test]
    fn loopback_bind_skips_lan_discovery() {
        let discovered = vec![
            "192.168.0.123:47653".to_string(),
            "172.18.0.1:47653".to_string(),
        ];
        let addresses = select_advertised_addresses(
            &HostSection::default(),
            &[],
            47653,
            true,
            true,
            Some("127.0.0.1:47653"),
            &discovered,
        );
        assert_eq!(addresses, vec!["127.0.0.1:47653".to_string()]);

        let addr: SocketAddr = "127.0.0.1:47700".parse().unwrap();
        let via_bind = advertised_addresses(&HostSection::default(), addr, false, &discovered);
        assert_eq!(via_bind, vec!["127.0.0.1:47700".to_string()]);

        let v6: SocketAddr = "[::1]:47653".parse().unwrap();
        let via_v6 = advertised_addresses(&HostSection::default(), v6, false, &discovered);
        assert_eq!(via_v6, vec!["[::1]:47653".to_string()]);
    }

    #[test]
    fn loopback_bind_keeps_explicit_addresses_without_discovery() {
        let host = HostSection {
            advertised_addrs: vec![
                " 192.168.1.4:1234 ".to_string(),
                "192.168.1.4:1234".to_string(),
                "   ".to_string(),
            ],
            ..HostSection::default()
        };
        let addresses = select_advertised_addresses(
            &host,
            &["10.0.0.5:47653".to_string(), "10.0.0.5:47653".to_string()],
            47653,
            true,
            true,
            Some("127.0.0.1:47653"),
            &["192.168.0.123:47653".to_string()],
        );
        assert_eq!(
            addresses,
            vec![
                "192.168.1.4:1234".to_string(),
                "10.0.0.5:47653".to_string(),
                "127.0.0.1:47653".to_string(),
            ]
        );
        assert!(!addresses.iter().any(|a| a == "192.168.0.123:47653"));
    }

    #[test]
    fn non_loopback_bind_includes_discovered_explicit_and_dev_loopback() {
        let host = HostSection::default();
        let discovered = vec![
            "192.168.0.123:47653".to_string(),
            "172.18.0.1:47653".to_string(),
        ];
        let addr: SocketAddr = "0.0.0.0:47653".parse().unwrap();
        assert!(!addr.ip().is_loopback());

        let dev_addresses = advertised_addresses(&host, addr, true, &discovered);
        assert_eq!(
            dev_addresses,
            vec![
                "192.168.0.123:47653".to_string(),
                "172.18.0.1:47653".to_string(),
                "127.0.0.1:47653".to_string(),
            ]
        );

        let live_addresses = advertised_addresses(&host, addr, false, &discovered);
        assert_eq!(
            live_addresses,
            vec![
                "192.168.0.123:47653".to_string(),
                "172.18.0.1:47653".to_string(),
            ]
        );

        let host = HostSection {
            advertised_addrs: vec!["192.168.1.20:47653".to_string()],
            ..HostSection::default()
        };
        let with_explicit = select_advertised_addresses(
            &host,
            &["10.0.0.5:47653".to_string()],
            47653,
            false,
            false,
            None,
            &[
                "192.168.1.20:47653".to_string(),
                "192.168.0.123:47653".to_string(),
            ],
        );
        assert_eq!(
            with_explicit,
            vec![
                "192.168.1.20:47653".to_string(),
                "10.0.0.5:47653".to_string(),
                "192.168.0.123:47653".to_string(),
            ]
        );
    }

    #[test]
    fn advertised_addresses_fall_back_to_loopback_with_actual_port() {
        let host = HostSection::default();
        let addr: SocketAddr = "0.0.0.0:49123".parse().unwrap();
        assert_eq!(
            advertised_addresses(&host, addr, false, &[]),
            vec!["127.0.0.1:49123".to_string()]
        );
        assert_eq!(
            advertised_addresses(&host, addr, true, &[]),
            vec!["127.0.0.1:49123".to_string()]
        );
        assert_eq!(
            select_advertised_addresses(&host, &[], 49123, false, true, None, &[]),
            vec!["127.0.0.1:49123".to_string()]
        );
    }

    #[test]
    fn default_data_dir_ends_with_deck() {
        let dir = default_data_dir();
        assert_eq!(dir.file_name().and_then(|name| name.to_str()), Some("deck"));
        assert!(dir.is_absolute() || dir.starts_with("."));
    }

    #[test]
    fn a_pairing_request_shows_its_suffix_only_next_to_a_device_with_the_same_name() {
        let paired = |name: &str| PairedDevice {
            id: name.to_string(),
            name: name.to_string(),
            shown: name.to_string(),
            paired_at_ms: 1,
            last_seen_ms: None,
            scope_numbers: Vec::new(),
        };
        let iphone = [paired("iPhone (3fa9)")];
        assert_eq!(
            shown_request_name("iPhone (71c0)", &iphone),
            "iPhone (71c0)"
        );
        assert_eq!(shown_request_name("Pixel 9 (71c0)", &iphone), "Pixel 9");
        // a request that replaces the phone it is listed with is one device, shown without the suffix
        let same = [paired("iPhone (71c0)")];
        assert_eq!(shown_request_name("iPhone (71c0)", &same), "iPhone");
        assert_eq!(shown_request_name("Pixel 9", &[]), "Pixel 9");
    }

    #[test]
    fn paired_device_loading_is_read_only_and_reports_errors() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert_eq!(
            load_paired_devices(dir.path()).expect("missing is empty"),
            Vec::new()
        );

        std::fs::write(dir.path().join("devices.json"), "not json").expect("write");
        let error = load_paired_devices(dir.path()).expect_err("invalid file errors");
        assert!(error.contains("invalid devices file"), "{error}");

        std::fs::write(
            dir.path().join("devices.json"),
            r#"[{"device_id":"d1","name":"Pixel\n9","public_key_der":"AA==","scope_numbers":[1],"paired_at_ms":1700000000000}]"#,
        )
        .expect("write");
        let devices = load_paired_devices(dir.path()).expect("valid file loads");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "d1");
        assert_eq!(devices[0].name, "Pixel 9");
        assert_eq!(devices[0].paired_at_ms, 1_700_000_000_000);
        assert_eq!(devices[0].last_seen_ms, None);
        assert_eq!(devices[0].scope_numbers, vec![1]);
    }

    #[test]
    fn paired_device_loading_reads_the_stored_scope_numbers() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("devices.json"),
            r#"[{"device_id":"d1","name":"Pixel 9","public_key_der":"AA==","scope_numbers":[1,2,3,4,5,6],"paired_at_ms":1700000000000}]"#,
        )
        .expect("write");
        let devices = load_paired_devices(dir.path()).expect("valid file loads");
        assert_eq!(devices[0].scope_numbers, vec![1, 2, 3, 4, 5, 6]);
    }
}
