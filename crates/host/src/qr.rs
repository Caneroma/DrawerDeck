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

    /// The link a browser opens, carrying the app payload in its fragment so one
    /// scan pairs any phone:
    /// `https://<first advertised addr>/#pair=<token>&fp=<fingerprint>&host=<id>&name=<name>&addr=<addr>…`.
    /// Every advertised address appears as its own `addr` field; the name is
    /// percent-encoded. The fields sit in the fragment, which browsers never send
    /// to the server. `None` when no address is advertised.
    pub fn browser_url(&self) -> Option<String> {
        let first = self.addresses.first()?;
        let mut url = format!("https://{first}/#pair={}", percent_encode(self.token_hex));
        push_pair(&mut url, "fp", self.fingerprint_hex);
        push_pair(&mut url, "host", self.host_id);
        push_pair(&mut url, "name", self.host_name);
        for address in self.addresses {
            push_pair(&mut url, "addr", address);
        }
        Some(url)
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

    /// A full 64-hex fingerprint, as the fragment contract carries.
    fn fp() -> &'static str {
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    }

    /// A full 64-hex pairing token.
    fn token() -> &'static str {
        "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
    }

    /// Percent-decodes a fragment value the way the phone and the browser do.
    fn percent_decode(value: &str) -> String {
        let bytes = value.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hi = (bytes[i + 1] as char).to_digit(16).expect("hex");
                let lo = (bytes[i + 2] as char).to_digit(16).expect("hex");
                out.push((hi * 16 + lo) as u8);
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).expect("utf-8")
    }

    /// Splits the `#` fragment into its ordered, percent-decoded key/value pairs.
    fn fragment_pairs(url: &str) -> Vec<(String, String)> {
        let fragment = url.split_once('#').map(|(_, rest)| rest).unwrap_or(url);
        fragment
            .split('&')
            .map(|pair| {
                let (key, value) = pair.split_once('=').expect("key=value");
                (key.to_string(), percent_decode(value))
            })
            .collect()
    }

    #[test]
    fn browser_url_has_all_five_keys_in_order() {
        let addresses = vec!["192.168.1.9:47653".to_string()];
        let info = PairingInfo {
            host_id: "host-1",
            host_name: "Studio PC",
            addresses: &addresses,
            fingerprint_hex: fp(),
            token_hex: token(),
        };
        let url = info.browser_url().expect("browser url");
        assert!(url.starts_with("https://192.168.1.9:47653/#"));
        let pairs = fragment_pairs(&url);
        let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, vec!["pair", "fp", "host", "name", "addr"]);
        assert_eq!(pairs[0].1, token());
        assert_eq!(pairs[1].1, fp());
        assert_eq!(pairs[2].1, "host-1");
        assert_eq!(pairs[3].1, "Studio PC");
        assert_eq!(pairs[4].1, "192.168.1.9:47653");
    }

    #[test]
    fn browser_url_percent_encodes_the_name() {
        let addresses = vec!["192.168.1.9:47653".to_string()];
        let info = PairingInfo {
            host_id: "host-1",
            host_name: "Studio PC",
            addresses: &addresses,
            fingerprint_hex: fp(),
            token_hex: token(),
        };
        let url = info.browser_url().expect("browser url");
        assert!(url.contains("&name=Studio%20PC&"));
    }

    #[test]
    fn browser_url_has_one_addr_per_advertised_address() {
        let addresses = vec![
            "192.168.1.9:47653".to_string(),
            "10.0.0.2:47653".to_string(),
        ];
        let info = info(&addresses);
        let url = info.browser_url().expect("browser url");
        let addr_values: Vec<String> = fragment_pairs(&url)
            .into_iter()
            .filter(|(key, _)| key == "addr")
            .map(|(_, value)| value)
            .collect();
        assert_eq!(
            addr_values,
            vec![
                "192.168.1.9:47653".to_string(),
                "10.0.0.2:47653".to_string()
            ]
        );
    }

    #[test]
    fn browser_url_round_trips_a_name_with_spaces_ampersand_and_apostrophe() {
        let addresses = vec!["192.168.1.9:47653".to_string()];
        let info = PairingInfo {
            host_id: "host-1",
            host_name: "Rijhan's PC & Co",
            addresses: &addresses,
            fingerprint_hex: fp(),
            token_hex: token(),
        };
        let url = info.browser_url().expect("browser url");
        let name = fragment_pairs(&url)
            .into_iter()
            .find(|(key, _)| key == "name")
            .map(|(_, value)| value)
            .expect("name key");
        assert_eq!(name, "Rijhan's PC & Co");
    }

    #[test]
    fn token_only_fragment_still_parses_as_the_browser_form() {
        let plain = format!("https://192.168.1.9:47653/#pair={}", token());
        let pairs = fragment_pairs(&plain);
        assert_eq!(pairs, vec![("pair".to_string(), token().to_string())]);
        assert_eq!(pairs[0].0, "pair");
        assert_eq!(pairs[0].1, token());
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
