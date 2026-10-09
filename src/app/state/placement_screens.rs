//! Which connected screen a step's `screen` names: the main screen (the one
//! primary at startup), the screen the run began from, the screen nearest the
//! main one in a direction, or the screen a `screen.<id>` record matches. A
//! screen that is not connected falls back to the main screen, and the end
//! line names what was missing; nothing is written.

// -- Crate Imports --
use super::AppState;
use crate::config::{
    ConnectedScreen, Direction, ScreenBox, ScreenChoice, ScreenPosition, match_screens,
    nearest_toward, position_of,
};
use crate::locale::TextKey;
use crate::platform::{
    Monitor, ScreenIdentity, ScreenRectangle, enumerate_monitors, screen_identity,
};
use crate::ui::copy::Phrase;

/// The words for a screen a direction names, and for a screen record with no
/// name of its own.
const LEFT: TextKey = TextKey::new("place.screen.left");
const RIGHT: TextKey = TextKey::new("place.screen.right");
const ABOVE: TextKey = TextKey::new("place.screen.above");
const BELOW: TextKey = TextKey::new("place.screen.below");
const DISPLAY: TextKey = TextKey::new("place.screen.display");

/// The screen a placement goes to, by device name, and what it fell back
/// from when the screen named is not connected.
pub(super) struct ScreenPick {
    pub(super) device_name: String,
    pub(super) missing: Option<Phrase>,
}

impl AppState {
    /// The screen `choice` names among the screens connected now.
    pub(super) fn pick_screen(&self, choice: &ScreenChoice) -> Option<ScreenPick> {
        let monitors = enumerate_monitors().ok()?;
        let main_index = self
            .default_bar_monitor
            .as_ref()
            .and_then(|name| {
                monitors
                    .iter()
                    .position(|monitor| monitor.device_name.eq_ignore_ascii_case(name))
            })
            .or_else(|| monitors.iter().position(|monitor| monitor.is_primary))
            .unwrap_or(0);
        let main = monitors.get(main_index)?;
        let pick = |index: usize, missing: Option<Phrase>| ScreenPick {
            device_name: monitors[index].device_name.clone(),
            missing,
        };
        let boxes: Vec<ScreenBox> = monitors
            .iter()
            .map(|monitor| screen_box(monitor.bounds))
            .collect();
        Some(match choice {
            ScreenChoice::Main => pick(main_index, None),
            ScreenChoice::Active => {
                let active = self.runs.windows.active_screen.as_ref().and_then(|name| {
                    monitors
                        .iter()
                        .position(|monitor| monitor.device_name.eq_ignore_ascii_case(name))
                });
                pick(active.unwrap_or(main_index), None)
            }
            ScreenChoice::Toward(direction) => {
                let (position, words) = match direction {
                    Direction::Left => (ScreenPosition::Left, LEFT),
                    Direction::Right => (ScreenPosition::Right, RIGHT),
                    Direction::Above => (ScreenPosition::Above, ABOVE),
                    Direction::Below => (ScreenPosition::Below, BELOW),
                };
                match nearest_toward(screen_box(main.bounds), &boxes, position) {
                    Some(index) => pick(index, None),
                    None => pick(main_index, Some(Phrase::new(words))),
                }
            }
            ScreenChoice::Record(id) => match self.recorded_screen(id, &monitors, main) {
                Ok(index) => pick(index, None),
                Err(name) => pick(main_index, Some(name)),
            },
        })
    }

    /// The connected screen `screen.<id>` matches, or the name to say it by
    /// when none does.
    fn recorded_screen(
        &self,
        id: &str,
        monitors: &[Monitor],
        main: &Monitor,
    ) -> Result<usize, Phrase> {
        let records = self.settings.session.store().screens();
        let Some(record) = records.iter().position(|record| record.id == id) else {
            return Err(Phrase::verbatim(format!("screen.{id}")));
        };
        let connected: Vec<ConnectedScreen> = connected_screens(monitors, main, &screen_identity)
            .into_iter()
            .map(|(screen, _)| screen)
            .collect();
        match_screens(records, &connected)
            .into_iter()
            .find(|(matched, _)| *matched == record)
            .map(|(_, screen)| screen)
            .ok_or_else(|| {
                records[record]
                    .name
                    .clone()
                    .map_or_else(|| Phrase::new(DISPLAY), Phrase::verbatim)
            })
    }
}

fn screen_box(rectangle: ScreenRectangle) -> ScreenBox {
    ScreenBox {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}

/// Each of `monitors` as screen matching sees it, with the name the monitor
/// gives itself: its identity clues and where it sits beside `main`.
pub(super) fn connected_screens(
    monitors: &[Monitor],
    main: &Monitor,
    identity_of: &dyn Fn(&str) -> ScreenIdentity,
) -> Vec<(ConnectedScreen, Option<String>)> {
    monitors
        .iter()
        .map(|monitor| {
            let identity = identity_of(&monitor.device_name);
            let screen = ConnectedScreen {
                device_path: identity.device_path,
                manufacturer: identity.manufacturer,
                product: identity.product,
                serial_number: identity.serial_number,
                serial_text: identity.serial_text,
                position: Some(position_of(
                    screen_box(main.bounds),
                    screen_box(monitor.bounds),
                )),
            };
            (screen, identity.name)
        })
        .collect()
}
