//! Where the Tools pages' parts sit, in window DIPs, in the unit page's
//! column: the Colour page's hexagon and plate over its card of six rows and
//! the note under it, the Number bases page's card of four rows and its note,
//! and the pixel density field on Copy's line. The cards and the plate run the
//! page's width; a taller window than 400 gives a card's rows up to 8 DIPs
//! more. Every figure is a DIP; the frame scales them with the screen.

// -- Crate Imports --
use super::page::{COPY_HEIGHT, FULL_HEIGHT, PageLayout};
use crate::render::{LogicalRect, LogicalSize};

/// The Colour page's hexagon and the plate beside it: the hexagon's width,
/// and the gap between them.
const SWATCH_WIDTH: f32 = 64.0;
const PLATE_GAP: f32 = 16.0;
const SWATCH_TOP: f32 = 52.0;
const SWATCH_BOTTOM: f32 = 100.0;
/// How far in from the hexagon's sides its points reach.
pub(super) const SWATCH_POINT_DEPTH: f32 = 12.0;
/// The checkerboard under a colour that is not opaque.
pub(super) const CHECKER_SIDE: f32 = 12.0;

/// Where each page's card of rows starts.
pub(super) const COLOUR_CARD_TOP: f32 = 108.0;
pub(super) const BASES_CARD_TOP: f32 = 52.0;
/// A row of the card, the shorter one of a window under the full height, and
/// the most a taller window adds, one DIP for each eight it is over.
const ROW_HEIGHT: f32 = 36.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;
const ROW_GROWTH_MAXIMUM: f32 = 8.0;
const ROW_GROWTH_PER: f32 = 8.0;
/// A row's name sits this far in; its field starts after it and ends before
/// the copy button.
pub(super) const NAME_INSET: f32 = 12.0;
pub(super) const FIELD_INSET: f32 = 62.0;
pub(super) const FIELD_HEIGHT: f32 = 28.0;
pub(super) const COPY_SIDE: f32 = 28.0;
pub(super) const COPY_INSET: f32 = 4.0;
/// The room a row's field leaves for the copy button at the card's right.
pub(super) const FIELD_RIGHT_ROOM: f32 = 36.0;
/// The line under a card, how far below it, and how tall.
pub(super) const NOTE_GAP: f32 = 8.0;
pub(super) const NOTE_HEIGHT: f32 = 16.0;

/// The pixel density field: its label, then its well, on Copy's line.
pub(super) const DPI_LABEL_WIDTH: f32 = 32.0;
pub(super) const DPI_WELL_WIDTH: f32 = 88.0;

/// The Colour page's hexagon.
pub(super) fn swatch_rect(size: LogicalSize) -> LogicalRect {
    let left = PageLayout::of(size).left;
    LogicalRect { left, top: SWATCH_TOP, right: left + SWATCH_WIDTH, bottom: SWATCH_BOTTOM }
}

/// The plate beside the hexagon, out to the page's right.
pub(super) fn plate_rect(size: LogicalSize) -> LogicalRect {
    let page = PageLayout::of(size);
    LogicalRect { left: page.left + SWATCH_WIDTH + PLATE_GAP, top: SWATCH_TOP, right: page.right, bottom: SWATCH_BOTTOM }
}

/// A card row's height in a window `height` tall.
pub(super) fn row_height(height: f32) -> f32 {
    if height < FULL_HEIGHT {
        return COMPACT_ROW_HEIGHT;
    }
    ROW_HEIGHT + ((height - FULL_HEIGHT) / ROW_GROWTH_PER).floor().min(ROW_GROWTH_MAXIMUM)
}

/// The card of `rows` rows from `top` in a window of `size`.
pub(super) fn card_rect(top: f32, rows: usize, size: LogicalSize) -> LogicalRect {
    let page = PageLayout::of(size);
    LogicalRect { left: page.left, top, right: page.right, bottom: top + rows as f32 * row_height(size.height) }
}

/// The line under a card.
pub(super) fn note_rect(card: LogicalRect) -> LogicalRect {
    LogicalRect { top: card.bottom + NOTE_GAP, bottom: card.bottom + NOTE_GAP + NOTE_HEIGHT, ..card }
}

/// The density field's label and well.
pub(super) fn dpi_label_rect(size: LogicalSize) -> LogicalRect {
    let page = PageLayout::of(size);
    let top = page.copy_top();
    LogicalRect { left: page.left, top, right: page.left + DPI_LABEL_WIDTH, bottom: top + COPY_HEIGHT }
}

pub(super) fn dpi_field_rect(size: LogicalSize) -> LogicalRect {
    let page = PageLayout::of(size);
    let (top, left) = (page.copy_top(), page.left + DPI_LABEL_WIDTH);
    LogicalRect { left, top, right: left + DPI_WELL_WIDTH, bottom: top + COPY_HEIGHT }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BASES_CARD_TOP, COLOUR_CARD_TOP, card_rect, dpi_field_rect, dpi_label_rect, note_rect, plate_rect, row_height, swatch_rect};
    use crate::render::{LogicalRect, LogicalSize};

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    fn size(width: f32, height: f32) -> LogicalSize {
        LogicalSize { width, height }
    }

    #[test]
    fn a_card_row_is_32_under_400_36_at_400_one_more_for_each_eight_and_44_at_most() {
        let heights = [360.0, 399.0, 400.0, 407.0, 408.0, 463.0, 464.0, 700.0].map(row_height);
        assert_eq!(heights, [32.0, 32.0, 36.0, 36.0, 37.0, 43.0, 44.0, 44.0]);
    }

    #[test]
    fn at_the_minimum_width_the_tools_parts_sit_where_they_always_did() {
        for height in [360.0, 400.0] {
            let minimum = size(560.0, height);
            let rows = if height < 400.0 { 32.0 } else { 36.0 };
            assert_eq!(swatch_rect(minimum), rect(172.0, 52.0, 236.0, 100.0));
            assert_eq!(plate_rect(minimum), rect(252.0, 52.0, 540.0, 100.0));
            let colour = card_rect(COLOUR_CARD_TOP, 6, minimum);
            assert_eq!(colour, rect(172.0, 108.0, 540.0, 108.0 + 6.0 * rows), "{height}");
            assert_eq!(note_rect(colour), rect(172.0, colour.bottom + 8.0, 540.0, colour.bottom + 24.0));
            assert_eq!(card_rect(BASES_CARD_TOP, 4, minimum), rect(172.0, 52.0, 540.0, 52.0 + 4.0 * rows), "{height}");
            assert_eq!(dpi_label_rect(minimum), rect(172.0, 276.0, 204.0, 308.0));
            assert_eq!(dpi_field_rect(minimum), rect(204.0, 276.0, 292.0, 308.0));
        }
    }

    #[test]
    fn a_larger_window_widens_the_cards_and_the_plate_and_moves_the_density_field_down_with_copy() {
        let opening = size(680.0, 460.0);
        assert_eq!(plate_rect(opening), rect(300.0, 52.0, 660.0, 100.0));
        assert_eq!(card_rect(COLOUR_CARD_TOP, 6, opening), rect(220.0, 108.0, 660.0, 108.0 + 6.0 * 43.0));
        assert_eq!(dpi_field_rect(opening), rect(252.0, 336.0, 340.0, 368.0));
        let card = card_rect(COLOUR_CARD_TOP, 6, opening);
        assert!(note_rect(card).bottom <= 460.0 - 36.0, "the note clears the key hints");
    }
}
