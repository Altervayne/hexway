//! Drawing the rail's search box: a glyph, the text or its hint, and a clear
//! button while there is text. The box answers under the button.

// -- Crate Imports --
use super::window::{ConverterTarget, Drawn, SEARCH_LAYOUT, Scene};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{FieldLayout, FieldLook, draw_text_field_ending, field_text_box};
use crate::ui::glyphs::{glyph_edit::CLOSE, glyph_set::SEARCH};

const SEARCH_HINT: TextKey = TextKey::new("converter.rail.search");

/// The search glyph's box and the room it takes before the text.
const SEARCH_GLYPH_LEFT: f32 = 10.0;
const SEARCH_GLYPH_SIDE: f32 = 16.0;
const SEARCH_LEAD: f32 = 22.0;
/// The clear button: a square at the box's right, and its glyph.
const CLEAR_SIDE: f32 = 18.0;
const CLEAR_RIGHT: f32 = 6.0;
const CLEAR_GLYPH: f32 = 10.0;
/// The room kept between the text and the clear button.
const CLEAR_GAP: f32 = 4.0;

/// The search box at `field`: a glyph, the text or its hint, and a clear
/// button while there is text. The box answers under the button.
pub(super) fn draw_search(context: &mut RenderContext<'_>, scene: &Scene<'_>, field: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let search = &scene.state.rail.search;
    let focused = scene.focus == Some(ConverterTarget::Search);
    let look = FieldLook {
        text: search.field().text(),
        placeholder: scene.catalog.text(SEARCH_HINT),
        editing: focused.then_some(search.field()),
        refused: false,
        disabled: false,
        lead: SEARCH_LEAD,
        scroll: if focused { scene.scroll } else { 0.0 },
    };
    let middle = (field.top + field.bottom) / 2.0;
    let button = LogicalRect {
        left: field.right - CLEAR_RIGHT - CLEAR_SIDE,
        top: middle - CLEAR_SIDE / 2.0,
        right: field.right - CLEAR_RIGHT,
        bottom: middle + CLEAR_SIDE / 2.0,
    };
    // The text and its caret end before the clear button.
    let text_right = if search.is_active() { button.left - CLEAR_GAP } else { field_text_box(field, SEARCH_LEAD).right };
    match draw_text_field_ending(context, palette, scene.style, field, text_right, &look)? {
        Some(shown) => {
            drawn.layouts[SEARCH_LAYOUT] = Some(shown.layout.clone());
            drawn.caret = Some(shown);
        }
        None => {
            let inner = LogicalRect { right: text_right, ..field_text_box(field, SEARCH_LEAD) };
            let stops = context.caret_stops(search.field().text(), TextStyle::Body);
            drawn.layouts[SEARCH_LAYOUT] = Some(FieldLayout::new(inner, inner.left, &stops));
        }
    }
    let left = field.left + SEARCH_GLYPH_LEFT;
    let glyph = LogicalRect { left, top: middle - SEARCH_GLYPH_SIDE / 2.0, right: left + SEARCH_GLYPH_SIDE, bottom: middle + SEARCH_GLYPH_SIDE / 2.0 };
    context.stroke_glyph(&SEARCH, glyph, palette.text_secondary, scene.finish())?;
    if search.is_active() {
        let target = ConverterTarget::SearchClear;
        let (hovered, pressed) = scene.is_hot(target);
        if hovered || pressed {
            context.fill_shape(&scene.shape(button), Fill::Solid(palette.surface_pressed))?;
        }
        let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
        let mark = LogicalRect {
            left: (button.left + button.right - CLEAR_GLYPH) / 2.0,
            top: middle - CLEAR_GLYPH / 2.0,
            right: (button.left + button.right + CLEAR_GLYPH) / 2.0,
            bottom: middle + CLEAR_GLYPH / 2.0,
        };
        context.stroke_glyph(&CLOSE, mark, ink, scene.finish())?;
        drawn.hits.push((button, target));
    }
    drawn.hits.push((field, ConverterTarget::Search));
    Ok(())
}
