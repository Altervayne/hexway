//! An open step's actions and "Add a step": the actions in words at the open
//! step's foot ("Add a step after" at the start, moving, duplicating and
//! removing it at the end), and the kind chips a new step starts from,
//! wrapping when the column is narrow, the Quick command chip dimmed with
//! its reason while no quick command can run.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, button_width, flow, widest_line};
use crate::ui::glyphs::{glyph_edit, glyph_tools};
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::target::Target;

/// The gap between kind chips, and between an open step's actions.
pub(in crate::ui) const CHIP_GAP: f32 = 6.0;
/// The line under the chips that says why the Quick command chip waits.
pub(in crate::ui) const REASON_LINE: f32 = 24.0;
/// The Quick command chip's place among the kinds.
pub(in crate::ui) const COMMAND_CHIP: usize = 3;

/// What an open step's action does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum StepAction {
    /// Show the kind chips that add a step after it.
    AddAfter,
    Up,
    Down,
    Duplicate,
    Remove,
}

const ACTIONS: [StepAction; 5] = [
    StepAction::AddAfter,
    StepAction::Up,
    StepAction::Down,
    StepAction::Duplicate,
    StepAction::Remove,
];

/// The open step's actions' height.
pub(in crate::ui) const STEP_ACTIONS_HEIGHT: f32 = SMALL_BUTTON_HEIGHT;

/// The kind chips' widths, in the step kinds' order.
pub(in crate::ui) fn chip_widths(measure: &dyn Fn(&str) -> f32, catalog: &Catalog) -> Vec<f32> {
    copy::STEP_KIND_CHOICES
        .iter()
        .map(|kind| (measure(catalog.text(*kind)) + 16.0).ceil())
        .collect()
}

/// The kind chips' size in `room`, with the reason line under them when
/// the Quick command chip waits.
pub(in crate::ui) fn chips_size(
    measure: &dyn Fn(&str) -> f32,
    catalog: &Catalog,
    room: f32,
    reason: bool,
) -> (f32, f32) {
    let widths = chip_widths(measure, catalog);
    let lines = flow(&widths, CHIP_GAP, room);
    let count = lines.len().max(1) as f32;
    let height = count * SMALL_BUTTON_HEIGHT + (count - 1.0) * CHIP_GAP;
    (widest_line(&widths, CHIP_GAP, &lines), height + if reason { REASON_LINE } else { 0.0 })
}

impl SettingsView {
    /// The open step at `index`'s actions in `bounds`; `count` is how many
    /// steps there are.
    pub(in crate::ui) fn draw_step_actions(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (index, count): (usize, usize),
    ) -> Result<(), RenderError> {
        let mut right = bounds.right;
        for action in ACTIONS.into_iter().rev() {
            let label = self.catalog.text(copy::STEP_ACTION_WORDS[action as usize]);
            let width = button_width(context, label, true) + 16.0;
            let (left, cell_right) = match action {
                StepAction::AddAfter => (bounds.left, bounds.left + width),
                _ => (right - width, right),
            };
            let cell = LogicalRect {
                left,
                top: bounds.top,
                right: cell_right,
                bottom: bounds.top + SMALL_BUTTON_HEIGHT,
            };
            if action != StepAction::AddAfter {
                right = cell.left - CHIP_GAP;
            }
            let disabled = match action {
                StepAction::Up => index == 0,
                StepAction::Down => index + 1 >= count,
                _ => false,
            };
            let button = RowButton {
                label: "",
                target: Target::StepAction(index, action),
                kind: ButtonKind::Plain,
                disabled,
            };
            self.draw_row_button(context, palette, cell, button)?;
            let glyph: &Glyph = match action {
                StepAction::AddAfter => &glyph_edit::PLUS,
                StepAction::Up => &glyph_tools::CHEVRON_UP,
                StepAction::Down => &glyph_tools::CHEVRON_DOWN,
                StepAction::Duplicate => &glyph_tools::DUPLICATE,
                StepAction::Remove => &glyph_edit::CLOSE,
            };
            let ink = if disabled { palette.text_disabled } else { palette.text_primary };
            let center = (cell.top + cell.bottom) / 2.0;
            let mark = LogicalRect {
                left: cell.left + 8.0,
                top: center - 6.0,
                right: cell.left + 20.0,
                bottom: center + 6.0,
            };
            context.stroke_glyph(glyph, mark, ink, self.finish())?;
            let words = LogicalRect {
                left: mark.right + 4.0,
                right: cell.right - 4.0,
                ..cell
            };
            context.draw_text(label, TextStyle::Caption, words, ink, TextAlignment::Leading)?;
        }
        Ok(())
    }

    /// The kind chips in `bounds`; `after` names the open step they add
    /// after, `None` for "Add a step", which adds at the end.
    pub(in crate::ui) fn draw_kind_chips(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        after: Option<usize>,
    ) -> Result<(), RenderError> {
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let widths = chip_widths(&measure, self.catalog);
        let lines = flow(&widths, CHIP_GAP, bounds.width());
        let no_commands = self.model.editor.runnable_commands().is_empty();
        let mut bottom = bounds.top;
        for (line_index, line) in lines.into_iter().enumerate() {
            let top = bounds.top + line_index as f32 * (SMALL_BUTTON_HEIGHT + CHIP_GAP);
            let mut left = bounds.left;
            for index in line {
                let chip = LogicalRect {
                    left,
                    top,
                    right: left + widths[index],
                    bottom: top + SMALL_BUTTON_HEIGHT,
                };
                let target = match after {
                    Some(_) => Target::AfterChip(index),
                    None => Target::KindChip(index),
                };
                let button = RowButton {
                    label: self.catalog.text(copy::STEP_KIND_CHOICES[index]),
                    target,
                    kind: ButtonKind::Plain,
                    disabled: index == COMMAND_CHIP && no_commands,
                };
                self.draw_row_button(context, palette, chip, button)?;
                left = chip.right + CHIP_GAP;
                bottom = chip.bottom;
            }
        }
        if !no_commands {
            return Ok(());
        }
        let line = LogicalRect {
            top: bottom + 4.0,
            bottom: bottom + REASON_LINE,
            ..bounds
        };
        self.draw_reason_mark(context, palette, line)?;
        let chip = self.catalog.text(copy::STEP_KIND_CHOICES[COMMAND_CHIP]);
        let words = self.catalog.fill(copy::CHIP_REASON, [chip, self.catalog.text(copy::NO_COMMANDS)]);
        let text = LogicalRect {
            left: line.left + 20.0,
            ..line
        };
        context.draw_text(&words, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)
    }
}
