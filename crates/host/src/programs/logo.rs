//! The logo of a program or a file: its own picture as a small square PNG, and
//! which of the seven button colours suits it. The files of a PC and of a website
//! may be broken or hostile, so they are read and drawn with limits.

use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use image::{RgbaImage, imageops};

use super::Program;
use crate::macros::icons::{MAX_ICON_BYTES, sniff_icon_mime};

/// The longest edge of a logo.
const SIDE: u32 = 128;
/// The widest and tallest picture that is decoded.
const WIDEST: u32 = 2048;
/// How long a drawing or the system may take over one picture.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logo {
    /// A square PNG of at most 128 x 128 and `MAX_ICON_BYTES`.
    pub png: Vec<u8>,
    /// The stored value of the button colour that suits it.
    pub colour: &'static str,
}

/// The logo of `program`. It reads and draws files and can take seconds: call it
/// from a thread that may wait.
pub fn logo_of(program: &Program) -> Option<Logo> {
    logo_of_file(program.picture.as_deref()?)
}

/// The logo in the picture file at `path` (PNG, JPEG, GIF, WebP, ICO or SVG). It
/// reads and draws files and can take seconds: call it from a thread that may wait.
#[cfg(not(windows))]
pub fn logo_of_file(path: &Path) -> Option<Logo> {
    use std::io::Read;

    const MOST_BYTES: u64 = 4 * 1024 * 1024;
    // Only an ordinary file: a pipe would never end.
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MOST_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    logo_of_bytes(&bytes)
}

/// The picture Windows shows for the file or shortcut at `path`. It can take
/// seconds: call it from a thread that may wait.
#[cfg(windows)]
pub fn logo_of_file(path: &Path) -> Option<Logo> {
    if !path.is_absolute() {
        return None;
    }
    let path = path.to_path_buf();
    logo_of_picture(&within(PATIENCE, move || shell::picture(&path))??)
}

/// The logo in the bytes of a picture file. SVG is drawn on Linux only.
pub(crate) fn logo_of_bytes(bytes: &[u8]) -> Option<Logo> {
    let picture = match sniff_icon_mime(bytes) {
        Some(_) => decoded(bytes)?,
        None => drawn(bytes)?,
    };
    logo_of_picture(&picture)
}

fn decoded(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(WIDEST);
    limits.max_image_height = Some(WIDEST);
    reader.limits(limits);
    Some(reader.decode().ok()?.to_rgba8())
}

#[cfg(not(target_os = "linux"))]
fn drawn(_bytes: &[u8]) -> Option<RgbaImage> {
    None
}

/// An SVG drawn at `SIDE`. Nothing outside the text is read.
#[cfg(target_os = "linux")]
fn drawn(bytes: &[u8]) -> Option<RgbaImage> {
    const MOST_BYTES: usize = 1024 * 1024;
    if bytes.len() > MOST_BYTES {
        return None;
    }
    let bytes = bytes.to_vec();
    within(PATIENCE, move || draw(&bytes))?
}

#[cfg(target_os = "linux")]
fn draw(bytes: &[u8]) -> Option<RgbaImage> {
    use resvg::{tiny_skia, usvg};

    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let options = usvg::Options {
        max_depth: 128,
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(bytes, &options, &resolvers).ok()?;
    // The file chooses the size of a pattern's tile and the length of a chain of
    // clips or masks, and memory that cannot be had ends the whole app.
    // shortcut: such a drawing is no logo; measure the tiles if real icons need them.
    if !tree.patterns().is_empty() || tree.clip_paths().len() + tree.masks().len() > 64 {
        return None;
    }
    let size = tree.size();
    let scale = SIDE as f32 / size.width().max(size.height());
    let left = (SIDE as f32 - size.width() * scale) / 2.0;
    let top = (SIDE as f32 - size.height() * scale) / 2.0;
    let mut pixmap = tiny_skia::Pixmap::new(SIDE, SIDE)?;
    let place = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, left, top);
    resvg::render(&tree, place, &mut pixmap.as_mut());
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let pixel = pixel.demultiply();
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
        })
        .collect();
    RgbaImage::from_raw(SIDE, SIDE, pixels)
}

/// What `work` gives, done on a thread of its own: None when it panics or takes
/// longer than `patience`. A thread that does not finish is left behind.
#[cfg(any(windows, target_os = "linux"))]
fn within<T: Send + 'static>(
    patience: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (send, done) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("deck-logo".to_string())
        // Deep chains in a drawing are followed by calls inside calls.
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let _ = send.send(work());
        })
        .ok()?;
    done.recv_timeout(patience).ok()
}

/// The logo of a picture, or None when it shows nothing.
fn logo_of_picture(picture: &RgbaImage) -> Option<Logo> {
    if picture.pixels().all(|pixel| pixel[3] == 0) {
        return None;
    }
    // A picture that is too many bytes at one size is tried smaller.
    [SIDE, 96, 64].into_iter().find_map(|most| {
        let square = squared(picture, most);
        let mut png = Vec::new();
        square
            .write_with_encoder(image::codecs::png::PngEncoder::new(&mut png))
            .ok()?;
        (png.len() <= MAX_ICON_BYTES).then(|| Logo {
            colour: colour_of(square.as_raw(), square.width(), square.height()),
            png,
        })
    })
}

