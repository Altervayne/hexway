//! The power menu above the power button, in the Windows Start menu's order:
//! Sleep, Hibernate where Windows offers it, Restart and Shut down. Sleep and
//! Hibernate run at once, since nothing is lost; Restart and Shut down expand
//! into the inline confirm, which a click arms only after Windows'
//! double-click time; with Shift held, theirs names Windows' other way. Sleep
//! stays where it cannot run, off with its reason.
//! Opened by the keyboard, Sleep is selected; Up and Down stop at the ends.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::account::OffReason;
use super::account::account_words::{HIBERNATE, SLEEP};
use super::confirm::{Confirm, ConfirmAction, ConfirmPlace, shift_changes, shifted_question};
use super::{Start, StartAction, StartKey, StartOutcome, StartRun, Target};
use crate::locale::TextKey;
use crate::render::Glyph;
use crate::ui::glyphs::{account_glyphs, glyph_set};
use crate::ui::widget::QuickAction;

/// One row of the power menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PowerRow {
    pub(super) verb: TextKey,
    pub(super) action: QuickAction,
    /// The question it asks first; `None` runs at once.
    pub(super) question: Option<TextKey>,
    pub(super) glyph: &'static Glyph,
    pub(super) off: Option<OffReason>,
}

impl Start {
    /// The power menu's rows, in order.
    pub(super) fn power_rows(&self) -> Vec<PowerRow> {
        let power = self.account.view.power;
        let mut rows = vec![PowerRow {
            verb: SLEEP,
            action: QuickAction::Sleep,
            question: None,
            glyph: &account_glyphs::SLEEP,
            off: power.sleep,
        }];
        if power.hibernate {
            rows.push(PowerRow {
                verb: HIBERNATE,
                action: QuickAction::Hibernate,
                question: None,
                glyph: &account_glyphs::HIBERNATE,
                off: None,
            });
        }
        rows.push(PowerRow {
            verb: TextKey::new("action.restart"),
            action: QuickAction::Restart,
            question: Some(TextKey::new("action.restart_question")),
            glyph: &glyph_set::RESTART,
            off: None,
        });
        rows.push(PowerRow {
            verb: TextKey::new("action.shut_down"),
            action: QuickAction::ShutDown,
            question: Some(TextKey::new("action.shut_down_question")),
            glyph: &glyph_set::POWER,
            off: None,
        });
        rows
    }

    /// A key while the power menu or a confirm is open.
    pub(super) fn transient_key(&mut self, key: StartKey, _shift: bool) -> StartOutcome {
        if self.confirm.is_some() {
            return match key {
                StartKey::Enter => self.accept_confirm(Instant::now()),
                // In a context menu an arrow leaves the confirm for the next row.
                StartKey::Up | StartKey::Down if self.arrange.menu.is_some() => {
                    self.confirm = None;
                    self.menu_key(key)
                }
                _ => StartOutcome::unchanged(),
            };
        }
        let rows = self.power_rows().len();
        let current = match self.focus {
            Some(Target::MenuRow(row)) => Some(row),
            _ => None,
        };
        let next = match key {
            StartKey::Up => Some(current.map_or(rows - 1, |row| row.saturating_sub(1))),
            StartKey::Down => Some(current.map_or(0, |row| (row + 1).min(rows - 1))),
            StartKey::Enter => {
                return current.map_or(StartOutcome::unchanged(), |row| self.choose_power_row(row, false));
            }
            _ => None,
        };
        match next {
            Some(row) => {
                let changed = current != Some(row);
                self.focus = Some(Target::MenuRow(row));
                self.motion.menu_repaint();
                StartOutcome::redraw(changed)
            }
            None => StartOutcome::unchanged(),
        }
    }

    /// Open the power menu, or close it. Opened by an Enter, Sleep is
    /// selected.
    pub(super) fn toggle_power_menu(&mut self) -> StartOutcome {
        self.power_menu_open = !self.power_menu_open;
        self.confirm = None;
        if self.power_menu_open {
            self.close_menu();
            self.account.tip = None;
            if self.enter_down {
                self.focus = Some(Target::MenuRow(0));
                self.menu_enter_held = true;
            }
        }
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// A power row was chosen: Sleep and Hibernate run, the others expand
    /// into their confirm. A row that is off does nothing.
    pub(super) fn choose_power_row(&mut self, row: usize, by_pointer: bool) -> StartOutcome {
        let Some(power) = self.power_rows().get(row).copied() else {
            return StartOutcome::unchanged();
        };
        // The Enter that opened the menu, held: never a stray Sleep.
        if !by_pointer && self.menu_enter_held {
            return StartOutcome::unchanged();
        }
        self.focus = Some(Target::MenuRow(row));
        if power.off.is_some() {
            self.motion.menu_repaint();
            return StartOutcome::redraw(true);
        }
        let Some(question) = power.question else {
            self.power_menu_open = false;
            self.motion.menu_changed();
            return StartOutcome::action(StartAction::Run(StartRun::Quick(power.action)));
        };
        if matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Menu(row)) {
            return self.accept_confirm(Instant::now());
        }
        // Shift held at this click or Enter names Windows' other way.
        let shifted = self.activation_shift && shift_changes(power.action);
        let question = shifted_question(power.action).filter(|_| shifted).unwrap_or(question);
        let (action, verb, question) = (ConfirmAction::Quick(power.action), self.text(power.verb), self.text(question));
        let place = ConfirmPlace::Menu(row);
        let confirm = match by_pointer && !self.enter_down {
            true => Confirm::open_under_pointer(action, verb, question, place, self.double_click),
            false => Confirm::open(action, verb, question, place, self.enter_down),
        };
        self.confirm = Some(confirm.with_shift(shifted));
        self.motion.menu_repaint();
        StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        }
    }

    /// The power menu's rows changed while it is open: a confirm on one
    /// goes, as its row may now run something else, and the focus stays on
    /// a row.
    pub(super) fn follow_power_rows(&mut self) {
        if matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Menu(_))) {
            self.confirm = None;
        }
        let last = self.power_rows().len().saturating_sub(1);
        if let Some(Target::MenuRow(row)) = self.focus.as_mut() {
            *row = (*row).min(last);
        }
        self.motion.menu_changed();
    }
}
