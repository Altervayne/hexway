//! What the status side shows of the network, the radios and the power, as
//! the bar and the quick settings panel are fed it. Every value is whole and
//! "not read yet" is a value of its own, so a level never reads as zero
//! because nothing was read. The network's name is `ShownText`: drawn as
//! written, never formatted into a diagnostic.

// -- Crate Imports --
use crate::ui::copy::ShownText;

/// What carries the connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkShown {
    #[default]
    Wireless,
    Wired,
}

/// The network as shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum NetworkShown {
    /// Not read yet, or Windows' network list is not there.
    #[default]
    Unknown,
    NotConnected,
    /// Connected; `internet` is Windows' own verdict, and `name` shows only
    /// when the person asked for it.
    Connected {
        link: LinkShown,
        internet: bool,
        name: Option<ShownText>,
    },
}

impl NetworkShown {
    /// Whether Windows says there is no internet: no network, or one with no
    /// internet. Not read yet says nothing.
    pub fn offline(&self) -> bool {
        matches!(self, NetworkShown::NotConnected | NetworkShown::Connected { internet: false, .. })
    }
}

/// A radio Hexway shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioName {
    WiFi,
    Bluetooth,
}

impl RadioName {
    pub const ALL: [RadioName; 2] = [RadioName::WiFi, RadioName::Bluetooth];

    /// Its place in a pair kept per radio.
    pub fn index(self) -> usize {
        match self {
            RadioName::WiFi => 0,
            RadioName::Bluetooth => 1,
        }
    }
}

/// A radio's state as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioStateShown {
    On,
    Off,
    /// A switch, the firmware or a missing driver keeps it off.
    Unavailable,
}

/// One radio tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioShown {
    pub name: RadioName,
    pub state: RadioStateShown,
    /// Turning on (`true`) or off, until Windows reports it.
    pub pending: Option<bool>,
    /// Windows lets Hexway turn it on and off.
    pub settable: bool,
}

/// What the message strip under the tiles says, if anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioStrip {
    #[default]
    None,
    /// Bluetooth turned off from here waits to be kept off.
    KeepOff,
    /// Windows refused a radio's change.
    Refused,
}

/// The battery as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryShown {
    /// `None` when Windows does not know.
    pub percent: Option<u8>,
    pub charging: bool,
    /// On the charger and full.
    pub full: bool,
    /// Windows' own estimate on battery, when it gives one.
    pub minutes_left: Option<u32>,
}

impl BatteryShown {
    /// The one orange moment: at or under 10 percent and not charging.
    pub fn low(&self) -> bool {
        !self.charging && self.percent.is_some_and(|percent| percent <= 10)
    }
}

/// The power mode slider's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerModeShown {
    BestEfficiency,
    Balanced,
    BestPerformance,
}

/// The power as shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerShown {
    /// `None` on a machine with no battery.
    pub battery: Option<BatteryShown>,
    pub energy_saver: bool,
    /// `None` until Windows says, or outside the slider's places.
    pub mode: Option<PowerModeShown>,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BatteryShown, LinkShown, NetworkShown};

    #[test]
    fn offline_is_windows_verdict_and_unread_says_nothing() {
        assert!(!NetworkShown::Unknown.offline());
        assert!(NetworkShown::NotConnected.offline());
        let connected = |internet| NetworkShown::Connected {
            link: LinkShown::Wired,
            internet,
            name: None,
        };
        assert!(connected(false).offline());
        assert!(!connected(true).offline());
    }

    #[test]
    fn low_is_ten_percent_or_under_and_never_while_charging() {
        let battery = |percent, charging| BatteryShown {
            percent,
            charging,
            full: false,
            minutes_left: None,
        };
        assert!(battery(Some(10), false).low());
        assert!(battery(Some(0), false).low());
        assert!(!battery(Some(11), false).low());
        assert!(!battery(Some(5), true).low());
        assert!(!battery(None, false).low(), "unknown is not low");
    }
}
