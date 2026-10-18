//! Where the installer's window opens: centred on the work area of the
//! screen the pointer is on, at its own size, its height clamped to that
//! work area less a margin so the caption and the footer always show and
//! the body scrolls between them. Whole DIPs, so its edges sit on pixels.
//! Its size in DIPs as the window reports it.

// -- Crate Imports --
use crate::platform::{Monitor, PhysicalSize, ScreenRectangle, active_monitor, cursor_position, enumerate_monitors};
use crate::render::{DpiScale, LogicalSize};
use crate::ui::{INSTALLER_SIZE, installer_height};

/// The screen the window opens on: the one under the pointer, else the one
/// the person works on.
pub(super) fn installer_monitor() -> Option<Monitor> {
    let pointer = cursor_position();
    let under = pointer.and_then(|point| {
        enumerate_monitors().ok()?.into_iter().find(|monitor| {
            let bounds = monitor.bounds;
            point.x >= bounds.left && point.x < bounds.right && point.y >= bounds.top && point.y < bounds.bottom
        })
    });
    under.or_else(active_monitor)
}

/// The window's client on `monitor`, in physical pixels, and its size in
/// DIPs.
pub(super) fn installer_client(monitor: &Monitor) -> (ScreenRectangle, LogicalSize) {
    let scale = DpiScale::from_dots_per_inch(monitor.dpi);
    let area = monitor.work_area;
    let area_width = scale.physical_to_logical(area.width());
    let area_height = scale.physical_to_logical(area.height());
    let size = LogicalSize { width: INSTALLER_SIZE.width, height: installer_height(area_height) };
    let left = area.left + scale.logical_to_physical(((area_width - size.width) / 2.0).floor());
    let top = area.top + scale.logical_to_physical(((area_height - size.height) / 2.0).floor());
    let client = ScreenRectangle {
        left,
        top,
        right: left + scale.logical_to_physical(size.width),
        bottom: top + scale.logical_to_physical(size.height),
    };
    (client, size)
}

/// A physical size in DIPs at `dpi`.
pub(super) fn logical_size(size: PhysicalSize, dpi: u32) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    LogicalSize {
        width: scale.physical_to_logical(size.width as i32),
        height: scale.physical_to_logical(size.height as i32),
    }
}

/// The client size the window reports, or the one asked for while it
/// reports none.
pub(super) fn fallback_size(reported: PhysicalSize, asked: ScreenRectangle) -> PhysicalSize {
    if reported.width > 0 && reported.height > 0 {
        return reported;
    }
    PhysicalSize { width: asked.width().max(1) as u32, height: asked.height().max(1) as u32 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::installer_client;
    use crate::platform::{Monitor, ScreenRectangle};

    fn monitor(width: i32, height: i32, dpi: u32) -> Monitor {
        let area = ScreenRectangle { left: 0, top: 0, right: width, bottom: height };
        Monitor { device_name: String::new(), bounds: area, work_area: area, is_primary: true, dpi }
    }

    #[test]
    fn the_window_opens_centred_at_its_size_and_a_short_screen_clamps_its_height() {
        let (client, size) = installer_client(&monitor(1920, 1032, 96));
        assert_eq!((size.width, size.height), (600.0, 440.0));
        assert_eq!((client.left, client.top, client.width(), client.height()), (660, 296, 600, 440));
        // 1280 x 720 at 150 percent, a 48 DIP bar: a work area 432 DIP tall.
        let (client, size) = installer_client(&monitor(1280, 648, 144));
        assert_eq!(size.height, 416.0, "the work area less 16 DIP");
        assert_eq!(client.height(), 624);
    }
}
