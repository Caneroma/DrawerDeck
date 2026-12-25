//! The icon text of a macro: a symbol of at most 4 characters, or a picture
//! name written as `:` and the name, such as `:youtube-logo`. The host only
//! checks the text; the phone and the PC window decide which names they draw.

/// Longest symbol a macro may carry.
pub const MAX_SYMBOL_CHARS: usize = 4;
const MAX_NAME_CHARS: usize = 30;

/// True for `:` and a picture name: 1 to 30 lowercase letters, digits or hyphens.
pub fn is_picture_name(text: &str) -> bool {
    text.strip_prefix(':').is_some_and(|name| {
        (1..=MAX_NAME_CHARS).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

/// A symbol of at most 4 characters, or a picture name.
pub fn valid_icon(text: &str) -> bool {
    text.chars().count() <= MAX_SYMBOL_CHARS || is_picture_name(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_name_is_a_colon_and_1_to_30_lowercase_letters_digits_or_hyphens() {
        assert!(is_picture_name(":youtube-logo"));
        assert!(is_picture_name(":a"));
        assert!(is_picture_name(":1"));
        assert!(is_picture_name(&format!(":{}", "a".repeat(30))));
        assert!(!is_picture_name(&format!(":{}", "a".repeat(31))));
        assert!(!is_picture_name(":"));
        assert!(!is_picture_name(":Youtube"));
        assert!(!is_picture_name(":a_b"));
        assert!(!is_picture_name(":a b"));
        assert!(!is_picture_name(":a:o"));
        assert!(!is_picture_name(" :a"));
        assert!(!is_picture_name("youtube-logo"));
    }

    #[test]
    fn an_icon_is_a_symbol_of_at_most_4_characters_or_a_picture_name() {
        assert!(valid_icon(""));
        assert!(valid_icon("▶"));
        assert!(valid_icon("▶▸◀»"));
        assert!(valid_icon(">_"));
        assert!(valid_icon(":"));
        assert!(valid_icon(":ab"));
        assert!(valid_icon(":youtube-logo"));
        assert!(!valid_icon("abcde"));
        assert!(!valid_icon("▶▸◀»+"));
        assert!(!valid_icon(":Youtube"));
    }
}
