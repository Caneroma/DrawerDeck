//! How loud the PC's mic is, from the samples it gives: the highest sample of each
//! 100 ms, in dB of full scale, mapped to 0 (nothing, or 60 dB down) to 1 (full scale).
//! The samples are only looked at here and never kept.

use std::time::Duration;

/// The span one level is made of.
pub const WINDOW: Duration = Duration::from_millis(100);

/// Turns the highest sample of a window (0 to 1 of full scale) into a level.
pub fn level_of_peak(peak: f32) -> f64 {
    if peak <= 0.0 || peak.is_nan() {
        return 0.0;
    }
    let db = 20.0 * f64::from(peak).log10();
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// Whether a level is sent in place of the last one sent: when it became set or
/// unset, or it changed by 0.02 or more.
pub fn is_news(last: Option<f64>, next: Option<f64>) -> bool {
    match (last, next) {
        (None, None) => false,
        (Some(before), Some(now)) => (before - now).abs() >= 0.02,
        _ => true,
    }
}

/// Takes samples as they come and gives the level of each window once it is full.
/// Keeps only the highest sample of the window.
#[derive(Debug)]
pub struct Meter {
    per_window: usize,
    count: usize,
    peak: f32,
}

impl Meter {
    /// A meter for windows of `per_window` samples (all channels together).
    pub fn new(per_window: usize) -> Self {
        Self {
            per_window: per_window.max(1),
            count: 0,
            peak: 0.0,
        }
    }

    /// Takes these samples (0 to 1 of full scale, any sign). The level of the last
    /// window that became full among them is returned, if one did.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) -> Option<f64> {
        let mut done = None;
        for sample in samples {
            self.peak = self.peak.max(sample.abs());
            self.count += 1;
            if self.count == self.per_window {
                done = Some(level_of_peak(self.peak));
                self.count = 0;
                self.peak = 0.0;
            }
        }
        done
    }
}

/// How the samples of a Windows mix format are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Samples {
    /// 32-bit floats, 0 to 1 of full scale.
    Float32,
    /// Signed 16-bit integers.
    Int16,
}

/// The format tags of `WAVEFORMATEX`.
pub const WAVE_FORMAT_PCM: u16 = 1;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
/// The sub-formats of an extensible format, as their GUIDs are laid out in memory.
pub const SUB_FORMAT_PCM: [u8; 16] = [
    1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71,
];
pub const SUB_FORMAT_FLOAT: [u8; 16] = [
    3, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71,
];

/// The kind of samples of a mix format: its tag, its bits per sample and, for an extensible
/// format, its sub-format. None for any kind this does not read.
pub fn sample_kind(tag: u16, bits: u16, sub_format: Option<[u8; 16]>) -> Option<Samples> {
    let tag = if tag == WAVE_FORMAT_EXTENSIBLE {
        match sub_format? {
            SUB_FORMAT_FLOAT => WAVE_FORMAT_IEEE_FLOAT,
            SUB_FORMAT_PCM => WAVE_FORMAT_PCM,
            _ => return None,
        }
    } else {
        tag
    };
    match (tag, bits) {
        (WAVE_FORMAT_IEEE_FLOAT, 32) => Some(Samples::Float32),
        (WAVE_FORMAT_PCM, 16) => Some(Samples::Int16),
        _ => None,
    }
}

/// The samples (all channels together) of one window at this rate.
pub fn window_samples(rate: u32, channels: u16) -> usize {
    (rate / 10) as usize * usize::from(channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_is_the_top_and_silence_is_nothing() {
        assert_eq!(level_of_peak(1.0), 1.0);
        assert_eq!(level_of_peak(0.0), 0.0);
    }

    #[test]
    fn thirty_db_down_is_half_and_sixty_or_more_down_is_nothing() {
        let thirty_down = 10f32.powf(-30.0 / 20.0);
        assert!((level_of_peak(thirty_down) - 0.5).abs() < 1e-6);
        let sixty_down = 10f32.powf(-60.0 / 20.0);
        assert!(level_of_peak(sixty_down).abs() < 1e-6);
        assert_eq!(level_of_peak(0.0001), 0.0);
    }

    #[test]
    fn a_louder_than_full_sample_is_still_the_top() {
        assert_eq!(level_of_peak(1.5), 1.0);
    }

    #[test]
    fn a_window_gives_its_highest_sample_only_when_it_is_full() {
        let mut meter = Meter::new(4);
        assert_eq!(meter.push([0.0, 0.5, -0.25]), None);
        let level = meter.push([0.1]).expect("the window is full");
        assert!((level - level_of_peak(0.5)).abs() < 1e-9);
    }

    #[test]
    fn the_next_window_starts_empty() {
        let mut meter = Meter::new(2);
        meter.push([1.0, 0.0]).expect("first window");
        let quiet = meter.push([0.0, 0.0]).expect("second window");
        assert_eq!(
            quiet, 0.0,
            "the loud sample of the first window is not kept"
        );
    }

    #[test]
    fn a_read_that_fills_more_than_one_window_gives_the_last_of_them() {
        let mut meter = Meter::new(2);
        let level = meter.push([1.0, 1.0, 0.0, 0.0, 0.5]).expect("two windows");
        assert_eq!(level, 0.0);
    }

    #[test]
    fn news_is_a_change_of_two_hundredths_or_a_set_or_unset() {
        assert!(is_news(None, Some(0.0)), "a level that is heard now");
        assert!(is_news(Some(0.3), None), "a level that is gone");
        assert!(!is_news(None, None));
        assert!(!is_news(Some(0.5), Some(0.51)));
        assert!(is_news(Some(0.5), Some(0.52)));
        assert!(is_news(Some(0.52), Some(0.5)));
    }

    #[test]
    fn the_mix_formats_that_are_read_are_float_and_16_bit_integers() {
        assert_eq!(
            sample_kind(WAVE_FORMAT_IEEE_FLOAT, 32, None),
            Some(Samples::Float32)
        );
        assert_eq!(sample_kind(WAVE_FORMAT_PCM, 16, None), Some(Samples::Int16));
        assert_eq!(
            sample_kind(WAVE_FORMAT_EXTENSIBLE, 32, Some(SUB_FORMAT_FLOAT)),
            Some(Samples::Float32)
        );
        assert_eq!(
            sample_kind(WAVE_FORMAT_EXTENSIBLE, 16, Some(SUB_FORMAT_PCM)),
            Some(Samples::Int16)
        );
        assert_eq!(
            sample_kind(WAVE_FORMAT_PCM, 24, None),
            None,
            "24-bit is not read"
        );
        assert_eq!(
            sample_kind(WAVE_FORMAT_EXTENSIBLE, 24, Some(SUB_FORMAT_PCM)),
            None
        );
        assert_eq!(
            sample_kind(WAVE_FORMAT_EXTENSIBLE, 16, None),
            None,
            "no sub-format"
        );
        assert_eq!(sample_kind(WAVE_FORMAT_EXTENSIBLE, 16, Some([0; 16])), None);
    }

    #[test]
    fn a_window_is_a_tenth_of_a_second_of_every_channel() {
        assert_eq!(window_samples(48_000, 2), 9_600);
        assert_eq!(window_samples(8_000, 1), 800);
    }
}
