//! The tray's cells on the bar. The chevron draws in the secondary text
//! colour, pointing away from the screen edge, toward it while the overflow
//! is open, with an accent dot while a hidden icon's balloon waits unread.
//! An icon cell draws its app's picture as decoded for the bar's screen, one
//! pixel to one pixel; while a new picture is on its way the one before it
//! stays, a first picture on its way leaves the cell empty, and an icon with
//! no picture that reads shows a hollow hexagon. The bar draws the plates; a
//! click hands up the cell. An icon lifted for a drag draws on its own held
//! plate, in the drag window.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use super::cells::{ChevronPoint, chevron_glyph_toward, unread_dot};
use super::{CellLook, TRAY_ICON, TrayCellShown, TrayShown, tray_picture_key};
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::bar::WidgetFrame;
use crate::ui::controls::centred_box;
use crate::ui::glyphs::glyph_edit::{CHEVRON_LEFT, CHEVRON_RIGHT};
use crate::ui::glyphs::glyph_tools::{CHEVRON_DOWN, CHEVRON_UP};
use crate::ui::widget::{Widget, WidgetAction};

/// The hollow hexagon an unreadable picture shows: its box, and how deep
/// its points are.
const HEXAGON: (f32, f32) = (14.0, 9.0);
const HEXAGON_POINT: f32 = 3.0;

/// The "Show hidden icons" chevron.
pub(in crate::ui) struct TrayChevron {
    shown: Rc<RefCell<TrayShown>>,
}

impl TrayChevron {
    pub(in crate::ui) fn new(shown: Rc<RefCell<TrayShown>>) -> TrayChevron {
        TrayChevron { shown }
    }
}

impl Widget for TrayChevron {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let shown = self.shown.borrow();
        let look = frame.look;
        let glyph = match chevron_glyph_toward(look.spec.edge, frame.state.open) {
            ChevronPoint::Up => &CHEVRON_UP,
            ChevronPoint::Down => &CHEVRON_DOWN,
            ChevronPoint::Left => &CHEVRON_LEFT,
            ChevronPoint::Right => &CHEVRON_RIGHT,
        };
        let finish = if look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let icon = centred_box(frame.bounds, TRAY_ICON);
        context.stroke_glyph(glyph, icon, look.palette.text_secondary, finish)?;
        if shown.hidden.iter().any(|cell| cell.unread) {
            let dot = unread_dot(icon, look.spec.edge, context.dpi_scale().device_pixel());
            context.fill_shape(&Shape::RoundedRect { bounds: dot, radius: 2.0 }, Fill::Solid(look.palette.accent))?;
        }
        Ok(())
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenTray
    }
}

/// One icon on the bar, by its place in the bar's order.
pub(in crate::ui) struct TrayCell {
    slot: usize,
    shown: Rc<RefCell<TrayShown>>,
}

impl TrayCell {
    pub(in crate::ui) fn new(slot: usize, shown: Rc<RefCell<TrayShown>>) -> TrayCell {
        TrayCell { slot, shown }
    }
}

impl Widget for TrayCell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let shown = self.shown.borrow();
        let Some(cell) = shown.on_bar.get(self.slot) else {
            return Ok(());
        };
        let look = frame.look;
        let icon = centred_box(frame.bounds, TRAY_ICON);
        if !draw_tray_picture(context, cell, frame.bounds, shown.ink, look.palette.text_tertiary)? {
            return Ok(());
        }
        if cell.unread {
            let dot = unread_dot(icon, look.spec.edge, context.dpi_scale().device_pixel());
            context.fill_shape(&Shape::RoundedRect { bounds: dot, radius: 2.0 }, Fill::Solid(look.palette.accent))?;
        }
        let horizontal = look.spec.edge.is_horizontal();
        draw_drop_marker(context, look.palette, frame.bounds, horizontal, (self.slot, shown.on_bar.len(), shown.drop_at))
    }

    fn on_click(&self) -> WidgetAction {
        let shown = self.shown.borrow();
        shown.on_bar.get(self.slot).map_or(WidgetAction::None, |cell| WidgetAction::TrayIcon(cell.id))
    }
}

/// Draw a tray cell's icon centred in `bounds`: its picture re-inked to
/// `ink`, else the one it showed before while its own is on its way, or the
/// hollow hexagon in `hexagon_ink` of one that never read. Returns false,
/// drawing nothing, for a blank cell.
pub(in crate::ui) fn draw_tray_picture(
    context: &mut RenderContext<'_>,
    cell: &TrayCellShown,
    bounds: LogicalRect,
    ink: u32,
    hexagon_ink: crate::render::Color,
) -> Result<bool, RenderError> {
    match cell.look() {
        CellLook::Blank => return Ok(false),
        CellLook::Picture(serial, previous) => {
            let pixels = context.dpi_scale().logical_to_physical(TRAY_ICON).max(1) as u32;
            let keys = [Some(serial), previous].map(|serial| serial.map(|serial| tray_picture_key(serial, pixels, ink)));
            first_drawn(keys, &mut |key| context.draw_image(key, bounds, 1.0))?;
        }
        CellLook::Unreadable => draw_unreadable(context, centred_box(bounds, TRAY_ICON), hexagon_ink)?,
    }
    Ok(true)
}

