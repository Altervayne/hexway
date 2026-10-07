//! The marks a run draws, on the chip and on a routine's tile: the station
//! strip, one station per step, and the critical pip a failure leaves.

// -- Crate Imports --
use super::StationState;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, Shape, ShapeAxis};

/// The station strip: a hairline with one 4 x 4 station per step.
pub(in crate::ui) fn draw_stations(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    stations: &[StationState],
    left: f32,
    width: f32,
    center: f32,
) -> Result<(), RenderError> {
    context.fill_rect(
        LogicalRect {
            left,
            top: center,
            right: left + width,
            bottom: center + context.dpi_scale().device_pixel(),
        },
        palette.stroke_strong,
    )?;
    let count = stations.len();
    for (index, state) in stations.iter().enumerate() {
        let x = if count <= 1 {
            left + width / 2.0 - 2.0
        } else {
            left + (index as f32 * (width - 4.0) / (count - 1) as f32).round()
        };
        let station = LogicalRect {
            left: x,
            top: center - 1.5,
            right: x + 4.0,
            bottom: center + 2.5,
        };
        let fill = match state {
            StationState::Pending => palette.stroke_strong,
            StationState::Running => palette.surface_base,
            StationState::Done => palette.accent,
            StationState::Failed => palette.status_critical,
        };
        context.fill_rect(station, fill)?;
        if *state == StationState::Running {
            context.outline_shape(&Shape::Rect(station), palette.accent)?;
        }
    }
    Ok(())
}

/// The critical pip: a 10 x 9 hexagon outline with "!" in it, at `left`,
/// centred on `center`.
pub(in crate::ui) fn draw_critical_pip(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    left: f32,
    center: f32,
) -> Result<(), RenderError> {
    let bounds = LogicalRect {
        left,
        top: center - 4.5,
        right: left + 10.0,
        bottom: center + 4.5,
    };
    context.outline_shape(
        &Shape::Hexagon {
            bounds,
            point_depth: 2.5,
            axis: ShapeAxis::Horizontal,
        },
        palette.status_critical,
    )?;
    context.fill_rect(
        LogicalRect {
            left: left + 4.5,
            top: center - 2.5,
            right: left + 5.5,
            bottom: center + 0.5,
        },
        palette.status_critical,
    )?;
    context.fill_rect(
        LogicalRect {
            left: left + 4.5,
            top: center + 1.5,
            right: left + 5.5,
            bottom: center + 2.5,
        },
        palette.status_critical,
    )
}
