//! The echo line under the rows: one of the From unit in the To unit, from
//! the same arithmetic and texts Start answers with ("1 km = 0.621371 mi"),
//! and for a data size the units it is in, as Start's answer says them. It
//! moves down when a caption sits under To.

// -- Crate Imports --
use super::model::{ConverterModel, Side};
use super::page::{ECHO_BELOW_CAPTION, ECHO_HEIGHT, ECHO_TOP, PAGE_LEFT, PAGE_RIGHT};
use super::window::Scene;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::start::converter_core::{convert, result_text, shown};

/// {from}: one and the From unit; {to}: what it is in the To unit; {note}:
/// which units a data size is in, or the density a pixel is read at.
const ECHO: TemplateKey<2> = TemplateKey::new("converter.echo", ["from", "to"]);
const ECHO_NOTE: TemplateKey<3> = TemplateKey::new("converter.echo_note", ["from", "to", "note"]);
/// The notes a data size takes, as Start's answers say them.
const DECIMAL_UNITS: TextKey = TextKey::new("answer.decimal_units");
const BINARY_UNITS: TextKey = TextKey::new("answer.binary_units");
const MIXED_UNITS: TextKey = TextKey::new("answer.mixed_units");
/// The note a pixel takes: {dpi}: the density it is read at ("96 dpi").
const DENSITY_NOTE: TemplateKey<1> = TemplateKey::new("answer.dpi_note", ["dpi"]);
/// What the To unit shows where it has no value for one of From.
const NO_VALUE: &str = "-";

/// The echo line for `model`'s units, in `catalog`'s numbers; a data size
/// says whether its units are decimal, binary or both.
pub(super) fn echo_text(model: &ConverterModel, catalog: &Catalog) -> String {
    let (from, to) = (model.unit(Side::From), model.unit(Side::To));
    let one = result_text(1.0, from, catalog);
    let converted = convert(1.0, from, to, model.dpi());
    let converted = converted.map_or_else(|| NO_VALUE.to_owned(), |value| result_text(value, to, catalog));
    if from.is_pixel() || to.is_pixel() {
        let density = catalog.fill(DENSITY_NOTE, [&shown(model.dpi(), catalog)]);
        return catalog.fill(ECHO_NOTE, [&one, &converted, &density]);
    }
    if !from.category().is_data() {
        return catalog.fill(ECHO, [&one, &converted]);
    }
    let note = match (from.is_binary(), to.is_binary()) {
        (false, false) => DECIMAL_UNITS,
        (true, true) => BINARY_UNITS,
        _ => MIXED_UNITS,
    };
    catalog.fill(ECHO_NOTE, [&one, &converted, catalog.text(note)])
}

pub(super) fn draw_echo(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<(), RenderError> {
    let model = &scene.state.model;
    let top = if model.is_unreadable(Side::To) { ECHO_BELOW_CAPTION } else { ECHO_TOP };
    let bounds = LogicalRect { left: PAGE_LEFT, top, right: PAGE_RIGHT, bottom: top + ECHO_HEIGHT };
    let text = echo_text(model, scene.catalog);
    context.draw_text(&text, TextStyle::Caption, bounds, scene.palette.text_secondary, TextAlignment::Leading)
}
