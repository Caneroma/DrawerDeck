//! The battery of a Windows PC: from `GetSystemPowerStatus` and `CallNtPowerInformation`.
//! `reading_of` is pure and runs on every system; only the two calls are Windows only.

use deck_protocol::{BatteryReading, BatteryState};

/// The battery flag of a PC with no battery, and of one whose state is not known.
const NO_BATTERY: u8 = 128;
const UNKNOWN: u8 = 255;
/// Rate 0 and 0x80000000 say the power is not known.
const RATE_UNKNOWN: i32 = i32::MIN;
/// The time left is not known at this value.
const TIME_UNKNOWN: u32 = u32::MAX;
/// More time left than this is not believed (as on Linux).
const MAX_SECONDS_LEFT: u64 = 24 * 3600;
/// From this percent, a battery that is neither charging nor used is full.
const FULL_PERCENT: f64 = 95.0;

/// What the two calls say, as they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Raw {
    pub battery_flag: u8,
    pub percent: u8,
    pub on_mains: bool,
    pub charging: bool,
    pub discharging: bool,
    /// Signed, in milliwatts.
    pub rate_mw: i32,
    pub seconds_left: u32,
    pub remaining_mwh: u32,
    pub max_mwh: u32,
}

/// The reading the app shows, or None when the PC has no battery or does not say.
pub fn reading_of(raw: Raw) -> Option<BatteryReading> {
    if raw.battery_flag == NO_BATTERY || raw.battery_flag == UNKNOWN {
        return None;
    }
    let percent = match (raw.remaining_mwh, raw.max_mwh) {
        (remaining, max) if max > 0 => f64::from(remaining) / f64::from(max) * 100.0,
        _ if raw.percent <= 100 => f64::from(raw.percent),
        _ => return None,
    }
    .clamp(0.0, 100.0);

    let idle = !raw.charging && !raw.discharging;
    let full = (raw.on_mains && percent >= 100.0) || (idle && percent >= FULL_PERCENT);
    let state = if full {
        BatteryState::Full
    } else if raw.charging {
        BatteryState::Charging
    } else if raw.discharging {
        BatteryState::Discharging
    } else {
        BatteryState::Idle
    };

    let watts = (raw.rate_mw != 0 && raw.rate_mw != RATE_UNKNOWN)
        .then(|| f64::from(raw.rate_mw.unsigned_abs()) / 1000.0);
    let seconds_left = (state == BatteryState::Discharging
        && raw.seconds_left != TIME_UNKNOWN
        && u64::from(raw.seconds_left) <= MAX_SECONDS_LEFT)
        .then_some(u64::from(raw.seconds_left));

    Some(BatteryReading {
        percent,
        state: state as i32,
        watts,
        seconds_left,
        health_percent: None,
    })
}

/// The battery now, or None when the calls fail.
#[cfg(windows)]
pub fn read_now() -> Option<Raw> {
    use windows::Win32::System::Power::{
        CallNtPowerInformation, GetSystemPowerStatus, SYSTEM_BATTERY_STATE, SYSTEM_POWER_STATUS,
        SystemBatteryState,
    };

    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: the call writes one `SYSTEM_POWER_STATUS` into the place it is given.
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    let mut state = SYSTEM_BATTERY_STATE::default();
    let size = std::mem::size_of::<SYSTEM_BATTERY_STATE>() as u32;
    // SAFETY: the buffer is one `SYSTEM_BATTERY_STATE` and its size is given with it.
    let code = unsafe {
        CallNtPowerInformation(
            SystemBatteryState,
            None,
            0,
            Some((&mut state as *mut SYSTEM_BATTERY_STATE).cast()),
            size,
        )
    };
    if code.is_err() {
        return None;
    }
    Some(Raw {
        battery_flag: status.BatteryFlag,
        percent: status.BatteryLifePercent,
        on_mains: status.ACLineStatus == 1,
        charging: state.Charging != 0,
        discharging: state.Discharging != 0,
        rate_mw: state.Rate as i32,
        seconds_left: state.EstimatedTime,
        remaining_mwh: state.RemainingCapacity,
        max_mwh: state.MaxCapacity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Raw {
        Raw {
            battery_flag: 8,
            percent: 50,
            on_mains: false,
            charging: false,
            discharging: true,
            rate_mw: 12_000,
            seconds_left: 3_600,
            remaining_mwh: 30_000,
            max_mwh: 60_000,
        }
    }

    #[test]
    fn no_battery_or_unknown_gives_no_reading() {
        assert_eq!(
            reading_of(Raw {
                battery_flag: NO_BATTERY,
                ..raw()
            }),
            None
        );
        assert_eq!(
            reading_of(Raw {
                battery_flag: UNKNOWN,
                ..raw()
            }),
            None
        );
    }

    #[test]
    fn discharging_shows_percent_power_and_time_left() {
        let reading = reading_of(raw()).expect("a reading");
        assert_eq!(reading.percent, 50.0);
        assert_eq!(reading.state, BatteryState::Discharging as i32);
        assert_eq!(reading.watts, Some(12.0));
        assert_eq!(reading.seconds_left, Some(3_600));
        assert_eq!(reading.health_percent, None);
    }

    #[test]
    fn unknown_rate_and_time_are_left_out() {
        let reading = reading_of(Raw {
            rate_mw: 0,
            seconds_left: TIME_UNKNOWN,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(reading.watts, None);
        assert_eq!(reading.seconds_left, None);
        let minimum = reading_of(Raw {
            rate_mw: RATE_UNKNOWN,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(minimum.watts, None);
    }

    #[test]
    fn charging_is_signed_rate_taken_as_positive() {
        let reading = reading_of(Raw {
            charging: true,
            discharging: false,
            rate_mw: -20_000,
            seconds_left: 100,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(reading.state, BatteryState::Charging as i32);
        assert_eq!(reading.watts, Some(20.0));
        assert_eq!(reading.seconds_left, None);
    }

    #[test]
    fn full_on_mains_at_100_or_idle_at_95() {
        let on_mains = reading_of(Raw {
            on_mains: true,
            charging: false,
            discharging: false,
            remaining_mwh: 60_000,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(on_mains.state, BatteryState::Full as i32);
        let idle = reading_of(Raw {
            charging: false,
            discharging: false,
            remaining_mwh: 57_000,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(idle.state, BatteryState::Full as i32);
        let idle_low = reading_of(Raw {
            charging: false,
            discharging: false,
            remaining_mwh: 56_000,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(idle_low.state, BatteryState::Idle as i32);
    }

    #[test]
    fn percent_falls_back_to_the_status_when_capacity_is_missing() {
        let reading = reading_of(Raw {
            remaining_mwh: 0,
            max_mwh: 0,
            percent: 80,
            ..raw()
        })
        .expect("a reading");
        assert_eq!(reading.percent, 80.0);
        assert_eq!(
            reading_of(Raw {
                percent: 255,
                max_mwh: 0,
                ..raw()
            }),
            None
        );
    }
}
