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
