//! A step's own controls and "+ Add a step": the step row's glyph buttons
//! (move up, move down, duplicate, remove, open its fields) and the kind
//! chips a new step starts from, wrapping when the column is narrow.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, draw_focus_ring, flow, widest_line};
use crate::ui::glyphs::{glyph_edit, glyph_tools};
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::target::Target;

/// A step row's glyph button and the gap between them.
const CELL: f32 = 28.0;
const CELL_GAP: f32 = 4.0;
/// The gap between kind chips.
pub(in crate::ui) const CHIP_GAP: f32 = 6.0;

/// What a step row's glyph button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum StepAction {
    Up,
    Down,
    Duplicate,
    Remove,
    /// Show its fields, or hide them.
    Expand,
}

const ACTIONS: [StepAction; 5] = [
    StepAction::Up,
    StepAction::Down,
    StepAction::Duplicate,
    StepAction::Remove,
    StepAction::Expand,
];

/// The step controls' size.
pub(in crate::ui) fn step_actions_width() -> f32 {
    ACTIONS.len() as f32 * CELL + (ACTIONS.len() - 1) as f32 * CELL_GAP
}

pub(in crate::ui) const STEP_ACTIONS_HEIGHT: f32 = CELL;

/// The kind chips' widths, in the step kinds' order.
pub(in crate::ui) fn chip_widths(measure: &dyn Fn(&str) -> f32, catalog: &Catalog) -> Vec<f32> {
    copy::STEP_KIND_CHOICES
        .iter()
        .map(|kind| (measure(catalog.text(*kind)) + 16.0).ceil())
        .collect()
}

/// The kind chips' size in `room`.
pub(in crate::ui) fn chips_size(
    measure: &dyn Fn(&str) -> f32,
    catalog: &Catalog,
    room: f32,
) -> (f32, f32) {
    let widths = chip_widths(measure, catalog);
    let lines = flow(&widths, CHIP_GAP, room);
    let count = lines.len().max(1) as f32;
    (
        widest_line(&widths, CHIP_GAP, &lines),
        count * SMALL_BUTTON_HEIGHT + (count - 1.0) * CHIP_GAP,
    )
}

impl SettingsView {
    /// A step row's glyph buttons in `bounds`; `index` is the step's place,
    /// `count` how many steps there are.
    pub(in crate::ui) fn draw_step_actions(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (index, count, expanded): (usize, usize, bool),
    ) -> Result<(), RenderError> {
        for (place, action) in ACTIONS.into_iter().enumerate() {
            let left = bounds.left + place as f32 * (CELL + CELL_GAP);
            let cell = LogicalRect {
                left,
                top: bounds.top,
                right: left + CELL,
                bottom: bounds.top + CELL,
            };
            let disabled = match action {
                StepAction::Up => index == 0,
                StepAction::Down => index + 1 >= count,
                _ => false,
            };
            let glyph: &Glyph = match action {
                StepAction::Up => &glyph_tools::CHEVRON_UP,
                StepAction::Down => &glyph_tools::CHEVRON_DOWN,
                StepAction::Duplicate => &glyph_tools::DUPLICATE,
                StepAction::Remove => &glyph_edit::CLOSE,
                StepAction::Expand if expanded => &glyph_edit::CHECK,
                StepAction::Expand => &glyph_edit::PENCIL,
            };
            let target = Target::StepAction(index, action);
            if !disabled && self.hover == Some(target) {
                context.fill_shape(&self.plate(cell, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            if expanded && action == StepAction::Expand {
                context.outline_shape(&self.plate(cell, 6.0), palette.stroke_strong)?;
            }
            let ink = if disabled {
                palette.text_disabled
            } else {
                palette.text_secondary
            };
            let inset = LogicalRect {
                left: cell.left + 7.0,
                top: cell.top + 7.0,
                right: cell.right - 7.0,
                bottom: cell.bottom - 7.0,
            };
            context.stroke_glyph(glyph, inset, ink, self.finish())?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, cell, 6.0)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
    }

    /// "+ Add a step"'s kind chips in `bounds`.
    pub(in crate::ui) fn draw_kind_chips(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let widths = chip_widths(&measure, self.catalog);
        let lines = flow(&widths, CHIP_GAP, bounds.width());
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
                let label = self.catalog.text(copy::STEP_KIND_CHOICES[index]);
                let button = RowButton {
                    label,
                    target: Target::KindChip(index),
                    kind: ButtonKind::Plain,
                    disabled: false,
                };
                self.draw_row_button(context, palette, chip, button)?;
                left = chip.right + CHIP_GAP;
            }
        }
        Ok(())
    }
}
