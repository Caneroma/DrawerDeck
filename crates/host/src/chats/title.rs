//! The title a device shows: control characters removed, at most 80 characters.

/// The most characters of a title that leave the PC.
pub const TITLE_CHARS: usize = 80;

/// Characters that are removed from a title: control characters, and marks that turn
/// text around (bidi embeddings, overrides and isolates) or hide text (zero-width
/// space, marks and no-break joiners, the byte order mark). Zero-width non-joiner and
/// joiner are kept: Hindi and other scripts need them.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{200B}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{2060}'
                | '\u{FEFF}'
        )
}

/// The title as it may leave the PC, or None when nothing is left of it.
pub fn clean_title(raw: &str) -> Option<String> {
    let kept: String = raw.chars().filter(|c| !hidden(*c)).collect();
    let trimmed = kept.trim();
    let cut: String = trimmed.chars().take(TITLE_CHARS).collect();
    (!cut.is_empty()).then_some(cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_are_removed_and_the_ends_trimmed() {
        assert_eq!(
            clean_title("  Tidy\u{7}\u{1b}[0m folder \n").as_deref(),
            Some("Tidy[0m folder")
        );
    }

    #[test]
    fn a_title_is_cut_at_eighty_characters_not_bytes() {
        let german: String = "ü".repeat(120);
        let cut = clean_title(&german).expect("a title");
        assert_eq!(cut.chars().count(), TITLE_CHARS);
        let hindi: String = "नमस्ते ".repeat(30);
        let cut = clean_title(&hindi).expect("a title");
        assert!(cut.chars().count() <= TITLE_CHARS);
        assert!(cut.starts_with("नमस्ते"));
    }

    #[test]
    fn marks_that_turn_text_around_or_hide_text_are_removed() {
        let raw =
            "a\u{202A}b\u{202E}c\u{2066}d\u{2069}e\u{200B}f\u{200E}g\u{200F}h\u{2060}i\u{FEFF}j";
        assert_eq!(clean_title(raw).as_deref(), Some("abcdefghij"));
    }

    #[test]
    fn zero_width_joiners_stay_for_hindi_and_other_scripts() {
        let hindi = "नमस्\u{200C}ते\u{200D}जी";
        assert_eq!(clean_title(hindi).as_deref(), Some(hindi));
    }

    #[test]
    fn nothing_left_is_no_title() {
        assert_eq!(clean_title(""), None);
        assert_eq!(clean_title(" \u{0}\t\n "), None);
    }
}
