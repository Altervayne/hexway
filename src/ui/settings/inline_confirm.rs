//! The inline confirm a few rows ask through: resetting a page or
//! everything, and quitting Hexway. It replaces the row's button with the
//! question and two buttons, the one that acts in the critical colour; it
//! accepts only an input that began after it armed. Quitting also says a
//! running routine stops.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width, wrap};
use crate::ui::copy::fill;

/// A line of the question, and the gap under it before the buttons.
const QUESTION_LINE: f32 = 20.0;
const BUTTONS_GAP: f32 = 8.0;

/// The height the open confirm on `id` takes, its question wrapped to
/// `width`.
pub(in crate::ui) fn confirm_height(
    model: &SettingsModel,
    id: RowId,
    width: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> f32 {
    let body = |text: &str| measure(text, TextStyle::Body);
    let lines = wrap(&body, &question_of(model, id).0, width).len();
    lines as f32 * QUESTION_LINE + BUTTONS_GAP + BUTTON_HEIGHT
}

/// The question the confirm on `id` asks, and the verb its button says.
pub(in crate::ui) fn question_of(model: &SettingsModel, id: RowId) -> (String, &'static str) {
    match id {
        RowId::ResetPage(page) => (
            fill(copy::CONFIRM_RESET_PAGE, &[("page", page.name())]),
            copy::RESET_VERB,
        ),
        RowId::ResetAll => (copy::CONFIRM_RESET_ALL.to_owned(), copy::RESET_VERB),
        RowId::Quit if model.routine_running => (
            copy::CONFIRM_QUIT_ROUTINE_RUNNING.to_owned(),
            copy::QUIT_VERB,
        ),
        _ => (copy::CONFIRM_QUIT.to_owned(), copy::QUIT_VERB),
    }
}

impl SettingsView {
    /// Draw the confirm open on `id` in `bounds`.
    pub(in crate::ui) fn draw_inline_confirm(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (question, verb) = question_of(&self.model, id);
        let body = |text: &str| context.measure_text(text, TextStyle::Body).width;
        let lines = wrap(&body, &question, bounds.width());
        for (index, text) in lines.iter().enumerate() {
            let top = bounds.top + index as f32 * QUESTION_LINE;
            let line = LogicalRect {
                top,
                bottom: top + QUESTION_LINE,
                ..bounds
            };
            context.draw_text(
                text,
                TextStyle::Body,
                line,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
        }
        let top = bounds.top + lines.len() as f32 * QUESTION_LINE + BUTTONS_GAP;
        let yes_label = fill(copy::CONFIRM_YES, &[("verb", verb)]);
        let yes_width = button_width(context, &yes_label, false);
        let yes = LogicalRect {
            left: bounds.left,
            top,
            right: bounds.left + yes_width,
            bottom: top + BUTTON_HEIGHT,
        };
        self.draw_row_button(
            context,
            palette,
            yes,
            RowButton {
                label: &yes_label,
                target: Target::ConfirmYes(id),
                kind: ButtonKind::Critical,
                disabled: false,
            },
        )?;
        let no_width = button_width(context, copy::CONFIRM_NO, false);
        let no = LogicalRect {
            left: yes.right + 8.0,
            right: yes.right + 8.0 + no_width,
            ..yes
        };
        self.draw_row_button(
            context,
            palette,
            no,
            RowButton {
                label: copy::CONFIRM_NO,
                target: Target::ConfirmNo(id),
                kind: ButtonKind::Plain,
                disabled: false,
            },
        )?;
        Ok(())
    }
}
