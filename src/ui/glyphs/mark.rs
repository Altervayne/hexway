//! The Hexway mark: a flat-top hexagon with the corridor line through it, in a
//! 28 x 24 box. The line is one device pixel heavier than the hexagon's
//! outline and is the bar's one orange stroke at rest. The mark never rotates
//! or mirrors, whatever edge the bar sits on.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis,
};

/// The mark's box.
const MARK_WIDTH: f32 = 28.0;
const MARK_HEIGHT: f32 = 24.0;
/// The hexagon inside the box: 20 x 16 from (4, 4), points 4.5 deep.
const HEXAGON_INSET: f32 = 4.0;
const HEXAGON_POINT_DEPTH: f32 = 4.5;

/// How the mark reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum MarkLook {
    /// A neutral hexagon: premium at rest.
    Rest,
    /// An accent hexagon: console at rest.
    Console,
    /// An accent hexagon with a washed fill: the hub is open.
    Open,
}

/// The mark's hexagon, for a mark centred on `center`.
pub(in crate::ui) fn mark_hexagon(center: LogicalPoint) -> Shape {
    let left = center.x - MARK_WIDTH / 2.0;
    let top = center.y - MARK_HEIGHT / 2.0;
    Shape::Hexagon {
        bounds: LogicalRect {
            left: left + HEXAGON_INSET,
            top: top + HEXAGON_INSET,
            right: left + MARK_WIDTH - HEXAGON_INSET,
            bottom: top + MARK_HEIGHT - HEXAGON_INSET,
        },
        point_depth: HEXAGON_POINT_DEPTH,
        axis: ShapeAxis::Horizontal,
    }
}

/// The mark's width, for content laid out after it.
pub(in crate::ui) const fn mark_width() -> f32 {
    MARK_WIDTH
}

/// Draw the mark centred on `center`.
pub(in crate::ui) fn draw_mark(
    context: &mut RenderContext<'_>,
    center: LogicalPoint,
    look: MarkLook,
    palette: &Palette,
) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let stroke = scale.glyph_stroke();
    let hexagon = mark_hexagon(center);
    if look == MarkLook::Open {
        context.fill_shape(&hexagon, Fill::Solid(palette.accent_open))?;
    }
    let outline = match look {
        MarkLook::Rest => palette.text_primary,
        MarkLook::Console | MarkLook::Open => palette.accent,
    };
    context.stroke_shape(&hexagon, stroke, outline)?;

    // The corridor runs the box's full width, over the hexagon's points.
    let line_thickness = stroke + scale.device_pixel();
    let left = center.x - MARK_WIDTH / 2.0;
    context.fill_rect(
        LogicalRect {
            left,
            top: center.y - line_thickness / 2.0,
            right: left + MARK_WIDTH,
            bottom: center.y + line_thickness / 2.0,
        },
        palette.accent,
    )
}
