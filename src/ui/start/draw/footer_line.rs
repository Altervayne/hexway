//! The footer line: for five seconds after a structural change it takes the
//! place of the person and the page indicator, saying what changed, with an
//! Undo chip, or a Redo chip when what changed was an undo.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::{Start, Target};

/// The line ends short of the settings and power buttons.
const BUTTONS_WIDTH: f32 = 96.0;

impl Start {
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
        let undo_label = if line.offers_redo { "Redo" } else { "Undo" };
        let undo_width = (context
            .measure_text(undo_label, TextStyle::CaptionStrong)
            .width
            + 16.0)
            .ceil();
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
