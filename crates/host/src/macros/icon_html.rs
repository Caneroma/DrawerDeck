//! Finds icon candidates in a site's HTML by reading its `<link>` tags. The
//! scanner is small and forgiving: it only needs `rel`, `href` and `sizes`.

use reqwest::Url;

/// One `<link>` tag with the attributes that matter for icons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTag {
    pub rel: String,
    pub href: String,
    pub sizes: String,
}

/// Every `<link>` tag in `html`, in document order. Tag and attribute names are
/// matched without regard to case.
pub fn link_tags(html: &str) -> Vec<LinkTag> {
    let lower = html.to_ascii_lowercase();
    let mut tags = Vec::new();
    let mut search = 0;
    while let Some(found) = lower[search..].find("<link") {
        let start = search + found + "<link".len();
        let end = lower[start..]
            .find('>')
            .map_or(html.len(), |offset| start + offset);
        let boundary = html[start..]
            .chars()
            .next()
            .is_none_or(|c| c.is_ascii_whitespace() || c == '/' || c == '>');
        if !boundary {
            search = start;
            continue;
        }
        search = end;
        let attributes = parse_attributes(&html[start..end]);
        let attribute = |name: &str| {
            attributes
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        tags.push(LinkTag {
            rel: attribute("rel"),
            href: attribute("href"),
            sizes: attribute("sizes"),
        });
    }
    tags
}

/// Attribute name and value pairs from the inside of one tag. Names are lower
/// case. Values may be quoted with either quote character or bare.
fn parse_attributes(inside: &str) -> Vec<(String, String)> {
    let bytes = inside.as_bytes();
    let mut attributes = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b'/') {
            pos += 1;
        }
        let name_start = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != b'='
            && bytes[pos] != b'/'
        {
            pos += 1;
        }
        if pos == name_start {
            pos += 1;
            continue;
        }
        let name = inside[name_start..pos].to_ascii_lowercase();
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let value = if pos < bytes.len() && bytes[pos] == b'=' {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            read_value(inside, &mut pos)
        } else {
            String::new()
        };
        attributes.push((name, decode_entities(&value)));
    }
    attributes
}

fn read_value(inside: &str, pos: &mut usize) -> String {
    let bytes = inside.as_bytes();
    if *pos < bytes.len() && (bytes[*pos] == b'"' || bytes[*pos] == b'\'') {
        let quote = bytes[*pos];
        *pos += 1;
        let start = *pos;
        while *pos < bytes.len() && bytes[*pos] != quote {
            *pos += 1;
        }
        let value = inside[start..*pos].to_string();
        if *pos < bytes.len() {
            *pos += 1;
        }
        value
    } else {
        let start = *pos;
        while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        inside[start..*pos].to_string()
    }
}

/// Only the entities that commonly appear in icon URLs.
fn decode_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .trim()
        .to_string()
}

/// Icon URLs in the order to try them: `apple-touch-icon` links first, then
/// other `icon` links, each largest first by their `sizes`. Hrefs are resolved
/// against `base`. Only http and https URLs are kept, and each URL appears once.
pub fn icon_candidates(html: &str, base: &Url) -> Vec<Url> {
    let mut apple: Vec<(u64, Url)> = Vec::new();
    let mut icons: Vec<(u64, Url)> = Vec::new();
    for tag in link_tags(html) {
        if tag.href.is_empty() {
            continue;
        }
        let Ok(url) = base.join(&tag.href) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        let rels: Vec<String> = tag
            .rel
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        let area = largest_area(&tag.sizes);
        if rels
            .iter()
            .any(|rel| rel == "apple-touch-icon" || rel == "apple-touch-icon-precomposed")
        {
            apple.push((area, url));
        } else if rels.iter().any(|rel| rel == "icon") {
            icons.push((area, url));
        }
    }
    let mut ordered = Vec::new();
    for (_, url) in sorted_largest_first(apple)
        .into_iter()
        .chain(sorted_largest_first(icons))
    {
        if !ordered.contains(&url) {
            ordered.push(url);
        }
    }
    ordered
}

