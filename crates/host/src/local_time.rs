//! The PC's own clock: the local fields of a moment and the offset from UTC they give.
//! The zone is read at every ask, because it can change while the app runs (travel):
//! `tzset` before `localtime_r` on Unix, and on Windows `SystemTimeToTzSpecificLocalTimeEx`
//! with no zone given, which uses the zone that is set now.

use crate::connections::calendar::civil::{DAY, days_from_civil};

/// The local calendar fields of a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalFields {
    pub year: i64,
    /// 1 to 12.
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

/// The offset from UTC, in seconds, of a moment whose local fields are `local`.
pub fn offset_from_fields(local: LocalFields, utc: i64) -> i32 {
    // Fields the runtime would never give are refused: the offset is then 0.
    let plausible = (-9_999..=9_999).contains(&local.year)
        && (1..=12).contains(&local.month)
        && (1..=31).contains(&local.day)
        && (0..=23).contains(&local.hour)
        && (0..=59).contains(&local.minute)
        && (0..=60).contains(&local.second);
    if !plausible {
        return 0;
    }
    let days = days_from_civil(local.year, local.month, local.day);
    let secs = local.hour * 3600 + local.minute * 60 + local.second;
    // Wide arithmetic, so that no moment overflows: an offset that does not fit is 0.
    let local_secs = i128::from(days) * i128::from(DAY) + i128::from(secs);
    i32::try_from(local_secs - i128::from(utc)).unwrap_or(0)
}

/// The PC's local fields at a moment (UTC seconds); None when the system cannot say.
#[cfg(unix)]
pub fn local_fields(utc: i64) -> Option<LocalFields> {
    let time = utc as libc::time_t;
    unsafe extern "C" {
        fn tzset();
    }
    // SAFETY: `tzset` takes no arguments and only reads the zone setting.
    unsafe { tzset() };
    // SAFETY: `localtime_r` reads `time` and writes only into `tm`, a zeroed struct of our own.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some(LocalFields {
        year: i64::from(tm.tm_year) + 1900,
        month: i64::from(tm.tm_mon) + 1,
        day: i64::from(tm.tm_mday),
        hour: i64::from(tm.tm_hour),
        minute: i64::from(tm.tm_min),
        second: i64::from(tm.tm_sec),
    })
}

/// The PC's local fields at a moment (UTC seconds); None when the system cannot say.
#[cfg(windows)]
pub fn local_fields(utc: i64) -> Option<LocalFields> {
    use std::ffi::c_void;

    /// A FILETIME: 100 ns ticks since 1601 in UTC, in two halves.
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    /// A SYSTEMTIME, as the Windows API lays it out.
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    unsafe extern "system" {
        fn FileTimeToSystemTime(file_time: *const FileTime, system_time: *mut SystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTimeEx(
            zone: *const c_void,
            utc_time: *const SystemTime,
            local_time: *mut SystemTime,
        ) -> i32;
    }

    // From 1601 to 1970, in seconds; a moment before 1601 cannot be given.
    let ticks = u64::try_from(utc.checked_add(11_644_473_600)?)
        .ok()?
        .checked_mul(10_000_000)?;
    let file_time = FileTime {
        low: ticks as u32,
        high: (ticks >> 32) as u32,
    };
    let mut utc_time = SystemTime::default();
    let mut local = SystemTime::default();
    // SAFETY: both structs are of the API's layout and live for the calls; a null zone
    // asks for the zone set now, and a false result is not read.
    unsafe {
        if FileTimeToSystemTime(&file_time, &mut utc_time) == 0 {
            return None;
        }
        if SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc_time, &mut local) == 0 {
            return None;
        }
    }
    Some(LocalFields {
        year: i64::from(local.year),
        month: i64::from(local.month),
        day: i64::from(local.day),
        hour: i64::from(local.hour),
        minute: i64::from(local.minute),
        second: i64::from(local.second),
    })
}

/// The PC's local fields at a moment; a platform without a clock of its own says none.
#[cfg(not(any(unix, windows)))]
pub fn local_fields(_utc: i64) -> Option<LocalFields> {
    None
}

/// The PC's offset from UTC at a moment, in seconds: the local fields minus UTC. 0 when the
/// system cannot say.
pub fn pc_offset(utc: i64) -> i32 {
    local_fields(utc).map_or(0, |local| offset_from_fields(local, utc))
}

#[cfg(test)]
pub(crate) static CLOCK_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-06-20 in UTC: summer in the northern half, winter in the southern.
    const SUMMER: i64 = 1_782_000_000;
    /// 2025-12-29 in UTC.
    const WINTER: i64 = 1_767_000_000;

    #[cfg(unix)]
    #[test]
    fn a_change_of_the_zone_is_seen_at_the_next_ask() {
        let _lock = CLOCK_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let before = std::env::var_os("TZ");
        // SAFETY: test-only; the setting is restored at the end, and the other tests that
        // read the clock wait for CLOCK_TEST.
        unsafe { std::env::set_var("TZ", "America/New_York") };
        assert_eq!(pc_offset(SUMMER), -4 * 3600, "New York in summer");
        assert_eq!(pc_offset(WINTER), -5 * 3600, "New York in winter");
        // SAFETY: as above.
        unsafe { std::env::set_var("TZ", "Asia/Kolkata") };
        assert_eq!(
            pc_offset(SUMMER),
            5 * 3600 + 1800,
            "the zone changed: Kolkata now"
        );
        // SAFETY: as above.
        unsafe {
            match before {
                Some(value) => std::env::set_var("TZ", value),
                None => std::env::remove_var("TZ"),
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_fields_agree_with_the_c_runtime_in_winter_and_summer() {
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

        let _lock = CLOCK_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        for utc in [now, WINTER, SUMMER] {
            let ours = local_fields(utc).expect("the system gives the fields");
            let mut out = MaybeUninit::<Tm>::uninit();
            // SAFETY: `_localtime64_s` returns 0 and fills `out` on success; `out` is read only then.
            let theirs = unsafe {
                assert_eq!(_localtime64_s(out.as_mut_ptr(), &utc), 0);
                out.assume_init()
            };
            assert_eq!(ours.year, i64::from(theirs.tm_year) + 1900);
            assert_eq!(ours.month, i64::from(theirs.tm_mon) + 1);
            assert_eq!(ours.day, i64::from(theirs.tm_mday));
            assert_eq!(ours.hour, i64::from(theirs.tm_hour));
            assert_eq!(ours.minute, i64::from(theirs.tm_min));
        }
    }
}
