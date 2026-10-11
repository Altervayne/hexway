//! Where the settings window's regions sit, in window-local DIPs: the title
//! bar across the top with its three caption cells at the right, the page
//! rail down the left, the scrolling content beside it with the status line
//! under it. The content column is centred past its widest.

// -- Crate Imports --
use crate::render::{LogicalRect, LogicalSize};

pub(in crate::ui) const TITLE_HEIGHT: f32 = 40.0;
pub(in crate::ui) const RAIL_WIDTH: f32 = 248.0;
pub(in crate::ui) const STATUS_HEIGHT: f32 = 40.0;
/// A caption button's cell.
pub(in crate::ui) const CAPTION_CELL_WIDTH: f32 = 46.0;
/// The window's size when it opens, and the smallest it can be made.
pub const SETTINGS_SIZE: LogicalSize = LogicalSize {
    width: 960.0,
    height: 680.0,
};
pub const SETTINGS_MINIMUM_SIZE: LogicalSize = LogicalSize {
    width: 720.0,
    height: 520.0,
};
/// The content column's padding from the viewport's sides, its widest, and
/// the space above and below a page.
const COLUMN_PADDING: f32 = 32.0;
const COLUMN_WIDEST: f32 = 680.0;
pub(in crate::ui) const PAGE_PADDING: f32 = 24.0;
/// The search field and the rail's items.
pub(in crate::ui) const SEARCH_FIELD: LogicalRect = LogicalRect {
    left: 12.0,
    top: TITLE_HEIGHT + 4.0,
    right: 236.0,
    bottom: TITLE_HEIGHT + 40.0,
};
pub(in crate::ui) const RAIL_ITEMS_TOP: f32 = 92.0;
pub(in crate::ui) const RAIL_ITEM_HEIGHT: f32 = 40.0;

/// The window's regions at one size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Regions {
    pub(in crate::ui) title: LogicalRect,
    pub(in crate::ui) rail: LogicalRect,
    pub(in crate::ui) viewport: LogicalRect,
    pub(in crate::ui) status: LogicalRect,
    /// The content column, across the viewport.
    pub(in crate::ui) column_left: f32,
    pub(in crate::ui) column_width: f32,
}

impl Regions {
    pub(in crate::ui) fn of(size: LogicalSize) -> Regions {
        let content_left = RAIL_WIDTH;
        let available = (size.width - content_left - COLUMN_PADDING * 2.0).max(0.0);
        let column_width = available.min(COLUMN_WIDEST).floor();
        let column_left =
            (content_left + COLUMN_PADDING + ((available - column_width) / 2.0)).floor();
        Regions {
            title: LogicalRect {
                left: 0.0,
                top: 0.0,
                right: size.width,
                bottom: TITLE_HEIGHT,
            },
            rail: LogicalRect {
                left: 0.0,
                top: TITLE_HEIGHT,
                right: RAIL_WIDTH,
                bottom: size.height,
            },
            viewport: LogicalRect {
                left: content_left,
                top: TITLE_HEIGHT,
                right: size.width,
                bottom: (size.height - STATUS_HEIGHT).max(TITLE_HEIGHT),
            },
            status: LogicalRect {
                left: content_left,
                top: (size.height - STATUS_HEIGHT).max(TITLE_HEIGHT),
                right: size.width,
                bottom: size.height,
            },
            column_left,
            column_width,
        }
    }

    /// The three caption cells, minimize first, at the title bar's right.
    pub(in crate::ui) fn caption_cells(&self) -> [LogicalRect; 3] {
        let cell = |index: f32| LogicalRect {
            left: self.title.right - CAPTION_CELL_WIDTH * (3.0 - index),
            top: 0.0,
            right: self.title.right - CAPTION_CELL_WIDTH * (2.0 - index),
            bottom: TITLE_HEIGHT,
        };
        [cell(0.0), cell(1.0), cell(2.0)]
    }

    /// A rail item's plate, `index` from the top, or About's at the foot.
    pub(in crate::ui) fn rail_item(&self, index: usize, pinned_to_foot: bool) -> LogicalRect {
        let top = if pinned_to_foot {
            self.rail.bottom - 12.0 - RAIL_ITEM_HEIGHT
        } else {
            RAIL_ITEMS_TOP + index as f32 * RAIL_ITEM_HEIGHT
        };
        LogicalRect {
            left: 12.0,
            top,
            right: RAIL_WIDTH - 12.0,
            bottom: top + RAIL_ITEM_HEIGHT,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RAIL_WIDTH, Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
    use crate::render::LogicalSize;

    #[test]
    fn the_column_is_centred_past_its_widest_and_fills_below_it() {
        let regions = Regions::of(SETTINGS_SIZE);
        assert_eq!(regions.column_width, 648.0);
        assert_eq!(regions.column_left, RAIL_WIDTH + 32.0);
        let narrow = Regions::of(SETTINGS_MINIMUM_SIZE);
        assert_eq!(narrow.column_width, 408.0);
        let wide = Regions::of(LogicalSize {
            width: 1600.0,
            height: 900.0,
        });
        assert_eq!(wide.column_width, 680.0);
        assert_eq!(
            wide.column_left + wide.column_width / 2.0,
            ((RAIL_WIDTH + 1600.0) / 2.0).floor()
        );
    }

    #[test]
    fn the_caption_cells_sit_side_by_side_at_the_right() {
        let cells = Regions::of(SETTINGS_SIZE).caption_cells();
        assert_eq!(cells[2].right, 960.0);
        assert_eq!(cells[0].right, cells[1].left);
        assert_eq!(cells[1].right, cells[2].left);
    }

    #[test]
    fn every_rail_item_fits_above_about_at_the_smallest_size() {
        let regions = Regions::of(SETTINGS_MINIMUM_SIZE);
        let pages = crate::ui::settings::pages::Page::ALL
            .into_iter()
            .filter(|page| page.on_rail())
            .count();
        let last = regions.rail_item(pages - 2, false);
        let about = regions.rail_item(pages - 1, true);
        assert!(last.bottom <= about.top);
    }
}
