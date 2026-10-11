//! What activating something in Start does: a result line (copy an answer,
//! open an app, run an action), a control (a tile, a chip, a page dot, the
//! gear, the power button), the power menu's rows, and the inline confirm an
//! action that cannot be undone asks first, which runs only once it has armed.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::catalog::{EntryRun, ResultLine};
use super::commands::AskAnswer;
use super::confirm::{Confirm, ConfirmAction, ConfirmPlace};
use super::{Start, StartAction, StartKey, StartOutcome, StartRun, Target};
use crate::config::StartItem;
use crate::locale::TextKey;
use crate::ui::widget::QuickAction;

impl Start {
    /// Run the line at `index`: copy an answer, open an app, or run an action,
    /// asking first for one that cannot be undone. `began` is when the input
    /// that activates it began.
    pub(super) fn activate_line(&mut self, index: usize, began: Instant) -> StartOutcome {
        let run = match self.lines.get(index) {
            // A unit keeps to its number on screen; the copy takes a plain space.
            Some(ResultLine::Answer(answer)) => StartRun::Copy(answer.value.replace('\u{a0}', " ")),
            Some(ResultLine::Entry(entry)) => match &entry.run {
                EntryRun::Open(target, label) => StartRun::Open {
                    target: target.clone(),
                    label: label.clone(),
                    record: entry.record.clone(),
                },
                EntryRun::Quick(action, None) => StartRun::Quick(*action),
                EntryRun::SwitchTo(window) => StartRun::SwitchTo(*window),
                EntryRun::NewWindow(app) => StartRun::NewWindow(*app),
                EntryRun::Command(target) => {
                    let target = target.clone();
                    return self.run_command(&target);
                }
                EntryRun::Quick(action, Some(question)) => {
                    let place = ConfirmPlace::Row(index);
                    if let Some(confirm) = &self.confirm {
                        if confirm.place == place {
                            return self.accept_confirm(began);
                        }
                    }
                    let enter_down = self.enter_down;
                    self.confirm = Some(Confirm::open(
                        ConfirmAction::Quick(*action),
                        &entry.title,
                        question,
                        place,
                        enter_down,
                    ));
                    self.scroll_selection_into_view();
                    return StartOutcome {
                        redraw: true,
                        action: StartAction::None,
                        deadline: self.deadline(),
                    };
                }
            },
            _ => return StartOutcome::unchanged(),
        };
        StartOutcome::action(StartAction::Run(run))
    }

    /// Accept the open confirm, if the input that began at `began` began after
    /// it armed.
    pub(super) fn accept_confirm(&mut self, began: Instant) -> StartOutcome {
        match &self.confirm {
            Some(confirm) if confirm.is_armed(began) => {
                let action = confirm.action.clone();
                self.confirm = None;
                self.power_menu_open = false;
                self.arrange.menu = None;
                self.motion.menu_changed();
                StartOutcome::action(match action {
                    ConfirmAction::Quick(action) => StartAction::Run(StartRun::Quick(action)),
                    ConfirmAction::Edit(edit) => StartAction::Edit(edit),
                })
            }
            _ => StartOutcome::unchanged(),
        }
    }

    // ================================
    //  The power menu and its confirm.
    // ================================

    pub(super) fn transient_key(&mut self, key: StartKey, _shift: bool) -> StartOutcome {
        if self.confirm.is_some() {
            return match key {
                StartKey::Enter => self.accept_confirm(Instant::now()),
                _ => StartOutcome::unchanged(),
            };
        }
        let rows = POWER_ROWS.len();
        let current = match self.focus {
            Some(Target::MenuRow(row)) => Some(row),
            _ => None,
        };
        let next = match key {
            StartKey::Up => Some(current.map_or(rows - 1, |row| row.saturating_sub(1))),
            StartKey::Down => Some(current.map_or(0, |row| (row + 1).min(rows - 1))),
            StartKey::Enter => {
                return current.map_or(StartOutcome::unchanged(), |row| self.choose_power_row(row));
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

    /// Open the power menu, or close it.
    pub(super) fn toggle_power_menu(&mut self) -> StartOutcome {
        self.power_menu_open = !self.power_menu_open;
        self.confirm = None;
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// A power row was chosen: it expands into its confirm.
    pub(super) fn choose_power_row(&mut self, row: usize) -> StartOutcome {
        let (verb, action, question) = POWER_ROWS[row];
        self.focus = Some(Target::MenuRow(row));
        self.confirm = Some(Confirm::open(
            ConfirmAction::Quick(action),
            self.text(verb),
            self.text(question),
            ConfirmPlace::Menu(row),
            self.enter_down,
        ));
        self.motion.menu_repaint();
        StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        }
    }

    /// What a click or Enter on `target` does; `began` is when that input began,
    /// the press of a click.
    pub(super) fn activate_target(&mut self, target: Target, began: Instant) -> StartOutcome {
        match target {
            Target::Tile(index) => match self.current_items().get(index) {
                _ if self.arrange.editing => {
                    self.focus = Some(target);
                    self.motion.page_changed_in_place();
                    StartOutcome::redraw(true)
                }
                Some(StartItem::Tile(tile)) => {
                    let tile = tile.clone();
                    self.activate_tile(&tile)
                }
                Some(StartItem::Folder { .. }) if self.arrange.folder.is_some() => {
                    self.close_folder()
                }
                Some(StartItem::Folder { .. }) => {
                    self.open_folder(index);
                    StartOutcome::redraw(true)
                }
                None => StartOutcome::unchanged(),
            },
            Target::Chip(_) if self.arrange.editing => StartOutcome::unchanged(),
            Target::Chip(index) => self.activate_chip(index),
            Target::ChipMore => self.open_band_more(),
            Target::ChipRemove(index) => self.remove_chip(index),
            Target::ChipAdd | Target::AddTile => self.open_add_menu(target),
            Target::PageDot(page) => self.go_to_page(page),
            Target::Gear => StartOutcome::action(StartAction::Run(StartRun::Quick(
                QuickAction::OpenHexwaySettings,
            ))),
            Target::Power => self.toggle_power_menu(),
            Target::MenuRow(row) if row < POWER_ROWS.len() => self.choose_power_row(row),
            Target::MenuRow(_) => StartOutcome::unchanged(),
            Target::ConfirmYes => self.accept_confirm(began),
            Target::AskRun => self.answer_ask(AskAnswer::RunOnce, began),
            Target::AskTrust => self.answer_ask(AskAnswer::Trust, began),
            Target::AskCancel => self.cancel_ask(),
            Target::Picker(hit) => self.picker_click(hit),
            Target::ConfirmNo => {
                self.confirm = None;
                StartOutcome::redraw(true)
            }
            Target::Row(index) => {
                self.selected = Some(index);
                self.activate_line(index, began)
            }
            other => self.activate_arrange_target(other, began),
        }
    }
}

/// The power menu: each row's verb, action, and confirm question.
pub(super) const POWER_ROWS: [(TextKey, QuickAction, TextKey); 3] = [
    (
        TextKey::new("action.sign_out"),
        QuickAction::SignOut,
        TextKey::new("action.sign_out_question"),
    ),
    (
        TextKey::new("action.restart"),
        QuickAction::Restart,
        TextKey::new("action.restart_question"),
    ),
    (
        TextKey::new("action.shut_down"),
        QuickAction::ShutDown,
        TextKey::new("action.shut_down_question"),
    ),
];
