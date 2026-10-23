//! One open's frame: where Start goes and where its shadow window goes, both
//! from the one work area Start was placed in, so the shadow is never cut to
//! another screen's work area. Pure geometry in physical screen pixels.

// -- Crate Imports --
use super::placement::{centred_start_placement, shadow_placement, start_placement, start_size};
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::START_SIZE;

/// Start's rectangle and its shadow's, at one DPI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartFrame {
    pub(super) placement: ScreenRectangle,
    pub(super) shadow: ScreenRectangle,
    pub(super) dpi: u32,
}

impl StartFrame {
    /// Against a bar's Start button, whose bar-local box is `anchor`.
    pub(super) fn anchored(
        anchor: LogicalRect,
        bar_screen_bounds: ScreenRectangle,
        dpi: u32,
        edge: DockEdge,
        work_area: ScreenRectangle,
    ) -> StartFrame {
        let size = start_size(START_SIZE, work_area, dpi);
        let placement = start_placement(anchor, bar_screen_bounds, dpi, edge, size, work_area);
        StartFrame::around(placement, work_area, dpi)
    }

    /// Centred on a screen with no bar.
    pub(super) fn centred(work_area: ScreenRectangle, dpi: u32) -> StartFrame {
        let size = start_size(START_SIZE, work_area, dpi);
        let placement = centred_start_placement(size, work_area, dpi);
        StartFrame::around(placement, work_area, dpi)
    }

    fn around(placement: ScreenRectangle, work_area: ScreenRectangle, dpi: u32) -> StartFrame {
        StartFrame {
            placement,
            shadow: shadow_placement(placement, work_area, dpi),
            dpi,
        }
    }

    /// Start's size in DIPs.
    pub(super) fn size(&self) -> LogicalSize {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        LogicalSize {
            width: scale.physical_to_logical(self.placement.width()),
            height: scale.physical_to_logical(self.placement.height()),
        }
    }

    /// Where the panel sits inside the shadow window, in DIPs.
    pub(super) fn panel_in_shadow(&self) -> LogicalRect {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        LogicalRect {
            left: scale.physical_to_logical(self.placement.left - self.shadow.left),
            top: scale.physical_to_logical(self.placement.top - self.shadow.top),
            right: scale.physical_to_logical(self.placement.right - self.shadow.left),
            bottom: scale.physical_to_logical(self.placement.bottom - self.shadow.top),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::StartFrame;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::LogicalRect;

    /// A second screen to the right of a first one, each 1920 wide.
    const SECOND_SCREEN: ScreenRectangle = ScreenRectangle {
        left: 1920,
        top: 0,
        right: 3840,
        bottom: 1125,
    };

    #[test]
    fn a_frame_on_the_second_screen_keeps_its_whole_shadow_there() {
        let frame = StartFrame::centred(SECOND_SCREEN, 96);
        assert_eq!(frame.placement.left, 2580);
        // The full reach on both sides, inside the second screen's work area.
        assert_eq!(frame.shadow.left, frame.placement.left - 32);
        assert_eq!(frame.shadow.right, frame.placement.right + 32);
        assert!(frame.shadow.left >= SECOND_SCREEN.left);
        assert_eq!(
            frame.panel_in_shadow(),
            LogicalRect {
                left: 32.0,
                top: 20.0,
                right: 632.0,
                bottom: 600.0,
            }
        );
    }

    #[test]
    fn a_frame_at_a_bar_cuts_its_shadow_to_that_bars_work_area() {
        let bar = ScreenRectangle {
            left: 1920,
            top: 1077,
            right: 3840,
            bottom: 1125,
        };
        let work_area = ScreenRectangle {
            bottom: 1077,
            ..SECOND_SCREEN
        };
        let anchor = LogicalRect {
            left: 4.0,
            top: 0.0,
            right: 52.0,
            bottom: 48.0,
        };
        let frame = StartFrame::anchored(anchor, bar, 96, DockEdge::Bottom, work_area);
        assert_eq!((frame.placement.left, frame.placement.bottom), (1928, 1077));
        // Cut at the screen's left edge and above the bar, never past them.
        assert_eq!(frame.shadow.left, 1920);
        assert_eq!(frame.shadow.bottom, 1077);
        assert_eq!(frame.shadow.right, frame.placement.right + 32);
        assert_eq!(frame.size().width, 600.0);
    }
}
