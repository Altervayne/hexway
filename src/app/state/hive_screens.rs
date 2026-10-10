//! The screens hives place on: each connected screen with its work area and
//! the screen record it matches, to choose a hive's arrangement and name
//! where each member goes, and with its clues, so a capture can record a
//! screen the file holds no record of. Reading a screen's identity asks the
//! display driver and the registry, never another process, once per screen
//! until the displays change.

// -- Crate Imports --
use super::AppState;
use crate::config::{ConnectedScreen, SeenScreen};
use crate::platform::{ScreenRectangle, enumerate_monitors};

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
        self.known_screens(&monitors)
            .into_iter()
            .map(|screen| HiveScreen {
                device_name: screen.monitor.device_name,
                work_area: screen.monitor.work_area,
                dpi: screen.monitor.dpi,
                record: screen.record,
                clues: screen.clues,
                name: screen.name,
            })
            .collect()
    }
}