/// `picture` in the middle of a clear square, at most `most` wide. A smaller one
/// is not blown up, and its own clear border stays.
fn squared(picture: &RgbaImage, most: u32) -> RgbaImage {
    let longest = picture.width().max(picture.height());
    let smaller;
    let picture = if longest > most {
        let side = |of: u32| (u64::from(of) * u64::from(most) / u64::from(longest)).max(1) as u32;
        let (width, height) = (side(picture.width()), side(picture.height()));
        smaller = imageops::resize(picture, width, height, imageops::FilterType::Triangle);
        &smaller
    } else {
        picture
    };
    let side = picture.width().max(picture.height());
    let mut square = RgbaImage::new(side, side);
    let left = i64::from((side - picture.width()) / 2);
    let top = i64::from((side - picture.height()) / 2);
    imageops::replace(&mut square, picture, left, top);
    square
}

/// The six hues a picture can vote for, each with the stored value of its button
/// colour: the same as in `desktop/src/macros/colour.rs`.
const HUES: [(f64, &str); 6] = [
    (8.0, "#FF7A66"),
    (38.0, "#FFBE55"),
    (154.0, "#4FD69A"),
    (192.0, "#52CDEB"),
    (218.0, "#74A8FF"),
    (253.0, "#AC93FF"),
];
/// The colour of a picture without colours.
const SLATE: &str = "#D5DDEE";

/// The button colour that suits a picture of `width` x `height` RGBA pixels: the
/// one most of its colourful pixels are nearest to, or slate when few are.
pub fn colour_of(rgba: &[u8], width: u32, height: u32) -> &'static str {
    let mut seen = 0u64;
    let mut coloured = 0u64;
    let mut votes = [0.0f64; HUES.len()];
    let pixels = width as usize * height as usize;
    for &[r, g, b, alpha] in rgba.as_chunks::<4>().0.iter().take(pixels) {
        if alpha < 128 {
            continue;
        }
        seen += 1;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = f64::from(max - min);
        // Saturation as in HSL, on channels of 0 to 255.
        let both = f64::from(max) + f64::from(min);
        if chroma < 38.0 || chroma / (255.0 - (both - 255.0).abs()) < 0.2 {
            continue;
        }
        coloured += 1;
        let [r, g, b] = [r, g, b].map(f64::from);
        let sixth = if max as f64 == r {
            (g - b) / chroma
        } else if max as f64 == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
        let hue = (sixth * 60.0).rem_euclid(360.0);
        let apart = |at: f64| (hue - at).abs().min(360.0 - (hue - at).abs());
        let nearest = (0..HUES.len())
            .min_by(|&a, &b| apart(HUES[a].0).total_cmp(&apart(HUES[b].0)))
            .unwrap_or(0);
        votes[nearest] += chroma / 255.0;
    }
    if seen == 0 || coloured * 100 < seen * 12 {
        return SLATE;
    }
    let mut winner = 0;
    for at in 1..HUES.len() {
        if votes[at] > votes[winner] {
            winner = at;
        }
    }
    HUES[winner].1
}

/// Turns the rows of a Windows bitmap, blue first, into red first.
#[cfg(any(windows, test))]
fn turn_rows(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

/// Undoes the premultiplied alpha of a Windows bitmap. A bitmap that is clear
/// everywhere has no alpha at all, and is opaque.
#[cfg(any(windows, test))]
fn undo_alpha(pixels: &mut [u8]) {
    let pixels = pixels.as_chunks_mut::<4>().0;
    if pixels.iter().all(|pixel| pixel[3] == 0) {
        pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        return;
    }
    for pixel in pixels {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel[..3] {
            let full = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha);
            *channel = full.unwrap_or(0).min(255) as u8;
        }
    }
}

/// The picture the Windows shell shows for a file: the only calls into Windows here.
#[cfg(windows)]
mod shell {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use ::windows::Win32::Foundation::SIZE;
    use ::windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits, GetObjectW, HBITMAP,
    };
    use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use ::windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };
    use ::windows::core::PCWSTR;
    use image::RgbaImage;

    /// Call it on a thread of its own: it sets COM up there.
    pub fn picture(path: &Path) -> Option<RgbaImage> {
        // SAFETY: COM is set up on this thread before the calls below, and taken
        // down after every object made by them is gone.
        unsafe {
            let ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let picture = of_item(path);
            if ready {
                CoUninitialize();
            }
            picture
        }
    }

    unsafe fn of_item(path: &Path) -> Option<RgbaImage> {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let size = SIZE {
            cx: super::SIDE as i32,
            cy: super::SIDE as i32,
        };
        // SAFETY: `name` ends with a NUL and outlives the call. The bitmap is
        // ours to free, and is freed once.
        unsafe {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
            let bitmap = factory
                .GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
                .ok()?;
            let picture = pixels(bitmap);
            let _ = DeleteObject(bitmap.into());
            picture
        }
    }

    unsafe fn pixels(bitmap: HBITMAP) -> Option<RgbaImage> {
        let mut shape = BITMAP::default();
        let bytes = size_of::<BITMAP>() as i32;
        // SAFETY: `shape` has the size that is told.
        let got = unsafe { GetObjectW(bitmap.into(), bytes, Some((&raw mut shape).cast())) };
        let (width, height) = (shape.bmWidth, shape.bmHeight);
        let sensible = 1..=1024;
        if got == 0 || !sensible.contains(&width) || !sensible.contains(&height) {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // A negative height asks for the top row first.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        // SAFETY: `pixels` holds `height` rows of `width` 32-bit pixels, the
        // form `info` asks for. The DC is freed once.
        let rows = unsafe {
            let dc = CreateCompatibleDC(None);
            let rows = GetDIBits(
                dc,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(dc);
            rows
        };
        if rows != height {
            return None;
        }
        super::turn_rows(&mut pixels);
        super::undo_alpha(&mut pixels);
        RgbaImage::from_raw(width as u32, height as u32, pixels)
    }
}

#[cfg(test)]
#[path = "logo_tests.rs"]
mod tests;
