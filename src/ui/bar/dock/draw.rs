//! Drawing the dock's buttons in their columns: the plate behind an icon that
//! is hovered or open, the icon on its tile, dimmed while pressed, its app's
//! overlay icon, and the marks in the foot. The hovered plate is painted with
//! the button, not as a veil, since it stands behind the icon. The tiles'
//! shadows fall in one pass, before any button.

// -- Crate Imports --
use super::marks::{call_shape, call_shown, draw_marks, slot_call};
use super::magnifier::around;
use super::metrics::{IconStep, back_plate, tile_growth, tile_rect};
use super::tile::{draw_app, draw_hive, draw_neutral, logo_box, tile_outline};
use crate::config::DockEdge;
use crate::render::theme::{object_colour, object_tint};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, ShapeAxis, TextStyle,
};
use crate::ui::bar::hives::tab_rect;
use crate::ui::bar::layout::PlacedElement;
use crate::ui::bar::spec::BarLook;
use crate::ui::bar::window_list::{ButtonContent, CallKind, WindowSlot, corner_rect, draw_overlay, overflow_disc, overlay_opacity, pip_rect};
use crate::ui::widget::WidgetState;

/// The strength of the primary text on the plate behind a hovered icon, and
/// behind one whose Start is open.
const HOVERED_ALPHA: f32 = 0.12;
const OPEN_ALPHA: f32 = 0.20;
/// How much a press dims the icon.
const PRESSED_SHADE: f32 = 0.28;
/// The side of an app's overlay icon.
const OVERLAY_SIDE: f32 = 16.0;

/// The dock stands on the bottom edge alone.
const EDGE: DockEdge = DockEdge::Bottom;

/// The shadows of the tiles of `columns`, each with its slot when it has one,
/// on a plate of `step`.
pub(in crate::ui::bar) fn draw_dock_shadows<'slot>(
    context: &mut RenderContext<'_>,
    columns: impl Iterator<Item = (LogicalRect, Option<&'slot WindowSlot>)>,
    step: IconStep,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let tiles: Vec<Shape> = columns
        .map(|(column, slot)| tile_outline(context, slot, tile_rect(column, step), step, look.spec.is_console()))
        .collect();
    let shadow = |distance: f32, blur: f32, color: Color| Shadow { offset: LogicalPoint { x: 0.0, y: distance }, blur, color };
    if !look.spec.is_console() {
        context.draw_shadow_in_clips(&tiles, shadow(3.0, 7.0, look.palette.shadow_ambient))?;
    }
    context.draw_shadow_in_clips(&tiles, shadow(1.0, 2.0, look.palette.shadow_ambient))
}

/// The plate behind the icon of `column` for its `state`, over that of its
/// `call` where the glass takes one.
fn draw_back_plate(
    context: &mut RenderContext<'_>,
    column: LogicalRect,
    step: IconStep,
    (state, call): (WidgetState, Option<CallKind>),
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let shape = back_plate(column, step, look.spec.is_console());
    if let Some(plate) = call.and_then(|kind| look.dock_ring(kind)) {
        context.fill_shape(&shape, Fill::Solid(plate))?;
    }
    let ink = look.palette.text_primary;
    let (open, hovered) = look.glass.map_or((ink.with_alpha(OPEN_ALPHA), ink.with_alpha(HOVERED_ALPHA)), |glass| (glass.open, glass.hovered));
    let plate = match (state.open, state.hovered) {
        (true, _) => open,
        (false, true) => hovered,
        (false, false) => return Ok(()),
    };
    context.fill_shape(&shape, Fill::Solid(plate))
}

/// The dim over a pressed tile of `outline`.
fn draw_press(context: &mut RenderContext<'_>, outline: &Shape, state: WidgetState) -> Result<(), RenderError> {
    if !state.pressed {
        return Ok(());
    }
    let dim = Color::from_rgb8(0, 0, 0).with_alpha(PRESSED_SHADE);
    context.fill_shape(outline, Fill::Solid(dim))
}

