//! Where a preview's cards sit and where each live thumbnail goes, apart from
//! drawing. Cards stand in a row beside a horizontal bar and in a column
//! beside a vertical one, 224 by 168 and 8 apart, with "New window" under
//! them; while a card in the panel shows its app's progress, every card's
//! title row grows from 32 to 44 for the words under the title. A thumbnail sits in its card's 208 by 128 well, inset 2 so it clears
//! the well's rounded corners, its source's shape kept and never larger than
//! the source itself, on whole device pixels so DWM's edges and ours agree.

// -- Crate Imports --
use crate::render::{DpiScale, LogicalRect, LogicalSize};

/// A card's size, and the gap between cards.
pub(super) const CARD: LogicalSize = LogicalSize {
    width: 224.0,
    height: 168.0,
};
const GAP: f32 = 8.0;
/// What a title row grows by for the progress words.
const GROWN: f32 = 12.0;
/// The panel's padding, and a row's: the well sits 8 in from the card.
const PADDING: f32 = 8.0;
/// The well, within its card.
const WELL: LogicalRect = LogicalRect {
    left: 8.0,
    top: 8.0,
    right: 216.0,
    bottom: 136.0,
};
/// How far a thumbnail stays inside its well.
const WELL_INSET: f32 = 2.0;
/// The "New window" row under the cards, and the gap before it.
pub(super) const NEW_WINDOW_ROW: f32 = 32.0;
/// The narrowest panel a row of cards makes.
const LEAST_ROW_WIDTH: f32 = 240.0;
/// The most windows shown as cards; more show as a list.
pub const MOST_CARDS: usize = 5;

/// How the cards stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardLayout {
    /// Side by side, beside a horizontal bar.
    Row,
    /// Stacked, beside a vertical bar.
    Column,
}

/// A card's height, its title row `grown` or not.
fn card_height(grown: bool) -> f32 {
    if grown { CARD.height + GROWN } else { CARD.height }
}

/// The panel's size for `count` cards and a "New window" row.
pub(super) fn cards_panel(count: usize, layout: CardLayout, grown: bool) -> LogicalSize {
    let count = count.max(1) as f32;
    let height = card_height(grown);
    match layout {
        CardLayout::Row => LogicalSize {
            width: (PADDING * 2.0 + count * CARD.width + (count - 1.0) * GAP).max(LEAST_ROW_WIDTH),
            height: PADDING + height + GAP + NEW_WINDOW_ROW + PADDING,
        },
        CardLayout::Column => LogicalSize {
            width: CARD.width + PADDING * 2.0,
            height: PADDING * 2.0 + count * height + (count - 1.0) * GAP + GAP + NEW_WINDOW_ROW,
        },
    }
}

/// The card at `index`, in panel DIPs.
pub(super) fn card_box(index: usize, layout: CardLayout, grown: bool) -> LogicalRect {
    let step = index as f32;
    let height = card_height(grown);
    let (left, top) = match layout {
        CardLayout::Row => (PADDING + step * (CARD.width + GAP), PADDING),
        CardLayout::Column => (PADDING, PADDING + step * (height + GAP)),
    };
    LogicalRect {
        left,
        top,
        right: left + CARD.width,
        bottom: top + height,
    }
}

/// The "New window" row under `count` cards on a panel `width` wide.
pub(super) fn new_window_box(count: usize, layout: CardLayout, width: f32, grown: bool) -> LogicalRect {
    let top = card_box(count.max(1) - 1, layout, grown).bottom + GAP;
    LogicalRect {
        left: PADDING,
        top,
        right: width - PADDING,
        bottom: top + NEW_WINDOW_ROW,
    }
}

/// A card's well.
pub(super) fn well_of(card: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: card.left + WELL.left,
        top: card.top + WELL.top,
        right: card.left + WELL.right,
        bottom: card.top + WELL.bottom,
    }
}

/// A card's title row, under its well.
pub(super) fn title_row_of(card: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: card.left,
        top: card.top + WELL.bottom,
        right: card.right,
        bottom: card.bottom,
    }
}

/// A card's close button.
pub(super) fn close_of(card: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: card.left + 192.0,
        top: card.top + 140.0,
        right: card.left + 216.0,
        bottom: card.top + 164.0,
    }
}

