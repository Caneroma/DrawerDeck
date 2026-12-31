//! Against drawn squares, and pictures and SVG texts of the tests' own.

use image::{ImageEncoder, Rgba, RgbaImage};

use super::*;

const CORAL: &str = HUES[0].1;
const BLUE: &str = HUES[4].1;
const RED: [u8; 4] = [255, 40, 20, 255];
const AZURE: [u8; 4] = [30, 110, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn colour(width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 4]) -> &'static str {
    let picture = RgbaImage::from_fn(width, height, |x, y| Rgba(paint(x, y)));
    colour_of(picture.as_raw(), width, height)
}

#[test]
fn a_picture_has_the_colour_most_of_it_is_near() {
    assert_eq!(colour(10, 10, |_, _| RED), CORAL);
    assert_eq!(colour(10, 10, |_, _| AZURE), BLUE);
    assert_eq!(colour(10, 10, |x, _| if x < 4 { RED } else { AZURE }), BLUE);
    // Half and half with one strength: the first in the order wins.
    let pure = |x: u32, _| {
        if x < 5 {
            [0, 0, 255, 255]
        } else {
            [255, 0, 0, 255]
        }
    };
    assert_eq!(colour(10, 10, pure), CORAL);
}

#[test]
fn a_picture_with_few_or_no_colours_is_slate() {
    let dot = |x, y| if x < 3 && y < 3 { RED } else { WHITE };
    assert_eq!(colour(10, 10, dot), SLATE, "a small red dot on white");
    let spot = |x, y| if x < 4 && y < 3 { RED } else { WHITE };
    assert_eq!(
        colour(10, 10, spot),
        CORAL,
        "twelve in a hundred are enough"
    );
    assert_eq!(
        colour(10, 10, |x, _| [
            x as u8 * 25,
            x as u8 * 25,
            x as u8 * 25,
            255
        ]),
        SLATE
    );
    assert_eq!(colour(10, 10, |_, _| [120, 100, 100, 255]), SLATE, "dull");
    assert_eq!(colour(10, 10, |_, _| CLEAR), SLATE);
    assert_eq!(colour_of(&[], 0, 0), SLATE);
    // Only what is seen counts.
    let half = |x, _| if x < 5 { [30, 110, 255, 127] } else { RED };
    assert_eq!(colour(10, 10, half), CORAL);
}

#[test]
fn the_colours_are_those_of_the_window() {
    let text = include_str!("../../../desktop/src/macros/colour.rs");
    let between = |from: &str| {
        let rest = &text[text.find(from).expect(from) + from.len()..];
        &rest[..rest.find("];").expect("end")]
    };
    let words = |list: &str| -> Vec<String> {
        list.split('"')
            .skip(1)
            .step_by(2)
            .map(String::from)
            .collect()
    };
    let swatches = words(between("SWATCHES: [&str; 7] = ["));
    let names = words(between("NAMES: [&str; 7] = ["));
    let hues: Vec<(f64, String)> = between("HUES: [(f64, &str); 6] = [")
        .lines()
        .filter_map(|line| {
            let (hue, name) = line.trim().strip_prefix('(')?.split_once(',')?;
            Some((hue.parse().ok()?, words(name).pop()?))
        })
        .collect();
    let of = |name: &str| {
        let at = names.iter().position(|n| n == name).expect("a name");
        swatches[at].as_str()
    };
    let theirs: Vec<(f64, &str)> = hues.iter().map(|(hue, name)| (*hue, of(name))).collect();
    assert_eq!(theirs, HUES);
    assert_eq!(of("slate"), SLATE);
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            picture.as_raw(),
            picture.width(),
            picture.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("png");
    out
}

fn shown(logo: &Logo) -> RgbaImage {
    assert!(logo.png.len() <= MAX_ICON_BYTES);
    image::load_from_memory(&logo.png)
        .expect("a PNG")
        .to_rgba8()
}

#[test]
fn a_logo_is_a_square_of_at_most_128_and_a_small_one_is_not_blown_up() {
    let of = |width, height| {
        let picture = RgbaImage::from_pixel(width, height, Rgba(RED));
        shown(&logo_of_bytes(&png(&picture)).expect("a logo"))
    };
    assert_eq!(of(16, 16).dimensions(), (16, 16));
    assert_eq!(of(512, 512).dimensions(), (128, 128));
    let wide = of(256, 128);
    assert_eq!(wide.dimensions(), (128, 128));
    assert_eq!(wide.get_pixel(64, 31).0, CLEAR);
    assert_eq!(wide.get_pixel(64, 32).0, RED);
    assert_eq!(of(48, 40).dimensions(), (48, 48));
}

#[test]
fn a_logo_keeps_to_the_bytes_of_an_icon() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let noise = RgbaImage::from_fn(128, 128, |_, _| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        Rgba(state.to_le_bytes()[..4].try_into().expect("four"))
    });
    assert!(png(&noise).len() > MAX_ICON_BYTES);
    let logo = logo_of_bytes(&png(&noise)).expect("a logo");
    assert_eq!(shown(&logo).dimensions(), (96, 96));
}