/// Draw one window button in `element`'s column.
pub(in crate::ui::bar) fn draw_dock_button(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    step: IconStep,
    look: &BarLook<'_>,
    content: ButtonContent<'_>,
    state: WidgetState,
) -> Result<(), RenderError> {
    let column = element.visual;
    let tile = tile_rect(column, step);
    let slot = match content {
        ButtonContent::Slot { slot, .. } => Some(slot),
        _ => None,
    };
    let outline = tile_outline(context, slot, tile, step, look.spec.is_console());
    let style = (look.palette, look.spec.is_console());
    match content {
        // Rows under a button show on a Wide bar alone.
        ButtonContent::Placeholder | ButtonContent::Child(_) => Ok(()),
        ButtonContent::Overflow { count, attention, overlay, call } => {
            let calling = call_shown(attention, call, look);
            draw_back_plate(context, column, step, (state, calling), look)?;
            draw_neutral(context, tile, 1.0, style)?;
            let text = format!("+{}", count.min(99));
            context.draw_text_grown(&text, TextStyle::BodyStrong, (tile, tile_growth(tile, step)), look.palette.text_primary)?;
            draw_press(context, &outline, state)?;
            let scale = context.dpi_scale();
            if overlay && look.badges.overlays {
                let bounds = overflow_disc(tile, EDGE, scale);
                let disc = Shape::RoundedRect { bounds, radius: bounds.width() / 2.0 };
                context.fill_shape(&disc, Fill::Solid(look.palette.accent))?;
            }
            match calling {
                Some(kind) => context.fill_shape(&call_shape(column, scale), Fill::Solid(look.dock_mark(kind))),
                None => Ok(()),
            }
        }
        ButtonContent::Slot { slot, .. } => {
            draw_back_plate(context, column, step, (state, slot_call(slot, look)), look)?;
            match &slot.hive {
                Some(face) => draw_hive(context, (slot, face), tile, step, style)?,
                None => draw_app(context, slot, tile, step, overlay_opacity(slot.hung), style)?,
            }
            draw_press(context, &outline, state)?;
            draw_corners(context, slot, column, step, look)?;
            draw_marks(context, slot, column, look)
        }
    }
}

/// What sits round an app's icon: the tab of the hive one of its windows is
/// in, its overlay icon, and the hollow mark of a watched window.
fn draw_corners(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    column: LogicalRect,
    step: IconStep,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let around = around(tile_rect(column, step));
    if let Some(colour) = slot.hive_tab.as_deref().and_then(object_colour) {
        context.fill_rect(tab_rect(around, EDGE), object_tint(colour))?;
    }
    if let Some(overlay) = look.badges.overlay_of(slot.badge) {
        let corner = corner_rect(column, EDGE, tile_rect(column, step), OVERLAY_SIDE, context.dpi_scale());
        draw_overlay(context, overlay, corner, overlay_opacity(slot.hung))?;
    }
    if slot.watched && !slot.attention {
        let pip = pip_rect(around, EDGE);
        let mark = Shape::Hexagon { bounds: pip, point_depth: 2.5, axis: ShapeAxis::Horizontal };
        context.fill_shape(&mark, Fill::Solid(look.palette.surface_base))?;
        context.outline_shape(&mark, look.palette.text_primary)?;
    }
    Ok(())
}

/// Draw the Start button in `element`'s column: `face` draws the logo or the
/// person's picture in the tile, as much grown as it says, as the button itself
/// does.
pub(in crate::ui::bar) fn draw_dock_start(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    step: IconStep,
    look: &BarLook<'_>,
    state: WidgetState,
    face: impl FnOnce(&mut RenderContext<'_>, (LogicalRect, f32)) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    let tile = tile_rect(element.visual, step);
    draw_back_plate(context, element.visual, step, (state, None), look)?;
    draw_neutral(context, tile, 1.0, (look.palette, look.spec.is_console()))?;
    face(context, (tile, tile_growth(tile, step)))?;
    draw_press(context, &tile_outline(context, None, tile, step, look.spec.is_console()), state)
}

/// The side of the logo in a Start button's `tile`.
pub(in crate::ui) fn dock_logo_side(tile: LogicalRect) -> f32 {
    logo_box(tile).width()
}
