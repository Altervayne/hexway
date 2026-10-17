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

/// Where a Wide row's label, meter (or the segments' start) and value sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct WideRowParts {
    pub(in crate::ui) label: LogicalRect,
    pub(in crate::ui) meter: LogicalRect,
    pub(in crate::ui) value: LogicalRect,
}

/// A Wide row's parts in `row`, 28 tall, inside telemetry's content: the
/// label at its start, a 96 DIP meter at 44, and the value at its end.
pub(in crate::ui) fn wide_row_parts(row: LogicalRect) -> WideRowParts {
    let middle = row.top + row.height() / 2.0;
    WideRowParts {
        label: LogicalRect {
            left: row.left,
            right: row.left + 44.0,
            ..band(row, (row.height() - 14.0) / 2.0, 14.0)
        },
        meter: LogicalRect {
            left: row.left + 44.0,
            top: middle - METER_HEIGHT / 2.0,
            right: row.left + 140.0,
            bottom: middle + METER_HEIGHT / 2.0,
        },
        value: LogicalRect {
            left: row.left + 144.0,
            right: row.right,
            ..band(row, (row.height() - 18.0) / 2.0, 18.0)
        },
    }
}

/// A Wide row: the label, the meter or the segments, and the value.
pub(super) fn draw_wide_row(
    context: &mut RenderContext<'_>,
    row: LogicalRect,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let console = look.spec.is_console();
    let parts = wide_row_parts(row);
    context.draw_text(
        &reading.label_for(look),
        TextStyle::Label,
        parts.label,
        palette.text_secondary,
        TextAlignment::Leading,
    )?;
    if console {
        let middle = row.top + row.height() / 2.0;
        draw_segments(
            context,
            parts.meter.left,
            middle - SEGMENT_HEIGHT / 2.0,
            reading,
            look,
        )?;
    } else {
        draw_meter(context, parts.meter, reading, look)?;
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
    context.draw_text(
        &value,
        TextStyle::BarValue,
        parts.value,
        value_color,
        TextAlignment::Trailing,
    )
}
