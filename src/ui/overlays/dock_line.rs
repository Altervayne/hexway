//! The line a hidden dock leaves on its edge, drawn over whatever app stands
//! there: short while nobody asks for the dock, growing to the dock's own
//! length as the pointer rests under it, and fading as the dock comes. Its ends
//! fade out, and a hairline halo keeps it apart from any ground. An app that
//! calls has its hexagon over the line, where its icon will be, in its call's
//! colour, and a new call hops.

// -- Crate Imports --
use crate::render::theme::{Palette, Rgb8, contrast_ratio};
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::bar::CallKind;

/// The line's length while the dock is away and nobody asks for it.
pub const DOCK_LINE_AWAY: f32 = 240.0;
/// How high a new call's hexagon hops.
pub const DOCK_CALL_HOP: f32 = 14.0;
/// The strip's thickness: a hexagon at the top of its hop, with its halo.
pub const DOCK_LINE_BAND: f32 = 32.0;
const LINE: f32 = 3.0;
/// How much of the line each end takes to fade out.
const FADE: f32 = 0.2;
const HALO: f32 = 0.5;
/// How strong the halo is on glass, where the line stands on no bar's colours:
/// the line or its halo stands at 2:1 or more on any grey.
const HALO_ON_GLASS: f32 = 0.85;
/// A call's hexagon, as the dock draws it, and how far it stands off the edge.
const CALL_WIDTH: f32 = 12.0;
const CALL_HEIGHT: f32 = 10.0;
const CALL_POINT: f32 = 3.0;
const CALL_FOOT: f32 = 5.0;

/// What the line shows now, along the dock's window in DIPs.
#[derive(Clone, Debug, PartialEq)]
pub struct DockLine {
    /// The line's middle and its length; `None` leaves the calls alone.
    pub line: Option<(f32, f32)>,
    /// How much of the line and the calls shows, 0 to 1: the line's follows
    /// the pointer's rest too under reduced motion.
    pub opacity: f32,
    pub call_opacity: f32,
    /// The middle of each app that calls and its call, and how high they hop.
    pub calls: Vec<(f32, CallKind)>,
    pub hop: f32,
    /// A contrast theme draws the line in its text's colour.
    pub contrast: bool,
    /// The look is glass: the halo is a pixel wide at every scale, and stronger.
    pub on_glass: bool,
}

/// The hairline that keeps a mark apart from what lies under it: dark on a
/// theme with light ink, light on one with dark ink.
fn halo_of(palette: &Palette) -> Color {
    let ink = Rgb8::from_color(palette.text_primary);
    if contrast_ratio(ink, Rgb8::new(255, 255, 255)) > contrast_ratio(ink, Rgb8::new(0, 0, 0)) {
        Color::from_rgb8(255, 255, 255).with_alpha(0.4)
    } else {
        Color::from_rgb8(0, 0, 0).with_alpha(0.42)
    }
}

/// `color` with `share` of its own opacity.
fn part_of(color: Color, share: f32) -> Color {
    color.with_alpha(color.alpha * share)
}

/// Draw `line` at the bottom of its strip.
pub fn draw_dock_line(context: &mut RenderContext<'_>, palette: &Palette, line: &DockLine) -> Result<(), RenderError> {
    let foot = context.bar_size().height;
    let halo = halo_of(palette);
    let (reach_out, halo) = if line.on_glass {
        (HALO.max(context.dpi_scale().device_pixel()), halo.with_alpha(HALO_ON_GLASS))
    } else {
        (HALO, halo)
    };
    if let Some((middle, length)) = line.line {
        let ink = if line.contrast { palette.text_primary } else { palette.accent };
        for (reach, color) in [(reach_out, halo), (0.0, ink)] {
            let bounds = LogicalRect {
                left: middle - length / 2.0 - reach,
                top: foot - LINE - reach,
                right: middle + length / 2.0 + reach,
                bottom: foot,
            };
            faded_line(context, bounds, part_of(color, line.opacity))?;
        }
    }
    for (middle, call) in &line.calls {
        let bottom = foot - CALL_FOOT - line.hop;
        let bounds = LogicalRect {
            left: middle - CALL_WIDTH / 2.0,
            top: bottom - CALL_HEIGHT,
            right: middle + CALL_WIDTH / 2.0,
            bottom,
        };
        let hexagon = |bounds, point_depth| Shape::Hexagon { bounds, point_depth, axis: ShapeAxis::Horizontal };
        let around = LogicalRect {
            left: bounds.left - reach_out,
            top: bounds.top - reach_out,
            right: bounds.right + reach_out,
            bottom: bounds.bottom + reach_out,
        };
        context.fill_shape(&hexagon(around, CALL_POINT + reach_out), Fill::Solid(part_of(halo, line.call_opacity)))?;
        context.fill_shape(&hexagon(bounds, CALL_POINT), Fill::Solid(part_of(call.color(palette), line.call_opacity)))?;
    }
    Ok(())
}

/// A line whose two ends fade to nothing.
fn faded_line(context: &mut RenderContext<'_>, bounds: LogicalRect, color: Color) -> Result<(), RenderError> {
    let clear = color.with_alpha(0.0);
    // On whole pixels, so the three pieces meet without a seam.
    let scale = context.dpi_scale();
    let fade = scale.snap_rect(LogicalRect { left: 0.0, right: bounds.width() * FADE, ..bounds }).right;
    let bounds = scale.snap_rect(bounds);
    let (inner_left, inner_right) = (bounds.left + fade, bounds.right - fade);
    let piece = |left, right| Shape::Rect(LogicalRect { left, right, ..bounds });
    context.fill_shape(&piece(bounds.left, inner_left), Fill::HorizontalGradient { left: clear, right: color })?;
    context.fill_shape(&piece(inner_left, inner_right), Fill::Solid(color))?;
    context.fill_shape(&piece(inner_right, bounds.right), Fill::HorizontalGradient { left: color, right: clear })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
