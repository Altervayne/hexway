//! The title bar Hexway draws in place of Windows' caption: Back at its far
//! left, the logo and the window's name, Undo and Redo naming the step each
//! would walk, the three caption buttons drawn in device pixels, and a
//! hairline along its foot. Close turns the critical colour under the
//! pointer, as every Windows close does. An inactive window dims its words
//! and glyphs. Where its parts sit is handed to the window for its hit test.

// -- Crate Imports --
use super::geometry::TITLE_HEIGHT;
use super::pages::Page;
use super::{CaptionLayout, SettingsView};
use super::copy;
use super::header_draw::BACK_CELL_WIDTH;
use super::outcome::CaptionCommand;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{CaptionButtonState, CaptionGlyph, draw_caption_button};
use crate::ui::copy::{HEXWAY_SETTINGS, Phrase};
use crate::ui::glyphs::{draw_caption_logo, glyph_edit};

/// How wide an Undo or Redo label may run.
const ACTION_WIDEST: f32 = 280.0;

impl SettingsView {
    /// Where the caption's parts sit.
    pub fn caption_layout(&self) -> CaptionLayout {
        if self.is_colour_history() || self.is_converter() || self.is_modules_history() || self.is_update_window() {
            return self.fixed_caption_layout();
        }
        let regions = self.regions();
        let controls = self
            .hits
            .iter()
            .filter(|(_, target)| matches!(target, Target::Back | Target::Undo | Target::Redo))
            .map(|(bounds, _)| *bounds)
            .collect();
        CaptionLayout {
            height: TITLE_HEIGHT,
            buttons: regions.caption_cells(),
            controls,
        }
    }

    /// Draw the title bar in `bounds`, recording its controls' places.
    pub(in crate::ui) fn draw_title_bar(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        // The editor window has no Back: there is nothing to go back to.
        let record = self.page == Page::Record;
        let lead = if record { 0.0 } else { BACK_CELL_WIDTH };
        if !record {
            self.draw_back_cell(context, palette)?;
        }
        let center_y = (bounds.top + bounds.bottom) / 2.0;
        draw_caption_logo(
            context,
            LogicalPoint {
                x: lead + 20.0,
                y: center_y,
            },
            &palette.logo,
        )?;
        let ink = if self.active {
            palette.text_secondary
        } else {
            palette.text_tertiary
        };
        let title = match record {
            true => self.window_title(),
            false => self.catalog.text(HEXWAY_SETTINGS).to_owned(),
        };
        let title_width = context
            .measure_text(&title, TextStyle::Caption)
            .width
            .ceil()
            .min(bounds.width() / 2.0);
        let title_box = LogicalRect {
            left: lead + 42.0,
            right: lead + 42.0 + title_width,
            ..bounds
        };
        context.draw_text(
            &title,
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
    pub(in crate::ui) fn draw_caption_button(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: LogicalRect,
        command: CaptionCommand,
    ) -> Result<(), RenderError> {
        let target = Target::Caption(command);
        let glyph = match command {
            CaptionCommand::Minimize => CaptionGlyph::Minimize,
            CaptionCommand::Maximize => CaptionGlyph::Maximize { maximized: self.maximized },
            CaptionCommand::Close => CaptionGlyph::Close,
        };
        let state = CaptionButtonState {
            hovered: self.hover == Some(target),
            pressed: self.pressed == Some(target),
            active: self.active,
        };
        draw_caption_button(context, palette, cell, glyph, state)
    }
}
