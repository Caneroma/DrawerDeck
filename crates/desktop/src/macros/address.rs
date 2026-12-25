//! The web address a button opens, as it is typed and as it is stored. What is
//! typed stays in the field; the stored address always has its scheme. Local
//! names and addresses get `http://`, all others `https://`.

/// The address to store for what was typed. Text with a scheme is kept as it is,
/// so a `ftp://` address is still refused by `url_problem`.
pub fn stored_address(typed: &str) -> String {
    let text = typed.trim();
    if text.is_empty() || has_scheme(text) {
        return text.to_string();
    }
    let scheme = if is_local(host_of(text)) {
        "http://"
    } else {
        "https://"
    };
    format!("{scheme}{text}")
}

/// The address as the Edit button field shows a stored one: `https://youtube.com`
/// reads `youtube.com`. Any other address is shown whole, and so is one that
/// would not be stored back as it is, so that showing and storing it again
/// gives the same stored address.
pub fn shown_address(stored: &str) -> String {
    match stored.strip_prefix("https://") {
        Some(rest) if !rest.is_empty() && stored_address(rest) == stored => rest.to_string(),
        _ => stored.to_string(),
    }
}

/// `name://`, where the name starts with a letter and has letters, digits, `+`, `.` or `-`.
fn has_scheme(text: &str) -> bool {
    let Some(at) = text.find("://") else {
        return false;
    };
    let name = &text[..at];
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// The name a website button gets from its address: the host without `www.`,
/// with the first part capitalised when two parts are left (`youtube.com` is
/// "Youtube"), the host as it is otherwise, and a few brands written their own
/// way. None when the address has no host yet.
pub fn website_name(typed: &str) -> Option<String> {
    let text = typed.trim();
    let without_scheme = match text.find("://") {
        Some(at) if has_scheme(text) => &text[at + 3..],
        _ => text,
    };
    let host = host_of(without_scheme).to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host.is_empty() {
        return None;
    }
    let parts: Vec<&str> = host.split('.').collect();
    let [first, _] = parts[..] else {
        return Some(host.to_string());
    };
    let brand = BRANDS.iter().find(|(lower, _)| *lower == first);
    if let Some((_, written)) = brand {
        return Some((*written).to_string());
    }
    let mut letters = first.chars();
    let capital = letters
        .next()
        .map(|c| c.to_uppercase().chain(letters).collect())
        .unwrap_or_default();
    Some(capital)
}

/// Brands that are written their own way: the first part of their address, and the name.
const BRANDS: [(&str, &str); 9] = [
    ("youtube", "YouTube"),
    ("github", "GitHub"),
    ("linkedin", "LinkedIn"),
    ("whatsapp", "WhatsApp"),
    ("tiktok", "TikTok"),
    ("paypal", "PayPal"),
    ("chatgpt", "ChatGPT"),
    ("imdb", "IMDb"),
    ("ebay", "eBay"),
];

/// The host of an address without a scheme: the text before the path, query or
/// fragment, without a port. A bracketed IPv6 address keeps its brackets.
fn host_of(text: &str) -> &str {
    let authority = text.split(['/', '?', '#']).next().unwrap_or("");
    if authority.starts_with('[') {
        return authority
            .find(']')
            .map_or(authority, |end| &authority[..=end]);
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => authority,
    }
}

/// `localhost`, a name under `.local`, an IPv4 address or the IPv6 loopback.
fn is_local(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    lower == "localhost" || lower.ends_with(".local") || lower == "[::1]" || is_ipv4(&lower)
}

fn is_ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part.parse::<u8>().is_ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_https_address_is_shown_without_the_scheme_it_is_stored_with() {
        assert_eq!(shown_address("https://youtube.com"), "youtube.com");
        assert_eq!(
            shown_address("https://youtube.com/watch?v=1"),
            "youtube.com/watch?v=1"
        );
    }

    #[test]
    fn an_address_that_does_not_come_back_the_same_is_shown_whole() {
        assert_eq!(
            shown_address("http://localhost:3000"),
            "http://localhost:3000"
        );
        assert_eq!(
            shown_address("https://localhost:3000"),
            "https://localhost:3000"
        );
        assert_eq!(
            shown_address("HTTPS://example.com/a"),
            "HTTPS://example.com/a"
        );
        assert_eq!(shown_address("https://"), "https://");
        assert_eq!(shown_address("https://http://x"), "https://http://x");
        assert_eq!(shown_address(""), "");
    }

    #[test]
    fn showing_and_storing_again_gives_the_same_address() {
        for stored in [
            "https://youtube.com",
            "http://localhost:3000",
            "https://localhost:3000",
            "ftp://example.com",
            "HTTPS://example.com/a",
            "https://",
        ] {
            assert_eq!(
                stored_address(&shown_address(stored)),
                stored,
                "round trip of {stored}"
            );
        }
    }

    #[test]
    fn an_address_without_a_scheme_gets_https() {
        assert_eq!(stored_address("youtube.com"), "https://youtube.com");
        assert_eq!(
            stored_address("  youtube.com/watch?v=1 "),
            "https://youtube.com/watch?v=1"
        );
        assert_eq!(
            stored_address("docs.example.org:8443"),
            "https://docs.example.org:8443"
        );
    }

    #[test]
    fn a_local_name_or_address_gets_http() {
        assert_eq!(stored_address("localhost:3000"), "http://localhost:3000");
        assert_eq!(stored_address("localhost"), "http://localhost");
        assert_eq!(stored_address("192.168.0.5"), "http://192.168.0.5");
        assert_eq!(
            stored_address("192.168.0.5:8080/app"),
            "http://192.168.0.5:8080/app"
        );
        assert_eq!(
            stored_address("printer.local/status"),
            "http://printer.local/status"
        );
        assert_eq!(stored_address("[::1]:8080"), "http://[::1]:8080");
    }

    #[test]
    fn an_address_with_a_scheme_is_kept_as_typed() {
        assert_eq!(stored_address("http://example.com"), "http://example.com");
        assert_eq!(
            stored_address("HTTPS://example.com/a"),
            "HTTPS://example.com/a"
        );
        assert_eq!(stored_address("ftp://example.com"), "ftp://example.com");
    }

    #[test]
    fn what_cannot_be_an_address_is_left_for_the_check_to_refuse() {
        assert_eq!(stored_address(""), "");
        assert_eq!(stored_address("   "), "");
        assert_eq!(stored_address("my site"), "https://my site");
        assert_eq!(stored_address("/just/a/path"), "https:///just/a/path");
    }

    #[test]
    fn a_website_is_named_by_its_host_without_www() {
        let name = |text| website_name(text).expect("a name");
        assert_eq!(name("youtube.com"), "YouTube");
        assert_eq!(name("https://www.youtube.com/watch?v=1"), "YouTube");
        assert_eq!(name("Www.YouTube.com"), "YouTube");
        assert_eq!(name("example.org"), "Example");
        assert_eq!(name("www.example.org"), "Example");
        assert_eq!(name("http://example.org:8080/a"), "Example");
        assert_eq!(name("docs.example.com"), "docs.example.com");
        assert_eq!(name("www.docs.example.com"), "docs.example.com");
        assert_eq!(name("192.168.0.20"), "192.168.0.20");
        assert_eq!(name("http://192.168.0.20:8080/x"), "192.168.0.20");
        assert_eq!(name("localhost:8080"), "localhost");
    }

    #[test]
    fn the_brands_written_their_own_way_keep_their_capitals() {
        let name = |text| website_name(text).expect("a name");
        assert_eq!(name("github.com"), "GitHub");
        assert_eq!(name("linkedin.com"), "LinkedIn");
        assert_eq!(name("whatsapp.com"), "WhatsApp");
        assert_eq!(name("tiktok.com"), "TikTok");
        assert_eq!(name("paypal.com"), "PayPal");
        assert_eq!(name("chatgpt.com"), "ChatGPT");
        assert_eq!(name("imdb.com"), "IMDb");
        assert_eq!(name("ebay.com"), "eBay");
    }

    #[test]
    fn an_address_without_a_host_has_no_name_of_its_own() {
        assert_eq!(website_name(""), None);
        assert_eq!(website_name("   "), None);
        assert_eq!(website_name("https://"), None);
    }
}
