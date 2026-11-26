//! A readout: one to three lines of figures and words on a contrast plate,
//! 22 DIP tall for one line and 16 more for each line after, 6 DIP of room
//! each side. A line is runs of text side by side, each strong or not and in
//! its own ink. Console writes them all in the readout face.

// -- Crate Imports --
use super::contrast_plate::draw_contrast_plate;
use crate::config::BarStyle;
use crate::render::theme::InstrumentPalette;
use crate::render::{
    Color, Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext, TextAlignment, TextStyle,
};

/// The room each side of the text, the first line's height and each
/// further line's, and the half-height of a line's text box.
const PADDING: f32 = 6.0;
const FIRST_LINE: f32 = 22.0;
const NEXT_LINE: f32 = 16.0;
const HALF_LINE: f32 = 8.0;

/// One run of a readout's line.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ReadoutRun {
    pub(in crate::ui) text: String,
    pub(in crate::ui) strong: bool,
    pub(in crate::ui) ink: Color,
}

/// A readout's lines, top first.
pub(in crate::ui) type ReadoutLines = Vec<Vec<ReadoutRun>>;

fn text_style(run: &ReadoutRun, style: BarStyle) -> TextStyle {
    match (style, run.strong) {
        (BarStyle::Console, _) => TextStyle::Readout,
        (BarStyle::Premium, true) => TextStyle::CaptionStrong,
        (BarStyle::Premium, false) => TextStyle::Caption,
    }
}

fn line_width(context: &RenderContext<'_>, line: &[ReadoutRun], style: BarStyle) -> f32 {
    line.iter().map(|run| context.measure_text(&run.text, text_style(run, style)).width).sum()
}

/// The plate's size for `lines`.
pub(in crate::ui) fn readout_size(context: &RenderContext<'_>, lines: &ReadoutLines, style: BarStyle) -> LogicalSize {
    let widest = lines.iter().map(|line| line_width(context, line, style)).fold(0.0, f32::max);
    LogicalSize {
        width: widest.ceil() + PADDING * 2.0,
        height: FIRST_LINE + lines.len().saturating_sub(1) as f32 * NEXT_LINE,
    }
}

/// Draw `lines` on a plate with its top-left at `origin`; returns the plate.
pub(in crate::ui) fn draw_readout(
    context: &mut RenderContext<'_>,
    (palette, style): (&InstrumentPalette, BarStyle),
    lines: &ReadoutLines,
    origin: LogicalPoint,
) -> Result<LogicalRect, RenderError> {
    let size = readout_size(context, lines, style);
    let plate = LogicalRect { left: origin.x, top: origin.y, right: origin.x + size.width, bottom: origin.y + size.height };
    draw_contrast_plate(context, palette, style, plate)?;
    for (index, line) in lines.iter().enumerate() {
        let middle = origin.y + FIRST_LINE / 2.0 + index as f32 * NEXT_LINE;
        let mut left = origin.x + PADDING;
        for run in line {
            let text_style = text_style(run, style);
            let width = context.measure_text(&run.text, text_style).width;
            let (top, bottom) = (middle - HALF_LINE, middle + HALF_LINE);
            let bounds = LogicalRect { left, top, right: left + width.ceil() + 1.0, bottom };
            context.draw_text(&run.text, text_style, bounds, run.ink, TextAlignment::Leading)?;
            left += width;
        }
    }
    Ok(plate)
}
