//! The horizontal telemetry slots: the premium label, value and meter; the
//! console label, zero-padded value and ten segments; the console network
//! lines. The meter and the segments are shared with the vertical cells.
//! Every slot has a fixed width, so a value only ever changes inside its own
//! rect.

// -- Crate Imports --
use super::rate_format::network_lines;
use super::telemetry::{PREMIUM_VALUE_WIDTH, THRESHOLD_PERCENT};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::BarLook;
use crate::ui::copy::console_upper;

/// The height a console slot needs to stack label, value, and segments.
pub(super) const CONSOLE_STACK_HEIGHT: f32 = 36.0;

/// Ten segments, 3 wide and 1 apart.
const SEGMENT_COUNT: usize = 10;
const SEGMENT_WIDTH: f32 = 3.0;
const SEGMENT_PITCH: f32 = 4.0;
pub(super) const SEGMENT_HEIGHT: f32 = 4.0;
pub(super) const SEGMENTS_WIDTH: f32 = SEGMENT_PITCH * SEGMENT_COUNT as f32 - 1.0;
pub(super) const METER_HEIGHT: f32 = 2.0;

/// The loads' and the network's labels, and how a value and a rate read.
pub(super) const CPU_LABEL: TextKey = TextKey::new("telemetry.cpu");
pub(super) const MEMORY_LABEL: TextKey = TextKey::new("telemetry.ram");
const NETWORK_LABEL: TextKey = TextKey::new("telemetry.net");
pub(super) const PERCENT: TemplateKey<1> = TemplateKey::new("telemetry.percent", ["value"]);
pub(super) const RECEIVED: TemplateKey<1> = TemplateKey::new("telemetry.received", ["rate"]);
pub(super) const SENT: TemplateKey<1> = TemplateKey::new("telemetry.sent", ["rate"]);

/// One load to show: its label and its latest percentage.
#[derive(Clone, Copy)]
pub(super) struct Reading {
    label: TextKey,
    percent: Option<u8>,
}

impl Reading {
    pub(super) fn percent(label: TextKey, percent: Option<u8>) -> Reading {
        Reading { label, percent }
    }

    pub(super) fn is_hot(self) -> bool {
        self.percent
            .is_some_and(|percent| percent > THRESHOLD_PERCENT)
    }

    /// "48%", or "--" before the first sample.
    pub(super) fn plain(self, catalog: &Catalog) -> String {
        self.percent.map_or_else(
            || "--".to_owned(),
            |percent| catalog.fill(PERCENT, [&percent.to_string()]),
        )
    }

    /// "07%": two figures at least, so the console's slot reads as a gauge.
    pub(super) fn padded(self, catalog: &Catalog) -> String {
        let value = self
            .percent
            .map_or_else(|| "--".to_owned(), |percent| format!("{percent:02}"));
        catalog.fill(PERCENT, [&value])
    }

    pub(super) fn label_for(self, look: &BarLook<'_>) -> String {
        let label = look.catalog.text(self.label);
        if look.spec.caps_labels() {
            console_upper(label)
        } else {
            label.to_owned()
        }
    }
}

/// A rect `height` tall starting `top` down from `bounds`'s top.
pub(super) fn band(bounds: LogicalRect, top: f32, height: f32) -> LogicalRect {
    LogicalRect {
        top: bounds.top + top,
        bottom: bounds.top + top + height,
        ..bounds
    }
}

/// A label sharing a row with a taller value: its box sits one DIP above the
/// row's foot, so the two baselines line up.
fn label_beside_value(row: LogicalRect) -> LogicalRect {
    LogicalRect {
        top: row.bottom - 15.0,
        bottom: row.bottom - 1.0,
        ..row
    }
}

/// A 2 DIP meter across `rect`: the track, then the fill to the load.
pub(super) fn draw_meter(
    context: &mut RenderContext<'_>,
    rect: LogicalRect,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    context.fill_rect(rect, palette.meter_track)?;
    let Some(percent) = reading.percent else {
        return Ok(());
    };
    let filled = (rect.width() * f32::from(percent.min(100)) / 100.0).round();
    if filled <= 0.0 {
        return Ok(());
    }
    let fill = if reading.is_hot() {
        palette.accent
    } else {
        palette.meter_fill
    };
    context.fill_rect(
        LogicalRect {
            right: rect.left + filled,
            ..rect
        },
        fill,
    )
}

