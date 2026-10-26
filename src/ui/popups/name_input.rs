//! A hive form's name field on its surface. Typing and the text keys
//! (Backspace, Delete, Ctrl+A, Ctrl+Z, Ctrl+Y and the clipboard's) reach it
//! wherever the mark is; the arrows, Home and End move its caret while the
//! mark is on it, with Shift or Ctrl always, and otherwise move the mark. A
//! press on it puts the caret there and marks it, and never chooses it. What
//! it copies waits for the application, which also reads the clipboard for a
//! paste and hands the text back, made one line.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::flyout_events::{FlyoutKey, FlyoutOutcome, FlyoutPointer};
use super::name_field::{NameField, field_box, text_box};
use super::rows::FlyoutRow;
use crate::render::{LogicalPoint, LogicalRect, TextStyle};
use crate::ui::controls::{ClipboardWish, pasted_line, text_command};
use crate::ui::start::{StartKey, StartModifiers};

impl WindowFlyout {
    /// The name field, its row's index, and its row's box when shown.
    fn name_field(&mut self) -> Option<(usize, Option<LogicalRect>, &mut NameField)> {
        let boxes = self.boxes();
        self.rows.iter_mut().enumerate().find_map(|(index, row)| match row {
            FlyoutRow::Name(field) => {
                let shown = boxes.iter().find(|(at, _)| *at == index).map(|(_, rect)| *rect);
                Some((index, shown, field))
            }
            _ => None,
        })
    }

    /// Whether `point` rests on the name field, which takes typing; never
    /// while a confirm holds the surface.
    pub fn takes_text_at(&self, point: LogicalPoint) -> bool {
        self.confirm.is_none()
            && self
                .boxes()
                .into_iter()
                .any(|(index, row)| matches!(self.rows[index], FlyoutRow::Name(_)) && field_box(row).contains(point))
    }

    /// Type `character` into the name field. Returns whether it changed.
    pub(super) fn type_character(&mut self, character: char) -> bool {
        self.mark_by_keys = false;
        let mut buffer = [0; 4];
        let typed = character.encode_utf8(&mut buffer);
        self.name_field().is_some_and(|(_, _, field)| field.type_text(typed))
    }

    /// A key other than Enter, Esc, Up and Down: the name field's when it
    /// takes it, else the mark's.
    pub(super) fn on_field_key(&mut self, key: StartKey, modifiers: StartModifiers) -> FlyoutOutcome {
        let navigation = match key {
            StartKey::Left => Some(FlyoutKey::Up),
            StartKey::Right => Some(FlyoutKey::Down),
            StartKey::Home => Some(FlyoutKey::Home),
            StartKey::End => Some(FlyoutKey::End),
            _ => None,
        };
        let plain_move = navigation.is_some() && !modifiers.shift && !modifiers.control;
        let marked = self.selected;
        let applied = match (text_command(key, modifiers), self.name_field()) {
            (Some(command), Some((index, _, field))) if !plain_move || marked == Some(index) => {
                Some(field.apply(command))
            }
            _ => None,
        };
        let Some(applied) = applied else {
            return navigation.map_or_else(FlyoutOutcome::default, |key| self.on_key(key));
        };
        self.mark_by_keys &= !applied.changed;
        let mut outcome = FlyoutOutcome {
            redraw: applied.changed,
            ..FlyoutOutcome::default()
        };
        match applied.clipboard {
            ClipboardWish::None => {}
            ClipboardWish::Put(text) => self.copied = Some(text),
            ClipboardWish::Fetch => outcome.paste = true,
        }
        outcome
    }

    /// Paste `text` into the name field, its line breaks made spaces.
    pub fn paste(&mut self, text: &str) -> FlyoutOutcome {
        let pasted = pasted_line(text);
        let changed = self.name_field().is_some_and(|(_, _, field)| field.type_text(&pasted));
        self.mark_by_keys &= !changed;
        FlyoutOutcome {
            redraw: changed,
            ..FlyoutOutcome::default()
        }
    }

    /// What the name field copied or cut, for the clipboard.
    pub fn take_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    /// Measure the name field's text with `caret_stops`, after the rows are
    /// fitted and before the surface is drawn.
    pub fn fit_name(&mut self, caret_stops: &dyn Fn(&str, TextStyle) -> Vec<f32>) {
        if let Some((_, Some(row), field)) = self.name_field() {
            let stops = caret_stops(field.text(), TextStyle::Body);
            field.measure(stops, text_box(row).width());
        }
    }

