//! The pixel density field on Copy's line: the word DPI and a small well
//! holding the density, shown only while a pixel is one of the two units.
//! Text that is no density in range outlines the well in the critical colour
//! and takes Copy away until it reads again.

// -- Crate Imports --
use super::tool_layout::{dpi_field_rect, dpi_label_rect};
use super::window::{ConverterTarget, DPI_LAYOUT, Drawn, Scene};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{FieldLayout, FieldLook, draw_text_field, field_text_box};

const DPI: TextKey = TextKey::new("converter.dpi");
/// The refusal's outline, thicker than the well's own.
const REFUSED_STROKE: f32 = 2.0;
/// Room before the density's digits beyond the well's own padding.
const TEXT_LEAD: f32 = 0.0;

/// Draw the density field when a pixel is one of the units, recording it.
pub(super) fn draw_dpi_field(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let model = &scene.state.model;
    if !model.shows_dpi() {
        return Ok(());
    }
    let palette = scene.palette;
    context.draw_text(scene.catalog.text(DPI), TextStyle::Label, dpi_label_rect(scene.size), palette.text_tertiary, TextAlignment::Leading)?;
    let bounds = dpi_field_rect(scene.size);
    let target = ConverterTarget::Dpi;
    let focused = scene.focus == Some(target);
    let field = model.dpi_field();
    let refused = model.is_dpi_refused();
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
    drawn.layouts[DPI_LAYOUT] = Some(layout);
    if refused {
        context.stroke_shape(&scene.shape(bounds), REFUSED_STROKE, palette.status_critical)?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}
