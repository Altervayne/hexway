//! Where the settings window opens: centred on its screen's work area at its
//! own size, or the work area less a margin on each side when the screen is
//! smaller, on whole DIPs.

// -- Crate Imports --
use crate::platform::{Monitor, ScreenRectangle};
use crate::render::DpiScale;
use crate::ui::SETTINGS_SIZE;

/// The work area's margin a window too big for it keeps on each side.
const MARGIN: f32 = 16.0;

/// The settings window's client on `monitor`: its default size, or the work
/// area less a margin on a smaller screen, centred, on whole DIPs.
pub(super) fn centred_client(monitor: &Monitor) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(monitor.dpi);
    let area = monitor.work_area;
    let area_width = scale.physical_to_logical(area.width());
    let area_height = scale.physical_to_logical(area.height());
    let width = SETTINGS_SIZE.width.min((area_width - MARGIN * 2.0).floor());
    let height = SETTINGS_SIZE
        .height
        .min((area_height - MARGIN * 2.0).floor());
    let left = area.left + scale.logical_to_physical(((area_width - width) / 2.0).floor());
    let top = area.top + scale.logical_to_physical(((area_height - height) / 2.0).floor());
    ScreenRectangle {
        left,
        top,
        right: left + scale.logical_to_physical(width),
        bottom: top + scale.logical_to_physical(height),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MARGIN, centred_client};
    use crate::platform::{Monitor, ScreenRectangle};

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
        let roomy = centred_client(&monitor(1920, 1040, 96));
        assert_eq!((roomy.width(), roomy.height()), (960, 680));
        assert_eq!(roomy.left - 100, (1920 - 960) / 2);
        let small = centred_client(&monitor(800, 600, 96));
        let margin = MARGIN as i32;
        assert_eq!(
            (small.width(), small.height()),
            (800 - margin * 2, 600 - margin * 2)
        );
        assert_eq!((small.left - 100, small.top), (margin, margin));
        let scaled = centred_client(&monitor(3840, 2080, 192));
        assert_eq!((scaled.width(), scaled.height()), (1920, 1360));
    }
}
