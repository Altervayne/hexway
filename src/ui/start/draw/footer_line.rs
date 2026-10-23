//! The page bar's line: for five seconds after a structural change it takes
//! the page indicator's place, saying what changed, with an Undo chip, or a
//! Redo chip when what changed was an undo, or a Show chip when it says
//! which page holds the tiles a short screen shows away from home, on a
//! second line rather than trimmed when one is too short. While two
//! tiles or more are picked in edit mode it says how many, with "Make a
//! group" in the chip's place. While a save has failed, it says so in a
//! whole sentence there, wrapped, since edit mode's toolbar has room only
//! for the word.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::wrap;
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::edit::FooterLine;
use crate::ui::start::start_copy::{MAKE_A_GROUP, NOT_SAVED_LINE, REDO, SHOW_PAGE, TILES_PICKED, UNDO};
use crate::ui::start::{Start, Target};

impl Start {
    /// Why Start's edits are not saved, in the page bar, in at most two
    /// lines.
    pub(super) fn draw_save_failure(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let text_box = LogicalRect {
            left: footer.left + SIDE_INSET,
            right: footer.right - SIDE_INSET,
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

    /// Whether the footer says how many tiles are picked, with "Make a
    /// group": in edit mode, from two picks.
    pub(in crate::ui::start) fn picks_shown(&self) -> bool {
        self.arrange.editing && self.arrange.selection.len() >= 2
    }

    pub(super) fn draw_footer_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let (line, chip_target) = match self.picks_shown() {
            true => {
                let count = self.arrange.selection.len();
                let line = FooterLine {
                    text: self.catalog.count(TILES_PICKED, count, []),
                    until: std::time::Instant::now(),
                    offers_redo: false,
                    offers_step: true,
                    shows_page: None,
                };
                (line, Target::MakeGroup)
            }
            false => match self.arrange.footer.clone() {
                Some(line) => (line, Target::FooterChip),
                None => return Ok(()),
            },
        };
        let middle = (footer.top + footer.bottom) / 2.0;
        let undo_label = match (chip_target, line.shows_page) {
            (Target::MakeGroup, _) => self.text(MAKE_A_GROUP),
            (_, Some(_)) => self.text(SHOW_PAGE),
            _ => self.text(if line.offers_redo { REDO } else { UNDO }),
        };
        let has_chip = line.offers_step || line.shows_page.is_some();
        let undo_width = if has_chip {
            (context
                .measure_text(undo_label, TextStyle::CaptionStrong)
                .width
                + 16.0)
                .ceil()
        } else {
            0.0
        };
        let right = footer.right - SIDE_INSET;
        let text_box = LogicalRect {
            left: footer.left + SIDE_INSET,
            right: right - undo_width - 8.0,
            ..footer
        };
        // A line too long for one row takes two, never trimmed.
        let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let mut lines = wrap(&caption, &line.text, text_box.width());
        lines.truncate(2);
        let text_width = lines.iter().map(|text| caption(text)).fold(0.0, f32::max).min(text_box.width());
        let top = middle - lines.len() as f32 * 8.0;
        for (index, text) in lines.iter().enumerate() {
            let line_box = LogicalRect {
                top: top + index as f32 * 16.0,
                bottom: top + index as f32 * 16.0 + 16.0,
                ..text_box
            };
            context.draw_text(text, TextStyle::Caption, line_box, palette.text_primary, TextAlignment::Leading)?;
        }
        if !has_chip {
            return Ok(());
        }
        let chip_left = text_box.left + text_width + 8.0;
        let chip = LogicalRect {
            left: chip_left,
            top: middle - 12.0,
            right: chip_left + undo_width,
            bottom: middle + 12.0,
        };
        let fill = if self.pressed == Some(chip_target) {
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
        if self.focus == Some(chip_target) {
            self.draw_focus(context, palette, chip, 6.0)?;
        }
        self.hits.push((chip, chip_target));
        Ok(())
    }
}
