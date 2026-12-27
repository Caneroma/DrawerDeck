//! The icon's pictures: the brand mark on a night blue plate, made small, in the
//! byte order the bus wants. The mark is off-white; on the plate it is seen on a
//! light panel as well as on a dark one.

/// One size of the icon: width, height, and ARGB32 pixels in network byte order.
pub type Pixmap = (i32, i32, Vec<u8>);

/// The sizes a panel may pick from, in pixels.
pub const SIDES: [u32; 5] = [22, 24, 32, 48, 64];

/// The plate's colour: the app's night blue.
const PLATE: [u8; 3] = [0x10, 0x18, 0x28];
/// How far inside the plate the mark's square stands, and how round the plate's
/// corners are, both as parts of the side.
const INSET: f32 = 0.08;
const CORNER: f32 = 0.22;
/// Points per pixel, each way, that smooth the plate's corners.
const SAMPLES: u32 = 4;

/// The pixels of `pixmap` in the byte order of a 32-bit bitmap in memory, blue first, as Windows takes an icon.
pub fn bgra(pixmap: &Pixmap) -> Vec<u8> {
    pixmap
        .2
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|argb| [argb[3], argb[2], argb[1], argb[0]])
        .collect()
}

/// The picture `rgba` of `side` pixels, on its plate at exactly `asked` pixels: the size the taskbar
/// asks for, kept between 16 and 64. None when `rgba` is not a square picture of `side` pixels.
pub fn for_size(rgba: &[u8], side: u32, asked: u32) -> Option<Pixmap> {
    if side == 0 || rgba.len() != (side as usize).pow(2) * 4 {
        return None;
    }
    Some(on_plate(rgba, side, asked.clamp(16, 64)))
}

/// The square picture `rgba` of `side` pixels, on its plate at every size in
/// `SIDES`. Empty when `rgba` is not a picture of that size.
pub fn pixmaps(rgba: &[u8], side: u32) -> Vec<Pixmap> {
    if side == 0 || rgba.len() != (side as usize).pow(2) * 4 {
        return Vec::new();
    }
    SIDES.iter().map(|&to| on_plate(rgba, side, to)).collect()
}

/// The mark over the plate, at `to` pixels.
fn on_plate(rgba: &[u8], from: u32, to: u32) -> Pixmap {
    let pad = (to as f32 * INSET).round() as u32;
    let (inner, _, mark) = scaled(rgba, from, to - 2 * pad);
    let inner = inner as u32;
    let mut bytes = Vec::with_capacity((to * to) as usize * 4);
    for y in 0..to {
        for x in 0..to {
            let plate = coverage(x, y, to);
            let over = if (pad..pad + inner).contains(&x) && (pad..pad + inner).contains(&y) {
                let at = (((y - pad) * inner + (x - pad)) * 4) as usize;
                [mark[at], mark[at + 1], mark[at + 2], mark[at + 3]]
            } else {
                [0; 4]
            };
            // "Over", with colours that are not multiplied by their alpha.
            let top = f32::from(over[0]) / 255.0;
            let under = plate * (1.0 - top);
            let alpha = top + under;
            bytes.push((alpha * 255.0).round() as u8);
            for channel in 0..3 {
                let sum = f32::from(over[channel + 1]) * top + f32::from(PLATE[channel]) * under;
                bytes.push((sum / alpha.max(f32::EPSILON)).round() as u8);
            }
        }
    }
    (to as i32, to as i32, bytes)
}

/// How much of the pixel at `x`, `y` the plate covers, from 0 to 1: a square of
/// `side` with round corners.
fn coverage(x: u32, y: u32, side: u32) -> f32 {
    let side = side as f32;
    let radius = side * CORNER;
    let mut inside = 0;
    for row in 0..SAMPLES {
        for column in 0..SAMPLES {
            let step = |at: u32, part: u32| at as f32 + (part as f32 + 0.5) / SAMPLES as f32;
            let (px, py) = (step(x, column), step(y, row));
            // How far the point is past the straight edges, into a corner.
            let dx = (radius - px).max(px - (side - radius)).max(0.0);
            let dy = (radius - py).max(py - (side - radius)).max(0.0);
            inside += u32::from(dx * dx + dy * dy <= radius * radius);
        }
    }
    inside as f32 / (SAMPLES * SAMPLES) as f32
}

