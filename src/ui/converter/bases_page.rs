//! The Number bases page: the card of its four rows (BIN, OCT, DEC, HEX), the
//! same card as the Colour page's, a line under it that says the range the
//! rows take, and the choices of how negative numbers are written
//! (`bases_choice`). Each row takes only the digits of its base, and a minus
//! sign where the mode allows one.

// -- Crate Imports --
use super::bases_choice::draw_choices;
use super::bases_model::BasesModel;
use super::code_card::{CodeRow, draw_card};
use super::tool_layout::{BASES_CARD_TOP, card_rect, note_rect};
use super::window::{Drawn, Scene};
use crate::locale::TemplateKey;
use crate::render::{Error as RenderError, RenderContext, TextAlignment, TextStyle};

/// What the rows take: the smallest and the largest number of the format.
const NOTE: TemplateKey<2> = TemplateKey::new("converter.bases_note", ["min", "max"]);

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
    let card = card_rect(BASES_CARD_TOP, rows.len(), scene.size);
    draw_card(context, scene, card, &rows, drawn)?;
    let (least, most) = model.format().range();
    let note = scene.catalog.fill(NOTE, [&least.to_string(), &most.to_string()]);
    context.draw_text(&note, TextStyle::Caption, note_rect(card), scene.palette.text_tertiary, TextAlignment::Leading)?;
    draw_choices(context, scene, note_rect(card), drawn)
}
