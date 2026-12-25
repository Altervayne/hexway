//! Drawing the interaction plates under an element: held while its Start is
//! open, then pressed on top, swapped on the frame they change; hover is a
//! compositor veil above the content. The plate follows the island when the
//! element fills a hexagon island, else it is the form's plate. Console plates
//! carry a frame, and a console element whose Start is open gets two accent
//! corner ticks.

// -- Crate Imports --
use super::dock::back_plate;
use super::end_groups::is_square_kind;
use super::layout::{ContainerKind, IslandShape, PlacedElement};
use super::spec::BarLook;
use super::tray_grid::is_grid;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::widget::WidgetState;

/// The plate hexagon's point depth inside a hexagon island.
const PLATE_POINT_DEPTH: f32 = 11.0;
/// Corner radii of the docked and island plates, and the console plate's cut.
const DOCKED_PLATE_RADIUS: f32 = 6.0;
const ISLAND_PLATE_RADIUS: f32 = 8.0;
const CONSOLE_PLATE_CUT: f32 = 4.0;
/// The length of each open tick's two arms.
const TICK_ARM: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Held,
    Pressed,
}

/// The plate shape for an element in `container`.
pub(super) fn plate_shape(
    element: &PlacedElement,
    container: ContainerKind,
    look: &BarLook<'_>,
) -> Shape {
    let bounds = element.visual;
    // A Wide tray cell is a 28 DIP square: a hexagon would read as a diamond,
    // so on console it takes the chamfer whatever its island.
    let grid_cell = is_grid(look.spec) && is_square_kind(element.kind);
    if let ContainerKind::DockPlate(dock) = container {
        return back_plate(bounds, dock.step, look.spec.is_console());
    }
    match container {
        ContainerKind::Island {
            shape: IslandShape::Hexagon,
            ..
        } if !grid_cell => Shape::Hexagon {
            bounds,
            point_depth: PLATE_POINT_DEPTH,
            axis: ShapeAxis::Horizontal,
        },
        ContainerKind::Island {
            shape: IslandShape::VerticalHexagon,
            ..
        } if !grid_cell => Shape::Hexagon {
            bounds,
            point_depth: PLATE_POINT_DEPTH,
            axis: ShapeAxis::Vertical,
        },
        _ if look.spec.is_console() => Shape::Chamfer {
            bounds,
            cut: CONSOLE_PLATE_CUT,
        },
        ContainerKind::Island { .. } => Shape::RoundedRect {
            bounds,
            radius: ISLAND_PLATE_RADIUS,
        },
        _ => Shape::RoundedRect {
            bounds,
            radius: DOCKED_PLATE_RADIUS,
        },
    }
}

fn draw_plate(
    context: &mut RenderContext<'_>,
    shape: &Shape,
    tone: Tone,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let fill = if tone == Tone::Pressed { look.pressed_plate() } else { look.held_plate() };
    context.fill_shape(shape, Fill::Solid(fill))?;
    if !look.spec.is_console() {
        return Ok(());
    }
    // A held plate in a hexagon island stays unframed: the island's own
    // outline already frames it.
    let frame = match (tone, shape) {
        (Tone::Held, Shape::Hexagon { .. }) => return Ok(()),
        (Tone::Pressed, _) => palette.stroke_strong,
        _ => palette.stroke_subtle,
    };
    context.outline_shape(shape, frame)
}

/// The held plate while the element's Start is open, then the pressed plate. The
/// hover fill is a compositor veil (`veil`); a console element hovered keeps its
/// frame here. An element at rest draws nothing, and the dock's buttons draw
/// their own.
pub(super) fn draw_plates(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    container: ContainerKind,
    state: WidgetState,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let dock = matches!(container, ContainerKind::DockPlate(_));
    if dock || !(state.open || state.hovered || state.pressed) {
        return Ok(());
    }
    let shape = plate_shape(element, container, look);
    // Over glass one plate lies on another only to take from the text.
    if state.open && !(look.glass.is_some() && state.pressed) {
        draw_plate(context, &shape, Tone::Held, look)?;
    }
    if state.pressed {
        draw_plate(context, &shape, Tone::Pressed, look)?;
    } else if state.hovered && look.spec.is_console() {
        context.outline_shape(&shape, look.palette.stroke_subtle)?;
    }
    Ok(())
}

/// The console's open mark: one-pixel accent arms at the top-right and
/// bottom-left corners of the element.
pub(super) fn draw_open_ticks(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    palette: &Palette,
) -> Result<(), RenderError> {
    let pixel = context.dpi_scale().device_pixel();
    let arms = [
        // Top-right: along the top, then down the right side.
        LogicalRect {
            left: bounds.right - TICK_ARM,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.top + pixel,
        },
        LogicalRect {
            left: bounds.right - pixel,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.top + TICK_ARM,
        },
        // Bottom-left: along the bottom, then up the left side.
        LogicalRect {
            left: bounds.left,
            top: bounds.bottom - pixel,
            right: bounds.left + TICK_ARM,
            bottom: bounds.bottom,
        },
        LogicalRect {
            left: bounds.left,
            top: bounds.bottom - TICK_ARM,
            right: bounds.left + pixel,
            bottom: bounds.bottom,
        },
    ];
    for arm in arms {
        context.fill_rect(arm, palette.accent)?;
    }
    Ok(())
}
