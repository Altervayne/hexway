//! An access key's underline under its letter: the letter's span measured
//! from the label's caret stops, and a line filled 1 DIP under the baseline,
//! one device pixel thick (two at 200 percent and up), in the label's own
//! ink. Measured, snapped and filled, never the text engine's range
//! underline, so it lands on whole pixels at every scale.

// -- Crate Imports --
use crate::render::{Color, DpiScale, Error as RenderError, LogicalRect, RenderContext, TextStyle};

/// The room under the baseline before the line.
const BELOW_BASELINE: f32 = 1.0;

/// Draw the underline of the character at `at` of `label`, drawn leading in
/// `bounds` in `style`, in `ink`. A place past the label draws nothing.
pub(in crate::ui) fn draw_access_underline(
    context: &mut RenderContext<'_>,
    (label, at): (&str, usize),
    (bounds, style): (LogicalRect, TextStyle),
    ink: Color,
) -> Result<(), RenderError> {
    let stops = context.caret_stops(label, style);
    let (Some(start), Some(end)) = (stops.get(at), stops.get(at + 1)) else {
        return Ok(());
    };
    let line = underline_rect((*start, *end), bounds, context.text_line(style), context.dpi_scale());
    context.fill_rect(line, ink)
}

/// The line under a letter spanning `start` to `end` along a label drawn in
/// `bounds`, its text line `height` tall with its baseline at `baseline`,
/// on the device pixels of `scale`.
fn underline_rect((start, end): (f32, f32), bounds: LogicalRect, (height, baseline): (f32, f32), scale: DpiScale) -> LogicalRect {
    let top = scale.snap(bounds.top + (bounds.height() - height) / 2.0 + baseline + BELOW_BASELINE);
    let pixel = scale.device_pixel();
    let thickness = if pixel <= 0.5 { pixel * 2.0 } else { pixel };
    LogicalRect {
        left: scale.snap(bounds.left + start),
        top,
        right: scale.snap(bounds.left + end),
        bottom: top + thickness,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::underline_rect;
    use crate::render::{DpiScale, LogicalRect};

    const ROW: LogicalRect = LogicalRect { left: 20.0, top: 100.0, right: 220.0, bottom: 132.0 };

    #[test]
    fn the_line_sits_on_whole_device_pixels_under_the_baseline() {
        let at_100 = underline_rect((7.3, 15.6), ROW, (16.0, 12.4), DpiScale::from_dots_per_inch(96));
        assert_eq!(at_100, LogicalRect { left: 27.0, top: 121.0, right: 36.0, bottom: 122.0 }, "1 DIP under 120.4, snapped");
        let at_125 = underline_rect((7.3, 15.6), ROW, (16.0, 12.4), DpiScale::from_dots_per_inch(120));
        assert!((at_125.bottom - at_125.top - 0.8).abs() < 1e-4, "one device pixel: {at_125:?}");
        for edge in [at_125.left, at_125.top, at_125.right] {
            assert!((edge * 1.25 - (edge * 1.25).round()).abs() < 1e-3, "{edge} is off the grid");
        }
        let at_200 = underline_rect((7.3, 15.6), ROW, (16.0, 12.4), DpiScale::from_dots_per_inch(192));
        assert_eq!(at_200.bottom - at_200.top, 1.0, "two device pixels at 200 percent");
    }
}