/// Ten segments from `left` at `top`, lit one per ten percent; past the
/// threshold the top two turn to the accent.
pub(super) fn draw_segments(
    context: &mut RenderContext<'_>,
    left: f32,
    top: f32,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let lit = reading.percent.map_or(0, |percent| {
        (f32::from(percent.min(100)) / 10.0).round() as usize
    });
    for index in 0..SEGMENT_COUNT {
        let color = match (index < lit, reading.is_hot() && index >= 8) {
            (false, _) => palette.meter_track,
            (true, true) => palette.accent,
            (true, false) => palette.text_secondary,
        };
        let segment_left = left + SEGMENT_PITCH * index as f32;
        context.fill_rect(
            LogicalRect {
                left: segment_left,
                top,
                right: segment_left + SEGMENT_WIDTH,
                bottom: top + SEGMENT_HEIGHT,
            },
            color,
        )?;
    }
    Ok(())
}

// ###########
// # Premium #
// ###########

/// Label and value on an 18 DIP row, a 3 DIP gap, then the meter: 23 tall,
/// centred in the slot.
pub(super) fn draw_premium_slot(
    context: &mut RenderContext<'_>,
    slot: LogicalRect,
    reading: Reading,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let row = band(slot, (slot.height() - 23.0) / 2.0, 18.0);
    let label = LogicalRect {
        right: slot.right - PREMIUM_VALUE_WIDTH,
        ..label_beside_value(row)
    };
    context.draw_text(
        &reading.label_for(look),
        TextStyle::Label,
        label,
        palette.text_secondary,
        TextAlignment::Leading,
    )?;
    let value_color = if reading.is_hot() {
        palette.accent
    } else {
        palette.text_primary
    };
    let value = LogicalRect {
        left: slot.right - PREMIUM_VALUE_WIDTH,
        ..row
    };
    context.draw_text(
        &reading.plain(look.catalog),
        TextStyle::BarValue,
        value,
        value_color,
        TextAlignment::Trailing,
    )?;
    draw_meter(
        context,
        band(row, row.height() + 3.0, METER_HEIGHT),
        reading,
        look,
    )
}

// ###########
// # Console #
// ###########

/// Stacked: label 12, value 16, segments 4, 2 apart, centred. One row: label
/// and value on an 18 DIP row, then the segments 2 below.
pub(super) fn draw_console_slot(
    context: &mut RenderContext<'_>,
    slot: LogicalRect,
    reading: Reading,
    stacked: bool,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let label = reading.label_for(look);
    let value = reading.padded(look.catalog);
    let segments_top = if stacked {
        let top = (slot.height() - CONSOLE_STACK_HEIGHT) / 2.0;
        context.draw_text(
            &label,
            TextStyle::Label,
            band(slot, top, 12.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        context.draw_text(
            &value,
            TextStyle::BarValue,
            band(slot, top + 14.0, 16.0),
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        slot.top + top + 32.0
    } else {
        let top = (slot.height() - 24.0) / 2.0;
        let row = band(slot, top, 18.0);
        context.draw_text(
            &label,
            TextStyle::Label,
            label_beside_value(row),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        context.draw_text(
            &value,
            TextStyle::BarValue,
            row,
            palette.text_primary,
            TextAlignment::Trailing,
        )?;
        row.bottom + 2.0
    };
    draw_segments(context, slot.left, segments_top, reading, look)
}

/// "NET" over the received and sent lines, 12 each; one row drops the label.
pub(super) fn draw_network_slot(
    context: &mut RenderContext<'_>,
    slot: LogicalRect,
    rates: &[String; 2],
    stacked: bool,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let palette = look.palette;
    let catalog = look.catalog;
    let lines = network_lines(rates, catalog);
    let mut top = if stacked {
        let top = (slot.height() - CONSOLE_STACK_HEIGHT) / 2.0;
        context.draw_text(
            catalog.text(NETWORK_LABEL),
            TextStyle::Label,
            band(slot, top, 12.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        top + 12.0
    } else {
        (slot.height() - 24.0) / 2.0
    };
    for line in &lines {
        context.draw_text(
            line,
            TextStyle::Readout,
            band(slot, top, 12.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        top += 12.0;
    }
    Ok(())
}
