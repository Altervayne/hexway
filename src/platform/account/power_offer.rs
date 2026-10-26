//! What the power menu may offer besides Restart and Shut down: Sleep, and
//! Hibernate where Windows' own power menu offers it. Windows decides from the
//! power capabilities (a sleep state, a hibernation file) and from the choices
//! it keeps for its own menu: a policy, else the "Show in Power menu" setting,
//! where Sleep shows and Hibernate does not unless turned on. A PC with only
//! Modern Standby (S0 low-power idle) has no sleep state `SetSuspendState`
//! reaches, so Sleep shows there dimmed. Read on the imagery worker.

// -- Windows Imports --
use windows::Win32::System::Power::{GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES};

// -- Crate Imports --
use crate::platform::registry_read::{Hive, dword};

const POLICY_KEY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\Explorer";
const MENU_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FlyoutMenuSettings";

/// Whether Sleep can run, or why not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SleepOffer {
    #[default]
    Available,
    /// Windows' own menu leaves it out, by policy or by the person's setting.
    TurnedOff,
    /// Modern Standby only: the power button sleeps; nothing an app calls does.
    ModernStandby,
    /// No sleep state at all.
    Unsupported,
}

/// What the power menu offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerOffer {
    pub sleep: SleepOffer,
    pub hibernate: bool,
}

/// The power capabilities the offer is decided from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Capabilities {
    sleep_state: bool,
    modern_standby: bool,
    hibernate: bool,
}

/// The power capabilities now; none that cannot be read.
fn read_capabilities() -> Capabilities {
    let mut read = SYSTEM_POWER_CAPABILITIES::default();
    // SAFETY: a structure of the size the call fills.
    let known = unsafe { GetPwrCapabilities(&mut read) };
    Capabilities {
        sleep_state: known && (read.SystemS1 || read.SystemS2 || read.SystemS3),
        modern_standby: known && read.AoAc,
        hibernate: known && read.SystemS4 && read.HiberFilePresent,
    }
}

/// Whether the PC can hibernate now, its hibernation file present: Fast
/// Startup needs it too.
pub(in crate::platform) fn hibernation_ready() -> bool {
    read_capabilities().hibernate
}

/// Read what the power menu offers now.
pub fn read_power_offer() -> PowerOffer {
    let capabilities = read_capabilities();
    let shown = |value: &str| {
        dword(Hive::Machine, POLICY_KEY, value).or_else(|| dword(Hive::Machine, MENU_KEY, value))
    };
    power_offer(capabilities, shown("ShowSleepOption"), shown("ShowHibernateOption"))
}

/// The offer from the capabilities and Windows' menu choices (`None`: not
/// set, so Windows' default).
fn power_offer(capabilities: Capabilities, show_sleep: Option<u32>, show_hibernate: Option<u32>) -> PowerOffer {
    let sleep = if !capabilities.sleep_state && capabilities.modern_standby {
        SleepOffer::ModernStandby
    } else if !capabilities.sleep_state {
        SleepOffer::Unsupported
    } else if show_sleep == Some(0) {
        SleepOffer::TurnedOff
    } else {
        SleepOffer::Available
    };
    PowerOffer {
        sleep,
        hibernate: capabilities.hibernate && show_hibernate.is_some_and(|shown| shown != 0),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Capabilities, SleepOffer, power_offer};

    const S3: Capabilities = Capabilities {
        sleep_state: true,
        modern_standby: false,
        hibernate: true,
    };

    #[test]
    fn sleep_shows_where_a_sleep_state_exists_and_hibernate_only_where_windows_lists_it() {
        let offer = power_offer(S3, None, None);
        assert_eq!(offer.sleep, SleepOffer::Available);
        assert!(!offer.hibernate, "Windows leaves Hibernate out unless it is turned on");
        assert!(power_offer(S3, None, Some(1)).hibernate);
        let no_file = Capabilities { hibernate: false, ..S3 };
        assert!(!power_offer(no_file, None, Some(1)).hibernate);
        assert_eq!(power_offer(S3, Some(0), None).sleep, SleepOffer::TurnedOff);
    }

    #[test]
    fn a_pc_without_a_sleep_state_shows_why() {
        let standby = Capabilities {
            sleep_state: false,
            modern_standby: true,
            hibernate: true,
        };
        assert_eq!(power_offer(standby, None, None).sleep, SleepOffer::ModernStandby);
        assert!(power_offer(standby, None, Some(1)).hibernate);
        let none = Capabilities::default();
        assert_eq!(power_offer(none, Some(1), None).sleep, SleepOffer::Unsupported);
    }
}
