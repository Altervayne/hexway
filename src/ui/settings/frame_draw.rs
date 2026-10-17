//! The title bar Hexway draws in place of Windows' caption: Back at its far
//! left, the mark and the window's name, Undo and Redo naming the step each
//! would walk, the three caption buttons drawn in device pixels, and a
//! hairline along its foot. Close turns the critical colour under the
//! pointer, as every Windows close does. An inactive window dims its words
//! and glyphs.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::header_draw::BACK_CELL_WIDTH;
use super::outcome::CaptionCommand;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, GlyphFinish, GlyphStep, LogicalPoint, LogicalRect,
    RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::copy::{HEXWAY_SETTINGS, Phrase};
use crate::ui::glyphs::{MarkLook, draw_mark, glyph_edit};

/// How wide an Undo or Redo label may run.
const ACTION_WIDEST: f32 = 280.0;

impl SettingsView {
    /// Draw the title bar in `bounds`, recording its controls' places.
    pub(in crate::ui) fn draw_title_bar(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        self.draw_back_cell(context, palette)?;
        let center_y = (bounds.top + bounds.bottom) / 2.0;
        draw_mark(
            context,
            LogicalPoint {
                x: BACK_CELL_WIDTH + 20.0,
                y: center_y,
            },
            MarkLook::Rest,
            palette,
        )?;
        let ink = if self.active {
            palette.text_secondary
        } else {
            palette.text_tertiary
        };
        let title = self.catalog.text(HEXWAY_SETTINGS);
        let title_width = context.measure_text(title, TextStyle::Caption).width.ceil();
        let title_box = LogicalRect {
            left: BACK_CELL_WIDTH + 42.0,
            right: BACK_CELL_WIDTH + 42.0 + title_width,
            ..bounds
        };
        context.draw_text(
            title,
            TextStyle::Caption,
            title_box,
            ink,
            TextAlignment::Leading,
        )?;
        let cells = self.regions().caption_cells();
        let mut left = title_box.right + 24.0;
        let compact = bounds.width() < 840.0;
        let actions = [
            (
                Target::Undo,
                self.model.undo_label.clone(),
                copy::UNDO_STEP,
                &glyph_edit::UNDO,
            ),
            (
                Target::Redo,
                self.model.redo_label.clone(),
                copy::REDO_STEP,
                &glyph_edit::REDO,
            ),
        ];
        for (target, step, template, glyph) in actions {
            let Some(step) = step else {
                continue;
            };
            let text = Phrase::new(template)
                .with_phrase("step", step)
                .render(self.catalog);
            let text_width = if compact {
                0.0
            } else {
                context
                    .measure_text(&text, TextStyle::Caption)
                    .width
                    .ceil()
                    .min(ACTION_WIDEST)
            };
            let width = 6.0 + 12.0 + if compact { 6.0 } else { 4.0 + text_width + 6.0 };
            let action = LogicalRect {
                left,
                top: center_y - 10.0,
                right: left + width,
                bottom: center_y + 10.0,
            };
            if action.right > cells[0].left - 8.0 {
                break;
            }
            let hovered = self.hover == Some(target) || self.pressed == Some(target);
            if hovered {
                let plate = Shape::RoundedRect {
                    bounds: action,
                    radius: 4.0,
                };
                context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
            }
            let glyph_box = LogicalRect {
                left: action.left + 6.0,
                top: center_y - 6.0,
                right: action.left + 18.0,
                bottom: center_y + 6.0,
            };
            let action_ink = if hovered { palette.text_primary } else { ink };
            context.stroke_glyph(glyph, glyph_box, action_ink, GlyphFinish::Round)?;
            if !compact {
                let text_box = LogicalRect {
                    left: glyph_box.right + 4.0,
                    right: action.right - 6.0,
                    ..action
                };
                context.draw_text(
                    &text,
                    TextStyle::Caption,
                    text_box,
                    action_ink,
                    TextAlignment::Leading,
                )?;
            }
            self.hits.push((action, target));
            left = action.right + 8.0;
        }
        let commands = [
            CaptionCommand::Minimize,
            CaptionCommand::Maximize,
            CaptionCommand::Close,
        ];
        for (cell, command) in cells.into_iter().zip(commands) {
            self.draw_caption_button(context, palette, cell, command)?;
            self.hits.push((cell, Target::Caption(command)));
        }
        // The foot's hairline, in the colour the rail's edge takes.
        let scale = context.dpi_scale();
        let foot = LogicalRect {
            top: scale.snap(bounds.bottom) - scale.device_pixel(),
            bottom: scale.snap(bounds.bottom),
            ..bounds
        };
        context.fill_rect(foot, self.divider_ink(palette))
    }

