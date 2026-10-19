//! The right-click menu of the field being typed in, in the settings
//! window's own menu style: a control-coloured plate with a hairline, rows
//! of 32 (Undo, Cut, Copy, Paste, Delete, Select all), each with its keys at
//! its end and dimmed when it would do nothing, rules before Cut and Select
//! all. It opens at the pointer, or under the field from the keyboard, kept
//! inside the window, upward when there is no room below. Up and Down step
//! over the dimmed rows, round the ends; Enter runs, Esc or a press outside
//! closes it; the field keeps its selection under it.

// -- Crate Imports --
use super::SettingsView;
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{TextMenuRow, text_menu_rows};
use crate::ui::start::StartKey;

const ROW: f32 = 32.0;
const PADDING: f32 = 4.0;
const RULE_GAP: f32 = 9.0;
const INSET: f32 = 12.0;
const CHORD_GAP: f32 = 16.0;
const NARROWEST: f32 = 200.0;
const WIDEST: f32 = 336.0;

/// The open menu: where it opened, and the row the keys are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct TextMenu {
    pub(in crate::ui) anchor: LogicalPoint,
    pub(in crate::ui) selected: Option<usize>,
}

/// Whether a rule goes above `row`.
fn ruled(row: TextMenuRow) -> bool {
    matches!(row, TextMenuRow::Cut | TextMenuRow::SelectAll)
}

impl SettingsView {
    /// Open the field's menu at `anchor`; `keyboard` puts the keys on its
    /// first row that does something.
    pub(in crate::ui) fn open_text_menu(&mut self, anchor: LogicalPoint, keyboard: bool) -> SettingsOutcome {
        let Some(field) = self.field.as_ref() else {
            return SettingsOutcome::unchanged();
        };
        let selected = keyboard
            .then(|| text_menu_rows(&field.edit).iter().position(|(_, offered)| *offered))
            .flatten();
        self.text_menu = Some(TextMenu { anchor, selected });
        SettingsOutcome::redraw(true)
    }

    /// A secondary click at `position`: on a field, the field opens as a
    /// click would open it, and its menu opens there.
    pub(in crate::ui) fn field_menu_at(&mut self, position: LogicalPoint, now: std::time::Instant) -> SettingsOutcome {
        let row = match self.hit_at(position) {
            Some(Target::Search) => None,
            Some(Target::Field(row)) => Some(row),
            _ => return SettingsOutcome::unchanged(),
        };
        if self.field.as_ref().is_none_or(|field| field.row != row) {
            let target = row.map_or(Target::Search, Target::Field);
            let opened = self.activate(target, now);
            if self.field.as_ref().is_none_or(|field| field.row != row) {
                return opened;
            }
        }
        self.open_text_menu(position, false)
    }

    /// Open it from the keyboard, under the field's text.
    pub(in crate::ui) fn open_text_menu_by_key(&mut self) -> SettingsOutcome {
        let anchor = self.caret.as_ref().map_or(LogicalPoint { x: 0.0, y: 0.0 }, |shown| LogicalPoint {
            x: shown.layout.bounds.left,
            y: shown.layout.bounds.bottom + 4.0,
        });
        self.open_text_menu(anchor, true)
    }

