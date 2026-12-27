//! What activating something in Start does: a result line (copy an answer,
//! open an app, run an action), a control (a tile, a side panel item, a page
//! dot, the account, the gear, the power button), and the inline confirm an action
//! that cannot be undone asks first, which runs only once it has armed. The
//! power menu's rows are `power_menu`'s.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::catalog::{EntryRun, ResultLine};
use super::commands::AskAnswer;
use super::confirm::{
    Confirm, ConfirmAction, ConfirmPlace, confirmed_run, shift_changes, shift_counts_at, shifted_question,
};
use super::{Start, StartAction, StartOutcome, StartRun, Target};
use crate::config::StartItem;
use crate::ui::widget::QuickAction;

impl Start {
    /// Run the line at `index`: copy an answer, open an app, or run an action,
    /// asking first for one that cannot be undone. `began` is when the input
    /// that activates it began.
    pub(super) fn activate_line(&mut self, index: usize, began: Instant) -> StartOutcome {
        let run = match self.lines.get(index) {
            // A unit keeps to its number on screen; the copy takes a plain space.
            Some(ResultLine::Answer(answer) | ResultLine::Format(answer, _)) => StartRun::Copy(answer.value.replace('\u{a0}', " ")),
            // An action a policy turns off says why on its line and runs nothing;
            // a quick command whose module is not added goes to where that is said.
            Some(ResultLine::Entry(entry)) if entry.off && !matches!(entry.run, EntryRun::Command(_)) => return StartOutcome::unchanged(),
            Some(ResultLine::Entry(entry)) => match &entry.run {
                EntryRun::Open(target, label) => StartRun::Open {
                    target: target.clone(),
                    label: label.clone(),
                    record: entry.record.clone(),
                },
                EntryRun::Quick(action, None) => StartRun::Quick(*action),
                EntryRun::Converter(prefill) => StartRun::OpenConverter(prefill.clone()),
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
                    // A click's confirm arms past a double-click, so the
                    // click's second half never lands on it.
                    let shifted = self.activation_shift && shift_changes(*action);
                    let asked = shifted_question(*action).filter(|_| shifted).map(|key| self.text(key).to_owned());
                    let question = asked.as_deref().unwrap_or(question);
                    let action = ConfirmAction::Quick(*action);
                    let confirm = match self.enter_down {
                        true => Confirm::open(action, &entry.title, question, place, true),
                        false => Confirm::open_under_pointer(action, &entry.title, question, place, self.double_click),
                    };
                    self.confirm = Some(confirm.with_shift(shifted));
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
                // Either click names Windows' other way: the row's, or this one.
                let shifted = confirm.shifted || (self.activation_shift && shift_counts_at(confirm.place));
                self.confirm = None;
                self.power_menu_open = false;
                self.arrange.menu = None;
                self.motion.menu_changed();
                StartOutcome::action(match action {
                    ConfirmAction::Quick(action) => StartAction::Run(confirmed_run(action, shifted)),
                    ConfirmAction::Edit(edit) => StartAction::Edit(edit),
                })
            }
            _ => StartOutcome::unchanged(),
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
                Some(StartItem::Label(_) | StartItem::Panel(_)) | None => StartOutcome::unchanged(),
            },
            Target::Pill(..)
            | Target::MoreTabs(_)
            | Target::AddTab(_)
            | Target::Grip(_)
            | Target::Inner(..)
            | Target::InnerRemove(..) => self.activate_panel_target(target),
            Target::SideItem(_) | Target::SideIcon(..) => self.activate_side(target),
            Target::SideMore => self.open_side_more(),
            Target::SideAdd => self.open_side_add(self.enter_down),
            Target::SideRemove(_) | Target::SideIconRemove(..) => self.activate_side_remove(target),
            Target::CascadeRow(row) => self.activate_cascade_row(row, began),
            Target::AddTile => self.open_add_menu(target),
            Target::PageDot(page) => self.go_to_page(page),
            Target::Gear => StartOutcome::action(StartAction::Run(StartRun::Quick(
                QuickAction::OpenHexwaySettings,
            ))),
            Target::Power => self.toggle_power_menu(),
            Target::MenuRow(row) => self.choose_power_row(row, true),
            // The head's avatar is the picker's live preview, not a control.
            Target::Account if self.picker.open.is_some() => StartOutcome::unchanged(),
            Target::Account if self.enter_down => self.open_account_menu(true),
            Target::Account => self.toggle_account_menu(),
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
            Target::OpenInConverter(index) => {
                self.selected = Some(index);
                self.open_in_converter(index).unwrap_or_else(StartOutcome::unchanged)
            }
            other => self.activate_arrange_target(other, began),
        }
    }
}
