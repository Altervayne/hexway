//! Two pieces of a laid-out page that sit between its groups: the sheet a
//! button opens, and the line a waiting card opens with.

// -- Crate Imports --
use super::layout::{BANNER_LINE, Block, CONDITION_TEXT_LEFT, ContentLayout, LayoutInput, rect};
use super::row_rule::Reason;
use super::rows::RowId;
use super::sheet::{SHEET_GAP, SheetOwner, lay_out_sheet, sheet_of};
use crate::render::TextStyle;
use crate::ui::controls::wrap;

/// The line a waiting group's card opens with, at least.
const CONDITION_HEIGHT: f32 = 40.0;

/// The sheet `owner` opens, its top at `top`. Returns where the card goes on
/// under it.
pub(super) fn push_sheet(layout: &mut ContentLayout, input: &LayoutInput<'_>, owner: SheetOwner, top: f32) -> f32 {
    let Some(sheet) = sheet_of(owner) else {
        return top;
    };
    let right = input.column_left + input.column_width;
    let laid = lay_out_sheet((owner, sheet), (input.column_left, right, top), input.measure, input.catalog);
    let bottom = laid.bounds.bottom + SHEET_GAP;
    layout.blocks.push(Block::Sheet(laid));
    bottom
}

/// A waiting card's opening line at `top`, its words wrapped short of the
/// hexagon before them and the link after them. Returns its bottom.
pub(super) fn lay_out_condition(
    layout: &mut ContentLayout,
    input: &LayoutInput<'_>,
    (row, reason): (RowId, Reason),
    top: f32,
) -> f32 {
    let caption = |text: &str| (input.measure)(text, TextStyle::Caption);
    let link = reason.link.map_or(0.0, |page| caption(input.catalog.text(page.name())).ceil() + 24.0);
    let room = input.column_width - CONDITION_TEXT_LEFT - link - 12.0;
    let lines = wrap(&caption, input.catalog.text(reason.text), room.max(80.0));
    let height = (24.0 + lines.len() as f32 * BANNER_LINE).max(CONDITION_HEIGHT);
    let bounds = rect(input.column_left, top, input.column_left + input.column_width, top + height);
    layout.blocks.push(Block::Condition { bounds, row, reason, lines });
    top + height
}