    /// A key while the menu is open: it takes them all.
    pub(in crate::ui) fn text_menu_key(&mut self, key: StartKey) -> SettingsOutcome {
        let (Some(menu), Some(field)) = (self.text_menu.as_mut(), self.field.as_ref()) else {
            return SettingsOutcome::unchanged();
        };
        let rows = text_menu_rows(&field.edit);
        match key {
            StartKey::Up | StartKey::Down => {
                let count = rows.len() as isize;
                let step = if key == StartKey::Up { -1 } else { 1 };
                let from = menu.selected.map_or(if step > 0 { -1 } else { count }, |at| at as isize);
                let next = (1..=count)
                    .map(|turn| (from + step * turn).rem_euclid(count) as usize)
                    .find(|at| rows[*at].1)
                    .or(menu.selected);
                if next == menu.selected {
                    return SettingsOutcome::unchanged();
                }
                menu.selected = next;
                SettingsOutcome::redraw(true)
            }
            StartKey::Enter => match menu.selected {
                Some(row) => self.run_text_menu_row(row),
                None => SettingsOutcome::unchanged(),
            },
            StartKey::Escape => {
                self.text_menu = None;
                SettingsOutcome::redraw(true)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// Run the row at `row`, when it does something, and close the menu.
    pub(in crate::ui) fn run_text_menu_row(&mut self, row: usize) -> SettingsOutcome {
        let Some(field) = self.field.as_ref() else {
            self.text_menu = None;
            return SettingsOutcome::redraw(true);
        };
        let Some((chosen, true)) = text_menu_rows(&field.edit).get(row).copied() else {
            return SettingsOutcome::unchanged();
        };
        self.text_menu = None;
        let mut outcome = self.field_command(chosen.command());
        outcome.redraw = true;
        outcome
    }

    /// The menu's plate and each row's box, `width` wide.
    fn text_menu_layout(&self, menu: TextMenu, width: f32) -> (LogicalRect, Vec<LogicalRect>) {
        let mut heights = Vec::new();
        let mut total = PADDING * 2.0;
        for (index, row) in TextMenuRow::ALL.iter().enumerate() {
            let before = if ruled(*row) && index > 0 { RULE_GAP } else { 0.0 };
            heights.push(before);
            total += before + ROW;
        }
        let left = menu.anchor.x.clamp(8.0, (self.size.width - 8.0 - width).max(8.0)).round();
        let top = match menu.anchor.y + total <= self.size.height - 8.0 {
            true => menu.anchor.y,
            false => (menu.anchor.y - total).max(8.0),
        }
        .round();
        let plate = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + total,
        };
        let mut y = plate.top + PADDING;
        let rows = heights
            .into_iter()
            .map(|before| {
                y += before;
                let row = LogicalRect {
                    top: y,
                    bottom: y + ROW,
                    ..plate
                };
                y += ROW;
                row
            })
            .collect();
        (plate, rows)
    }

    /// Draw the menu above everything, and keep where its rows are for the
    /// pointer.
    pub(in crate::ui) fn draw_text_menu(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        self.text_menu_hits.clear();
        let (Some(menu), Some(field)) = (self.text_menu, self.field.as_ref()) else {
            return Ok(());
        };
        let rows = text_menu_rows(&field.edit);
        let words: Vec<(&str, &str)> = rows
            .iter()
            .map(|(row, _)| (self.catalog.text(row.label()), self.catalog.text(row.chord())))
            .collect();
        let widest = words
            .iter()
            .map(|(label, chord)| {
                context.measure_text(label, TextStyle::Body).width + CHORD_GAP + context.measure_text(chord, TextStyle::Caption).width
            })
            .fold(0.0, f32::max);
        let width = ((INSET * 2.0 + widest) / 4.0).ceil() * 4.0;
        let (plate, boxes) = self.text_menu_layout(menu, width.clamp(NARROWEST, WIDEST));
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: plate, radius: 8.0 },
            BarStyle::Console => Shape::Rect(plate),
        };
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape, palette.stroke_subtle)?;
        let pixel = context.dpi_scale().device_pixel();
        self.text_menu_hits.push((plate, Target::TextMenuPlate));
        for (index, (((row, offered), (label, chord)), bounds)) in rows.iter().zip(&words).zip(boxes).enumerate() {
            if ruled(*row) && index > 0 {
                let rule = LogicalRect {
                    left: plate.left + INSET,
                    top: bounds.top - 5.0,
                    right: plate.right - INSET,
                    bottom: bounds.top - 5.0 + pixel,
                };
                context.fill_rect(rule, palette.stroke_subtle)?;
            }
            let target = Target::TextMenuRow(index);
            let lit = *offered && (menu.selected == Some(index) || self.hover == Some(target));
            if lit {
                let plate = LogicalRect {
                    left: bounds.left + 4.0,
                    top: bounds.top + 2.0,
                    right: bounds.right - 4.0,
                    bottom: bounds.bottom - 2.0,
                };
                context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            let ink = if *offered { palette.text_primary } else { palette.text_disabled };
            let text = LogicalRect {
                left: bounds.left + INSET,
                right: bounds.right - INSET,
                ..bounds
            };
            context.draw_text(label, TextStyle::Body, text, ink, TextAlignment::Leading)?;
            context.draw_text(chord, TextStyle::Caption, text, palette.text_tertiary, TextAlignment::Trailing)?;
            self.text_menu_hits.insert(0, (bounds, target));
        }
        Ok(())
    }

    /// The menu's row or plate under `point`, while it is open on a field.
    pub(in crate::ui) fn text_menu_hit(&self, point: LogicalPoint) -> Option<Target> {
        self.text_menu.filter(|_| self.field.is_some())?;
        self.text_menu_hits
            .iter()
            .find(|(bounds, _)| bounds.contains(point))
            .map(|(_, target)| *target)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::SettingsView;
    use super::super::target::Target;
    use super::super::test_model::model_on_screens;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::LogicalPoint;
    use crate::ui::start::{StartKey, StartKeyEvent, StartPointerEvent};

    /// The window with the search holding `text` and its menu open from the
    /// keyboard.
    fn menu_on_search(text: &str) -> SettingsView {
        let mut view = SettingsView::new(model_on_screens(&Default::default(), 1), BarStyle::Premium, Catalog::english());
        view.activate(Target::Search, Instant::now());
        for character in text.chars() {
            view.on_key(StartKeyEvent::Character(character), Instant::now());
        }
        view.open_text_menu(LogicalPoint { x: 40.0, y: 90.0 }, true);
        view
    }

    #[test]
    fn down_steps_over_the_rows_that_are_off_and_a_step_going_nowhere_draws_nothing() {
        let mut view = menu_on_search("abc");
        let selected = |view: &SettingsView| view.text_menu.and_then(|menu| menu.selected);
        assert_eq!(selected(&view), Some(0), "Undo first");
        let mut walked = Vec::new();
        for _ in 0..3 {
            assert!(view.text_menu_key(StartKey::Down).redraw);
            walked.push(selected(&view));
        }
        assert_eq!(walked, [Some(3), Some(5), Some(0)], "Paste, Select all, round to Undo");

        let mut lone = menu_on_search("");
        assert_eq!(selected(&lone), Some(3), "only Paste is on");
        assert!(!lone.text_menu_key(StartKey::Down).redraw, "nowhere to go: no repaint");
        assert!(!lone.text_menu_key(StartKey::Up).redraw);
    }

    #[test]
    fn the_wheel_closes_the_menu() {
        let mut view = menu_on_search("abc");
        let outcome = view.on_pointer(StartPointerEvent::Wheel { delta: -120, control: false }, Instant::now());
        assert!(outcome.redraw && view.text_menu.is_none());
        assert_eq!(view.field.as_ref().map(|field| field.edit.text()), Some("abc"), "the field stays");
    }
}
