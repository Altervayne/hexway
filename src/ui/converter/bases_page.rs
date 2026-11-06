//! The Number bases page: the card of its four rows (BIN, OCT, DEC, HEX), the
//! same card as the Colour page's, and a line under it that says what the
//! rows take. Each row takes only the digits of its base; the number is a
//! whole one of up to 64 bits.

// -- Crate Imports --
use super::bases_model::BasesModel;
use super::code_card::{CodeRow, draw_card};
use super::tool_layout::{BASES_CARD_TOP, card_rect, note_rect};
use super::window::{Drawn, Scene};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, RenderContext, TextAlignment, TextStyle};

/// What the rows take: whole numbers from 0 to the largest 64 bits hold.
const NOTE: TextKey = TextKey::new("converter.bases_note");

/// Draw the Number bases page.
pub(super) fn draw_bases_page(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let model = scene.state.tools.bases();
    let rows: Vec<CodeRow<'_>> = (0..BasesModel::count())
        .map(|at| CodeRow {
            name: BasesModel::label(at),
            edit: model.row(at),
            refused: model.is_refused(at),
            copyable: model.code(at).is_some(),
        })
        .collect();
    let card = card_rect(BASES_CARD_TOP, rows.len(), scene.size.height);
    draw_card(context, scene, card, &rows, drawn)?;
    context.draw_text(scene.catalog.text(NOTE), TextStyle::Caption, note_rect(card), scene.palette.text_tertiary, TextAlignment::Leading)
}