/// The first of `keys` that `draw` draws, trying each in order: a cell's own
/// picture, then the one it showed before. `None` when the device holds none.
fn first_drawn<E>(keys: [Option<u64>; 2], draw: &mut dyn FnMut(u64) -> Result<bool, E>) -> Result<Option<u64>, E> {
    for key in keys.into_iter().flatten() {
        if draw(key)? {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

/// A tray icon lifted for a drag, filling its window: its plate held, and
/// its picture, by its serial and the ink a dark one is re-inked to, or the
/// hollow hexagon of one that never read.
pub fn draw_lifted_tray_icon(
    context: &mut RenderContext<'_>,
    palette: &crate::render::theme::Palette,
    style: crate::config::BarStyle,
    picture: Option<(u64, u32)>,
) -> Result<(), RenderError> {
    let size = context.bar_size();
    let bounds = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
    let plate = match style {
        crate::config::BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
        crate::config::BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
    match picture {
        Some((serial, ink)) => {
            let pixels = context.dpi_scale().logical_to_physical(TRAY_ICON).max(1) as u32;
            context.draw_image(tray_picture_key(serial, pixels, ink), bounds, 1.0)?;
        }
        None => draw_unreadable(context, centred_box(bounds, TRAY_ICON), palette.text_tertiary)?,
    }
    Ok(())
}

/// The line where a dragged icon would land, at the leading edge of the
/// cell at `slot` of `count`, or the trailing edge of the last, when `drop_at`
/// names it: across the bar on a horizontal one, along it on a side one.
pub(in crate::ui) fn draw_drop_marker(
    context: &mut RenderContext<'_>,
    palette: &crate::render::theme::Palette,
    cell: LogicalRect,
    horizontal: bool,
    (slot, count, drop_at): (usize, usize, Option<usize>),
) -> Result<(), RenderError> {
    let edge = match drop_at {
        Some(at) if at == slot => Some(true),
        Some(at) if at == count && slot + 1 == count => Some(false),
        _ => None,
    };
    let Some(leading) = edge else {
        return Ok(());
    };
    let (width, inset) = (2.0, 6.0);
    let marker = match (horizontal, leading) {
        (true, true) => LogicalRect { left: cell.left - width / 2.0, right: cell.left + width / 2.0, top: cell.top + inset, bottom: cell.bottom - inset },
        (true, false) => LogicalRect { left: cell.right - width / 2.0, right: cell.right + width / 2.0, top: cell.top + inset, bottom: cell.bottom - inset },
        (false, true) => LogicalRect { top: cell.top - width / 2.0, bottom: cell.top + width / 2.0, left: cell.left + inset, right: cell.right - inset },
        (false, false) => LogicalRect { top: cell.bottom - width / 2.0, bottom: cell.bottom + width / 2.0, left: cell.left + inset, right: cell.right - inset },
    };
    context.fill_rect(marker, palette.accent)
}

/// The hollow hexagon of a picture that never read, centred in `icon`.
pub(in crate::ui) fn draw_unreadable(
    context: &mut RenderContext<'_>,
    icon: LogicalRect,
    ink: crate::render::Color,
) -> Result<(), RenderError> {
    let (width, height) = HEXAGON;
    let (x, y) = ((icon.left + icon.right) / 2.0, (icon.top + icon.bottom) / 2.0);
    let bounds = LogicalRect { left: x - width / 2.0, top: y - height / 2.0, right: x + width / 2.0, bottom: y + height / 2.0 };
    context.outline_shape(&Shape::Hexagon { bounds, point_depth: HEXAGON_POINT, axis: ShapeAxis::Horizontal }, ink)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::first_drawn;

    /// Draws a key only when `held` holds it, noting each key tried.
    fn device(held: &[u64], tried: &mut Vec<u64>, key: u64) -> Result<bool, ()> {
        tried.push(key);
        Ok(held.contains(&key))
    }

    #[test]
    fn a_picture_on_its_way_leaves_the_one_before_it_showing() {
        let mut tried = Vec::new();
        assert_eq!(first_drawn([Some(6), Some(5)], &mut |key| device(&[5], &mut tried, key)), Ok(Some(5)));
        assert_eq!(tried, [6, 5], "its own picture first");
        let mut tried = Vec::new();
        assert_eq!(first_drawn([Some(6), Some(5)], &mut |key| device(&[5, 6], &mut tried, key)), Ok(Some(6)));
        assert_eq!(tried, [6], "the one before is not drawn under it");
    }

    #[test]
    fn with_neither_picture_on_the_device_nothing_draws() {
        let mut tried = Vec::new();
        assert_eq!(first_drawn([Some(6), Some(5)], &mut |key| device(&[], &mut tried, key)), Ok(None));
        assert_eq!(first_drawn([Some(6), None], &mut |key| device(&[], &mut tried, key)), Ok(None), "a first picture");
    }
}
