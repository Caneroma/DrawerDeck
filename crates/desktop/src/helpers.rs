//! Pure helpers shared by the desktop host GUI and its unit tests.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use deck_host::config::HostSection;
use deck_host::devices::DeviceStore;
use deck_protocol::Scope;
use qrcode::{Color, EcLevel, QrCode};

/// Maximum characters shown for an untrusted device name in the approval card.
pub const APPROVAL_DEVICE_MAX_CHARS: usize = 64;
/// Maximum characters shown for an untrusted remote address in the approval card.
pub const APPROVAL_ADDRESS_MAX_CHARS: usize = 96;
/// Quiet zone around the QR modules, in modules. The QR spec requires 4.
pub const QR_QUIET_ZONE: u32 = 4;
/// Extra white padding (in logical pixels) outside the quiet zone.
pub const QR_OUTER_PAD: u32 = 8;
/// Upper bound for the QR target size, so it stays crisp and dominant.
pub const QR_MAX_TARGET_PX: f32 = 340.0;
/// Largest module size in the wide window, in logical pixels per module.
pub const QR_MAX_CELL_PX: u32 = 12;

/// Human-readable label for a requested scope, matching the CLI panel wording.
pub fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::UsageRead => "Usage limits",
        Scope::SystemRead => "PC metrics",
        Scope::MacrosRead => "Macros (view)",
        Scope::MacrosRun => "Macros (run)",
        Scope::InputControl => "Mouse & keyboard",
        Scope::Unspecified => "Unspecified access",
    }
}

/// Human-readable access list shown on the pairing request card.
pub fn access_labels(scopes: &[Scope]) -> Vec<&'static str> {
    if scopes.is_empty() {
        return vec!["No access requested"];
    }
    scopes.iter().map(|scope| scope_label(*scope)).collect()
}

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

/// Display address for the pairing request card (never empty).
pub fn display_address(raw: Option<&str>) -> String {
    let cleaned = raw
        .map(|address| sanitize_display(address, APPROVAL_ADDRESS_MAX_CHARS))
        .unwrap_or_default();
    if cleaned.is_empty() {
        "unknown address".to_string()
    } else {
        cleaned
    }
}

/// Warning under a phone's pairing request.
pub const PHONE_APPROVAL_WARNING: &str =
    "Only approve if you just scanned or pasted a pairing code from this PC.";
/// Warning under a browser's pairing request. Browsers cannot prove the PC's identity.
pub const BROWSER_APPROVAL_WARNING: &str =
    "Browsers cannot check this PC's identity. Approve only if you opened this link yourself.";

/// Title and warning for a pairing request card, by kind of client.
pub fn approval_wording(browser: bool) -> (&'static str, &'static str) {
    if browser {
        ("A browser asks to pair", BROWSER_APPROVAL_WARNING)
    } else {
        ("Pairing request", PHONE_APPROVAL_WARNING)
    }
}

/// Mode chip text, matching the CLI panel wording.
pub fn mode_label(dev: bool) -> &'static str {
    if dev {
        "Development: simulated usage, sensors, and input"
    } else {
        "Live: real providers and PC sensors"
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

/// Integer-pixel QR geometry. All modules sit on whole logical-pixel
/// boundaries so the rendered code stays crisp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QrLayout {
    pub cell_px: u32,
    pub outer_px: u32,
    pub modules_px: u32,
    pub quiet_px: u32,
    pub pad_px: u32,
}

/// Pick an integer cell size so the QR (with a 4-module quiet zone) fits inside
/// `available_width`, caps at `QR_MAX_TARGET_PX`, and never drops below one
/// pixel per module while there is room.
pub fn plan_qr_layout(matrix_modules: usize, available_width: f32) -> QrLayout {
    let available = available_width.max(64.0);
    let target = available.min(QR_MAX_TARGET_PX);
    fit_qr_layout(matrix_modules, available, target, u32::MAX)
}

/// Pick the largest integer cell size whose whole square (tile, padding and
/// quiet zone included) is at most `max_side` pixels. Modules are capped at
/// `QR_MAX_CELL_PX` and never drop below one pixel.
pub fn plan_qr_within(matrix_modules: usize, max_side: f32) -> QrLayout {
    fit_qr_layout(matrix_modules, max_side, max_side, QR_MAX_CELL_PX)
}

fn fit_qr_layout(matrix_modules: usize, limit: f32, target: f32, max_cell_px: u32) -> QrLayout {
    let cells = matrix_modules as u32 + 2 * QR_QUIET_ZONE;
    let fit = (target - 2.0 * QR_OUTER_PAD as f32) / cells as f32;
    let mut cell_px = (fit.floor() as i64).clamp(1, i64::from(max_cell_px)) as u32;
    let mut outer_px = cells * cell_px + 2 * QR_OUTER_PAD;
    while outer_px as f32 > limit && cell_px > 1 {
        cell_px -= 1;
        outer_px = cells * cell_px + 2 * QR_OUTER_PAD;
    }
    QrLayout {
        cell_px,
        outer_px,
        modules_px: matrix_modules as u32 * cell_px,
        quiet_px: QR_QUIET_ZONE * cell_px,
        pad_px: QR_OUTER_PAD,
    }
}

/// Paired device row shown in the window (never includes keys or secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    pub paired_at_ms: u64,
}

/// Read paired device names from `devices.json` under `data_dir`.
pub fn load_paired_devices(data_dir: &Path) -> Result<Vec<PairedDevice>, String> {
    let store = DeviceStore::load(data_dir).map_err(|error| error.to_string())?;
    Ok(store
        .list()
        .into_iter()
        .map(|record| PairedDevice {
            id: record.device_id,
            name: sanitize_display(&record.name, 80),
            paired_at_ms: record.paired_at_ms,
        })
        .collect())
}

