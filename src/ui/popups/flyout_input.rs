//! Keys and the pointer on a window list surface. The pointer and the keys
//! move one shared mark; a press and a release on the same row choose it (on
//! a window row's close button, close that window), as `flyout_choose` says;
//! Enter chooses the marked row; Esc closes an open confirm first, then the
//! surface. A confirm accepts only a click or an Enter that began after it
//! armed. Text, and a press on it, go to a form's name field (`name_input`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::flyout::{CONFIRM_PRESS, WindowFlyout};
use super::flyout_events::{FlyoutChoice, FlyoutKey, FlyoutOutcome, FlyoutPointer};
use super::rows::{FlyoutRow, scrolling_rows};
use crate::render::LogicalPoint;

/// What a pointer hit on an open confirm is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConfirmHit {
    Accept,
    Cancel,
}

impl WindowFlyout {
    /// Fold one key into the surface itself, its submenu aside.
    pub(super) fn own_key(&mut self, key: FlyoutKey) -> FlyoutOutcome {
        let now = Instant::now();
        let redraw = FlyoutOutcome {
            redraw: true,
            ..FlyoutOutcome::default()
        };
        if self.confirm.is_some() {
            return match key {
                FlyoutKey::Escape => {
                    self.confirm = None;
                    redraw
                }
                FlyoutKey::Enter { repeat: false } => {
                    if let Some(confirm) = &mut self.confirm {
                        confirm.arming.enter_pressed(now);
                    }
                    self.accept_confirm(now)
                }
                FlyoutKey::EnterReleased => {
                    let changed = self
                        .confirm
                        .as_mut()
                        .is_some_and(|confirm| confirm.arming.enter_released());
                    FlyoutOutcome {
                        redraw: changed,
                        ..FlyoutOutcome::default()
                    }
                }
                _ => FlyoutOutcome::default(),
            };
        }
        // A menu's access keys answer before any typing into a field.
        if let FlyoutKey::Character(character) = key {
            if let Some(outcome) = self.answer_access(character, now) {
                return outcome;
            }
        }
        let typed = match key {
            // Space on a tick, colour or mode the keys marked, with nothing
            // typed since, changes it as a click does; otherwise it types
            // into the name.
            FlyoutKey::Character(' ') if self.mark_by_keys && self.marks_form_choice() => self
                .selected
                .map(|index| self.choose_form_row(index, None, None)),
            FlyoutKey::Character(character) => Some(self.type_character(character)),
            FlyoutKey::Field { key, modifiers } => return self.on_field_key(key, modifiers),
            _ => None,
        };
        if let Some(changed) = typed {
            return FlyoutOutcome {
                redraw: changed,
                ..FlyoutOutcome::default()
            };
        }
        let last = self.rows.len().saturating_sub(1);
        let moved = match key {
            FlyoutKey::Escape => {
                return FlyoutOutcome {
                    dismiss: !self.go_back(),
                    redraw: true,
                    ..FlyoutOutcome::default()
                };
            }
            FlyoutKey::Enter { repeat } => {
                return match self.selected {
                    Some(index) if !repeat => self.choose(index, false, now, true),
                    _ => FlyoutOutcome::default(),
                };
            }
            FlyoutKey::EnterReleased | FlyoutKey::Character(_) | FlyoutKey::Field { .. } => {
                return FlyoutOutcome::default();
            }
            FlyoutKey::Up => self
                .selected
                .and_then(|index| index.checked_sub(1))
                .and_then(|from| self.next_selectable(from, -1)),
            FlyoutKey::Down => self
                .selected
                .map_or(Some(0), |index| Some(index + 1))
                .filter(|from| *from <= last)
                .and_then(|from| self.next_selectable(from, 1)),
            FlyoutKey::Home => self.next_selectable(0, 1),
            FlyoutKey::End => self.next_selectable(last, -1),
        };
        self.mark_by_keys = true;
        match moved {
            Some(index) if Some(index) != self.selected => {
                self.selected = Some(index);
                self.close_hovered = false;
                self.reveal_selected();
                redraw
            }
            _ => FlyoutOutcome::default(),
        }
    }