/// The picture at `to` pixels: each one is the mean of the pixels it covers,
/// weighted by their alpha, so that clear pixels lend no colour.
fn scaled(rgba: &[u8], from: u32, to: u32) -> Pixmap {
    let (from, to) = (from as usize, to as usize);
    let span = |at: usize| {
        let start = at * from / to;
        start..((at + 1) * from).div_ceil(to).max(start + 1)
    };
    let mut bytes = Vec::with_capacity(to * to * 4);
    for y in 0..to {
        for x in 0..to {
            let (mut sum, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
            for row in span(y) {
                for column in span(x) {
                    let pixel = &rgba[(row * from + column) * 4..][..4];
                    let weight = u64::from(pixel[3]);
                    for (total, &channel) in sum.iter_mut().zip(pixel) {
                        *total += u64::from(channel) * weight;
                    }
                    alpha += weight;
                    count += 1;
                }
            }
            bytes.push((alpha / count) as u8);
            bytes.extend(sum.map(|total| (total / alpha.max(1)) as u8));
        }
    }
    (to as i32, to as i32, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(side: u32, pixel: [u8; 4]) -> Vec<u8> {
        pixel.repeat((side * side) as usize)
    }

    /// The pixel at `x`, `y` of a pixmap, as alpha, red, green, blue.
    fn at(map: &Pixmap, x: usize, y: usize) -> [u8; 4] {
        let from = (y * map.0 as usize + x) * 4;
        map.2[from..from + 4].try_into().expect("four bytes")
    }

    /// The contrast of two colours as WCAG defines it, from 1 to 21.
    fn contrast(one: [u8; 3], other: [u8; 3]) -> f64 {
        let luminance = |colour: [u8; 3]| {
            let [r, g, b] = colour.map(|channel| {
                let part = f64::from(channel) / 255.0;
                if part <= 0.04045 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(one), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_size_has_its_pixels_as_alpha_red_green_blue() {
        let maps = pixmaps(&plain(256, [10, 20, 30, 255]), 256);
        let sides: Vec<i32> = maps.iter().map(|map| map.0).collect();
        assert_eq!(sides, [22, 24, 32, 48, 64]);
        for map in maps {
            assert_eq!(map.0, map.1);
            assert_eq!(map.2.len(), (map.0 * map.1 * 4) as usize);
            let middle = map.0 as usize / 2;
            assert_eq!(at(&map, middle, middle), [255, 10, 20, 30]);
        }
    }

    #[test]
    fn a_night_blue_plate_with_round_corners_lies_under_the_mark() {
        // A clear picture leaves the plate alone.
        for map in pixmaps(&plain(256, [0, 0, 0, 0]), 256) {
            let side = map.0 as usize;
            let night = [255, 0x10, 0x18, 0x28];
            assert_eq!(at(&map, side / 2, side / 2), night, "{side}");
            for edge in [
                (side / 2, 0),
                (side / 2, side - 1),
                (0, side / 2),
                (side - 1, side / 2),
            ] {
                assert_eq!(at(&map, edge.0, edge.1), night, "{side} {edge:?}");
            }
            for corner in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
                assert_eq!(at(&map, corner.0, corner.1)[0], 0, "{side} {corner:?}");
            }
        }
    }

    #[test]
    fn the_brand_mark_is_seen_on_a_light_panel_and_on_a_dark_one() {
        let mark = include_bytes!("../../../../packaging/brand/open-deck-256.rgba");
        // Breeze and Adwaita, light and dark, and the two ends.
        let panels = [
            [0xFF, 0xFF, 0xFF],
            [0xEF, 0xF0, 0xF1],
            [0x2A, 0x2E, 0x32],
            [0x00, 0x00, 0x00],
        ];
        for map in pixmaps(mark, 256) {
            for panel in panels {
                let seen = map
                    .2
                    .chunks(4)
                    .filter(|pixel| {
                        let alpha = u32::from(pixel[0]);
                        let mixed = [0, 1, 2].map(|i| {
                            let over = u32::from(pixel[i + 1]) * alpha;
                            ((over + u32::from(panel[i]) * (255 - alpha)) / 255) as u8
                        });
                        contrast(mixed, panel) >= 3.0
                    })
                    .count();
                let share = seen as f64 / (map.0 * map.1) as f64;
                assert!(share >= 0.3, "{} on {panel:?}: {share}", map.0);
            }
        }
    }

    #[test]
    fn clear_pixels_give_no_colour_to_their_neighbours() {
        // Left half solid red, right half clear green: the middle stays red.
        let mut rgba = Vec::new();
        for _ in 0..64 {
            for x in 0..64 {
                rgba.extend_from_slice(if x < 33 {
                    &[200, 0, 0, 255]
                } else {
                    &[0, 200, 0, 0]
                });
            }
        }
        let (width, _, bytes) = scaled(&rgba, 64, 32);
        assert_eq!(width, 32);
        let middle = &bytes[16 * 4..16 * 4 + 4];
        assert_eq!(middle[1..], [200, 0, 0]);
        assert!(middle[0] > 0 && middle[0] < 255);
    }

    #[test]
    fn the_picture_is_drawn_at_the_size_the_taskbar_asks_for() {
        let mark = include_bytes!("../../../../packaging/brand/open-deck-256.rgba");
        for side in [16, 20, 24, 32, 48] {
            let map = for_size(mark, 256, side).expect("a picture");
            assert_eq!((map.0, map.1), (side as i32, side as i32), "{side}");
            assert_eq!(map.2.len(), (side * side * 4) as usize, "{side}");
        }
        let smallest = for_size(mark, 256, 0).expect("a picture");
        let largest = for_size(mark, 256, 200).expect("a picture");
        assert_eq!((smallest.0, largest.0), (16, 64));
    }

    #[test]
    fn a_pixel_is_handed_over_blue_first_with_its_alpha_last() {
        let map: Pixmap = (1, 1, vec![0xAA, 0x11, 0x22, 0x33]);
        assert_eq!(bgra(&map), [0x33, 0x22, 0x11, 0xAA]);
    }

    #[test]
    fn a_picture_of_the_wrong_length_gives_no_icon() {
        assert!(pixmaps(&[0; 15], 2).is_empty());
        assert!(pixmaps(&[], 0).is_empty());
    }
}
