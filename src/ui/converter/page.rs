//! Where the converter window's parts sit, in window DIPs: a 560 x 400
//! client under a 40 DIP title bar, the category rail's 152 DIP column on the
//! left, and the unit page in a 368 DIP column from x 172. Every figure is a
//! DIP constant; the frame scales them with the screen.

// -- Crate Imports --
use super::model::Side;
use crate::render::{LogicalRect, LogicalSize};

/// The window's client size, its title bar included, and the shortest it
/// becomes on a short work area.
pub const CONVERTER_SIZE: LogicalSize = LogicalSize { width: 560.0, height: 400.0 };
pub const CONVERTER_MINIMUM_HEIGHT: f32 = 360.0;

/// The unit page's column.
pub(super) const PAGE_LEFT: f32 = 172.0;
pub(super) const PAGE_RIGHT: f32 = 540.0;

/// A row of a number field and its unit button.
const ROW_HEIGHT: f32 = 44.0;
const FIELD_WIDTH: f32 = 224.0;
const UNIT_LEFT: f32 = PAGE_LEFT + 236.0;
/// The label above each row, and how far below its row a refusal's caption
/// starts.
const LABEL_HEIGHT: f32 = 14.0;
const CAPTION_GAP: f32 = 2.0;
pub(super) const CAPTION_HEIGHT: f32 = 16.0;

/// Swap, centred between the two rows.
pub(super) const SWAP_BUTTON: LogicalRect = LogicalRect { left: PAGE_LEFT + 168.0, top: 128.0, right: PAGE_LEFT + 200.0, bottom: 160.0 };

/// The echo line, and where it moves when a caption sits under To.
pub(super) const ECHO_TOP: f32 = 244.0;
pub(super) const ECHO_BELOW_CAPTION: f32 = 252.0;
pub(super) const ECHO_HEIGHT: f32 = 16.0;

/// Copy: at least 132 wide, its right edge on the column's.
pub(super) const COPY_TOP: f32 = 276.0;
pub(super) const COPY_HEIGHT: f32 = 32.0;
pub(super) const COPY_MINIMUM_WIDTH: f32 = 132.0;
pub(super) const COPY_PADDING: f32 = 12.0;

/// The key hints, 16 above the window's foot.
pub(super) const HINTS_HEIGHT: f32 = 20.0;
pub(super) const HINTS_FOOT: f32 = 16.0;
pub(super) const HINT_GAP: f32 = 14.0;

/// Corners of fields and buttons in the premium style; the console's are
/// square.
pub(super) const PREMIUM_RADIUS: f32 = 6.0;

/// The top of a side's row.
fn row_top(side: Side) -> f32 {
    match side {
        Side::From => 76.0,
        Side::To => 188.0,
    }
}

/// The label naming a side, above its row.
pub(super) fn label_rect(side: Side) -> LogicalRect {
    let top = row_top(side) - 20.0;
    LogicalRect { left: PAGE_LEFT, top, right: PAGE_LEFT + FIELD_WIDTH, bottom: top + LABEL_HEIGHT }
}

/// A side's number field.
pub(super) fn field_rect(side: Side) -> LogicalRect {
    let top = row_top(side);
    LogicalRect { left: PAGE_LEFT, top, right: PAGE_LEFT + FIELD_WIDTH, bottom: top + ROW_HEIGHT }
}

/// A side's unit button.
pub(super) fn unit_rect(side: Side) -> LogicalRect {
    LogicalRect { left: UNIT_LEFT, right: PAGE_RIGHT, ..field_rect(side) }
}

/// The caption under a side's field that says its text is not a number.
pub(super) fn caption_rect(side: Side) -> LogicalRect {
    let top = field_rect(side).bottom + CAPTION_GAP;
    LogicalRect { left: PAGE_LEFT, top, right: PAGE_RIGHT, bottom: top + CAPTION_HEIGHT }
}

/// The key hints' row in a window `height` tall.
pub(super) fn hints_rect(height: f32) -> LogicalRect {
    let bottom = height - HINTS_FOOT;
    LogicalRect { left: PAGE_LEFT, top: bottom - HINTS_HEIGHT, right: PAGE_RIGHT, bottom }
}
