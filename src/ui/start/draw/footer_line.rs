//! The footer line: for five seconds after a structural change it takes the
//! place of the person and the page indicator, saying what changed, with an
//! Undo chip, or a Redo chip when what changed was an undo. While a save has
//! failed, it says so in a whole sentence there, wrapped, since edit mode's
//! toolbar has room only for the word.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::wrap;
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::start_copy::{NOT_SAVED_LINE, REDO, UNDO};
use crate::ui::start::{Start, Target};

/// The line ends short of the settings and power buttons.
const BUTTONS_WIDTH: f32 = 96.0;

impl Start {
    /// Why Start's edits are not saved, in the footer, in at most two lines.
    pub(super) fn draw_save_failure(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let text_box = LogicalRect {
            left: footer.left + SIDE_INSET,
            right: footer.right - SIDE_INSET - BUTTONS_WIDTH,
            ..footer
        };
        let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let mut lines = wrap(&caption, self.text(NOT_SAVED_LINE), text_box.width());
        lines.truncate(2);
        let middle = (footer.top + footer.bottom) / 2.0;
        let top = middle - lines.len() as f32 * 8.0;
        for (index, line) in lines.iter().enumerate() {
            let line_box = LogicalRect {
                top: top + index as f32 * 16.0,
                bottom: top + index as f32 * 16.0 + 16.0,
                ..text_box
            };
            context.draw_text(
                line,
                TextStyle::Caption,
                line_box,
                palette.status_critical,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }

    pub(super) fn draw_footer_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(line) = self.arrange.footer.clone() else {
            return Ok(());
        };
        let middle = (footer.top + footer.bottom) / 2.0;
        let undo_label = self.text(if line.offers_redo { REDO } else { UNDO });
        let undo_width = if line.offers_step {
            (context
                .measure_text(undo_label, TextStyle::CaptionStrong)
                .width
                + 16.0)
                .ceil()
        } else {
            0.0
        };
        let right = footer.right - SIDE_INSET - BUTTONS_WIDTH;
        let text_box = LogicalRect {
            left: footer.left + SIDE_INSET,
            right: right - undo_width - 8.0,
            ..footer
        };
        let text_width = context
            .measure_text(&line.text, TextStyle::Caption)
            .width
            .min(text_box.width());
        context.draw_text(
            &line.text,
            TextStyle::Caption,
            text_box,
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        if !line.offers_step {
            return Ok(());
        }
        let chip_left = text_box.left + text_width + 8.0;
        let chip = LogicalRect {
            left: chip_left,
            top: middle - 12.0,
            right: chip_left + undo_width,
            bottom: middle + 12.0,
        };
        let fill = if self.pressed == Some(Target::FooterChip) {
            palette.plate_pressed
        } else {
            palette.surface_control
        };
        context.fill_shape(&self.plate_shape(chip, 6.0), Fill::Solid(fill))?;
        context.draw_text(
            undo_label,
            TextStyle::CaptionStrong,
            chip,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        self.hits.push((chip, Target::FooterChip));
        Ok(())
    }
}
