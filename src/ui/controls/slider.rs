//! The slider: a track whose fill runs to a thumb, the level under the
//! pointer while it is dragged. Premium a rounded track and a round thumb,
//! console a square track with a tick every tenth and a hexagon thumb. Muted,
//! the level stays where it was and dims, still draggable; disabled, it
//! takes no input. The small one is a timeline; read only, it has no thumb.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};

/// How a slider draws now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct SliderLook {
    pub(in crate::ui) hovered: bool,
    /// Muted: the level dims and stays.
    pub(in crate::ui) dimmed: bool,
    pub(in crate::ui) disabled: bool,
    /// The timeline's smaller thumb, with no ticks.
    pub(in crate::ui) small: bool,
    /// Read only: no thumb.
    pub(in crate::ui) read_only: bool,
}

/// The value from 0 to 1 at `x` along a slider whose track is `track`.
pub(in crate::ui) fn slider_value_at(track: LogicalRect, x: f32) -> f32 {
    if track.width() <= 0.0 {
        return 0.0;
    }
    ((x - track.left) / track.width()).clamp(0.0, 1.0)
}

/// The track a slider draws in `band`: the band's width, 4 tall, centred.
pub(in crate::ui) fn slider_track(band: LogicalRect) -> LogicalRect {
    let middle = (band.top + band.bottom) / 2.0;
    LogicalRect {
        top: middle - 2.0,
        bottom: middle + 2.0,
        ..band
    }
}

/// Draw a slider at `value`, 0 to 1, in `band`.
pub(in crate::ui) fn draw_slider(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    band: LogicalRect,
    value: f32,
    look: SliderLook,
) -> Result<(), RenderError> {
    let track = slider_track(band);
    let thumb_x = track.left + track.width() * value.clamp(0.0, 1.0);
    let console = style == BarStyle::Console;
    let track_shape = |bounds: LogicalRect| {
        if console {
            Shape::Rect(bounds)
        } else {
            Shape::RoundedRect { bounds, radius: 2.0 }
        }
    };
    context.fill_shape(&track_shape(track), Fill::Solid(palette.meter_track))?;
    let fill = if look.disabled || look.dimmed {
        palette.stroke_strong
    } else if look.hovered {
        palette.accent_hover
    } else {
        palette.accent
    };
    let filled = LogicalRect { right: thumb_x, ..track };
    if filled.width() > 0.0 {
        context.fill_shape(&track_shape(filled), Fill::Solid(fill))?;
    }
    if console && !look.small {
        let pixel = context.dpi_scale().device_pixel();
        for tenth in 0..=10 {
            let x = track.left + track.width() * tenth as f32 / 10.0;
            let tick = LogicalRect {
                left: x,
                top: track.bottom + 2.0,
                right: x + pixel,
                bottom: track.bottom + 5.0,
            };
            context.fill_rect(tick, palette.stroke_strong)?;
        }
    }
    if look.read_only {
        return Ok(());
    }
    let middle = (track.top + track.bottom) / 2.0;
    let thumb_colour = if look.disabled { palette.text_disabled } else { palette.text_primary };
    let thumb = match (console, look.small) {
        (false, small) => {
            let side = if small { 12.0 } else { 16.0 };
            let bounds = LogicalRect {
                left: thumb_x - side / 2.0,
                top: middle - side / 2.0,
                right: thumb_x + side / 2.0,
                bottom: middle + side / 2.0,
            };
            Shape::RoundedRect { bounds, radius: side / 2.0 }
        }
        (true, small) => {
            let (width, height, depth) = if small { (8.0, 14.0, 3.0) } else { (10.0, 18.0, 4.0) };
            Shape::Hexagon {
                bounds: LogicalRect {
                    left: thumb_x - width / 2.0,
                    top: middle - height / 2.0,
                    right: thumb_x + width / 2.0,
                    bottom: middle + height / 2.0,
                },
                point_depth: depth,
                axis: ShapeAxis::Vertical,
            }
        }
    };
    context.fill_shape(&thumb, Fill::Solid(thumb_colour))?;
    if !console {
        context.outline_shape(&thumb, palette.surface_base)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{slider_track, slider_value_at};
    use crate::render::LogicalRect;

    #[test]
    fn the_value_under_the_pointer_runs_along_the_track_and_holds_at_its_ends() {
        let band = LogicalRect {
            left: 64.0,
            top: 100.0,
            right: 264.0,
            bottom: 124.0,
        };
        let track = slider_track(band);
        assert_eq!((track.top, track.bottom), (110.0, 114.0));
        assert_eq!(slider_value_at(track, 64.0), 0.0);
        assert_eq!(slider_value_at(track, 164.0), 0.5);
        assert_eq!(slider_value_at(track, 400.0), 1.0);
        assert_eq!(slider_value_at(track, 0.0), 0.0);
        let empty = LogicalRect { right: 64.0, ..band };
        assert_eq!(slider_value_at(empty, 70.0), 0.0);
    }
}
