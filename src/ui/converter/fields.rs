//! The window's two rows: each side's label, its number field and its unit
//! button. The field with the focus draws its caret and selection and hands
//! back where its text fell; the other's text is laid out as drawn too, so a
//! press on it lands where it was aimed. A field whose text is not a number
//! takes the critical outline and a caption under it saying so.

// -- Crate Imports --
use super::model::Side;
use super::page::PageLayout;
use super::window::{ConverterTarget, Drawn, Scene};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{FieldLayout, FieldLook, draw_focus_ring, draw_text_field, field_text_box};
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;

const FROM: TextKey = TextKey::new("converter.from");
const TO: TextKey = TextKey::new("converter.to");
const NOT_A_NUMBER: TextKey = TextKey::new("converter.not_a_number");

/// Room before a field's text beyond the well's own padding.
const TEXT_LEAD: f32 = 2.0;
/// The refusal's outline, thicker than the well's own.
const REFUSED_STROKE: f32 = 2.0;
/// A unit button's symbol inset, and its chevron's room at the right.
const UNIT_TEXT_INSET: f32 = 12.0;
const CHEVRON_SIDE: f32 = 16.0;
const CHEVRON_INSET: f32 = 10.0;

/// Draw `side`'s row, recording its field and its unit button.
pub(super) fn draw_row(context: &mut RenderContext<'_>, scene: &Scene<'_>, side: Side, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let model = &scene.state.model;
    let page = PageLayout::of(scene.size);
    let label = match side {
        Side::From => FROM,
        Side::To => TO,
    };
    context.draw_text(scene.catalog.text(label), TextStyle::Label, page.label(side), palette.text_tertiary, TextAlignment::Leading)?;
    let bounds = page.field(side);
    let target = ConverterTarget::Field(side);
    let focused = scene.focus == Some(target);
    let refused = model.is_unreadable(side);
    let field = model.field(side);
    let look = FieldLook {
        text: field.text(),
        placeholder: "",
        editing: focused.then_some(field),
        refused,
        disabled: false,
        lead: TEXT_LEAD,
        scroll: if focused { scene.scroll } else { 0.0 },
    };
    let layout = match draw_text_field(context, palette, scene.style, bounds, &look)? {
        Some(shown) => {
            let layout = shown.layout.clone();
            drawn.caret = Some(shown);
            layout
        }
        None => {
            let inner = field_text_box(bounds, TEXT_LEAD);
            FieldLayout::new(inner, inner.left, &context.caret_stops(field.text(), TextStyle::Body))
        }
    };
    drawn.layouts[side.index()] = Some(layout);
    if refused {
        context.stroke_shape(&scene.shape(bounds), REFUSED_STROKE, palette.status_critical)?;
        let caption = scene.catalog.text(NOT_A_NUMBER);
        context.draw_text(caption, TextStyle::Caption, page.caption(side), palette.status_critical, TextAlignment::Leading)?;
    }
    drawn.hits.push((bounds, target));
    draw_unit_button(context, scene, side, drawn)
}

/// `side`'s unit button: the unit's symbol and a chevron.
fn draw_unit_button(context: &mut RenderContext<'_>, scene: &Scene<'_>, side: Side, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let bounds = PageLayout::of(scene.size).unit(side);
    let target = ConverterTarget::Unit(side);
    let (hovered, pressed) = scene.is_hot(target);
    let fill = if hovered || pressed { palette.surface_pressed } else { palette.surface_control };
    context.fill_shape(&scene.shape(bounds), Fill::Solid(fill))?;
    context.outline_shape(&scene.shape(bounds), palette.stroke_subtle)?;
    let middle = (bounds.top + bounds.bottom) / 2.0;
    let chevron = LogicalRect {
        left: bounds.right - CHEVRON_INSET - CHEVRON_SIDE,
        top: middle - CHEVRON_SIDE / 2.0,
        right: bounds.right - CHEVRON_INSET,
        bottom: middle + CHEVRON_SIDE / 2.0,
    };
    let symbol = scene.state.model.unit(side).symbol(scene.catalog);
    let text = LogicalRect { left: bounds.left + UNIT_TEXT_INSET, right: chevron.left - 4.0, ..bounds };
    context.draw_text(&symbol, TextStyle::Body, text, palette.text_primary, TextAlignment::Leading)?;
    context.stroke_glyph(&CHEVRON_DOWN, chevron, palette.text_secondary, scene.finish())?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, bounds, scene.radius())?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}