    /// The window whose row or card lies under `position`, by its id.
    pub fn window_at(&self, position: LogicalPoint) -> Option<u64> {
        let (index, _) = self.hit(position)?;
        match self.rows.get(index)? {
            FlyoutRow::Window { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// Fold one pointer event into the surface itself, its submenu aside.
    pub(super) fn own_pointer(&mut self, event: FlyoutPointer) -> FlyoutOutcome {
        let now = Instant::now();
        let previous = (self.selected, self.close_hovered, self.scroll, self.toolbar);
        if let Some(changed) = self.name_pointer(event, now) {
            return FlyoutOutcome {
                redraw: changed,
                ..FlyoutOutcome::default()
            };
        }
        let mut outcome = FlyoutOutcome::default();
        match event {
            FlyoutPointer::Moved(position) => {
                self.mark_at(position);
                self.toolbar.hovered = self.toolbar_button_at(position);
            }
            FlyoutPointer::Exited => {
                self.close_hovered = false;
                self.toolbar.hovered = None;
            }
            FlyoutPointer::Wheel(notches) => {
                let look = self.row_look();
                let most = scrolling_rows(&self.rows, look).saturating_sub(look.most_shown);
                self.scroll = if notches > 0 {
                    self.scroll.saturating_sub(notches.unsigned_abs() as usize)
                } else {
                    (self.scroll + notches.unsigned_abs() as usize).min(most)
                };
            }
            FlyoutPointer::Pressed(position) => {
                // A press on a toolbar button never presses its card, even
                // on a button that takes no click.
                let on_toolbar = self.toolbar_button_at(position);
                let ids = on_toolbar.and_then(|hit| self.button_ids(hit));
                self.toolbar.pressed = ids.filter(|ids| self.pressable(*ids).is_some());
                self.press = self
                    .confirm_hit(position)
                    .map(|_| (CONFIRM_PRESS, false, now))
                    .or_else(|| self.hit(position).map(|(index, close)| (index, close, now)))
                    .filter(|_| on_toolbar.is_none());
            }
            FlyoutPointer::Released(position) => {
                let press = self.press.take();
                if let Some(pressed) = self.toolbar.pressed.take() {
                    let released_on = self.toolbar_button_at(position).and_then(|hit| self.button_ids(hit));
                    if released_on == Some(pressed) {
                        outcome = self.click_toolbar(pressed);
                    }
                } else if let Some(hit) = self.confirm_hit(position) {
                    outcome = match (hit, press) {
                        (ConfirmHit::Accept, Some((_, _, began))) => self.accept_confirm(began),
                        (ConfirmHit::Cancel, Some(_)) => {
                            self.confirm = None;
                            FlyoutOutcome {
                                redraw: true,
                                ..FlyoutOutcome::default()
                            }
                        }
                        _ => FlyoutOutcome::default(),
                    };
                } else if let (Some(hit), Some((row, close, _))) = (self.hit(position), press) {
                    if hit == (row, close) && self.confirm.is_none() {
                        outcome = if self.is_form_row(row) {
                            let row_box = self.boxes().into_iter().find(|(index, _)| *index == row);
                            FlyoutOutcome {
                                redraw: self.choose_form_row(
                                    row,
                                    Some(position),
                                    row_box.map(|(_, rect)| rect),
                                ),
                                ..FlyoutOutcome::default()
                            }
                        } else {
                            self.choose(row, close, now, false)
                        };
                    }
                }
            }
        }
        outcome.redraw |= (self.selected, self.close_hovered, self.scroll, self.toolbar) != previous;
        outcome
    }

    /// The button of window `window` with `id` was clicked: its app hears it,
    /// while the button still takes clicks.
    fn click_toolbar(&self, (window, id): (u64, u32)) -> FlyoutOutcome {
        let Some(button) = self.pressable((window, id)) else {
            return FlyoutOutcome { redraw: true, ..FlyoutOutcome::default() };
        };
        FlyoutOutcome {
            redraw: true,
            choice: Some(FlyoutChoice::ThumbButton { window, id, dismiss: button.dismiss }),
            ..FlyoutOutcome::default()
        }
    }

    /// Put the mark on the row under `position`.
    fn mark_at(&mut self, position: LogicalPoint) {
        match self.hit(position) {
            Some((index, close)) if self.rows[index].is_selectable() => {
                self.mark_by_keys &= self.selected == Some(index);
                self.selected = Some(index);
                self.close_hovered = close;
            }
            _ => self.close_hovered = false,
        }
    }

    /// The open confirm's button under `position`.
    fn confirm_hit(&self, position: LogicalPoint) -> Option<ConfirmHit> {
        let confirm = self.confirm.as_ref()?;
        let (_, row) = self
            .boxes()
            .into_iter()
            .find(|(index, _)| *index == confirm.row)?;
        let (accept, cancel) = self.confirm_buttons(confirm.row, row);
        if accept.contains(position) {
            Some(ConfirmHit::Accept)
        } else if cancel.contains(position) {
            Some(ConfirmHit::Cancel)
        } else {
            None
        }
    }

    /// Whether the marked row is a window row the pointer marks its close
    /// button on.
    pub(super) fn close_marked(&self, index: usize) -> bool {
        self.close_hovered
            && self.selected == Some(index)
            && matches!(
                self.rows.get(index),
                Some(FlyoutRow::Window { closable: true, .. })
            )
    }
}

impl WindowFlyout {
    pub(super) fn next_selectable(&self, from: usize, step: isize) -> Option<usize> {
        let mut index = from as isize;
        while index >= 0 && (index as usize) < self.rows.len() {
            if self.rows[index as usize].is_selectable() {
                return Some(index as usize);
            }
            index += step;
        }
        None
    }

    /// Scroll so the marked row shows.
    pub(super) fn reveal_selected(&mut self) {
        let Some(selected) = self.selected else {
            return;
        };
        let look = self.row_look();
        let position = self.rows[..selected]
            .iter()
            .filter(|row| look.scrolls(row))
            .count();
        if position < self.scroll {
            self.scroll = position;
        } else if position >= self.scroll + look.most_shown {
            self.scroll = position + 1 - look.most_shown;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::flyout::{FlyoutKind, WindowFlyout};
    use super::super::flyout_events::{FlyoutChoice, FlyoutKey, FlyoutPointer};
    use super::super::menu_action::MenuAction;
    use super::super::rows::{FlyoutRow, ROW};
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::copy::Phrase;

    /// Longer than the confirm takes to arm.
    const PAST_ARMING: Duration = Duration::from_millis(350);

    fn close_all_menu() -> WindowFlyout {
        let rows = vec![FlyoutRow::Action {
            action: MenuAction::CloseAll,
            label: "Close all 3 windows".to_owned(),
            note: None,
            separated: false,
            confirm: Some(Phrase::verbatim("Close all 3 Code windows?")),
            access: None,
        }];
        let mut menu = WindowFlyout::new(
            FlyoutKind::Menu,
            rows,
            BarStyle::Premium,
            None,
            Catalog::english(),
        );
        menu.fit_text(&|text, _| text.len() as f32 * 7.0);
        menu
    }

    fn centre(rect: LogicalRect) -> LogicalPoint {
        LogicalPoint {
            x: (rect.left + rect.right) / 2.0,
            y: (rect.top + rect.bottom) / 2.0,
        }
    }

    /// The middle of the only row's head.
    fn head(menu: &WindowFlyout) -> LogicalPoint {
        let (_, row) = menu.boxes()[0];
        centre(LogicalRect {
            bottom: row.top + ROW,
            ..row
        })
    }

    /// The middle of the only row's accept button.
    fn accept(menu: &WindowFlyout) -> LogicalPoint {
        let (index, row) = menu.boxes()[0];
        centre(menu.confirm_buttons(index, row).0)
    }

    fn click(menu: &mut WindowFlyout, at: LogicalPoint) -> Option<FlyoutChoice> {
        menu.on_pointer(FlyoutPointer::Pressed(at));
        menu.on_pointer(FlyoutPointer::Released(at)).choice
    }

    #[test]
    fn the_enter_that_opens_a_confirm_and_its_repeats_never_accept_it() {
        let mut menu = close_all_menu();
        let opened = menu.on_key(FlyoutKey::Enter { repeat: false });
        assert!(opened.choice.is_none() && opened.deadline.is_some());
        std::thread::sleep(PAST_ARMING);
        assert!(
            menu.on_key(FlyoutKey::Enter { repeat: true })
                .choice
                .is_none()
        );
        assert!(
            menu.on_key(FlyoutKey::Enter { repeat: false })
                .choice
                .is_none()
        );
        menu.on_key(FlyoutKey::EnterReleased);
        assert!(
            menu.on_key(FlyoutKey::Enter { repeat: true })
                .choice
                .is_none()
        );
        assert_eq!(
            menu.on_key(FlyoutKey::Enter { repeat: false }).choice,
            Some(FlyoutChoice::Action(MenuAction::CloseAll))
        );
    }

    #[test]
    fn a_row_with_a_note_does_nothing() {
        let rows = vec![FlyoutRow::Action {
            action: MenuAction::CloseWindow,
            label: "Close window".to_owned(),
            note: Some("Runs as administrator".to_owned()),
            separated: false,
            confirm: None,
            access: None,
        }];
        let mut menu = WindowFlyout::new(
            FlyoutKind::Menu,
            rows,
            BarStyle::Premium,
            None,
            Catalog::english(),
        );
        let at = head(&menu);
        assert!(click(&mut menu, at).is_none());
        assert!(
            menu.on_key(FlyoutKey::Enter { repeat: false })
                .choice
                .is_none()
        );
    }

    fn window_rows(title: &str) -> Vec<FlyoutRow> {
        (1..=2)
            .map(|id| FlyoutRow::Window {
                id,
                own_icon: None,
                icon: None,
                initial: 'C',
                title: format!("{title} {id}"),
                active: false,
                hung: false,
                closable: true,
                badge: Default::default(),
                card: Default::default(),
            })
            .collect()
    }

    #[test]
    fn a_refresh_between_press_and_release_keeps_the_click_on_its_window() {
        let mut picker = WindowFlyout::new(
            FlyoutKind::Picker,
            window_rows("build 1%"),
            BarStyle::Premium,
            None,
            Catalog::english(),
        );
        let (_, row) = picker.boxes()[0];
        let at = LogicalPoint {
            x: row.left + 20.0,
            y: (row.top + row.bottom) / 2.0,
        };
        picker.on_pointer(FlyoutPointer::Pressed(at));
        picker.set_rows(window_rows("build 2%"));
        assert_eq!(
            picker.on_pointer(FlyoutPointer::Released(at)).choice,
            Some(FlyoutChoice::Window(1))
        );
        picker.on_pointer(FlyoutPointer::Pressed(at));
        let mut fewer = window_rows("build 3%");
        fewer.remove(0);
        picker.set_rows(fewer);
        assert!(
            picker
                .on_pointer(FlyoutPointer::Released(at))
                .choice
                .is_none(),
            "the window it went down on is gone"
        );
    }

    #[test]
    fn an_early_click_never_accepts_and_esc_closes_the_confirm_first() {
        let mut menu = close_all_menu();
        let at = head(&menu);
        assert!(click(&mut menu, at).is_none());
        let at = accept(&menu);
        assert!(click(&mut menu, at).is_none());
        assert!(!menu.on_key(FlyoutKey::Escape).dismiss);
        std::thread::sleep(PAST_ARMING);
        let at = head(&menu);
        assert!(click(&mut menu, at).is_none());
        std::thread::sleep(PAST_ARMING);
        let at = accept(&menu);
        assert_eq!(
            click(&mut menu, at),
            Some(FlyoutChoice::Action(MenuAction::CloseAll))
        );
    }
}
