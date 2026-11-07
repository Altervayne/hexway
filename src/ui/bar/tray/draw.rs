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
use crate::ui::bar::{BarSpec, WidgetFrame};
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
        // A blank cell draws no picture or dot, but a drop can still land on it.
        if draw_tray_picture(context, cell, frame.bounds, shown.ink, look.palette.text_tertiary)? && cell.unread {
            let dot = unread_dot(icon, look.spec.edge, context.dpi_scale().device_pixel());
            context.fill_shape(&Shape::RoundedRect { bounds: dot, radius: 2.0 }, Fill::Solid(look.palette.accent))?;
        }
        let upright = marker_upright(look.spec);
        draw_drop_marker(context, look.palette, frame.bounds, upright, (self.slot, shown.on_bar.len(), shown.drop_at))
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
/// names it: an upright line on a horizontal bar or a grid, a level one on
/// a slim side bar.
pub(in crate::ui) fn draw_drop_marker(
    context: &mut RenderContext<'_>,
    palette: &crate::render::theme::Palette,
    cell: LogicalRect,
    upright: bool,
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
    context.fill_rect(drop_marker_rect(cell, upright, leading), palette.accent)
}

/// Whether the marker stands upright on this bar: on a horizontal bar and in
/// a grid's rows; a slim side bar's cells stack, so its line lies level.
pub(super) fn marker_upright(spec: &BarSpec) -> bool {
    spec.edge.is_horizontal() || spec.has_tray_grid()
}

/// The marker's rect: 2 DIP thick, just inside `cell`'s leading or trailing
/// edge, which the cell's clip would cut a line straddling it to, and 6 DIP
/// short of the cell's other two edges.
pub(super) fn drop_marker_rect(cell: LogicalRect, upright: bool, leading: bool) -> LogicalRect {
    let (width, inset) = (2.0, 6.0);
    match (upright, leading) {
        (true, true) => LogicalRect { left: cell.left, right: cell.left + width, top: cell.top + inset, bottom: cell.bottom - inset },
        (true, false) => LogicalRect { left: cell.right - width, right: cell.right, top: cell.top + inset, bottom: cell.bottom - inset },
        (false, true) => LogicalRect { top: cell.top, bottom: cell.top + width, left: cell.left + inset, right: cell.right - inset },
        (false, false) => LogicalRect { top: cell.bottom - width, bottom: cell.bottom, left: cell.left + inset, right: cell.right - inset },
    }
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
    use super::{drop_marker_rect, first_drawn, marker_upright};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
    use crate::render::{DpiScale, LogicalRect};
    use crate::ui::bar::layout_tests::spec;

    #[test]
    fn the_marker_stands_upright_on_horizontal_bars_and_grids_only() {
        let look = |edge, width| spec(edge, BarForm::Docked, BarStyle::Premium, 48.0, width);
        assert!(marker_upright(&look(DockEdge::Bottom, BarWidth::Slim)));
        assert!(marker_upright(&look(DockEdge::Left, BarWidth::Wide)));
        assert!(marker_upright(&look(DockEdge::Right, BarWidth::Wide)));
        assert!(!marker_upright(&look(DockEdge::Left, BarWidth::Slim)));
    }

    #[test]
    fn the_marker_stands_just_inside_the_cell_edge_it_marks() {
        let cell = LogicalRect { left: 40.0, top: 100.0, right: 68.0, bottom: 128.0 };
        let leading = drop_marker_rect(cell, true, true);
        let trailing = drop_marker_rect(cell, true, false);
        assert_eq!((leading.left, leading.right, leading.top, leading.bottom), (40.0, 42.0, 106.0, 122.0));
        assert_eq!((trailing.left, trailing.right), (66.0, 68.0));
        let level = drop_marker_rect(cell, false, false);
        assert_eq!((level.top, level.bottom, level.left, level.right), (126.0, 128.0, 46.0, 62.0));
        for marker in [leading, trailing, level] {
            assert!(marker.left >= cell.left && marker.right <= cell.right && marker.top >= cell.top && marker.bottom <= cell.bottom);
        }
    }

    #[test]
    fn the_marker_snaps_to_its_width_and_length_at_every_scale() {
        let cell = LogicalRect { left: 10.0 + 32.0 * 3.0, top: 100.0 + 28.0, right: 10.0 + 32.0 * 3.0 + 28.0, bottom: 100.0 + 56.0 };
        let sizes = [(96, 2.0, 16.0), (120, 3.0, 20.0), (144, 3.0, 24.0), (168, 4.0, 28.0), (192, 4.0, 32.0), (216, 5.0, 36.0), (240, 5.0, 40.0)];
        for (dpi, width, length) in sizes {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let factor = dpi as f32 / 96.0;
            for leading in [true, false] {
                let snapped = scale.snap_rect(drop_marker_rect(cell, true, leading));
                assert!((snapped.width() * factor - width).abs() < 0.01, "{dpi} dpi: width {}", snapped.width() * factor);
                assert!((snapped.height() * factor - length).abs() < 0.01, "{dpi} dpi: length {}", snapped.height() * factor);
            }
        }
    }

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
