//! The power on the host, with no worker: read at startup, registered for on
//! the host once it runs, and read again whole when Windows says something
//! changed or the machine woke. A battery that comes or goes lays the bars
//! out again (the cluster keeps its slot for it); energy saver coming or
//! going changes the motion and the logo. Waking reads every worker's state
//! again and lets the guard's countdown catch up with the clock.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_spec::{BarSpec, shown_icons};
use super::media_worker::MediaInput;
use super::network_worker::NetworkCommand;
use super::sound_worker::SoundInput;
use crate::app::status::{power_change, power_shown};
use crate::platform::{PowerNotifications, PowerReading, power_mode, read_power_status};
use crate::ui::PowerShown;

/// One thing waking does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WakeStep {
    ReadPower,
    ListNetwork,
    ReadSound,
    ReadMedia,
    CatchUpGuard,
}

/// Waking, in order: the power first, so the rest sees it.
const ON_WAKE: [WakeStep; 5] = [
    WakeStep::ReadPower,
    WakeStep::ListNetwork,
    WakeStep::ReadSound,
    WakeStep::ReadMedia,
    WakeStep::CatchUpGuard,
];

/// The power as the UI thread holds it. Its notifications are released when
/// it drops, before the host goes.
pub(in crate::app::state) struct PowerSide {
    notifications: Option<PowerNotifications>,
    pub(super) shown: PowerShown,
}

impl PowerSide {
    pub(super) fn new(reading: PowerReading) -> PowerSide {
        PowerSide {
            notifications: None,
            shown: power_shown(&reading, power_mode()),
        }
    }

    /// Whether the machine has a battery.
    pub(in crate::app::state) fn battery_present(&self) -> bool {
        self.shown.battery.is_some()
    }

    /// Whether energy saver is on.
    pub(in crate::app::state) fn energy_saver(&self) -> bool {
        self.shown.energy_saver
    }
}

impl AppState {
    /// Listen to the power's changes on the host.
    pub(in crate::app::state) fn listen_to_power(&mut self) {
        self.status.power.notifications = Some(PowerNotifications::register(self.host.handle()));
        self.on_power_changed();
    }

    /// The power changed: read it again and show what changed.
    pub(in crate::app::state) fn on_power_changed(&mut self) {
        let shown = power_shown(&read_power_status(), power_mode());
        let before = std::mem::replace(&mut self.status.power.shown, shown);
        let Some(change) = power_change(&before, &shown) else {
            return;
        };
        if change.battery {
            self.restyle_bars_for_battery();
        }
        if change.energy_saver {
            self.read_motion_settings();
            self.follow_tray_calm();
        }
        self.refresh_bar_status();
        self.refresh_status_feed();
    }

    /// The machine woke: the power, the network, the radios, the sound and
    /// the media are read again, the guard catches up with the clock, and a
    /// look for updates waits no longer.
    pub(in crate::app::state) fn on_resumed(&mut self) {
        self.update_work_woke();
        for step in ON_WAKE {
            match step {
                WakeStep::ReadPower => self.on_power_changed(),
                WakeStep::ListNetwork => {
                    self.send_network(NetworkCommand::Refresh);
                }
                WakeStep::ReadSound => {
                    if let Some(worker) = &self.workers.sound {
                        worker.send(SoundInput::DevicesChanged);
                    }
                }
                WakeStep::ReadMedia => {
                    if let Some(worker) = &self.workers.media {
                        worker.send(MediaInput::Changed);
                    }
                }
                WakeStep::CatchUpGuard => self.tick_radios(),
            }
        }
    }

    /// A battery came or went: every bar's cluster takes its slot or gives
    /// it back.
    fn restyle_bars_for_battery(&mut self) {
        let icons = shown_icons(self.settings.effective.quick_settings.icons, self.status.power.battery_present());
        for index in 0..self.bars.len() {
            let spec = BarSpec {
                status_icons: icons,
                ..self.bars[index].spec
            };
            match self.bars[index].restyle(spec) {
                Ok(_) => self.draw_bar_now(index),
                Err(error) => self.note_render_failure("bar restyle failed", &error),
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ON_WAKE, WakeStep};

    #[test]
    fn waking_reads_the_power_first_and_lets_the_guard_catch_up() {
        assert_eq!(ON_WAKE.first(), Some(&WakeStep::ReadPower));
        for step in [WakeStep::ListNetwork, WakeStep::ReadSound, WakeStep::ReadMedia, WakeStep::CatchUpGuard] {
            assert!(ON_WAKE.contains(&step), "{step:?}");
        }
    }
}