    /// The pointer on the name field: a press on its row, and the drag and
    /// release that follow it. `None` for an event that is not the field's.
    /// Reports whether anything shown changed.
    pub(super) fn name_pointer(&mut self, event: FlyoutPointer, now: Instant) -> Option<bool> {
        if self.confirm.is_some() {
            return None;
        }
        let (index, row, field) = self.name_field()?;
        let changed = match event {
            FlyoutPointer::Pressed(position) => {
                let row = row.filter(|row| row.contains(position))?;
                field.press(position, text_box(row), now)
            }
            FlyoutPointer::Moved(position) if field.is_dragging() => {
                return Some(row.is_some_and(|row| field.drag(position, text_box(row))));
            }
            FlyoutPointer::Released(_) | FlyoutPointer::Exited if field.is_dragging() => {
                field.release();
                return Some(false);
            }
            _ => return None,
        };
        let marked = self.selected != Some(index);
        self.selected = Some(index);
        self.press = None;
        Some(changed || marked)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::{FlyoutKey, FlyoutPointer};
    use super::super::menu_action::MenuAction;
    use super::super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, TextStyle};
    use crate::ui::start::{StartKey, StartModifiers};

    /// A naming popover: the name, a colour, the Done button.
    fn popover(name: &str) -> WindowFlyout {
        let rows = vec![
            FlyoutRow::name(name),
            FlyoutRow::Swatches {
                colors: vec!["slate".to_owned()],
                chosen: Some(0),
                more: None,
            },
            FlyoutRow::Action {
                action: MenuAction::Done,
                label: "Done".to_owned(),
                note: None,
                separated: true,
                confirm: None,
                access: None,
            },
        ];
        let mut flyout = WindowFlyout::new(FlyoutKind::Naming, rows, BarStyle::Premium, None, Catalog::english());
        flyout.fit_name(&stops);
        flyout
    }

    /// Ten DIPs a character.
    fn stops(text: &str, _: TextStyle) -> Vec<f32> {
        (0..=text.chars().count()).map(|index| index as f32 * 10.0).collect()
    }

    fn press(key: StartKey, shift: bool, control: bool) -> FlyoutKey {
        FlyoutKey::Field {
            key,
            modifiers: StartModifiers {
                shift,
                control,
                alt: false,
            },
        }
    }

    fn name(flyout: &WindowFlyout) -> (String, usize, Option<(usize, usize)>) {
        match &flyout.rows[0] {
            FlyoutRow::Name(field) => (field.text().to_owned(), field.edit().caret(), field.edit().selection()),
            _ => panic!("the name row leads"),
        }
    }

    #[test]
    fn the_text_cursor_shows_over_the_name_field_only() {
        let form = popover("Work hive");
        let boxes = form.boxes();
        let field = super::field_box(boxes[0].1);
        let middle = |rect: crate::render::LogicalRect| LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 };
        assert!(form.takes_text_at(middle(field)));
        assert!(!form.takes_text_at(LogicalPoint { x: field.left - 2.0, ..middle(field) }), "the row's inset");
        assert!(!form.takes_text_at(middle(boxes[1].1)), "the colours");
        assert!(!form.takes_text_at(middle(boxes[2].1)), "Done");
        let menu = WindowFlyout::new(FlyoutKind::Menu, vec![FlyoutRow::Action {
            action: MenuAction::Done,
            label: "Done".to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        }], BarStyle::Premium, None, Catalog::english());
        assert!(!menu.takes_text_at(middle(menu.boxes()[0].1)), "a surface with no field");