    /// One caption button: its plate under the pointer, and its glyph.
    fn draw_caption_button(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: LogicalRect,
        command: CaptionCommand,
    ) -> Result<(), RenderError> {
        let target = Target::Caption(command);
        let hovered = self.hover == Some(target);
        let pressed = self.pressed == Some(target);
        let close = command == CaptionCommand::Close;
        let plate = match (close, pressed, hovered) {
            (true, true, _) => Some(palette.status_critical.with_alpha(0.8)),
            (true, false, true) => Some(palette.status_critical),
            (false, true, _) => Some(palette.surface_pressed),
            (false, false, true) => Some(palette.surface_control),
            _ => None,
        };
        if let Some(plate) = plate {
            context.fill_rect(cell, plate)?;
        }
        let ink = if close && (hovered || pressed) {
            palette.text_primary
        } else if self.active {
            palette.text_secondary
        } else {
            palette.text_tertiary
        };
        let scale = context.dpi_scale();
        let pixel = scale.device_pixel();
        let center_x = scale.snap((cell.left + cell.right) / 2.0);
        let center_y = scale.snap((cell.top + cell.bottom) / 2.0);
        let glyph = LogicalRect {
            left: center_x - 5.0,
            top: center_y - 5.0,
            right: center_x + 5.0,
            bottom: center_y + 5.0,
        };
        match command {
            CaptionCommand::Minimize => context.fill_rect(
                LogicalRect {
                    top: center_y,
                    bottom: center_y + pixel,
                    ..glyph
                },
                ink,
            ),
            CaptionCommand::Maximize if self.maximized => {
                let front = LogicalRect {
                    left: glyph.left,
                    top: glyph.top + 2.0,
                    right: glyph.right - 2.0,
                    bottom: glyph.bottom,
                };
                context.outline_shape(&Shape::Rect(front), ink)?;
                let back_top = LogicalRect {
                    left: glyph.left + 2.0,
                    top: glyph.top,
                    right: glyph.right,
                    bottom: glyph.top + pixel,
                };
                context.fill_rect(back_top, ink)?;
                let back_side = LogicalRect {
                    left: glyph.right - pixel,
                    top: glyph.top,
                    right: glyph.right,
                    bottom: glyph.bottom - 2.0,
                };
                context.fill_rect(back_side, ink)
            }
            CaptionCommand::Maximize => context.outline_shape(&Shape::Rect(glyph), ink),
            CaptionCommand::Close => context.stroke_glyph_at(
                &glyph_edit::CLOSE,
                box_spanning(&glyph_edit::CLOSE, glyph),
                ink,
                GlyphFinish::Square,
                pixel,
            ),
        }
    }
}

/// The box to draw `glyph` in so its strokes span exactly `square`, as the
/// other caption glyphs do: the drawing covers only part of its canvas.
fn box_spanning(glyph: &Glyph, square: LogicalRect) -> LogicalRect {
    let (low, high) = glyph
        .steps
        .iter()
        .filter_map(|step| match *step {
            GlyphStep::Move(x, y) | GlyphStep::Line(x, y) => Some((x, y)),
            _ => None,
        })
        .fold((glyph.canvas, 0.0_f32), |(low, high), (x, y)| {
            (low.min(x).min(y), high.max(x).max(y))
        });
    if high <= low {
        return square;
    }
    let unit = square.width() / (high - low);
    let left = square.left - low * unit;
    let top = square.top - low * unit;
    LogicalRect {
        left,
        top,
        right: left + glyph.canvas * unit,
        bottom: top + glyph.canvas * unit,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::box_spanning;
    use crate::render::LogicalRect;
    use crate::ui::glyphs::glyph_edit;

    #[test]
    fn the_close_cross_spans_the_same_square_as_its_neighbours() {
        let square = LogicalRect {
            left: 100.0,
            top: 40.0,
            right: 110.0,
            bottom: 50.0,
        };
        let drawn = box_spanning(&glyph_edit::CLOSE, square);
        assert_eq!(
            drawn,
            LogicalRect {
                left: 95.0,
                top: 35.0,
                right: 115.0,
                bottom: 55.0,
            },
            "the cross's 5 to 15 on its 20 canvas lands on the 10 DIP square"
        );
    }
}
