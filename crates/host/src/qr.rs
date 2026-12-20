use crate::error::HostError;
use qrcode::{EcLevel, QrCode, render::unicode};

/// Encode the pairing payload URI described in spec §5.3.
pub fn encode_pairing_uri(
    host_id: &str,
    host_name: &str,
    addrs: &[String],
    fingerprint_hex: &str,
    token_hex: &str,
) -> String {
    let mut uri = String::from("deck://pair?v=1");
    push_pair(&mut uri, "host", host_id);
    push_pair(&mut uri, "name", host_name);
    for addr in addrs {
        push_pair(&mut uri, "addr", addr);
    }
    push_pair(&mut uri, "fp", fingerprint_hex);
    push_pair(&mut uri, "token", token_hex);
    uri
}

fn push_pair(uri: &mut String, key: &str, value: &str) {
    uri.push('&');
    uri.push_str(key);
    uri.push('=');
    uri.push_str(&percent_encode(value));
}

fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    encoded
}

/// Render a pairing URI as a printable Unicode-block terminal QR code with a
/// quiet zone.
pub fn render_terminal_qr(uri: &str) -> Result<String, HostError> {
    let code = QrCode::with_error_correction_level(uri.as_bytes(), EcLevel::M)
        .map_err(|e| HostError::Invalid(format!("could not encode QR payload: {e}")))?;
    let rendered = code
        .render::<unicode::Dense1x2>()
        .quiet_zone(true)
        .dark_color(unicode::Dense1x2::Dark)
        .light_color(unicode::Dense1x2::Light)
        .build();
    Ok(rendered)
}

/// What a pairing link is built from. The phone link and the browser link share
/// the token and the advertised addresses.
#[derive(Debug, Clone, Copy)]
pub struct PairingInfo<'a> {
    pub host_id: &'a str,
    pub host_name: &'a str,
    pub addresses: &'a [String],
    pub fingerprint_hex: &'a str,
    pub token_hex: &'a str,
}

impl PairingInfo<'_> {
    /// The `deck://` link phone apps scan or paste.
    pub fn deck_uri(&self) -> String {
        encode_pairing_uri(
            self.host_id,
            self.host_name,
            self.addresses,
            self.fingerprint_hex,
            self.token_hex,
        )
    }

    /// The link a browser opens: `https://<first advertised addr>/#pair=<token>`.
    /// The token is in the fragment, which browsers never send to the server.
    /// `None` when no address is advertised.
    pub fn browser_url(&self) -> Option<String> {
        self.addresses
            .first()
            .map(|address| format!("https://{address}/#pair={}", self.token_hex))
    }
}

#[cfg(test)]
mod pairing_info_tests {
    use super::*;

    fn info(addresses: &[String]) -> PairingInfo<'_> {
        PairingInfo {
            host_id: "host-1",
            host_name: "Studio PC",
            addresses,
            fingerprint_hex: "ab",
            token_hex: "cafe",
        }
    }

    #[test]
    fn browser_url_uses_first_address_and_keeps_token_in_fragment() {
        let addresses = vec![
            "192.168.1.9:47653".to_string(),
            "10.0.0.2:47653".to_string(),
        ];
        assert_eq!(
            info(&addresses).browser_url().as_deref(),
            Some("https://192.168.1.9:47653/#pair=cafe")
        );
    }

    #[test]
    fn browser_url_is_none_without_an_address() {
        assert_eq!(info(&[]).browser_url(), None);
    }

    #[test]
    fn deck_uri_is_unchanged_by_the_browser_link() {
        let addresses = vec!["192.168.1.9:47653".to_string()];
        let info = info(&addresses);
        assert_eq!(
            info.deck_uri(),
            encode_pairing_uri("host-1", "Studio PC", &addresses, "ab", "cafe")
        );
        assert!(info.deck_uri().starts_with("deck://pair?v=1"));
    }
}
