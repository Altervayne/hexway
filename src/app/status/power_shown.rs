//! The power as shown, from what the host read: the battery only when the
//! machine has one, "full" only on the charger at a hundred, Windows' own
//! estimate only while it gives one (never a guess), energy saver, and the
//! power mode's place. And the motion Hexway runs with: what Windows and the
//! motion setting allow, stopped while energy saver is on and the person
//! wants Hexway calmer then. The stored motion setting is never touched.

// -- Crate Imports --
use crate::config::MotionSetting;
use crate::platform::{PowerMode, PowerReading};
use crate::render::MotionScale;
use crate::ui::{BatteryShown, PowerModeShown, PowerShown};

/// The power as shown, from `reading` and the power mode Windows reported.
pub(in crate::app) fn power_shown(reading: &PowerReading, mode: Option<PowerMode>) -> PowerShown {
    let on_charger = reading.on_charger == Some(true);
    let battery = reading.battery.map(|battery| BatteryShown {
        percent: battery.percent,
        charging: battery.charging,
        full: on_charger && !battery.charging && battery.percent == Some(100),
        minutes_left: battery
            .seconds_left
            .filter(|_| !on_charger && !battery.charging)
            .map(|seconds| seconds / 60),
    });
    PowerShown {
        battery,
        energy_saver: reading.energy_saver,
        mode: mode.map(|mode| match mode {
            PowerMode::BestEfficiency => PowerModeShown::BestEfficiency,
            PowerMode::Balanced => PowerModeShown::Balanced,
            PowerMode::BestPerformance => PowerModeShown::BestPerformance,
        }),
    }
}

/// The motion Hexway runs with: none when Windows animates nothing, else
/// the motion setting's, and none while `calm` (energy saver on, and the
/// person wants Hexway calmer then).
pub(in crate::app) fn effective_motion(setting: MotionSetting, windows_animates: bool, calm: bool) -> MotionScale {
    match setting {
        _ if !windows_animates || calm => MotionScale::Off,
        MotionSetting::FollowWindows => MotionScale::Full,
        MotionSetting::Reduced => MotionScale::Reduced,
        MotionSetting::Off => MotionScale::Off,
    }
}

/// What a new reading of the power changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct PowerChange {
    /// A battery came or went: the bars lay their clusters out again.
    pub(in crate::app) battery: bool,
    /// Energy saver came or went: the motion and the mark follow.
    pub(in crate::app) energy_saver: bool,
}

/// What showing `after` instead of `before` changes, `None` when nothing
/// does, so nothing repaints.
pub(in crate::app) fn power_change(before: &PowerShown, after: &PowerShown) -> Option<PowerChange> {
    (before != after).then(|| PowerChange {
        battery: before.battery.is_some() != after.battery.is_some(),
        energy_saver: before.energy_saver != after.energy_saver,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PowerChange, effective_motion, power_change, power_shown};
    use crate::config::MotionSetting;
    use crate::platform::{BatteryReading, PowerMode, PowerReading};
    use crate::render::MotionScale;
    use crate::ui::PowerModeShown;

    fn reading(on_charger: Option<bool>, battery: Option<(Option<u8>, bool, Option<u32>)>, saver: bool) -> PowerReading {
        PowerReading {
            on_charger,
            battery: battery.map(|(percent, charging, seconds_left)| BatteryReading {
                percent,
                charging,
                seconds_left,
            }),
            energy_saver: saver,
        }
    }

    #[test]
    fn a_desktop_shows_no_battery_and_an_unknown_level_stays_unknown() {
        let desktop = power_shown(&reading(Some(true), None, false), Some(PowerMode::Balanced));
        assert_eq!(desktop.battery, None);
        assert_eq!(desktop.mode, Some(PowerModeShown::Balanced));
        let unknown = power_shown(&reading(None, Some((None, false, None)), false), None).battery.expect("a battery");
        assert_eq!((unknown.percent, unknown.full, unknown.minutes_left), (None, false, None));
        assert!(!unknown.low(), "unknown is not low");
        assert_eq!(power_shown(&reading(None, None, true), None).mode, None);
    }

    #[test]
    fn the_estimate_shows_only_on_battery_and_full_only_on_the_charger_at_a_hundred() {
        let draining = power_shown(&reading(Some(false), Some((Some(84), false, Some(11_520))), true), None);
        let battery = draining.battery.expect("a battery");
        assert_eq!((battery.percent, battery.minutes_left, battery.full), (Some(84), Some(192), false));
        assert!(draining.energy_saver);
        let plugged = power_shown(&reading(Some(true), Some((Some(84), true, Some(11_520))), false), None);
        let battery = plugged.battery.expect("a battery");
        assert_eq!((battery.charging, battery.minutes_left, battery.full), (true, None, false));
        let held = power_shown(&reading(Some(true), Some((Some(80), false, Some(11_520))), false), None);
        assert_eq!(held.battery.expect("a battery").minutes_left, None, "on the charger, not charging: no estimate");
        let full = power_shown(&reading(Some(true), Some((Some(100), false, None)), false), None).battery.expect("a battery");
        assert!(full.full);
        let unplugged_full = power_shown(&reading(Some(false), Some((Some(100), false, None)), false), None);
        assert!(!unplugged_full.battery.expect("a battery").full);
        let low = power_shown(&reading(Some(false), Some((Some(10), false, None)), false), None).battery.expect("a battery");
        assert!(low.low());
    }

    #[test]
    fn calm_stops_the_motion_and_the_stored_setting_still_rules_otherwise() {
        assert_eq!(effective_motion(MotionSetting::FollowWindows, true, false), MotionScale::Full);
        assert_eq!(effective_motion(MotionSetting::Reduced, true, false), MotionScale::Reduced);
        assert_eq!(effective_motion(MotionSetting::Off, true, false), MotionScale::Off);
        assert_eq!(effective_motion(MotionSetting::FollowWindows, false, false), MotionScale::Off);
        for setting in [MotionSetting::FollowWindows, MotionSetting::Reduced, MotionSetting::Off] {
            assert_eq!(effective_motion(setting, true, true), MotionScale::Off, "{setting:?}");
        }
    }

    #[test]
    fn only_a_real_change_repaints_and_it_says_what_changed() {
        let desktop = power_shown(&reading(Some(true), None, false), None);
        assert_eq!(power_change(&desktop, &desktop), None, "the same reading changes nothing");
        let saver = power_shown(&reading(Some(true), None, true), None);
        assert_eq!(power_change(&desktop, &saver), Some(PowerChange { battery: false, energy_saver: true }));
        let laptop = power_shown(&reading(Some(true), Some((Some(50), true, None)), false), None);
        assert_eq!(power_change(&desktop, &laptop), Some(PowerChange { battery: true, energy_saver: false }));
        let lower = power_shown(&reading(Some(true), Some((Some(49), true, None)), false), None);
        assert_eq!(power_change(&laptop, &lower), Some(PowerChange { battery: false, energy_saver: false }));
    }
}
