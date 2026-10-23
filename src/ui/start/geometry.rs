//! Start's geometry, in DIPs on the 4 DIP grid: the rows of the compact
//! frame, the grid body, and the results viewport. On a short work area the
//! chrome rows keep their heights and the body shrinks, always a gap above the
//! footer; the frame never changes size between Home and Results.

// -- Crate Imports --
use crate::render::{LogicalRect, LogicalSize};

/// Start's compact size.
pub const START_SIZE: LogicalSize = LogicalSize {
    width: 600.0,
    height: 580.0,
};

pub(super) const SIDE_INSET: f32 = 16.0;
pub(super) const SEARCH_HEIGHT: f32 = 56.0;
pub(super) const CHIP_TOP: f32 = 64.0;
pub(super) const CHIP_HEIGHT: f32 = 32.0;
pub(super) const HEADER_TOP: f32 = 104.0;
pub(super) const HEADER_HEIGHT: f32 = 40.0;
pub(super) const BODY_TOP: f32 = 144.0;
/// The grid's lowest edge: 8 rows of cells below its top.
pub(super) const BODY_BOTTOM: f32 = 520.0;
/// How far the page draws past the grid's foot: a tab panel's well, its
/// grip and the focus rings around the last row.
pub(super) const PAGE_BLEED: f32 = 8.0;
/// The room between the grid's foot and the footer, which the bleed never
/// crosses.
pub(super) const FOOTER_GAP: f32 = 16.0;
pub(super) const FOOTER_HEIGHT: f32 = 44.0;
/// The results viewport's padding above its first line.
pub(super) const RESULTS_PADDING: f32 = 8.0;

/// Where each part of Start sits for a size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartGeometry {
    pub(super) panel: LogicalRect,
    pub(super) footer: LogicalRect,
    /// The grid's area: its cells start at its top-left.
    pub(super) body: LogicalRect,
    pub(super) results: LogicalRect,
}

impl StartGeometry {
    pub(super) fn of(size: LogicalSize) -> StartGeometry {
        let panel = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        let footer_top = (size.height - FOOTER_HEIGHT).max(BODY_TOP);
        StartGeometry {
            panel,
            footer: LogicalRect {
                top: footer_top,
                ..panel
            },
            body: LogicalRect {
                left: SIDE_INSET,
                top: BODY_TOP,
                right: size.width - SIDE_INSET,
                bottom: BODY_BOTTOM.min(footer_top - FOOTER_GAP).max(BODY_TOP),
            },
            results: LogicalRect {
                top: SEARCH_HEIGHT,
                bottom: footer_top,
                ..panel
            },
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FOOTER_GAP, PAGE_BLEED, START_SIZE, StartGeometry};
    use crate::render::LogicalSize;

    #[test]
    fn the_compact_frame_holds_the_twelve_by_eight_grid() {
        let geometry = StartGeometry::of(START_SIZE);
        assert_eq!(geometry.body.width(), 568.0);
        assert_eq!(geometry.body.height(), 376.0);
        assert_eq!(geometry.body.bottom + FOOTER_GAP, geometry.footer.top);
        assert_eq!(geometry.footer.top, 536.0);
        assert_eq!(geometry.results.height(), 480.0);
    }

    #[test]
    fn a_short_frame_keeps_its_chrome_and_shrinks_the_body() {
        let geometry = StartGeometry::of(LogicalSize {
            width: 600.0,
            height: 500.0,
        });
        assert_eq!(geometry.footer.top, 456.0);
        assert_eq!(geometry.body.bottom, 440.0);
        assert!(geometry.body.bottom + PAGE_BLEED < geometry.footer.top, "the bleed stays off the footer");
        assert_eq!(geometry.footer.height(), 44.0);
    }
}
