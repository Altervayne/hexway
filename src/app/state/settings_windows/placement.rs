//! Where the settings window and the editor window open: on the screen they
//! were asked from (a bar's, Start's, or else the window in front's),
//! centred on its work area at their own size, or the work area less a
//! margin on each side when the screen is smaller, on whole DIPs.

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use crate::platform::{Monitor, ScreenRectangle, active_monitor, enumerate_monitors};
use crate::render::{DpiScale, LogicalSize};

/// The work area's margin a window too big for it keeps on each side.
const MARGIN: f32 = 16.0;

/// A window's client on `monitor`: `size`, or the work area less a margin
/// on a smaller screen, centred, on whole DIPs.
pub(in crate::app::state) fn centred_client(monitor: &Monitor, size: LogicalSize) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(monitor.dpi);
    let area = monitor.work_area;
    let area_width = scale.physical_to_logical(area.width());
    let area_height = scale.physical_to_logical(area.height());
    let width = size.width.min((area_width - MARGIN * 2.0).floor());
    let height = size.height.min((area_height - MARGIN * 2.0).floor());
    let left = area.left + scale.logical_to_physical(((area_width - width) / 2.0).floor());
    let top = area.top + scale.logical_to_physical(((area_height - height) / 2.0).floor());
    ScreenRectangle {
        left,
        top,
        right: left + scale.logical_to_physical(width),
        bottom: top + scale.logical_to_physical(height),
    }
}

impl AppState {
    /// A request made while Start shows was made from Start: it opens on
    /// Start's screen, read before Start hides and the window in front is
    /// the one before it.
    pub(in crate::app::state) fn asked_from(&self, opening: SettingsOpening) -> SettingsOpening {
        match opening {
            SettingsOpening::Requested if self.start.visible => SettingsOpening::FromWindow(self.start.handle),
            other => other,
        }
    }

    /// The screen a window asked for by `opening` opens on.
    pub(in crate::app::state) fn settings_monitor(&self, opening: SettingsOpening) -> Option<Monitor> {
        let device = match opening {
            SettingsOpening::Requested => None,
            SettingsOpening::FromBar(window) => {
                self.bars.iter().find(|bar| bar.handle == window).map(|bar| bar.monitor_device_name.clone())
            }
            SettingsOpening::FromWindow(window) => window.monitor_device_name(),
        };
        let found = device.and_then(|device| {
            let monitors = enumerate_monitors().unwrap_or_default();
            monitors.into_iter().find(|monitor| device.eq_ignore_ascii_case(&monitor.device_name))
        });
        found.or_else(active_monitor)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MARGIN, centred_client};
    use crate::platform::{Monitor, ScreenRectangle};
    use crate::ui::{RECORD_SIZE, SETTINGS_SIZE};

    fn monitor(width: i32, height: i32, dpi: u32) -> Monitor {
        let area = ScreenRectangle {
            left: 100,
            top: 0,
            right: 100 + width,
            bottom: height,
        };
        Monitor {
            device_name: String::new(),
            bounds: area,
            work_area: area,
            is_primary: true,
            dpi,
        }
    }

    #[test]
    fn the_window_opens_centred_at_its_size_or_the_area_less_a_margin_each_side() {
        let roomy = centred_client(&monitor(1920, 1040, 96), SETTINGS_SIZE);
        assert_eq!((roomy.width(), roomy.height()), (960, 720));
        assert_eq!(roomy.left - 100, (1920 - 960) / 2);
        let small = centred_client(&monitor(800, 600, 96), SETTINGS_SIZE);
        let margin = MARGIN as i32;
        assert_eq!(
            (small.width(), small.height()),
            (800 - margin * 2, 600 - margin * 2)
        );
        assert_eq!((small.left - 100, small.top), (margin, margin));
        let scaled = centred_client(&monitor(3840, 2080, 192), SETTINGS_SIZE);
        assert_eq!((scaled.width(), scaled.height()), (1920, 1440));
        let laptop = centred_client(&monitor(1366, 720, 144), SETTINGS_SIZE);
        assert!(laptop.width() <= 1366 && laptop.height() <= 720 && laptop.top >= 0, "{laptop:?}");
        let editor = centred_client(&monitor(1920, 1040, 96), RECORD_SIZE);
        assert_eq!((editor.width(), editor.height()), (720, 680));
    }
}