/// Format a pairing timestamp as a UTC `YYYY-MM-DD` date.
pub fn format_paired_date(paired_at_ms: u64) -> Option<String> {
    let seconds = i64::try_from(paired_at_ms / 1000).ok()?;
    let datetime = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        datetime.year(),
        u8::from(datetime.month()),
        datetime.day()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::qr::encode_pairing_uri;

    #[test]
    fn approval_wording_names_browsers_and_keeps_phone_copy() {
        assert_eq!(
            approval_wording(true),
            (
                "A browser asks to pair",
                "Browsers cannot check this PC's identity. Approve only if you opened this link yourself."
            )
        );
        assert_eq!(
            approval_wording(false),
            (
                "Pairing request",
                "Only approve if you just scanned or pasted a pairing code from this PC."
            )
        );
    }

    fn sample_long_uri() -> String {
        encode_pairing_uri(
            "00000000-0000-4000-8000-000000000001",
            "Studio PC — Living Room Desk",
            &[
                "192.168.100.200:47653".to_string(),
                "10.0.0.5:47653".to_string(),
                "172.16.0.5:47653".to_string(),
            ],
            &"ab".repeat(32),
            &"cd".repeat(32),
        )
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
    fn scope_labels_match_cli_wording() {
        assert_eq!(scope_label(Scope::UsageRead), "Usage limits");
        assert_eq!(scope_label(Scope::SystemRead), "PC metrics");
        assert_eq!(scope_label(Scope::MacrosRead), "Macros (view)");
        assert_eq!(scope_label(Scope::MacrosRun), "Macros (run)");
        assert_eq!(scope_label(Scope::InputControl), "Mouse & keyboard");
        assert_eq!(scope_label(Scope::Unspecified), "Unspecified access");
        assert_eq!(
            access_labels(&[
                Scope::UsageRead,
                Scope::SystemRead,
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::InputControl,
            ]),
            vec![
                "Usage limits",
                "PC metrics",
                "Macros (view)",
                "Macros (run)",
                "Mouse & keyboard",
            ]
        );
        assert_eq!(
            access_labels(&[Scope::Unspecified]),
            vec!["Unspecified access"]
        );
        assert_eq!(access_labels(&[]), vec!["No access requested"]);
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
    fn approval_display_fields_have_safe_fallbacks() {
        assert_eq!(display_device_name("  Pixel\n9  "), "Pixel 9");
        assert_eq!(display_device_name("\u{1b}\r\n"), "(unnamed device)");
        let long = format!("Pixel\nApprove {}", "A".repeat(200));
        let name = display_device_name(&long);
        assert!(name.chars().count() <= APPROVAL_DEVICE_MAX_CHARS);
        assert!(name.ends_with("..."));
        assert!(!name.contains('\n'));

        assert_eq!(
            display_address(Some("192.168.1.50:51234")),
            "192.168.1.50:51234"
        );
        assert_eq!(display_address(None), "unknown address");
        assert_eq!(display_address(Some(" \t\n")), "unknown address");
        let address = display_address(Some(&"1".repeat(200)));
        assert_eq!(address.chars().count(), APPROVAL_ADDRESS_MAX_CHARS);
        assert!(address.ends_with("..."));
    }

    #[test]
    fn mode_labels_distinguish_live_and_development() {
        assert_eq!(mode_label(false), "Live: real providers and PC sensors");
        assert_eq!(
            mode_label(true),
            "Development: simulated usage, sensors, and input"
        );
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
            (300..=330).contains(&length),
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
        let matrix = QrMatrix::from_uri("deck://pair?v=1&host=test").expect("encodes");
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
    fn qr_layout_is_integer_aligned_with_quiet_zone_and_fits() {
        let matrix = QrMatrix::from_uri(&sample_long_uri()).expect("encodes");
        let size = matrix.size();
        for available in [120.0_f32, 200.0, 320.0, 376.0, 520.0] {
            let layout = plan_qr_layout(size, available);
            let cells = size as u32 + 2 * QR_QUIET_ZONE;
            assert!(layout.cell_px >= 1);
            assert_eq!(layout.outer_px, cells * layout.cell_px + 2 * layout.pad_px);
            assert_eq!(
                layout.outer_px,
                layout.modules_px + 2 * layout.quiet_px + 2 * layout.pad_px
            );
            assert_eq!(layout.quiet_px, QR_QUIET_ZONE * layout.cell_px);
            assert_eq!(layout.modules_px, size as u32 * layout.cell_px);
            assert_eq!(layout.pad_px, QR_OUTER_PAD);
            assert!(
                layout.outer_px as f32 <= available,
                "QR {}px must fit in {available}px",
                layout.outer_px
            );
            assert!(layout.outer_px as f32 <= QR_MAX_TARGET_PX + 2.0 * QR_OUTER_PAD as f32);
        }
        let card_layout = plan_qr_layout(size, 376.0);
        assert_eq!(
            card_layout.cell_px, 4,
            "dense URI keeps 4px modules at min width"
        );
        assert!(card_layout.outer_px >= 240, "QR stays dominant in the card");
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
    }

    #[test]
    fn paired_dates_format_as_utc_days() {
        assert_eq!(format_paired_date(0).as_deref(), Some("1970-01-01"));
        assert_eq!(
            format_paired_date(1_700_000_000_000).as_deref(),
            Some("2023-11-14")
        );
        assert_eq!(
            format_paired_date(1_700_000_000_999).as_deref(),
            Some("2023-11-14")
        );
        assert_eq!(format_paired_date(u64::MAX), None);
    }
}
