//! Each connected screen as Hexway knows it: the monitor, its identity clues
//! and own name, and the screen record it matches now. Bars, hives, routines
//! and the Screens page all read one list. A screen's identity is read from
//! the display driver and the registry once per screen until the displays
//! change; matching is pure and runs again against the file as it is now, or
//! as a change would leave it. Also the main screen fixed at startup, known
//! by its identity rather than by the name Windows gives it this session.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_plan::same_screen;
use super::super::placement_screens::connected_screens;
use super::ScreenState;
use super::settings_screens::screen_box;
use crate::config::{
    BarProfile, BarRecord, ConnectedScreen, DockEdge, ScreenBox, ScreenRecord, match_screens,
};
use crate::platform::{Monitor, ScreenIdentity, screen_identity, windows_taskbar_edges};

/// One connected screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct KnownScreen {
    pub(in crate::app::state) monitor: Monitor,
    pub(in crate::app::state) clues: ConnectedScreen,
    /// The monitor's own name.
    pub(in crate::app::state) name: Option<String>,
    /// The screen record it matches, by id.
    pub(in crate::app::state) record: Option<String>,
}

impl KnownScreen {
    /// Whether a record could ever find the screen again: it gives a device
    /// path or an EDID product.
    pub(in crate::app::state) fn is_identifiable(&self) -> bool {
        self.clues.device_path.is_some() || self.clues.product.is_some()
    }
}

/// The screen that was primary at startup, the main one for the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct MainScreen {
    pub(in crate::app::state) device_name: String,
    pub(in crate::app::state) clues: ConnectedScreen,
}

impl MainScreen {
    /// The main screen among `screens`: the primary one.
    pub(in crate::app::state) fn of(screens: &[KnownScreen]) -> Option<MainScreen> {
        let screen = screens.iter().find(|screen| screen.monitor.is_primary)?;
        Some(MainScreen {
            device_name: screen.monitor.device_name.clone(),
            clues: screen.clues.clone(),
        })
    }

    /// Whether `screen` is the main screen: by its identity when both can
    /// be identified, else by its name.
    pub(in crate::app::state) fn is(&self, screen: &KnownScreen) -> bool {
        if screen.is_identifiable() && identifiable(&self.clues) {
            same_screen(&self.clues, &screen.clues)
        } else {
            screen
                .monitor
                .device_name
                .eq_ignore_ascii_case(&self.device_name)
        }
    }
}

/// Whether clues could ever find a screen again.
fn identifiable(clues: &ConnectedScreen) -> bool {
    clues.device_path.is_some() || clues.product.is_some()
}

/// `screens` matched again against `records`: the records a change would
/// leave in the file.
pub(in crate::app::state) fn rematched(
    screens: &[KnownScreen],
    records: &[ScreenRecord],
) -> Vec<KnownScreen> {
    let clues: Vec<ConnectedScreen> = screens.iter().map(|screen| screen.clues.clone()).collect();
    let pairs = match_screens(records, &clues);
    screens
        .iter()
        .enumerate()
        .map(|(index, screen)| KnownScreen {
            record: pairs
                .iter()
                .find(|(_, matched)| *matched == index)
                .map(|(record, _)| records[*record].id.clone()),
            ..screen.clone()
        })
        .collect()
}

/// Each of `screens`' box and the edges its Windows taskbar holds, in order.
pub(in crate::app::state) fn screen_places(
    screens: &[KnownScreen],
) -> (Vec<ScreenBox>, Vec<Vec<DockEdge>>) {
    let boxes = screens.iter().map(screen_box).collect();
    let taskbars = screens
        .iter()
        .map(|screen| windows_taskbar_edges(screen.monitor.bounds))
        .collect();
    (boxes, taskbars)
}

/// Whether one of `bars` names main on a screen none of `screens` matches.
pub(in crate::app::state) fn main_away(screens: &[KnownScreen], bars: &[BarRecord]) -> bool {
    bars.iter().any(|bar| {
        bar.keys.profile == Some(BarProfile::Main)
            && !screens
                .iter()
                .any(|screen| screen.record.as_deref() == Some(bar.screen.as_str()))
    })
}

impl ScreenState {
    /// A screen's identity, read once per screen until the displays change.
    pub(in crate::app::state) fn identity(&self, device_name: &str) -> ScreenIdentity {
        let mut cache = self.identities.borrow_mut();
        if let Some((_, identity)) = cache
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(device_name))
        {
            return identity.clone();
        }
        let identity = screen_identity(device_name);
        cache.push((device_name.to_owned(), identity.clone()));
        identity
    }

    /// `monitors` as Hexway knows them, each matched against `records`.
    pub(in crate::app::state) fn known(
        &self,
        monitors: &[Monitor],
        records: &[ScreenRecord],
    ) -> Vec<KnownScreen> {
        let Some(main) = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .or_else(|| monitors.first())
        else {
            return Vec::new();
        };
        let identity_of = |device_name: &str| self.identity(device_name);
        let connected = connected_screens(monitors, main, &identity_of);
        let clues: Vec<ConnectedScreen> =
            connected.iter().map(|(screen, _)| screen.clone()).collect();
        let pairs = match_screens(records, &clues);
        monitors
            .iter()
            .zip(connected)
            .enumerate()
            .map(|(index, (monitor, (clues, name)))| KnownScreen {
                monitor: monitor.clone(),
                clues,
                name,
                record: pairs
                    .iter()
                    .find(|(_, screen)| *screen == index)
                    .map(|(record, _)| records[*record].id.clone()),
            })
            .collect()
    }
}

impl AppState {
    /// `monitors` as Hexway knows them now.
    pub(in crate::app::state) fn known_screens(&self, monitors: &[Monitor]) -> Vec<KnownScreen> {
        self.screens
            .known(monitors, self.settings.session.store().screens())
    }
}
