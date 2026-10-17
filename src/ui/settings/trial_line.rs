//! The status line while the Windows taskbar's trial runs, on every page:
//! the question with its countdown and Keep. Something said in the last
//! moments takes the line's words, with its Undo, while the countdown
//! shrinks to its seconds beside Keep, so neither hides the other.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, button_width, draw_button, draw_focus_ring};

impl SettingsView {
    /// Draw the trial's line in `bounds`, `seconds` left, with the words just
    /// said and whether they offer an Undo, when there are some.
    pub(in crate::ui) fn draw_trial_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (seconds, updated): (u32, bool),
        said: Option<(String, bool)>,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        let rule = LogicalRect {
            bottom: bounds.top + context.dpi_scale().device_pixel(),
            ..bounds
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let keep = self.status_button(context, palette, (bounds, bounds.right - 32.0), copy::KEEP_BUTTON, Target::TrialKeep)?;
        let mut right = keep.left - 12.0;
        let words = match said {
            Some((words, undo)) => {
                let left_seconds = self.catalog.fill(copy::SECONDS, [&seconds.to_string()]);
                let width = context.measure_text(&left_seconds, TextStyle::Caption).width.ceil();
                let countdown = LogicalRect { left: right - width, right, ..bounds };
                context.draw_text(&left_seconds, TextStyle::Caption, countdown, palette.text_primary, TextAlignment::Leading)?;
                right = countdown.left - 12.0;
                if undo {
                    let button = self.status_button(context, palette, (bounds, right), copy::UNDO, Target::StatusAction)?;
                    right = button.left - 8.0;
                }
                words
            }
            None => {
                let key = if updated { copy::REPLACE_UPDATE_TRIAL } else { copy::REPLACE_TRIAL };
                self.catalog.fill(key, [&seconds.to_string()])
            }
        };
        let left = bounds.left + 32.0;
        let line = LogicalRect {
            left,
            right: right.max(left),
            ..bounds
        };
        context.draw_text(&words, TextStyle::Caption, line, palette.text_secondary, TextAlignment::Leading)
    }

    /// A small button on the status line ending at `right`: Keep in the
    /// accent, any other plain.
    fn status_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (bounds, right): (LogicalRect, f32),
        word: crate::locale::TextKey,
        target: Target,
    ) -> Result<LogicalRect, RenderError> {
        let label = self.catalog.text(word);
        let button = LogicalRect {
            left: right - button_width(context, label, true),
            top: bounds.top + 8.0,
            right,
            bottom: bounds.bottom - 8.0,
        };
        let state = ButtonState {
            hovered: self.hover == Some(target),
            pressed: self.pressed == Some(target),
            small: true,
            ..ButtonState::default()
        };
        let kind = if target == Target::TrialKeep { ButtonKind::Accent } else { ButtonKind::Plain };
        draw_button(context, palette, self.style, button, label, kind, state)?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, button, 4.0)?;
        }
        self.hits.push((button, target));
        Ok(button)
    }
}
