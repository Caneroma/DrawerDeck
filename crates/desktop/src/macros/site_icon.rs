//! Site icons for web-link buttons: the rules the editor follows. No egui types.
//! The host fetches and stores the icon; the window only decodes it to show it,
//! so an icon the window cannot decode is not kept.

use deck_host::macros::{MacroDefinition, MacroKind};

use super::model::MacroForm;

/// Edge of the icon in the editor, in points.
pub const ICON_SIZE: f32 = 48.0;
pub const FETCHING: &str = "Fetching icon";
pub const NO_ICON: &str = "This site has no icon we can use";
pub const SAVE_FIRST: &str = "Save the button first, then the site's icon can be added.";

/// An icon decoded for drawing: width, height and RGBA bytes, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Decodes PNG bytes. Other image types the host can store (JPEG, GIF, WebP,
/// ICO) return `None`: the window cannot draw them, so they are not kept.
pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = image.to_rgba8();
    Some(Decoded {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        rgba: rgba.into_raw(),
    })
}

/// Whether a save should try the site's icon: a web-link button whose address
/// changed, or one with no icon unless its owner removed the icon this session.
pub fn tries_icon_on_save(form: &MacroForm, url_changed: bool, icon_removed: bool) -> bool {
    form.kind == MacroKind::Url && (url_changed || (form.site_icon.is_none() && !icon_removed))
}

/// Whether the form's web address differs from the saved one, ignoring
/// surrounding whitespace on either side.
pub fn url_changed(form: &MacroForm, stored: &MacroDefinition) -> bool {
    form.url.trim() != stored.url.trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::new(width, height);
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("encode png");
        bytes
    }

    #[test]
    fn a_png_decodes_to_its_size_and_rgba_bytes() {
        let decoded = decode(&png(3, 2)).expect("decodes");
        assert_eq!((decoded.width, decoded.height), (3, 2));
        assert_eq!(decoded.rgba.len(), 3 * 2 * 4);
    }

    #[test]
    fn bytes_that_are_not_a_png_are_not_kept() {
        assert_eq!(decode(b"not an image"), None);
        assert_eq!(decode(&[0xff, 0xd8, 0xff, 0xe0, 0, 0, 0, 0]), None);
        assert_eq!(decode(&[]), None);
    }

    fn web_form(url: &str) -> MacroForm {
        MacroForm {
            label: "Docs".into(),
            kind: MacroKind::Url,
            url: url.into(),
            ..MacroForm::default()
        }
    }

    #[test]
    fn a_web_form_without_an_icon_tries_on_save_unless_the_icon_was_removed() {
        let web = web_form("https://example.com");
        assert!(tries_icon_on_save(&web, false, false));
        assert!(tries_icon_on_save(&web, true, false));
        assert!(!tries_icon_on_save(&web, false, true));
        assert!(tries_icon_on_save(&web, true, true));
    }

    #[test]
    fn a_changed_address_tries_even_when_an_icon_is_kept() {
        let with_icon = MacroForm {
            site_icon: Some("0123456789abcdef".into()),
            ..web_form("https://example.com")
        };
        assert!(!tries_icon_on_save(&with_icon, false, false));
        assert!(tries_icon_on_save(&with_icon, true, false));
        assert!(!tries_icon_on_save(&with_icon, false, true));
    }

    #[test]
    fn command_macros_never_try_the_site_icon() {
        let command = MacroForm {
            kind: MacroKind::Command,
            ..MacroForm::default()
        };
        assert!(!tries_icon_on_save(&command, false, false));
        assert!(!tries_icon_on_save(&command, true, false));
    }

    #[test]
    fn url_changed_compares_the_trimmed_addresses() {
        let stored = web_form("https://example.com/docs").to_definition(&[]);
        assert!(!url_changed(&web_form("https://example.com/docs"), &stored));
        assert!(!url_changed(
            &web_form("  https://example.com/docs \t"),
            &stored
        ));
        assert!(url_changed(&web_form("https://example.com/other"), &stored));
    }
}