        let mut confirming = popover("Work hive");
        confirming.confirm = Some(super::super::flyout::RowConfirm {
            row: 2,
            question: "Close all?".to_owned(),
            arming: crate::ui::start::Arming::begin(std::time::Instant::now(), false),
            shifted: false,
        });
        assert!(!confirming.takes_text_at(middle(field)), "a confirm holds the surface");
    }

    #[test]
    fn the_name_field_edits_as_every_text_field_does() {
        let mut form = popover("Work hive");
        assert_eq!(form.selected, Some(0), "the mark starts on the name");
        assert!(form.on_key(press(StartKey::End, false, false)).redraw);
        assert!(form.on_key(press(StartKey::Left, false, true)).redraw);
        assert_eq!(name(&form).1, 5, "Ctrl+Left goes by word");
        assert!(form.on_key(press(StartKey::Home, true, false)).redraw);
        assert_eq!(name(&form).2, Some((0, 5)));
        assert!(form.on_key(FlyoutKey::Character('M')).redraw);
        assert_eq!(name(&form).0, "Mhive");
        assert!(form.on_key(press(StartKey::Delete, false, false)).redraw);
        assert_eq!(name(&form).0, "Mive");
        assert!(form.on_key(press(StartKey::Undo, false, true)).redraw);
        assert_eq!(name(&form).0, "Mhive");
        assert!(form.on_key(press(StartKey::Redo, false, true)).redraw);
        assert_eq!(name(&form).0, "Mive");
        assert!(!form.on_key(press(StartKey::Redo, false, true)).redraw, "nothing more to put back");
    }

    #[test]
    fn plain_arrows_move_the_mark_once_it_leaves_the_name() {
        let mut form = popover("Hive");
        form.on_key(FlyoutKey::Down);
        assert_eq!(form.selected, Some(1));
        let before = name(&form);
        form.on_key(press(StartKey::Right, false, false));
        assert_eq!(form.selected, Some(2), "Right moves the mark on");
        form.on_key(press(StartKey::Home, false, false));
        assert_eq!(form.selected, Some(0), "Home goes to the first row");
        assert_eq!(name(&form), before, "the name never moved");
        assert!(form.on_key(press(StartKey::Backspace, false, false)).redraw);
        assert_eq!(name(&form).0, "", "Backspace reaches the name from anywhere");
    }

    #[test]
    fn copy_waits_for_the_application_and_a_paste_is_one_line_within_forty() {
        let mut form = popover("Hive");
        let copied = form.on_key(press(StartKey::Copy, false, true));
        assert!(!copied.redraw && !copied.paste);
        assert_eq!(form.take_copied().as_deref(), Some("Hive"));
        assert_eq!(form.take_copied(), None, "taken once");
        assert!(form.on_key(press(StartKey::Paste, false, true)).paste);
        assert!(form.paste("Deep\r\nwork").redraw);
        assert_eq!(name(&form).0, "Deep work");
        assert!(form.paste(&"x".repeat(60)).redraw);
        assert_eq!(name(&form).0.chars().count(), 40, "what passes forty is left out");
        assert!(!form.paste("more").redraw);
    }

    #[test]
    fn a_press_puts_the_caret_where_it_lands_and_a_drag_selects_never_choosing() {
        let mut form = popover("Hive");
        let (_, row) = form.boxes()[0];
        let left = super::text_box(row).left;
        let middle = (row.top + row.bottom) / 2.0;
        let at = |x: f32| LogicalPoint { x: left + x, y: middle };
        form.selected = Some(1);
        let pressed = form.on_pointer(FlyoutPointer::Pressed(at(21.0)));
        assert!(pressed.redraw);
        assert_eq!((name(&form).1, form.selected), (2, Some(0)));
        assert!(form.on_pointer(FlyoutPointer::Moved(at(39.0))).redraw);
        let released = form.on_pointer(FlyoutPointer::Released(at(39.0)));
        assert_eq!(released.choice, None, "a press on the name never does what Done does");
        assert_eq!(name(&form).2, Some((2, 4)));
        let soon = Instant::now() + Duration::from_secs(5);
        assert!(form.name_pointer(FlyoutPointer::Pressed(at(9.0)), soon).is_some());
        assert_eq!(name(&form).1, 1);
    }

    #[test]
    fn a_long_name_slides_only_as_far_as_keeps_the_caret_in_view() {
        let mut form = popover(&"n".repeat(30));
        let (_, row) = form.boxes()[0];
        let shown = super::text_box(row);
        let layout = |form: &WindowFlyout| match &form.rows[0] {
            FlyoutRow::Name(field) => field.layout(shown),
            _ => panic!("the name row leads"),
        };
        assert_eq!(layout(&form).stop(0), shown.left, "a whole selection shows its start");
        form.on_key(press(StartKey::End, false, false));
        form.fit_name(&stops);
        let end = layout(&form);
        assert!(end.stop(30) <= shown.right && end.stop(30) > shown.right - 10.0, "the caret at the end shows");
        form.on_key(press(StartKey::Left, false, false));
        form.fit_name(&stops);
        assert_eq!(layout(&form).stop(0), end.stop(0), "a step inside the room slides nothing");
    }
}
