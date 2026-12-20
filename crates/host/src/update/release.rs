//! Parsing of the GitHub latest-release JSON, the asset names the app uses, and
//! release notes reduced to short plain text.

use serde::Deserialize;

use super::error::UpdateError;

/// Longest release notes text the app keeps.
pub const NOTES_LIMIT: usize = 600;

#[derive(Debug, Deserialize)]
pub struct ReleaseJson {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<AssetJson>,
}

#[derive(Debug, Deserialize)]
pub struct AssetJson {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
}

pub fn parse(bytes: &[u8]) -> Result<ReleaseJson, UpdateError> {
    serde_json::from_slice(bytes).map_err(|_| UpdateError::BadRelease)
}

/// The asset names the app looks for in a release of `version` (no leading `v`).
pub fn wanted_asset_names(version: &str) -> Vec<String> {
    vec![
        "DeckHost-x86_64.AppImage".to_owned(),
        "DeckHost-Setup.exe".to_owned(),
        format!("deck-host_{version}_amd64.deb"),
        format!("deck-host-{version}-linux-x86_64.tar.gz"),
        "OpenDeck-android.apk".to_owned(),
        "SHA256SUMS".to_owned(),
        "SHA256SUMS.sig".to_owned(),
    ]
}

/// Release notes as plain text: HTML tags and markdown links, emphasis and
/// heading marks removed, control characters dropped, at most `NOTES_LIMIT`
/// characters.
pub fn plain_notes(markdown: &str) -> String {
    let without_tags = strip_tags(markdown);
    let without_links = strip_links(&without_tags);
    let lines: Vec<String> = without_links
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            let trimmed = if trimmed.starts_with('#') {
                trimmed.trim_start_matches('#').trim_start()
            } else {
                trimmed
            };
            trimmed
                .replace("**", "")
                .replace("__", "")
                .replace('`', "")
                .chars()
                .filter(|character| !character.is_control() || *character == '\t')
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    lines.join("\n").trim().chars().take(NOTES_LIMIT).collect()
}

/// Drops `<tag ...>`, `</tag>` and `<!-- ... -->`-style markup. A `<` that does
/// not start a tag (for example `a < b`) is kept.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_tag = false;
    while let Some(character) = chars.next() {
        if in_tag {
            if character == '>' {
                in_tag = false;
            }
            continue;
        }
        let starts_tag = matches!(chars.peek(), Some(next) if next.is_ascii_alphabetic() || *next == '/' || *next == '!');
        if character == '<' && starts_tag {
            in_tag = true;
            continue;
        }
        out.push(character);
    }
    out
}

/// Turns `[text](target)` into `text`. Anything else is kept as written.
fn strip_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let link = after.find(']').and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            let end = target.find(')')?;
            Some((&after[..close], &target[end + 1..]))
        });
        match link {
            Some((label, remaining)) => {
                out.push_str(label);
                rest = remaining;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_notes_strips_markup_and_truncates() {
        let notes =
            plain_notes("## Title\n\n**Bold** [link](https://x.example) <b>tag</b> `code`\n");
        assert_eq!(notes, "Title\n\nBold link tag code");
        assert_eq!(plain_notes("a < b and c > d"), "a < b and c > d");
        assert_eq!(plain_notes(&"x".repeat(1000)).chars().count(), NOTES_LIMIT);
        assert_eq!(plain_notes("line\u{7}bell"), "linebell");
        assert_eq!(plain_notes("[open only"), "[open only");
    }

    #[test]
    fn asset_names_follow_the_release_naming() {
        let names = wanted_asset_names("0.2.0");
        assert!(names.contains(&"deck-host_0.2.0_amd64.deb".to_owned()));
        assert!(names.contains(&"deck-host-0.2.0-linux-x86_64.tar.gz".to_owned()));
        assert_eq!(names.len(), 7);
    }
}