#[test]
fn a_picture_that_shows_nothing_and_what_is_no_picture_are_no_logo() {
    let clear = RgbaImage::new(32, 32);
    assert_eq!(logo_of_bytes(&png(&clear)), None);
    assert_eq!(logo_of_bytes(b"not a picture"), None);
    assert_eq!(logo_of_bytes(b""), None);
    let wide = RgbaImage::from_pixel(WIDEST + 1, 1, Rgba(RED));
    assert_eq!(logo_of_bytes(&png(&wide)), None);
}

#[cfg(not(windows))]
#[test]
fn a_program_has_the_logo_of_its_picture() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("a.png");
    std::fs::write(&file, png(&RgbaImage::from_pixel(8, 8, Rgba(AZURE)))).expect("written");
    assert_eq!(logo_of_file(dir.path()), None);
    assert_eq!(logo_of_file(&dir.path().join("missing.png")), None);
    let mut program = Program::default();
    assert_eq!(logo_of(&program), None);
    program.picture = Some(file);
    assert_eq!(logo_of(&program).expect("a logo").colour, BLUE);
}

#[cfg(target_os = "linux")]
mod drawings {
    use super::*;

    fn svg(inside: &str) -> Vec<u8> {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" \
             xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"20\" height=\"10\">{inside}</svg>"
        )
        .into_bytes()
    }

    const SQUARE: &str = "<rect width=\"20\" height=\"10\" fill=\"#ff2814\"/>";

    #[test]
    fn an_svg_is_drawn_at_128_in_the_middle_of_a_square() {
        let logo = logo_of_bytes(&svg(SQUARE)).expect("a logo");
        assert_eq!(logo.colour, CORAL);
        let picture = shown(&logo);
        assert_eq!(picture.dimensions(), (128, 128));
        assert_eq!(picture.get_pixel(64, 64).0, RED);
        assert_eq!(picture.get_pixel(64, 10).0, CLEAR);
    }

    #[test]
    fn an_svg_reads_no_other_file_and_no_picture_inside_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let other = dir.path().join("other.svg");
        std::fs::write(&other, svg(SQUARE)).expect("written");
        let image = |href: &str| {
            logo_of_bytes(&svg(&format!(
                "<image width=\"20\" height=\"10\" xlink:href=\"{href}\"/>"
            )))
        };
        assert_eq!(image(other.to_str().expect("text")), None);
        // The red square again, as base64 inside the drawing.
        use base64::Engine;
        let inside = base64::engine::general_purpose::STANDARD.encode(svg(SQUARE));
        assert_eq!(image(&format!("data:image/svg+xml;base64,{inside}")), None);
    }

    #[test]
    fn an_svg_that_is_too_large_or_would_ask_for_much_memory_is_no_logo() {
        let large = svg(&format!("{SQUARE}<!--{}-->", " ".repeat(1024 * 1024)));
        assert_eq!(logo_of_bytes(&large), None);
        let pattern = "<pattern id=\"p\" width=\"100000\" height=\"100000\" \
                       patternUnits=\"userSpaceOnUse\"><rect width=\"9\" height=\"9\"/></pattern>\
                       <rect width=\"20\" height=\"10\" fill=\"url(#p)\"/>";
        assert_eq!(logo_of_bytes(&svg(pattern)), None);
        let deep = format!("{}{SQUARE}{}", "<g>".repeat(5000), "</g>".repeat(5000));
        assert_eq!(logo_of_bytes(&svg(&deep)), None);
        assert_eq!(logo_of_bytes(b"<svg"), None);
    }

    #[test]
    fn work_that_panics_or_does_not_end_gives_nothing() {
        assert_eq!(within(PATIENCE, || 7), Some(7));
        assert_eq!(
            within(PATIENCE, || -> u8 { panic!("broken drawing") }),
            None
        );
        let (_hold, never) = std::sync::mpsc::channel::<()>();
        let short = Duration::from_millis(20);
        assert_eq!(within(short, move || never.recv().is_ok()), None);
    }
}

#[test]
fn a_windows_bitmap_is_turned_to_red_first_and_its_alpha_undone() {
    let mut pixels = [10, 20, 30, 255, 0, 0, 64, 128, 9, 9, 9, 0];
    turn_rows(&mut pixels);
    assert_eq!(pixels, [30, 20, 10, 255, 64, 0, 0, 128, 9, 9, 9, 0]);
    undo_alpha(&mut pixels);
    assert_eq!(pixels, [30, 20, 10, 255, 128, 0, 0, 128, 0, 0, 0, 0]);
    let mut without = [1, 2, 3, 0, 4, 5, 6, 0];
    undo_alpha(&mut without);
    assert_eq!(without, [1, 2, 3, 255, 4, 5, 6, 255]);
}
