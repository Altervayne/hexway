//! Drawing the context menu above everything else in the window, in the
//! house menu's look: a control-coloured plate with a hairline, items of 32
//! with their glyph and words, the one under the pointer or the keys lit,
//! the ones that cannot be done dimmed. The plate answers nothing of its
//! own and the rest of the window answers by closing the menu.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::menu::{Acts, act_glyph, act_label, menu_layout};
use crate::config::BarStyle;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate};

/// How far in the glyph sits, its side, and the room between it and the words.
const GLYPH_LEFT: f32 = 10.0;
const GLYPH: f32 = 16.0;
const GLYPH_GAP: f32 = 10.0;
/// The lit plate's inset from the item's box.
const LIT_INSET_X: f32 = 4.0;
const LIT_INSET_Y: f32 = 2.0;

/// Draw the menu when one is open, and put what answers in front of every
/// other control.
pub(super) fn draw_menu(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let Some(menu) = scene.state.menu() else {
        return Ok(());
    };
    let Some(item) = scene.state.row(menu.key) else {
        return Ok(());
    };
    let palette = scene.palette;
    let items = Acts::of(&item.row).items();
    let (plate, boxes) = menu_layout(menu.at, items.len(), scene.size);
    let shape = match scene.style {
        BarStyle::Premium => Shape::RoundedRect { bounds: plate, radius: 8.0 },
        BarStyle::Console => Shape::Rect(plate),
    };
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    let mut hits = Vec::new();
    for (index, (action, bounds)) in items.iter().zip(&boxes).enumerate() {
        let target = WindowTarget::MenuItem(index);
        let lit = action.enabled && (menu.selected == Some(index) || scene.hover == Some(target));
        if lit {
            let inset = LogicalRect {
                left: bounds.left + LIT_INSET_X,
                top: bounds.top + LIT_INSET_Y,
                right: bounds.right - LIT_INSET_X,
                bottom: bounds.bottom - LIT_INSET_Y,
            };
            context.fill_shape(&control_plate(scene.style, inset, 6.0), Fill::Solid(palette.plate_hover))?;
        }
        let ink = if action.enabled { palette.text_primary } else { palette.text_disabled };
        let mut text = LogicalRect { left: bounds.left + GLYPH_LEFT, ..*bounds };
        if let Some(glyph) = act_glyph(action.act) {
            let place = centred_box(LogicalRect { right: text.left + GLYPH, ..text }, GLYPH);
            context.stroke_glyph(glyph, place, ink, scene.finish())?;
            text.left += GLYPH + GLYPH_GAP;
        }
        context.draw_text(scene.catalog.text(act_label(action.act)), TextStyle::Body, text, ink, TextAlignment::Leading)?;
        if action.enabled {
            hits.push((*bounds, target));
        }
    }
    hits.push((plate, WindowTarget::Menu));
    let whole = LogicalRect { left: 0.0, top: scene.title, right: scene.size.width, bottom: scene.size.height };
    hits.push((whole, WindowTarget::MenuAway));
    drawn.hits.splice(0..0, hits);
    Ok(())
}
