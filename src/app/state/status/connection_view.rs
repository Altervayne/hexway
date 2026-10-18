//! The network, the radios and the power as the bars and the quick settings
//! panel show them: every bar's cluster takes the network (named only on a
//! Wide bar, the only one that writes it) and the battery, and its Start
//! button's logo takes the state it carries; the panel takes the radio
//! tiles with their waits, the strip under them, the network with today's
//! rates, and the power. A bar repaints only when what it shows changed.

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::{airplane_like, network_on_bar};
use crate::ui::{LogoState, NetworkShown, PowerShown, RadioName, RadioShown, RadioStrip, StatusPanel};

impl AppState {
    /// Hand every bar the network, the battery and the logo's state,
    /// repainting the ones that changed.
    pub(super) fn refresh_bar_connection(&mut self) {
        let network = &self.status.shown.network.network;
        let airplane = airplane_like(&self.status.shown.network);
        let power = self.status.power.shown;
        let living = self.settings.effective.personality.living_mark;
        let logo = LogoState::of(network, power.energy_saver, living, self.status.quiet.logo);
        for bar in &mut self.bars {
            let shown = network_on_bar(network, bar.spec.edge, bar.spec.width);
            let connection = bar.bar.set_connection(shown, airplane, power.battery);
            if bar.bar.set_logo(logo) | connection {
                bar.handle.invalidate_all();
            }
        }
    }

    /// The panel's radio tiles, Wi-Fi then Bluetooth, each only when Windows
    /// lists it, and the strip under them.
    pub(super) fn radio_feed(&self) -> (Vec<RadioShown>, RadioStrip) {
        let now = self.status.clock();
        let network = &self.status.shown.network;
        let tiles = RadioName::ALL
            .into_iter()
            .filter_map(|name| {
                Some(RadioShown {
                    name,
                    state: network.radio(name)?,
                    pending: self.status.toggles.pending(name, now),
                    settable: network.radios_settable,
                })
            })
            .collect();
        (tiles, self.status.toggles.strip(self.status.guard.armed(), now))
    }

    /// The network and the power as the panel shows them, with today's rates.
    pub(super) fn connection_feed(&self) -> (NetworkShown, Option<(u64, u64)>, PowerShown) {
        let rates = self.bars.iter().find_map(|bar| bar.bar.network_rates());
        (self.status.shown.network.network.clone(), rates, self.status.power.shown)
    }

    /// Telemetry took the network's rates: the open quick settings panel
    /// shows them again when what it writes changed.
    pub(in crate::app::state) fn follow_network_rates(&mut self) {
        let rates = self.bars.iter().find_map(|bar| bar.bar.network_rates());
        let stale = match self.status_flyout.panel.as_ref().filter(|_| self.status_flyout.visible) {
            Some(StatusPanel::QuickSettings(panel)) => !panel.shows_rates(rates),
            _ => false,
        };
        if stale {
            self.refresh_status_feed();
        }
    }
}
