//! The segmented choice: a track holding one option per label, the chosen
//! one on a pressed plate. The plate is neutral, never the accent: choosing
//! is not a warning and not "on". Console squares the corners and marks the
//! chosen option with two corner ticks. Disabled is its own colour set.
//! Options that do not fit their room go on further tracks under the first.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::flow::{flow, widest_line};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

pub(in crate::ui) const SEGMENTED_HEIGHT: f32 = 32.0;
const OPTION_PADDING: f32 = 12.0;
const GAP: f32 = 2.0;
const INSET: f32 = 2.0;
/// Between one track and the next when the options wrap.
const LINE_GAP: f32 = 8.0;

/// The track's width for options of these text widths.
pub(in crate::ui) fn segmented_width(label_widths: &[f32]) -> f32 {
    let options: f32 = label_widths
        .iter()
        .map(|width| width.ceil() + OPTION_PADDING * 2.0)
        .sum();
    options + GAP * label_widths.len().saturating_sub(1) as f32 + INSET * 2.0
}

/// The options on each track when they wrap to fit `room`.
fn track_lines(label_widths: &[f32], room: f32) -> Vec<Range<usize>> {
    let options: Vec<f32> = label_widths
        .iter()
        .map(|width| width.ceil() + OPTION_PADDING * 2.0)
        .collect();
    flow(&options, GAP, room - INSET * 2.0)
}

/// The width and height of the tracks for options of these text widths,
/// wrapped to fit `room`.
pub(in crate::ui) fn segmented_size(label_widths: &[f32], room: f32) -> (f32, f32) {
    let lines = track_lines(label_widths, room);
    let options: Vec<f32> = label_widths
        .iter()
        .map(|width| width.ceil() + OPTION_PADDING * 2.0)
        .collect();
    let count = lines.len().max(1) as f32;
    (
        widest_line(&options, GAP, &lines) + INSET * 2.0,
        count * SEGMENTED_HEIGHT + (count - 1.0) * LINE_GAP,
    )
}

/// Each option's box inside a track at `bounds`, for options of these text
/// widths.
pub(in crate::ui) fn option_boxes(bounds: LogicalRect, label_widths: &[f32]) -> Vec<LogicalRect> {
    let mut left = bounds.left + INSET;
    label_widths
        .iter()
        .map(|width| {
            let right = left + width.ceil() + OPTION_PADDING * 2.0;
            let option = LogicalRect {
                left,
                top: bounds.top + INSET,
                right,
                bottom: bounds.bottom - INSET,
            };
            left = right + GAP;
            option
        })
        .collect()
}

/// How one segmented control draws.
pub(in crate::ui) struct SegmentedLook<'a> {
    pub(in crate::ui) labels: &'a [&'a str],
    pub(in crate::ui) chosen: Option<usize>,
    pub(in crate::ui) hovered: Option<usize>,
    pub(in crate::ui) disabled: bool,
}

/// Draw the tracks from `bounds`, wrapped to its width, and return each
/// option's box.
pub(in crate::ui) fn draw_segmented(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    look: &SegmentedLook<'_>,
) -> Result<Vec<LogicalRect>, RenderError> {
    draw_options(context, palette, style, bounds, (look, &|index| look.chosen == Some(index)))
}

/// The same tracks with every option `on` says so of on its plate.
pub(in crate::ui) fn draw_toggles(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    (look, on): (&SegmentedLook<'_>, &[bool]),
) -> Result<Vec<LogicalRect>, RenderError> {
    draw_options(context, palette, style, bounds, (look, &|index| on.get(index) == Some(&true)))
}

fn draw_options(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    (look, is_chosen): (&SegmentedLook<'_>, &dyn Fn(usize) -> bool),
) -> Result<Vec<LogicalRect>, RenderError> {
    let widths: Vec<f32> = look
        .labels
        .iter()
        .map(|label| context.measure_text(label, TextStyle::Body).width)
        .collect();
    let mut boxes = Vec::new();
    for (index, line) in track_lines(&widths, bounds.width()).into_iter().enumerate() {
        let top = bounds.top + index as f32 * (SEGMENTED_HEIGHT + LINE_GAP);
        let track = LogicalRect {
            left: bounds.left,
            top,
            right: bounds.left + segmented_width(&widths[line.clone()]),
            bottom: top + SEGMENTED_HEIGHT,
        };
        context.fill_shape(
            &track_shape(style, track, 6.0),
            Fill::Solid(palette.surface_control),
        )?;
        context.outline_shape(&track_shape(style, track, 6.0), palette.stroke_subtle)?;
        boxes.extend(option_boxes(track, &widths[line]));
    }
    let shape = |bounds, radius| track_shape(style, bounds, radius);
    for (index, (option, label)) in boxes.iter().zip(look.labels).enumerate() {
        let chosen = is_chosen(index);
        let plate = if chosen && !look.disabled {
            Some(palette.surface_pressed)
        } else if chosen {
            Some(palette.surface_control)
        } else if look.hovered == Some(index) && !look.disabled {
            Some(palette.plate_hover)
        } else {
            None
        };
        if let Some(plate) = plate {
            context.fill_shape(&shape(*option, 4.0), Fill::Solid(plate))?;
        }
        if chosen && style == BarStyle::Console && !look.disabled {
            draw_corner_ticks(context, palette, *option)?;
        }
        let ink = if look.disabled {
            palette.text_disabled
        } else if chosen {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        context.draw_text(label, TextStyle::Body, *option, ink, TextAlignment::Center)?;
    }
    Ok(boxes)
}

/// A track or plate: rounded in premium, square in console.
fn track_shape(style: BarStyle, bounds: LogicalRect, radius: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    }
}

/// The console's 4 x 4 accent ticks at a box's top right and bottom left.
pub(in crate::ui) fn draw_corner_ticks(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    bounds: LogicalRect,
) -> Result<(), RenderError> {
    let pixel = context.dpi_scale().device_pixel();
    let ticks = [
        (
            bounds.right - 4.0,
            bounds.top,
            bounds.right,
            bounds.top + pixel,
        ),
        (
            bounds.right - pixel,
            bounds.top,
            bounds.right,
            bounds.top + 4.0,
        ),
        (
            bounds.left,
            bounds.bottom - pixel,
            bounds.left + 4.0,
            bounds.bottom,
        ),
        (
            bounds.left,
            bounds.bottom - 4.0,
            bounds.left + pixel,
            bounds.bottom,
        ),
    ];
    for (left, top, right, bottom) in ticks {
        context.fill_rect(
            LogicalRect {
                left,
                top,
                right,
                bottom,
            },
            palette.accent,
        )?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{option_boxes, segmented_width};
    use crate::render::LogicalRect;

    #[test]
    fn the_options_fill_the_track_edge_to_edge_inside_its_inset() {
        let widths = [40.2, 51.0, 30.0];
        let width = segmented_width(&widths);
        assert_eq!(width, 41.0 + 51.0 + 30.0 + 24.0 * 3.0 + 2.0 * 2.0 + 4.0);
        let track = LogicalRect {
            left: 100.0,
            top: 0.0,
            right: 100.0 + width,
            bottom: 32.0,
        };
        let boxes = option_boxes(track, &widths);
        assert_eq!(boxes[0].left, 102.0);
        assert_eq!(boxes[2].right, track.right - 2.0);
        assert_eq!(boxes[1].left - boxes[0].right, 2.0);
    }
}
