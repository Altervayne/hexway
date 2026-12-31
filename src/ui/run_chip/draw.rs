//! Drawing the chip into its window: the raised plate with its elevation in
//! the margin, its frame strong while its menu is open, then, running, the
//! routine's sequence glyph, its name, the step, the station strip, "2/5"
//! and Stop; paused, the critical pip, the notice, Retry, Skip, Stop and the
//! seconds left; ended, the line, Undo when the line offers it, and close.
//! Where each part stands follows the layout the window was sized by.

// -- Crate Imports --
use super::buttons::{inset, row};
use super::chip::{BUTTON_PADDING, GAP, MARGIN, PAUSE_BUTTONS, RunChip, SWATCH, offer_label};
use super::layout::RUNNING_LEFT;
use super::marks::{draw_critical_pip, draw_stations};
use super::{LineOffer, RunChipAction, WordedMode};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{CHIP_HEIGHT, CHIP_TEXT_LINE, ChipFlow};
use crate::ui::copy::seconds_text;
use crate::ui::glyphs::glyph_set;

/// The station strip's width on the chip.
const STRIP_WIDTH: f32 = 64.0;

impl RunChip {
    /// Draw the chip filling a window `size` DIPs wide.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        self.hits.clear();
        let Some(view) = self.view.clone() else {
            return Ok(());
        };
        let catalog = self.catalog();
        let style = self.style.unwrap_or(BarStyle::Premium);
        let size = context.bar_size();
        let widest = Some(self.widest.get()).filter(|widest| *widest > 0.0).unwrap_or(size.width - MARGIN * 2.0);
        let layout = self.layout(&|text, style| context.measure_text(text, style).width, widest);
        let chip = LogicalRect {
            left: MARGIN,
            top: MARGIN,
            right: size.width - MARGIN,
            bottom: MARGIN + layout.height,
        };
        self.plate = chip;
        let plate = match style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: chip,
                radius: 8.0,
            },
            BarStyle::Console => Shape::Chamfer {
                bounds: chip,
                cut: 4.0,
            },
        };
        context.draw_shadow(
            &[plate],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        let frame = if view.pulsing {
            palette.accent
        } else if self.held {
            palette.stroke_strong
        } else {
            palette.stroke_subtle
        };
        context.outline_shape(&plate, frame)?;
        // A step under way keeps its top row, words that wrap going under it.
        let center = chip.top + CHIP_HEIGHT / 2.0;
        match &view.mode {
            WordedMode::Running { line } => {
                let finish = self.finish();
                let tile = LogicalRect {
                    left: chip.left + 12.0,
                    top: center - 8.0,
                    right: chip.left + 28.0,
                    bottom: center + 8.0,
                };
                context.fill_shape(
                    &Shape::RoundedRect {
                        bounds: tile,
                        radius: 4.0,
                    },
                    Fill::Solid(palette.surface_control),
                )?;
                let glyph = inset(tile, 2.0);
                context.stroke_glyph(
                    &glyph_set::SEQUENCE,
                    glyph,
                    palette.text_secondary,
                    finish,
                )?;
                let right = self.button(context, palette, chip.right - 4.0, center, None)?;
                let count = format!("{}/{}", view.step, view.stations.len());
                let count_width = context
                    .measure_text(&count, TextStyle::Caption)
                    .width
                    .ceil();
                let count_left = right - GAP - count_width;
                context.draw_text(
                    &count,
                    TextStyle::Caption,
                    row(count_left, right - GAP, center),
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
                let strip_left = count_left - GAP - STRIP_WIDTH;
                draw_stations(
                    context,
                    palette,
                    &view.stations,
                    strip_left,
                    STRIP_WIDTH,
                    center,
                )?;
                let name_left = chip.left + 36.0;
                let name_width = context
                    .measure_text(&view.name, TextStyle::BodyStrong)
                    .width
                    .ceil()
                    .min(104.0);
                context.draw_text(
                    &view.name,
                    TextStyle::BodyStrong,
                    row(name_left, name_left + name_width, center),
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
                match &layout.flow {
                    None => context.draw_text(
                        line,
                        TextStyle::Caption,
                        row(name_left + name_width + GAP, strip_left - GAP, center),
                        palette.text_secondary,
                        TextAlignment::Leading,
                    )?,
                    Some(flow) => {
                        for (index, (_, words)) in flow.lines.iter().enumerate() {
                            let top = chip.top + CHIP_HEIGHT - 4.0 + index as f32 * CHIP_TEXT_LINE;
                            let bounds = LogicalRect { left: chip.left + RUNNING_LEFT, top, right: chip.right - GAP, bottom: top + CHIP_TEXT_LINE };
                            context.draw_text(words, TextStyle::Caption, bounds, palette.text_secondary, TextAlignment::Leading)?;
                        }
                    }
                }
            }
            WordedMode::Paused { seconds_left, .. } => {
                let Some(flow) = &layout.flow else {
                    return Ok(());
                };
                draw_critical_pip(context, palette, chip.left + 12.0, flow.text_center(chip.top))?;
                let center = flow.button_center(chip.top);
                let seconds = seconds_text(seconds_left.saturating_mul(1000), catalog);
                let seconds_width = context
                    .measure_text(&seconds, TextStyle::Caption)
                    .width
                    .ceil();
                let seconds_left_edge = chip.right - 12.0 - seconds_width;
                context.draw_text(
                    &seconds,
                    TextStyle::Caption,
                    row(seconds_left_edge, chip.right - 12.0, center),
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
                let mut right = seconds_left_edge - GAP;
                for (label, action) in PAUSE_BUTTONS.iter().rev() {
                    let label = catalog.text(*label);
                    let width = context.measure_text(label, TextStyle::Caption).width.ceil()
                        + BUTTON_PADDING * 2.0;
                    let bounds = LogicalRect {
                        left: right - width,
                        top: center - 12.0,
                        right,
                        bottom: center + 12.0,
                    };
                    self.text_button(context, palette, bounds, label, *action)?;
                    right = bounds.left - GAP;
                }
                draw_words(context, palette, flow, chip, (chip.left + 30.0, right))?;
            }
            WordedMode::Ended { failed, offer, swatch, .. } => {
                let Some(flow) = &layout.flow else {
                    return Ok(());
                };
                let (words_center, center) = (flow.text_center(chip.top), flow.button_center(chip.top));
                let mut left = chip.left + 12.0;
                if *failed {
                    draw_critical_pip(context, palette, left, words_center)?;
                    left += 10.0 + GAP;
                }
                if let Some((red, green, blue)) = *swatch {
                    let bounds = LogicalRect { left, top: words_center - SWATCH / 2.0, right: left + SWATCH, bottom: words_center + SWATCH / 2.0 };
                    let shape = match style {
                        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 3.0 },
                        BarStyle::Console => Shape::Rect(bounds),
                    };
                    context.fill_shape(&shape, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
                    context.outline_shape(&shape, palette.stroke_strong)?;
                    left += SWATCH + GAP;
                }
                let mut right = if offer.is_none_or(LineOffer::closable) {
                    self.button(context, palette, chip.right - 4.0, center, Some(RunChipAction::Close))?
                } else {
                    chip.right - 4.0
                };
                if let Some(offer) = *offer {
                    let label = catalog.text(offer_label(offer));
                    let width = context
                        .measure_text(label, TextStyle::Caption)
                        .width
                        .ceil()
                        + BUTTON_PADDING * 2.0;
                    let bounds = LogicalRect {
                        left: right - GAP - width,
                        top: center - 12.0,
                        right: right - GAP,
                        bottom: center + 12.0,
                    };
                    self.text_button(context, palette, bounds, label, offer.action())?;
                    right = bounds.left;
                }
                draw_words(context, palette, flow, chip, (left, right - GAP))?;
            }
        }
        Ok(())
    }
}

/// The words of a pause or an end line from `left` to `right`, or across the
/// chip when its buttons stand under them: a note is the second paragraph, in
/// the quieter ink.
fn draw_words(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    flow: &ChipFlow,
    chip: LogicalRect,
    (left, right): (f32, f32),
) -> Result<(), RenderError> {
    let right = if flow.stacked { chip.right - GAP } else { right };
    for (index, (paragraph, words)) in flow.lines.iter().enumerate() {
        let top = flow.line_top(chip.top, index);
        let bounds = LogicalRect { left, top, right, bottom: top + CHIP_TEXT_LINE };
        let ink = if *paragraph == 0 { palette.text_primary } else { palette.text_secondary };
        context.draw_text(words, TextStyle::Caption, bounds, ink, TextAlignment::Leading)?;
    }
    Ok(())
}
