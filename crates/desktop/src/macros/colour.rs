//! The seven colours a macro button can have. A chosen colour is stored as its
//! bright value; a colour a macro already has is shown as the nearest of the
//! seven, and is kept until the person chooses another. The phone's key colour
//! uses the same names (web/public/js/deck/model.js `nearestColour`).

/// The seven swatches in display order, as they are stored.
pub const SWATCHES: [&str; 7] = [
    "#FF7A66", "#FFBE55", "#4FD69A", "#52CDEB", "#74A8FF", "#AC93FF", "#D5DDEE",
];

/// The name of each swatch, in the same order as `SWATCHES`.
const NAMES: [&str; 7] = ["coral", "amber", "green", "cyan", "blue", "violet", "slate"];

/// Colours that earlier versions offered, with the name they show as.
const OLD_COLOURS: [(&str, &str); 8] = [
    ("#DAFA9C", "green"),
    ("#5EEAD4", "cyan"),
    ("#60A5FA", "blue"),
    ("#FBBF24", "amber"),
    ("#F87171", "coral"),
    ("#C4B5FD", "violet"),
    ("#F9A8D4", "coral"),
    ("#A3A599", "slate"),
];

/// The hue, in degrees, that each name stands for. Other colours go to the nearest.
const HUES: [(f64, &str); 6] = [
    (8.0, "coral"),
    (38.0, "amber"),
    (154.0, "green"),
    (192.0, "cyan"),
    (218.0, "blue"),
    (253.0, "violet"),
];

/// The name of the colour `text` shows as. Any text that is not a colour is slate.
pub fn nearest_colour(text: &str) -> &'static str {
    let key = text.trim().to_ascii_uppercase();
    if let Some(index) = SWATCHES.iter().position(|hex| *hex == key) {
        return NAMES[index];
    }
    if let Some((_, name)) = OLD_COLOURS.iter().find(|(hex, _)| *hex == key) {
        return name;
    }
    let Some(rgb) = rgb_of(&key) else {
        return "slate";
    };
    let [r, g, b] = rgb.map(|value| f64::from(value) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let spread = max - min;
    let lightness = (max + min) / 2.0;
    let saturation = if spread == 0.0 {
        0.0
    } else {
        spread / (1.0 - (2.0 * lightness - 1.0).abs())
    };
    if saturation < 0.2 {
        return "slate";
    }
    let hue = if max == r {
        ((g - b) / spread) % 6.0
    } else if max == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let degrees = (hue * 60.0 + 360.0) % 360.0;
    let mut best = "slate";
    let mut best_distance = f64::INFINITY;
    for (at, name) in HUES {
        let apart = (degrees - at).abs();
        let distance = apart.min(360.0 - apart);
        if distance < best_distance {
            best_distance = distance;
            best = name;
        }
    }
    best
}

/// The bright swatch a colour shows as, for the colour field to mark.
pub fn nearest_swatch(text: &str) -> &'static str {
    let name = nearest_colour(text);
    NAMES
        .iter()
        .position(|known| *known == name)
        .map_or(SWATCHES[6], |index| SWATCHES[index])
}

/// Red, green and blue of `#RRGGBB` or `#RGB`, in upper case. None for anything else.
fn rgb_of(key: &str) -> Option<[u8; 3]> {
    let digits = key.strip_prefix('#')?;
    let full: String = match digits.len() {
        6 => digits.to_string(),
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    if !full.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&full[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The cases the phone also runs: web/test/deck/look-cases.json.
    fn shared_cases() -> Value {
        serde_json::from_str(include_str!("../../../../web/test/deck/look-cases.json"))
            .expect("shared cases are valid JSON")
    }

    #[test]
    fn each_swatch_is_its_own_name_and_nearest_swatch_keeps_it() {
        for (index, hex) in SWATCHES.iter().enumerate() {
            assert_eq!(nearest_colour(hex), NAMES[index], "{hex}");
            assert_eq!(nearest_swatch(&hex.to_ascii_lowercase()), *hex);
        }
    }

    #[test]
    fn colours_match_the_shared_cases() {
        let cases = shared_cases();
        let colours = cases["colours"].as_array().expect("colours list");
        assert!(colours.len() > 20);
        for case in colours {
            let colour = case["colour"].as_str().expect("colour");
            let name = case["name"].as_str().expect("name");
            assert_eq!(nearest_colour(colour), name, "{colour:?}");
        }
    }

    #[test]
    fn a_colour_that_is_not_a_swatch_shows_as_the_nearest_of_the_seven() {
        assert_eq!(nearest_swatch("#5EEAD4"), "#52CDEB");
        assert_eq!(nearest_swatch("#A3A599"), "#D5DDEE");
        assert_eq!(nearest_swatch("nonsense"), "#D5DDEE");
    }
}
