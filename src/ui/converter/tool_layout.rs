//! Where the Tools pages' parts sit, in window DIPs, in the unit page's
//! column: the Colour page's hexagon and plate over its card of six rows and
//! the note under it, the Number bases page's card of four rows and its note,
//! and the pixel density field on Copy's line. Every figure is a DIP constant;
//! the frame scales them with the screen.

// -- Crate Imports --
use super::page::{COPY_HEIGHT, COPY_TOP, CONVERTER_SIZE, PAGE_LEFT, PAGE_RIGHT};
use crate::render::LogicalRect;

/// The Colour page's hexagon and the plate beside it.
pub(super) const SWATCH: LogicalRect = LogicalRect { left: PAGE_LEFT, top: 52.0, right: PAGE_LEFT + 64.0, bottom: 100.0 };
pub(super) const PLATE: LogicalRect = LogicalRect { left: PAGE_LEFT + 80.0, top: 52.0, right: PAGE_RIGHT, bottom: 100.0 };
/// How far in from the hexagon's sides its points reach.
pub(super) const SWATCH_POINT_DEPTH: f32 = 12.0;
/// The checkerboard under a colour that is not opaque.
pub(super) const CHECKER_SIDE: f32 = 12.0;

/// Where each page's card of rows starts.
pub(super) const COLOUR_CARD_TOP: f32 = 108.0;
pub(super) const BASES_CARD_TOP: f32 = 52.0;
/// A row of the card, and the shorter one of a window at its minimum height.
const ROW_HEIGHT: f32 = 36.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;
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

/// A card row's height in a window `height` tall.
pub(super) fn row_height(height: f32) -> f32 {
    if height < CONVERTER_SIZE.height { COMPACT_ROW_HEIGHT } else { ROW_HEIGHT }
}

/// The card of `rows` rows from `top`.
pub(super) fn card_rect(top: f32, rows: usize, height: f32) -> LogicalRect {
    LogicalRect { left: PAGE_LEFT, top, right: PAGE_RIGHT, bottom: top + rows as f32 * row_height(height) }
}

/// The line under a card.
pub(super) fn note_rect(card: LogicalRect) -> LogicalRect {
    LogicalRect { top: card.bottom + NOTE_GAP, bottom: card.bottom + NOTE_GAP + NOTE_HEIGHT, ..card }
}

/// The density field's label and well.
pub(super) fn dpi_label_rect() -> LogicalRect {
    LogicalRect { left: PAGE_LEFT, top: COPY_TOP, right: PAGE_LEFT + DPI_LABEL_WIDTH, bottom: COPY_TOP + COPY_HEIGHT }
}

pub(super) fn dpi_field_rect() -> LogicalRect {
    let left = PAGE_LEFT + DPI_LABEL_WIDTH;
    LogicalRect { left, top: COPY_TOP, right: left + DPI_WELL_WIDTH, bottom: COPY_TOP + COPY_HEIGHT }
}
