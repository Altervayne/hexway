//! The smaller parts of Results: the inline confirm under a row, the empty
//! state, and the footer of key hints with the result count.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::panel_shape::fill_panel_part;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::draw_keycap;
use crate::ui::copy::{KEY_ENTER, KEY_ESCAPE, KEY_UP_DOWN};
use crate::ui::start::catalog::ResultLine;
use crate::ui::start::geometry::{SIDE_INSET, StartGeometry};
use crate::ui::start::start_copy::{
    CONFIRM_NO, CONFIRM_YES, KEY_CLOSE, KEY_OPEN, KEY_SELECT, NO_MATCHES, NO_MATCHES_HINT,
    RESULT_COUNT,
};
use crate::ui::start::{Start, Target};

const BUTTON_HEIGHT: f32 = 28.0;
const BUTTON_PADDING: f32 = 8.0;

impl Start {
    /// The confirm under `row`: the question, then the destructive button and
    /// Cancel, dimmed until they arm.
    pub(super) fn draw_confirm(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        hits: &mut Vec<(LogicalRect, Target)>,
    ) -> Result<(), RenderError> {
        let Some(confirm) = &self.confirm else {
            return Ok(());
        };
        let armed = confirm.is_armed(Instant::now());
        let dim = |color: crate::render::Color| {
            if armed {
                color
            } else {
                color.with_alpha(color.alpha * 0.5)
            }
        };
        let top = row.top + 46.0;
        let question_width = context
            .measure_text(&confirm.question, TextStyle::CaptionStrong)
            .width;
        let question = LogicalRect {
            left: row.left + 56.0,
            top,
            right: row.left + 57.0 + question_width,
            bottom: top + BUTTON_HEIGHT,
        };
        context.draw_text(
            &confirm.question,
            TextStyle::CaptionStrong,
            question,
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        let accept_text = self.catalog.fill(CONFIRM_YES, [&confirm.verb]);
        let accept_width = (context.measure_text(&accept_text, TextStyle::Caption).width
            + BUTTON_PADDING * 2.0)
            .ceil();
        let accept = LogicalRect {
            left: question.right + 12.0,
            top,
            right: question.right + 12.0 + accept_width,
            bottom: top + BUTTON_HEIGHT,
        };
        context.outline_shape(&self.plate_shape(accept, 6.0), dim(palette.status_critical))?;
        context.draw_text(
            &accept_text,
            TextStyle::Caption,
            accept,
            dim(palette.status_critical),
            TextAlignment::Center,
        )?;
        let cancel_text = self.text(CONFIRM_NO);
        let cancel_width = (context.measure_text(cancel_text, TextStyle::Caption).width
            + BUTTON_PADDING * 2.0)
            .ceil();
        let cancel = LogicalRect {
            left: accept.right + 8.0,
            right: accept.right + 8.0 + cancel_width,
            ..accept
        };
        context.fill_shape(
            &self.plate_shape(cancel, 6.0),
            Fill::Solid(palette.surface_control),
        )?;
        context.draw_text(
            cancel_text,
            TextStyle::Caption,
            cancel,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        hits.push((accept, Target::ConfirmYes));
        hits.push((cancel, Target::ConfirmNo));
        Ok(())
    }

    /// Nothing matched: a hexagon outline and two lines, centred.
    pub(super) fn draw_no_matches(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        viewport: LogicalRect,
    ) -> Result<(), RenderError> {
        let center_x = (viewport.left + viewport.right) / 2.0;
        let top = viewport.top + 140.0;
        let hexagon = Shape::Hexagon {
            bounds: LogicalRect {
                left: center_x - 16.0,
                top,
                right: center_x + 16.0,
                bottom: top + 28.0,
            },
            point_depth: 8.0,
            axis: ShapeAxis::Horizontal,
        };
        context.outline_shape(&hexagon, palette.stroke_strong)?;
        let first = LogicalRect {
            left: viewport.left + SIDE_INSET,
            top: top + 40.0,
            right: viewport.right - SIDE_INSET,
            bottom: top + 60.0,
        };
        let text = self.catalog.fill(NO_MATCHES, [self.query.text()]);
        context.draw_text(
            &text,
            TextStyle::Body,
            first,
            palette.text_secondary,
            TextAlignment::Center,
        )?;
        let second = LogicalRect {
            top: first.bottom + 4.0,
            bottom: first.bottom + 20.0,
            ..first
        };
        context.draw_text(
            self.text(NO_MATCHES_HINT),
            TextStyle::Caption,
            second,
            palette.text_tertiary,
            TextAlignment::Center,
        )
    }

    /// The key hints and the count.
    pub(super) fn draw_results_footer(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let footer = geometry.footer;
        fill_panel_part(
            context,
            self.style,
            self.flush_edge,
            geometry.panel,
            footer,
            palette.surface_base,
        )?;
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                bottom: footer.top + pixel,
                ..footer
            },
            palette.stroke_subtle,
        )?;
        let middle = (footer.top + footer.bottom) / 2.0;
        let mut left = SIDE_INSET;
        for (key, meaning) in [
            (KEY_UP_DOWN, KEY_SELECT),
            (KEY_ENTER, KEY_OPEN),
            (KEY_ESCAPE, KEY_CLOSE),
        ] {
            let keycap = draw_keycap(
                context,
                palette,
                self.style,
                self.text(key),
                left,
                middle,
                false,
            )?;
            let word = self.styled(self.text(meaning));
            let width = context.measure_text(&word, TextStyle::Label).width;
            let bounds = LogicalRect {
                left: keycap.right + 8.0,
                top: footer.top,
                right: keycap.right + 9.0 + width,
                bottom: footer.bottom,
            };
            context.draw_text(
                &word,
                TextStyle::Label,
                bounds,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
            left = bounds.right + 16.0;
        }
        let count = self
            .lines
            .iter()
            .filter(|line| matches!(line, ResultLine::Entry(_) | ResultLine::Answer(_)))
            .count();
        let text = self.styled(&self.catalog.count(RESULT_COUNT, count, []));
        // The count starts after the hints, so a longer language never puts
        // the two together.
        let bounds = LogicalRect {
            left: left.max(footer.right / 2.0),
            top: footer.top,
            right: footer.right - SIDE_INSET,
            bottom: footer.bottom,
        };
        context.draw_text(
            &text,
            TextStyle::Caption,
            bounds,
            palette.text_tertiary,
            TextAlignment::Trailing,
        )
    }
}
