//! Drawing the chip into its window: the raised plate with its elevation in
//! the margin, then, running, the routine's sequence glyph, its name, the
//! step, the station strip, "2/5" and Stop; paused, the critical pip, the
//! notice, Retry, Skip, Stop and the seconds left; ended, the line and close.

// -- Crate Imports --
use super::chip::{BUTTON_PADDING, CLOSE_SIDE, GAP, HEIGHT, MARGIN, PAUSE_BUTTONS, RunChip};
use super::marks::{draw_critical_pip, draw_stations};
use super::{RunChipAction, RunChipMode};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow,
    Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{glyph_edit, glyph_set};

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
        let style = self.style.unwrap_or(BarStyle::Premium);
        let size = context.bar_size();
        let chip = LogicalRect {
            left: MARGIN,
            top: MARGIN,
            right: size.width - MARGIN,
            bottom: MARGIN + HEIGHT,
        };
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
        } else {
            palette.stroke_subtle
        };
        context.outline_shape(&plate, frame)?;
        let center = chip.top + HEIGHT / 2.0;
        match &view.mode {
            RunChipMode::Running { line } => {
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
                context.draw_text(
                    line,
                    TextStyle::Caption,
                    row(name_left + name_width + GAP, strip_left - GAP, center),
                    palette.text_secondary,
                    TextAlignment::Leading,
                )?;
            }
            RunChipMode::Paused {
                notice,
                seconds_left,
            } => {
                draw_critical_pip(context, palette, chip.left + 12.0, center)?;
                let seconds = format!("{seconds_left} s");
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
                context.draw_text(
                    notice,
                    TextStyle::Caption,
                    row(chip.left + 30.0, right, center),
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
            }
            RunChipMode::Ended { line, failed } => {
                let mut left = chip.left + 12.0;
                if *failed {
                    draw_critical_pip(context, palette, left, center)?;
                    left += 10.0 + GAP;
                }
                let right = self.button(
                    context,
                    palette,
                    chip.right - 4.0,
                    center,
                    Some(RunChipAction::Close),
                )?;
                context.draw_text(
                    line,
                    TextStyle::Caption,
                    row(left, right - GAP, center),
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
            }
        }
        Ok(())
    }

    /// The close-glyph button ending at `right`: Stop, or `action`. Returns
    /// its left edge.
    fn button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        right: f32,
        center: f32,
        action: Option<RunChipAction>,
    ) -> Result<f32, RenderError> {
        let action = action.unwrap_or(RunChipAction::Stop);
        let bounds = LogicalRect {
            left: right - CLOSE_SIDE,
            top: center - CLOSE_SIDE / 2.0,
            right,
            bottom: center + CLOSE_SIDE / 2.0,
        };
        if self.hover == Some(action) || self.pressed == Some(action) {
            let fill = if self.pressed == Some(action) {
                palette.surface_pressed
            } else {
                palette.surface_control
            };
            context.fill_shape(
                &Shape::RoundedRect {
                    bounds,
                    radius: 6.0,
                },
                Fill::Solid(fill),
            )?;
        }
        let glyph = inset(bounds, 7.0);
        context.stroke_glyph(
            &glyph_edit::CLOSE,
            glyph,
            palette.text_secondary,
            self.finish(),
        )?;
        self.hits.push((bounds, action));
        Ok(bounds.left)
    }

    fn text_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        action: RunChipAction,
    ) -> Result<(), RenderError> {
        let fill = if self.pressed == Some(action) {
            palette.surface_pressed
        } else if self.hover == Some(action) {
            palette.plate_hover
        } else {
            palette.surface_control
        };
        context.fill_shape(
            &Shape::RoundedRect {
                bounds,
                radius: 6.0,
            },
            Fill::Solid(fill),
        )?;
        context.draw_text(
            label,
            TextStyle::Caption,
            bounds,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        self.hits.push((bounds, action));
        Ok(())
    }

    fn finish(&self) -> GlyphFinish {
        match self.style {
            Some(BarStyle::Console) => GlyphFinish::Square,
            _ => GlyphFinish::Round,
        }
    }
}

/// A one-line text box from `left` to `right`, centred on `center`.
fn row(left: f32, right: f32, center: f32) -> LogicalRect {
    LogicalRect {
        left,
        top: center - 10.0,
        right: right.max(left),
        bottom: center + 10.0,
    }
}

fn inset(bounds: LogicalRect, amount: f32) -> LogicalRect {
    LogicalRect {
        left: bounds.left + amount,
        top: bounds.top + amount,
        right: bounds.right - amount,
        bottom: bounds.bottom - amount,
    }
}
