//! The picture library as files for the phone: one small SVG per picture, made
//! from `packaging/icons/phosphor-2.1.1.json` (the data the program carries).
//! `name.svg` is the filled picture and `name.outline.svg` its outline. The phone
//! asks for one picture at a time; a name the library does not have is not found.

use std::sync::OnceLock;

use serde::Deserialize;
use serde::de::IgnoredAny;

const LIBRARY_JSON: &str = include_str!("../../../packaging/icons/phosphor-2.1.1.json");
const OUTLINE_SUFFIX: &str = ".outline";
const SVG_SUFFIX: &str = ".svg";
const SVG_OPEN: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="currentColor">"#;

#[derive(Deserialize)]
struct Library {
    icons: Vec<Row>,
}

/// One picture: name, filled path data, outline path data, then the categories
/// and search words, which the phone does not need.
#[derive(Deserialize)]
struct Row(String, Vec<String>, Vec<String>, IgnoredAny, IgnoredAny);

fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        serde_json::from_str(LIBRARY_JSON).expect("the picture library is valid JSON")
    })
}

/// The SVG file of a picture, by its file name (`star.svg`, `star.outline.svg`),
/// or `None` when the name is not a file of the library. Only path data is written
/// into the file, so nothing a download could have held gets through.
pub fn svg_for(file: &str) -> Option<String> {
    let stem = file.strip_suffix(SVG_SUFFIX)?;
    let (name, outline) = match stem.strip_suffix(OUTLINE_SUFFIX) {
        Some(name) => (name, true),
        None => (stem, false),
    };
    if !is_name(name) {
        return None;
    }
    let all = &library().icons;
    let at = all.binary_search_by(|row| row.0.as_str().cmp(name)).ok()?;
    let Row(_, fill, line, _, _) = &all[at];
    let paths = if outline { line } else { fill };
    if paths.is_empty() || !paths.iter().all(|d| is_path_data(d)) {
        return None;
    }
    let mut svg = String::from(SVG_OPEN);
    for d in paths {
        svg.push_str(&format!(r#"<path d="{d}"/>"#));
    }
    svg.push_str("</svg>");
    Some(svg)
}

/// Picture names are lower case letters, digits and single hyphens.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Path data is commands, numbers and separators: nothing that could end the
/// attribute or open markup.
pub fn is_path_data(d: &str) -> bool {
    !d.is_empty()
        && d.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() && b"MmLlHhVvCcSsQqTtAaZzEe".contains(&byte)
                || byte.is_ascii_digit()
                || matches!(byte, b' ' | b'.' | b',' | b'+' | b'-')
        })
}

/// The names of every picture the library has, in name order.
pub fn names() -> impl Iterator<Item = &'static str> {
    library().icons.iter().map(|row| row.0.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filled_picture_is_one_svg_with_its_path_data() {
        let svg = svg_for("star.svg").expect("star is in the library");
        assert!(svg.starts_with(SVG_OPEN), "{svg}");
        assert!(svg.ends_with("</svg>"), "{svg}");
        assert_eq!(svg.matches("<path d=\"").count(), 1, "{svg}");
    }

    #[test]
    fn the_outline_is_its_own_file_and_differs_from_the_filled_one() {
        let filled = svg_for("article.svg").unwrap();
        let outline = svg_for("article.outline.svg").unwrap();
        assert_ne!(filled, outline);
        assert!(outline.starts_with(SVG_OPEN));
    }

    #[test]
    fn a_picture_with_several_paths_keeps_them_all() {
        let svg = svg_for("stack.svg").unwrap();
        assert!(svg.matches("<path d=\"").count() >= 2, "{svg}");
    }

    #[test]
    fn a_name_the_library_does_not_have_is_not_found() {
        for file in [
            "no-such-picture.svg",
            "star",
            "star.png",
            "star.outline.svg.svg",
            "STAR.svg",
            "star:o.svg",
            "star.svg/",
            "../star.svg",
            "a/../star.svg",
            "-star.svg",
            "star-.svg",
            "star--x.svg",
            "",
            ".svg",
            "star%2e.svg",
            "star .svg",
        ] {
            assert_eq!(svg_for(file), None, "{file:?}");
        }
    }

    #[test]
    fn a_name_of_the_library_with_the_wrong_suffix_is_not_found() {
        assert_eq!(svg_for("star.outline"), None);
        assert_eq!(svg_for("no-such.outline.svg"), None);
    }

    #[test]
    fn only_path_data_passes_the_check() {
        assert!(is_path_data("M0,0H256V256Z"));
        assert!(is_path_data(
            "M216,40H40A16,16,0,0,0,24,56V200a16,16,0,0,0,16,16"
        ));
        assert!(is_path_data("m1.5-2e3 .5"));
        for bad in [
            "",
            "M0,0<script>",
            "M0,0\"/><script>x</script><path d=\"",
            "M0,0 javascript:x",
            "M0,0&amp;",
            "M0,0'",
            "M0,0\\",
            "M0,0\n",
        ] {
            assert!(!is_path_data(bad), "{bad:?}");
        }
    }

    #[test]
    fn every_picture_of_the_library_has_both_files_and_only_path_data() {
        let names: Vec<&str> = names().collect();
        assert!(names.len() > 1500, "the library is unexpectedly small");
        for name in names {
            for file in [format!("{name}.svg"), format!("{name}.outline.svg")] {
                let svg = svg_for(&file).unwrap_or_else(|| panic!("{file} is not served"));
                assert_eq!(
                    svg.matches("<path d=\"").count(),
                    svg.matches("/>").count(),
                    "{file}"
                );
            }
        }
    }

    #[test]
    fn the_library_is_sorted_by_name_so_a_name_is_found_by_search() {
        let names: Vec<&str> = names().collect();
        assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