/// Where the thumbnail of a source `source` DIPs large goes in `well`: inset
/// 2, its shape kept, never above its own size, centred, on device pixels.
pub fn thumbnail_fit(well: LogicalRect, source: LogicalSize, scale: DpiScale) -> LogicalRect {
    let pixel = scale.device_pixel();
    // The room inside the inset, its edges moved inward onto the pixel grid.
    let inward = |logical: f32, up: bool| {
        let pixels = logical / pixel;
        let whole = if up { pixels.ceil() } else { pixels.floor() };
        whole as i32
    };
    let (left, top) = (
        inward(well.left + WELL_INSET, true),
        inward(well.top + WELL_INSET, true),
    );
    let (right, bottom) = (
        inward(well.right - WELL_INSET, false),
        inward(well.bottom - WELL_INSET, false),
    );
    let (room_width, room_height) = ((right - left).max(1), (bottom - top).max(1));
    let (source_width, source_height) = (
        (source.width / pixel).max(1.0),
        (source.height / pixel).max(1.0),
    );
    let shrink = (room_width as f32 / source_width)
        .min(room_height as f32 / source_height)
        .min(1.0);
    let width = ((source_width * shrink).floor() as i32).clamp(1, room_width);
    let height = ((source_height * shrink).floor() as i32).clamp(1, room_height);
    let fitted_left = left + (room_width - width) / 2;
    let fitted_top = top + (room_height - height) / 2;
    LogicalRect {
        left: scale.physical_to_logical(fitted_left),
        top: scale.physical_to_logical(fitted_top),
        right: scale.physical_to_logical(fitted_left + width),
        bottom: scale.physical_to_logical(fitted_top + height),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CardLayout, card_box, cards_panel, new_window_box, thumbnail_fit, well_of};
    use crate::render::{DpiScale, LogicalRect, LogicalSize};

    fn size(width: f32, height: f32) -> LogicalSize {
        LogicalSize { width, height }
    }

    #[test]
    fn a_row_and_a_column_size_their_panels_as_drawn() {
        assert_eq!(cards_panel(1, CardLayout::Row, false), size(240.0, 224.0));
        assert_eq!(
            cards_panel(3, CardLayout::Row, false),
            size(16.0 + 3.0 * 224.0 + 16.0, 224.0)
        );
        assert_eq!(
            cards_panel(2, CardLayout::Column, false),
            size(240.0, 16.0 + 2.0 * 168.0 + 8.0 + 40.0)
        );
        let panel = cards_panel(2, CardLayout::Column, false);
        let row = new_window_box(2, CardLayout::Column, panel.width, false);
        assert_eq!(row.bottom + 8.0, panel.height);
        assert_eq!(card_box(1, CardLayout::Row, false).left, 8.0 + 232.0);
    }

    #[test]
    fn a_grown_title_row_adds_12_to_every_card_and_keeps_the_wells() {
        assert_eq!(cards_panel(3, CardLayout::Row, true).height, 236.0);
        assert_eq!(cards_panel(2, CardLayout::Column, true), size(240.0, 16.0 + 2.0 * 180.0 + 8.0 + 40.0));
        let (card, grown) = (card_box(1, CardLayout::Column, false), card_box(1, CardLayout::Column, true));
        assert_eq!((grown.top, grown.height()), (8.0 + 188.0, 180.0));
        assert_eq!(super::title_row_of(grown).height(), 44.0);
        assert_eq!(super::title_row_of(card).height(), 32.0);
        assert_eq!(well_of(card_box(0, CardLayout::Row, true)), well_of(card_box(0, CardLayout::Row, false)));
        let panel = cards_panel(2, CardLayout::Column, true);
        assert_eq!(new_window_box(2, CardLayout::Column, panel.width, true).bottom + 8.0, panel.height);
    }

    #[test]
    fn a_thumbnail_stays_inside_its_well_keeps_its_shape_and_never_grows() {
        for dots in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let well = well_of(card_box(2, CardLayout::Row, false));
            for source in [size(1920.0, 1080.0), size(400.0, 1200.0), size(90.0, 40.0)] {
                let fit = thumbnail_fit(well, source, scale);
                assert!(fit.left >= well.left + 2.0 && fit.right <= well.right - 2.0);
                assert!(fit.top >= well.top + 2.0 && fit.bottom <= well.bottom - 2.0);
                assert!(fit.width() <= source.width + scale.device_pixel());
                let pixel = |logical: f32| (logical * dots as f32 / 96.0).round();
                for edge in [fit.left, fit.top, fit.right, fit.bottom] {
                    let physical = edge * dots as f32 / 96.0;
                    assert!((physical - pixel(edge)).abs() < 0.01, "{dots} {edge}");
                }
            }
        }
        let small = thumbnail_fit(
            LogicalRect {
                left: 0.0,
                top: 0.0,
                right: 208.0,
                bottom: 128.0,
            },
            size(90.0, 40.0),
            DpiScale::from_dots_per_inch(96),
        );
        assert_eq!(
            (small.width(), small.height()),
            (90.0, 40.0),
            "true size, centred"
        );
        assert_eq!((small.left, small.top), (59.0, 44.0));
    }
}
