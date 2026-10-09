//! The vertical telemetry cells: on a slim bar a centred column of value,
//! label, and meter or segments; on a Wide bar a row of label, meter or
//! segments, and value.

// -- Crate Imports --
use super::telemetry_slot::{
    METER_HEIGHT, Reading, SEGMENT_HEIGHT, SEGMENTS_WIDTH, band, draw_meter, draw_segments,
};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::BarLook;

/// A slim cell, 40 x 36, each line centred: premium shows the value, the
/// label, then a meter; console shows the label, the zero-padded value, then
/// the segments, 34 tall and centred.
pub(super) fn draw_slim_cell(
    context: &mut RenderContext<'_>,
    cell: LogicalRect,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let label = reading.label_for(look);
    let center = TextAlignment::Center;
    if look.spec.is_console() {
        let top = (cell.height() - 34.0) / 2.0;
        context.draw_text(
            &label,
            TextStyle::Label,
            band(cell, top, 12.0),
            palette.text_secondary,
            center,
        )?;
        let value = band(cell, top + 13.0, 16.0);
        context.draw_text(
            &reading.padded(look.catalog),
            TextStyle::CaptionStrong,
            value,
            palette.text_primary,
            center,
        )?;
        let left = cell.left + (cell.width() - SEGMENTS_WIDTH) / 2.0;
        return draw_segments(context, left, cell.top + top + 30.0, reading, look);
    }
    let value_color = if reading.is_hot() {
        palette.accent
    } else {
        palette.text_primary
    };
    let value = band(cell, 0.0, 16.0);
    context.draw_text(
        &reading.plain(look.catalog),
        TextStyle::CaptionStrong,
        value,
        value_color,
        center,
    )?;
    context.draw_text(
        &label,
        TextStyle::Label,
        band(cell, 17.0, 14.0),
        palette.text_secondary,
        center,
    )?;
    let meter_left = cell.left + (cell.width() - 32.0) / 2.0;
    let meter = LogicalRect {
        left: meter_left,
        right: meter_left + 32.0,
        ..band(cell, 34.0, METER_HEIGHT)
    };
    draw_meter(context, meter, reading, look)
}

/// A Wide row, 28 tall: the label at 4, a 96 DIP meter (or the segments) at
/// 52, and the value 8 from the end.
pub(super) fn draw_wide_row(
    context: &mut RenderContext<'_>,
    row: LogicalRect,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let console = look.spec.is_console();
    let middle = row.top + row.height() / 2.0;
    let label = LogicalRect {
        left: row.left + 4.0,
        right: row.left + 52.0,
        ..band(row, (row.height() - 14.0) / 2.0, 14.0)
    };
    context.draw_text(
        &reading.label_for(look),
        TextStyle::Label,
        label,
        palette.text_secondary,
        TextAlignment::Leading,
    )?;
    if console {
        draw_segments(
            context,
            row.left + 52.0,
            middle - SEGMENT_HEIGHT / 2.0,
            reading,
            look,
        )?;
    } else {
        let meter = LogicalRect {
            left: row.left + 52.0,
            top: middle - METER_HEIGHT / 2.0,
            right: row.left + 148.0,
            bottom: middle + METER_HEIGHT / 2.0,
        };
        draw_meter(context, meter, reading, look)?;
    }
    let value = if console {
        reading.padded(look.catalog)
    } else {
        reading.plain(look.catalog)
    };
    let value_color = if reading.is_hot() {
        palette.accent
    } else {
        palette.text_primary
    };
    let value_rect = LogicalRect {
        left: row.left + 152.0,
        right: row.right - 8.0,
        ..band(row, (row.height() - 18.0) / 2.0, 18.0)
    };
    context.draw_text(
        &value,
        TextStyle::BarValue,
        value_rect,
        value_color,
        TextAlignment::Trailing,
    )
}