fn sorted_largest_first(mut items: Vec<(u64, Url)>) -> Vec<(u64, Url)> {
    items.sort_by_key(|item| std::cmp::Reverse(item.0));
    items
}

/// The biggest `WxH` in a `sizes` attribute. `any` and unknown values count as 0.
fn largest_area(sizes: &str) -> u64 {
    sizes
        .split_ascii_whitespace()
        .filter_map(|size| {
            let (width, height) = size.split_once(['x', 'X'])?;
            let width: u64 = width.parse().ok()?;
            let height: u64 = height.parse().ok()?;
            Some(width.saturating_mul(height))
        })
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://site.example.test/blog/index.html").unwrap()
    }

    #[test]
    fn apple_touch_icon_comes_before_rel_icon() {
        let html = r#"<head>
            <link rel="icon" href="/small.png" sizes="32x32">
            <link rel="apple-touch-icon" href="/touch.png">
        </head>"#;
        let urls: Vec<String> = icon_candidates(html, &base())
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            urls,
            vec![
                "https://site.example.test/touch.png".to_string(),
                "https://site.example.test/small.png".to_string(),
            ]
        );
    }

    #[test]
    fn largest_sizes_come_first_within_each_group() {
        let html = r#"<link rel="icon" href="a.png" sizes="16x16">
            <link rel="icon" href="b.png" sizes="192X192">
            <link rel="apple-touch-icon" href="t1.png" sizes="60x60">
            <link rel="apple-touch-icon" href="t2.png" sizes="180x180">"#;
        let urls: Vec<String> = icon_candidates(html, &base())
            .into_iter()
            .map(|url| url.path().to_string())
            .collect();
        assert_eq!(
            urls,
            vec!["/blog/t2.png", "/blog/t1.png", "/blog/b.png", "/blog/a.png"]
        );
    }

    #[test]
    fn relative_and_absolute_hrefs_resolve_against_the_page() {
        let html = r#"<link rel="icon" href="icons/one.png">
            <link rel="icon" href="https://cdn.example.test/two.png">
            <link rel="icon" href="//static.example.test/three.png">"#;
        let urls: Vec<String> = icon_candidates(html, &base())
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            urls,
            vec![
                "https://site.example.test/blog/icons/one.png".to_string(),
                "https://cdn.example.test/two.png".to_string(),
                "https://static.example.test/three.png".to_string(),
            ]
        );
    }

    #[test]
    fn tag_and_attribute_names_ignore_case_and_quotes_vary() {
        let html =
            "<LINK REL='Shortcut Icon' HREF=/bare.ico>\n<link rel=\"icon\" href=\"/q.png\" />";
        let tags = link_tags(html);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].rel, "Shortcut Icon");
        assert_eq!(tags[0].href, "/bare.ico");
        let urls: Vec<String> = icon_candidates(html, &base())
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(urls.len(), 2);
    }

    #[test]
    fn non_icon_links_and_unsafe_schemes_are_ignored() {
        let html = r#"<link rel="stylesheet" href="/site.css">
            <link rel="icon" href="javascript:alert(1)">
            <link rel="icon" href="data:image/png;base64,AAAA">
            <link rel="icon" href="">
            <link rel="manifest" href="/m.json">"#;
        assert!(icon_candidates(html, &base()).is_empty());
    }

    #[test]
    fn ampersands_in_hrefs_are_decoded_and_duplicates_dropped() {
        let html = r#"<link rel="icon" href="/i.png?a=1&amp;b=2">
            <link rel="icon" href="/i.png?a=1&amp;b=2">"#;
        let urls: Vec<String> = icon_candidates(html, &base())
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            urls,
            vec!["https://site.example.test/i.png?a=1&b=2".to_string()]
        );
    }

    #[test]
    fn unterminated_link_at_end_of_document_is_read_without_panicking() {
        let html = "<head><link rel=\"icon\" href=\"/cut";
        let tags = link_tags(html);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].rel, "icon");
    }

    #[test]
    fn largest_area_reads_the_biggest_listed_size() {
        assert_eq!(largest_area("16x16 32x32"), 1024);
        assert_eq!(largest_area("any"), 0);
        assert_eq!(largest_area(""), 0);
    }
}
