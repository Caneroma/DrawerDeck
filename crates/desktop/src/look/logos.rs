//! The logos of the AI programs. Where a program has one, its picture is drawn in place of
//! the stand-in icon. The files are in `web/public/logos/` (its README says whose they are);
//! the table of names is the one in `web/public/js/look/logos.js`, which the test reads.

use eframe::egui::{
    Color32, ColorImage, Context, CornerRadius, Id, Painter, Rect, TextureHandle, TextureOptions,
    pos2, vec2,
};

use super::colors::INK;

/// The largest side a logo is drawn at.
const MAX_SIDE: f32 = 28.0;
/// The dark plate behind a logo on a light or coloured ground: its margin round the picture.
const PLATE_MARGIN: f32 = 2.0;
const PLATE_CORNER: u8 = 5;

/// The start of a program's name (lower case), its file in `web/public/logos/`, its bytes.
const LOGOS: [(&str, &str, &[u8]); 4] = [
    (
        "claude",
        "claude.png",
        include_bytes!("../../../../web/public/logos/claude.png"),
    ),
    (
        "codex",
        "codex.png",
        include_bytes!("../../../../web/public/logos/codex.png"),
    ),
    (
        "opencode",
        "opencode.png",
        include_bytes!("../../../../web/public/logos/opencode.png"),
    ),
    (
        "antigravity",
        "antigravity.png",
        include_bytes!("../../../../web/public/logos/antigravity.png"),
    ),
];

/// The table entry of a program's name: its file and bytes. None for a name without a logo.
fn entry_of(name: &str) -> Option<(&'static str, &'static [u8])> {
    let text = name.trim().to_lowercase();
    LOGOS
        .iter()
        .find(|(start, _, _)| text.starts_with(start))
        .map(|(_, file, bytes)| (*file, *bytes))
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let picture = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}

/// The texture of a program's logo, decoded once and kept for the window. None for a name
/// without a logo.
pub fn logo_of(ctx: &Context, name: &str) -> Option<TextureHandle> {
    let (file, bytes) = entry_of(name)?;
    let id = Id::NULL.with(("program-logo", file));
    if let Some(kept) = ctx.data(|data| data.get_temp::<Option<TextureHandle>>(id)) {
        return kept;
    }
    let texture = decode(bytes).map(|image| ctx.load_texture(file, image, TextureOptions::LINEAR));
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// Draws a program's logo in the square of `at` (at most 28 px, centred), its own colours.
/// On a light or coloured ground (`light`) it sits on a dark plate. False when the name has no
/// logo: the caller then draws its own icon.
pub fn draw(painter: &Painter, at: Rect, name: &str, light: bool) -> bool {
    let Some(texture) = logo_of(painter.ctx(), name) else {
        return false;
    };
    let side = at.width().min(at.height()).min(MAX_SIDE);
    let square = Rect::from_center_size(at.center(), vec2(side, side));
    if light {
        let plate = square.expand(PLATE_MARGIN);
        painter.rect_filled(plate, CornerRadius::same(PLATE_CORNER), INK);
    }
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), square, whole, Color32::WHITE);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web client's table of logos.
    const WEB_TABLE: &str = include_str!("../../../../web/public/js/look/logos.js");

    /// The (start, file) pairs of the web table, in its order.
    fn web_table() -> Vec<(String, String)> {
        WEB_TABLE
            .lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("match: /^")?;
                let (start, rest) = rest.split_once("/i")?;
                let (_, file) = rest.split_once("file: '")?;
                Some((start.to_string(), file.split_once('\'')?.0.to_string()))
            })
            .collect()
    }

    #[test]
    fn the_table_is_the_web_table_in_the_same_order() {
        let here: Vec<(String, String)> = LOGOS
            .iter()
            .map(|(start, file, _)| (start.to_string(), file.to_string()))
            .collect();
        assert_eq!(here, web_table());
    }

    #[test]
    fn the_four_programs_have_their_logos_and_the_others_have_none() {
        for (name, file) in [
            ("Claude Code", "claude.png"),
            ("Codex", "codex.png"),
            ("OpenCode", "opencode.png"),
            ("Antigravity", "antigravity.png"),
        ] {
            let (found, bytes) = entry_of(name).expect("a logo");
            assert_eq!(found, file);
            assert!(decode(bytes).is_some(), "{file} does not decode");
        }
        assert!(entry_of("Cursor").is_none());
        assert!(entry_of("GitHub").is_none());
        assert!(entry_of("").is_none());
    }

    #[test]
    fn a_name_is_matched_without_case_and_at_its_start() {
        assert_eq!(
            entry_of("  codex  ").map(|(file, _)| file),
            Some("codex.png")
        );
        assert!(entry_of("My Codex").is_none());
    }
}
