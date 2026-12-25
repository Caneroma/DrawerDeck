//! The local calendar time of a moment, for "Last here today at 14:20". The
//! desktop crate has no time library, so the local time comes from the C
//! runtime that every platform has (`localtime_r` on Unix, `_localtime64_s` on
//! Windows). Only the fields the words need are read.

/// A moment in the PC's own time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i64,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// The local time of `unix_ms` (milliseconds since 1970 in UTC), or `None` when
/// the platform cannot say.
pub fn local_time(unix_ms: u64) -> Option<LocalTime> {
    let secs = i64::try_from(unix_ms / 1000).ok()?;
    platform::fields(secs)
}

/// The number of days from 1970-01-01 to the given calendar day (negative before).
/// Two days differ by the number of days between them, whatever the months are.
pub fn day_number(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let m = i64::from(month);
    let shifted_month = if m > 2 { m - 3 } else { m + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(unix)]
mod platform {
    use super::LocalTime;
    use std::ffi::{c_char, c_int, c_long};
    use std::mem::MaybeUninit;

    /// The C `struct tm` as glibc and macOS lay it out.
    #[repr(C)]
    struct Tm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
        tm_gmtoff: c_long,
        tm_zone: *const c_char,
    }

    unsafe extern "C" {
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }

    pub fn fields(secs: i64) -> Option<LocalTime> {
        let mut out = MaybeUninit::<Tm>::uninit();
        // SAFETY: `secs` lives for the call, and `localtime_r` writes a full `Tm` into
        // `out` when it returns a non-null pointer, so `out` is only read after that.
        let tm = unsafe {
            let ptr = localtime_r(&secs, out.as_mut_ptr());
            if ptr.is_null() {
                return None;
            }
            out.assume_init()
        };
        Some(LocalTime {
            year: i64::from(tm.tm_year) + 1900,
            month: u32::try_from(tm.tm_mon + 1).ok()?,
            day: u32::try_from(tm.tm_mday).ok()?,
            hour: u32::try_from(tm.tm_hour).ok()?,
            minute: u32::try_from(tm.tm_min).ok()?,
        })
    }
}

#[cfg(windows)]
mod platform {
    use super::LocalTime;
    use std::ffi::c_int;
    use std::mem::MaybeUninit;

    /// The first nine fields of the C `struct tm`, which is all that is read.
    #[repr(C)]
    struct Tm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
    }

    unsafe extern "C" {
        fn _localtime64_s(out: *mut Tm, time: *const i64) -> c_int;
    }

    pub fn fields(secs: i64) -> Option<LocalTime> {
        let mut out = MaybeUninit::<Tm>::uninit();
        // SAFETY: `_localtime64_s` returns 0 and fills `out` on success; `out` is read only then.
        let tm = unsafe {
            if _localtime64_s(out.as_mut_ptr(), &secs) != 0 {
                return None;
            }
            out.assume_init()
        };
        Some(LocalTime {
            year: i64::from(tm.tm_year) + 1900,
            month: u32::try_from(tm.tm_mon + 1).ok()?,
            day: u32::try_from(tm.tm_mday).ok()?,
            hour: u32::try_from(tm.tm_hour).ok()?,
            minute: u32::try_from(tm.tm_min).ok()?,
        })
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use super::LocalTime;

    pub fn fields(_secs: i64) -> Option<LocalTime> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers_count_calendar_days_across_months_and_leap_years() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(1970, 1, 2), 1);
        assert_eq!(day_number(1969, 12, 31), -1);
        assert_eq!(
            day_number(2000, 3, 1) - day_number(2000, 2, 28),
            2,
            "2000 is a leap year"
        );
        assert_eq!(day_number(2025, 3, 1) - day_number(2025, 2, 28), 1);
        assert_eq!(day_number(2026, 1, 1) - day_number(2025, 12, 31), 1);
        assert_eq!(day_number(2026, 12, 24) - day_number(2026, 12, 1), 23);
    }

    #[test]
    fn the_local_time_of_a_moment_has_its_calendar_fields() {
        // A moment in the middle of a day is on the same calendar day in every
        // time zone within a day's reach, so the test does not depend on the PC's zone.
        let at = local_time(1_782_000_000_000).expect("the platform gives a local time");
        assert!((2026..=2027).contains(&at.year));
        assert!((1..=12).contains(&at.month));
        assert!((1..=31).contains(&at.day));
        assert!(at.hour < 24 && at.minute < 60);
    }
}
