//! The one sentence about a speed test result, and the sentence of a failed test. Plain words, the
//! same for every device.

/// What a test that did not finish says.
pub const FAILED_WORDS: &str = "The test did not finish. Try again.";

/// The sentence for a result: slow sending comes first, since it spoils video calls whatever the
/// download is; otherwise the download says what it is good for.
pub fn words_of(down_mbit: f64, up_mbit: f64) -> &'static str {
    if up_mbit < 3.0 {
        "Video calls may stutter: sending is slow."
    } else if down_mbit < 5.0 {
        "Enough for mail and web pages."
    } else if down_mbit < 25.0 {
        "Good for video in HD."
    } else if down_mbit < 100.0 {
        "Good for video calls and 4K films."
    } else {
        "Fast enough for everything at once."
    }
}
