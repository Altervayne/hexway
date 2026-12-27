//! The inline confirm a few rows ask through: resetting a page or
//! everything, the handover, a replacing import, clearing the clipboard
//! history, turning it on, and quitting Hexway. It
//! replaces the row's button with the question and two buttons, the one that
//! acts in the critical colour, or the accent's where it removes nothing,
//! named by its verb alone: the focus opens on
//! the one that backs out, and Enter acts on the focus. It accepts only an
//! input that began after it armed. Quitting also says a running routine
//! stops, and that the Windows taskbar comes back while Hexway holds its
//! place.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::module_rows::BoardRow;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use super::taskbar_page::replaces;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, button_width, wrap};
use crate::ui::copy::{BOARD_CLEAR, BOARD_CLEAR_ASK, BOARD_NOT_NOW, BOARD_START_KEEPING, BOARD_WELCOME, Phrase};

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
    catalog: &Catalog,
) -> f32 {
    let body = |text: &str| measure(text, TextStyle::Body);
    let lines = wrap(&body, &question_of(model, id, catalog).0, width).len();
    lines as f32 * QUESTION_LINE + BUTTONS_GAP + BUTTON_HEIGHT
}

/// The question the confirm on `id` asks, and the verb its button says.
pub(in crate::ui) fn question_of<'catalog>(
    model: &SettingsModel,
    id: RowId,
    catalog: &'catalog Catalog,
) -> (String, &'catalog str) {
    let text = |key| catalog.text(key).to_owned();
    match id {
        RowId::ResetPage(page) => (
            catalog.fill(copy::CONFIRM_RESET_PAGE, [catalog.text(page.name())]),
            catalog.text(copy::RESET_VERB),
        ),
        RowId::ResetAll => (
            text(copy::CONFIRM_RESET_ALL),
            catalog.text(copy::RESET_VERB),
        ),
        RowId::Handover => {
            let question = text(copy::HANDOVER_QUESTION);
            let question = match model.handover.map_or(0, |facts| facts.stays) {
                0 => question,
                stays => {
                    let behind = Phrase::counted(copy::HANDOVER_STAYS, stays).render(catalog);
                    catalog.fill(copy::THEN, [&question, &behind])
                }
            };
            (question, catalog.text(copy::HANDOVER_VERB))
        }
        RowId::ImportConfirm => {
            let removes = model
                .import_preview
                .as_ref()
                .map_or("", |preview| preview.removes.as_str());
            (
                catalog.fill(copy::IMPORT_REPLACE_QUESTION, [removes]),
                catalog.text(copy::IMPORT_REPLACE_VERB),
            )
        }
        RowId::Editor(_) if model.editor.open_routine().is_some() => (
            text(copy::DELETE_ROUTINE_QUESTION),
            catalog.text(copy::DELETE_VERB),
        ),
        RowId::Editor(_) => (
            text(copy::DELETE_COMMAND_QUESTION),
            catalog.text(copy::DELETE_VERB),
        ),
        // The panel's own two questions.
        RowId::Board(BoardRow::Keep) => (text(BOARD_WELCOME), catalog.text(BOARD_START_KEEPING)),
        RowId::Board(_) => (text(BOARD_CLEAR_ASK), catalog.text(BOARD_CLEAR)),
        RowId::HiveDelete => (text(copy::HIVE_DELETE_QUESTION), catalog.text(copy::DELETE_VERB)),
        _ => {
            let question = text(if model.routine_running { copy::CONFIRM_QUIT_ROUTINE_RUNNING } else { copy::CONFIRM_QUIT });
            let question = match replaces(model) {
                true => catalog.fill(copy::THEN, [&question, catalog.text(copy::QUIT_TASKBAR_BACK)]),
                false => question,
            };
            (question, catalog.text(copy::QUIT_VERB))
        }
    }
}

impl SettingsView {
    /// Whether the confirm is open on `id`.
    pub(in crate::ui) fn confirms(&self, id: RowId) -> bool {
        self.confirm.as_ref().is_some_and(|(row, _)| *row == id)
    }

    /// Draw the confirm open on `id` in `bounds`.
    pub(in crate::ui) fn draw_inline_confirm(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let (question, verb) = question_of(&self.model, id, catalog);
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
        let (kind, refusal) = match id {
            RowId::Board(BoardRow::Keep) => (ButtonKind::Accent, BOARD_NOT_NOW),
            _ => (ButtonKind::Critical, copy::CONFIRM_NO),
        };
        let top = bounds.top + lines.len() as f32 * QUESTION_LINE + BUTTONS_GAP;
        // Focus opens on the safe answer and Enter acts on the focus, so the
        // button that acts names only its verb.
        let yes_label = verb;
        let yes_width = button_width(context, yes_label, false);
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
                label: yes_label,
                target: Target::ConfirmYes(id),
                kind,
                disabled: false,
            },
        )?;
        let no_label = catalog.text(refusal);
        let no_width = button_width(context, no_label, false);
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
                label: no_label,
                target: Target::ConfirmNo(id),
                kind: ButtonKind::Plain,
                disabled: false,
            },
        )?;
        Ok(())
    }
}
