//! The screens hives place on: each connected screen with its work area and
//! the screen record it matches, to choose a hive's arrangement and name
//! where each member goes, and with its clues, so a capture can record a
//! screen the file holds no record of. Reading a screen's identity asks the
//! display driver and the registry, never another process, once per screen
//! until the displays change.

// -- Crate Imports --
use super::AppState;
use super::placement_screens::connected_screens;
use crate::config::{ConnectedScreen, SeenScreen, match_screens};
use crate::platform::{ScreenIdentity, ScreenRectangle, enumerate_monitors, screen_identity};

/// One connected screen as hives see it.
#[derive(Clone, Debug)]
pub(super) struct HiveScreen {
    pub(super) device_name: String,
    pub(super) work_area: ScreenRectangle,
    pub(super) dpi: u32,
    /// The screen record it matches, by id.
    pub(super) record: Option<String>,
    pub(super) clues: ConnectedScreen,
    pub(super) name: Option<String>,
}

impl HiveScreen {
    /// The screen as a capture records it.
    pub(super) fn seen(&self) -> SeenScreen {
        SeenScreen {
            record: self.record.clone(),
            clues: self.clues.clone(),
            name: self.name.clone(),
        }
    }
}

impl AppState {
    /// Every connected screen, in the order Windows lists them.
    pub(super) fn hive_screens(&self) -> Vec<HiveScreen> {
        let Ok(monitors) = enumerate_monitors() else {
            return Vec::new();
        };
        let Some(main) = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .or_else(|| monitors.first())
        else {
            return Vec::new();
        };
        let identity_of = |device_name: &str| self.cached_identity(device_name);
        let connected = connected_screens(&monitors, main, &identity_of);
        let clues: Vec<ConnectedScreen> =
            connected.iter().map(|(screen, _)| screen.clone()).collect();
        let records = self.settings.session.store().screens();
        let pairs = match_screens(records, &clues);
        monitors
            .iter()
            .zip(connected)
            .enumerate()
            .map(|(index, (monitor, (clues, name)))| HiveScreen {
                device_name: monitor.device_name.clone(),
                work_area: monitor.work_area,
                dpi: monitor.dpi,
                record: pairs
                    .iter()
                    .find(|(_, screen)| *screen == index)
                    .map(|(record, _)| records[*record].id.clone()),
                clues,
                name,
            })
            .collect()
    }
}

impl AppState {
    /// A screen's identity, read from the display driver and the registry
    /// once per screen until the displays change.
    fn cached_identity(&self, device_name: &str) -> ScreenIdentity {
        let mut cache = self.hives.identities.borrow_mut();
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
}
