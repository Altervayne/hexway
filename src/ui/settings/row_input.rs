//! What activating a target does, by click or by key: a choice gives back its
//! edit at once, a button opens what it names or its inline confirm, a
//! hotkey's Change starts recording, a search result goes to its row. The
//! confirm accepts only an input that began after it armed.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::capture::Capture;
use super::copy;
use super::model::FolderKind;
use super::outcome::{SettingsAction, SettingsOutcome, StepRow};
use super::rows::{Control, RowId, spec_of};
use super::screen_rows::is_screen_row;
use super::status::Status;
use super::target::Target;
use super::values::{choice_step, option_edits, toggle_edit};
use crate::config::{AccentSeed, Edit};
use crate::ui::copy::Phrase;
use crate::ui::start::Arming;

impl SettingsView {
    /// Activate `target`; `began` is when the input that activates it began.
    pub(in crate::ui) fn activate(&mut self, target: Target, began: Instant) -> SettingsOutcome {
        self.fresh = false;
        if let Some(outcome) = self.navigation_activate(target) {
            return outcome;
        }
        let hooked = self.editor_activate(target, began).or_else(|| self.setup_activate(target));
        let hooked = hooked.or_else(|| self.status_activate(target)).or_else(|| self.taskbar_activate(target));
        if let Some(outcome) = hooked.or_else(|| self.screen_tools_activate(target)) {
            return outcome;
        }
        let act = SettingsOutcome::action;
        match target {
            Target::Caption(command) => act(SettingsAction::Caption(command)),
            Target::Undo => act(SettingsAction::Undo),
            Target::StatusAction => match self.status.as_ref().and_then(Status::undo_step) {
                Some(serial) => act(SettingsAction::UndoStep(serial)),
                None => SettingsOutcome::unchanged(),
            },
            Target::Redo => act(SettingsAction::Redo),
            Target::Search => self.begin_field(None),
            Target::Segment(RowId::Thickness, 3) => self.begin_field(Some(RowId::Thickness)),
            Target::Segment(RowId::TerminalOpens, index) => {
                match super::terminal_row::shell_edit(&self.model, index) {
                    Some(change) => self.commit_edits(change, Some(RowId::TerminalOpens)),
                    None => SettingsOutcome::redraw(true),
                }
            }
            Target::Segment(RowId::TerminalCustom, _) if self.model.terminal.custom.is_none() => {
                self.begin_terminal_command()
            }
            Target::Segment(RowId::TerminalCustom, _) => SettingsOutcome::unchanged(),
            Target::Button(RowId::TerminalCustom) => match self.model.terminal.custom.clone() {
                Some((record, _)) => self.open_terminal_command(&record),
                None => SettingsOutcome::unchanged(),
            },
            Target::Segment(RowId::Language, index) => {
                match super::language_row::language_edit(&self.model, index, self.catalog) {
                    Some((edits, label)) => {
                        self.commit_edits((edits, label), Some(RowId::Language))
                    }
                    None => SettingsOutcome::redraw(true),
                }
            }
            Target::Segment(row, index) if is_screen_row(row) => {
                let change = self.screen_option(row, index);
                self.screen_change(row, change)
            }
            Target::Segment(row, index) => match option_edits(&self.model, row, index) {
                Some((edits, label)) => self.commit_edits((edits, label), Some(row)),
                None => SettingsOutcome::redraw(true),
            },
            Target::Toggle(row) if is_screen_row(row) => {
                let change = self.screen_toggle(row);
                self.screen_change(row, change)
            }
            Target::Toggle(row) => match toggle_edit(&self.model, row) {
                Some((edit, label)) => self.commit_edits((vec![edit], label), Some(row)),
                None => SettingsOutcome::unchanged(),
            },
            Target::MapScreen(index) => self.select_screen(index),
            Target::MapEdge(index, edge) => {
                let change = self.edge_action(index, edge);
                self.select_screen(index);
                self.screen_change(RowId::ScreenEdge, change)
            }
            Target::Edge(edge) => {
                let change = self.edge_action(self.selected_screen(), edge);
                self.screen_change(RowId::ScreenEdge, change)
            }
            Target::Identify => act(SettingsAction::IdentifyScreens),
            Target::GuardKeep => act(SettingsAction::KeepChange),
            Target::GuardRevert => act(SettingsAction::RevertChange),
            Target::Swatch(index) => match super::row_extras::ACCENTS.get(index) {
                Some((accent, _, name)) if self.chosen_swatch() != index => {
                    let edit = Edit::Accent(AccentSeed::Curated(*accent));
                    let label = choice_step(copy::ACCENT_STEP).with_copy("choice", *name);
                    self.commit_edits((vec![edit], label), Some(RowId::Accent))
                }
                Some(_) => SettingsOutcome::unchanged(),
                None => self.begin_field(Some(RowId::CustomAccent)),
            },
            Target::Field(row) => self.begin_field(Some(row)),
            Target::Info(owner) => self.toggle_sheet(owner),
            Target::Reset(row) if is_screen_row(row) => {
                let change = self.screen_option(row, 0);
                self.screen_change(row, change)
            }
            Target::Reset(RowId::AccountPicture) => act(self.account_picture_reset()),
            Target::Reset(row) => {
                match spec_of(row).and_then(|spec| Some((spec.step?, spec.key?))) {
                    Some((step, key)) => act(SettingsAction::Reset {
                        label: Phrase::new(copy::STEP_RESET_SETTING).with_copy("setting", step),
                        key,
                    }),
                    None => SettingsOutcome::unchanged(),
                }
            }
            Target::LockOpen(_) => act(SettingsAction::OpenConfigFile),
            Target::GoToScreens(row) => self.go_to_own_screen(row),
            Target::Scope => SettingsOutcome::unchanged(),
            Target::TextMenuRow(row) => self.run_text_menu_row(row),
            Target::TextMenuPlate => SettingsOutcome::unchanged(),
            Target::ScopeChange => self.change_screen(),
            Target::Button(row) => self.activate_button(row),
            // A routine not written yet has nothing to hold its shortcut.
            Target::HotkeyChange(row @ RowId::Editor(_)) if self.hotkey_target(row).is_none() => {
                SettingsOutcome::unchanged()
            }
            Target::HotkeyChange(row) => {
                self.capture = Some(Capture::new(row));
                self.note = None;
                self.swap = None;
                act(SettingsAction::CaptureStarted)
            }
            Target::HotkeyClear(row) => match self.hotkey_target(row) {
                Some(hotkey) => act(SettingsAction::ClearHotkey(hotkey)),
                None => SettingsOutcome::unchanged(),
            },
            Target::HotkeyTry => act(SettingsAction::TryStartHotkey),
            Target::HotkeySwap(row) => match (self.hotkey_target(row), self.swap.take()) {
                (Some(target), Some((_, chord))) => {
                    self.note = None;
                    act(SettingsAction::TakeChord { target, chord })
                }
                _ => SettingsOutcome::unchanged(),
            },
            Target::BandRow(_) | Target::Scrollbar => SettingsOutcome::redraw(true),
            Target::BandTool(line, tool) => self.use_band_tool(line, tool),
            Target::BandAdd => {
                let open = !self.band.menu;
                self.close_band_menu();
                self.band.menu = open && !self.band_locked();
                SettingsOutcome::redraw(true)
            }
            Target::BandChoice(index) => self.add_band_entry(index),
            Target::BandCascade(cascade) => self.toggle_band_cascade(cascade),
            Target::BandInsert(item) => self.add_band_empty(item),
            Target::BandNew(cascade) => self.new_band_record(cascade),
            Target::BandPath(kind) if !self.band_locked() => {
                self.close_band_menu();
                act(SettingsAction::AddPathToBand(kind))
            }
            Target::BandPath(_) => SettingsOutcome::unchanged(),
            Target::Line(RowId::Folders, index) => match self.model.folders.get(index) {
                Some(folder) => act(SettingsAction::OpenPath(folder.path.clone())),
                None => SettingsOutcome::unchanged(),
            },
            Target::Line(RowId::NotConnected, index) => match self.model.remembered.get(index) {
                Some(screen) => act(SettingsAction::ForgetScreen(screen.record.clone())),
                None => SettingsOutcome::unchanged(),
            },
            Target::Line(_, _) => act(SettingsAction::OpenConfigFile),
            Target::ConfirmYes(row) => self.accept_confirm(row, began),
            Target::ConfirmNo(_) => {
                self.confirm = None;
                SettingsOutcome::redraw(true)
            }
            // The ways around answer in `navigation_activate` above.
            Target::Back
            | Target::Nav(_)
            | Target::Crumb(_)
            | Target::Link(..)
            | Target::TrialKeep
            | Target::Result(_) => SettingsOutcome::unchanged(),
            // The editors' own targets answer in `editor_activate` above.
            Target::Choice(..)
            | Target::StepRow(_)
            | Target::StepAction(..)
            | Target::KindChip(_)
            | Target::AfterChip(_)
            | Target::HeaderAction
            | Target::Done
            | Target::Template(_)
            | Target::Zone(..)
            | Target::Unplace
            | Target::Browse(_)
            | Target::SeedTrack(..)
            | Target::History(_) => SettingsOutcome::unchanged(),
            Target::UseColour(row, colour) => self.use_colour(row, colour),
        }
    }

    /// A row's button.
    fn activate_button(&mut self, row: RowId) -> SettingsOutcome {
        let act = SettingsOutcome::action;
        match row {
            RowId::OpenStart => act(SettingsAction::OpenStart),
            RowId::EditLayout => act(SettingsAction::EditStartLayout),
            RowId::AccountPicture => act(SettingsAction::OpenAccountPicker),
            RowId::Uninstall => act(SettingsAction::OpenUninstaller),
            RowId::ConfigFile => act(SettingsAction::OpenConfigFile),
            RowId::QuietWindows => act(SettingsAction::OpenWindowsPage("ms-settings:notifications")),
            RowId::EdgeEverywhere => match self.model.screens.get(self.selected_screen()) {
                Some(line) => act(SettingsAction::EdgeEverywhere(line.bar.edge)),
                None => SettingsOutcome::unchanged(),
            },
            RowId::Backups => match self
                .model
                .folders
                .iter()
                .find(|folder| folder.kind == FolderKind::Backups)
            {
                Some(folder) => act(SettingsAction::OpenPath(folder.path.clone())),
                None => SettingsOutcome::unchanged(),
            },
            _ if spec_of(row).is_some_and(|spec| matches!(spec.control, Control::Confirm(_))) => {
                // The focus, and its ring, open on the safe answer: Enter
                // acts on the focus.
                self.confirm = Some((row, Arming::begin(Instant::now(), false)));
                self.focus = Some(Target::ConfirmNo(row));
                self.focus_visible = true;
                SettingsOutcome::redraw(true)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// A screen row's change handed back, or its refusal said under the row.
    fn screen_change(
        &mut self,
        row: RowId,
        change: Option<Result<SettingsAction, Phrase>>,
    ) -> SettingsOutcome {
        match change {
            Some(Ok(action)) => {
                self.note = None;
                SettingsOutcome::action(action)
            }
            Some(Err(reason)) => {
                self.note = Some((row, reason));
                SettingsOutcome::redraw(true)
            }
            None => SettingsOutcome::redraw(true),
        }
    }

    /// The confirm on `row` accepted, when it was armed for an input that
    /// began at `began`.
    fn accept_confirm(&mut self, row: RowId, began: Instant) -> SettingsOutcome {
        let armed = self
            .confirm
            .as_ref()
            .is_some_and(|(confirming, arming)| *confirming == row && arming.is_armed(began));
        if !armed {
            return SettingsOutcome::unchanged();
        }
        self.confirm = None;
        let action = match row {
            RowId::ResetPage(page) => SettingsAction::ResetPage(page),
            RowId::ResetAll => SettingsAction::ResetAll,
            RowId::Quit => SettingsAction::Quit,
            RowId::Handover => SettingsAction::Handover,
            RowId::ImportConfirm => SettingsAction::ConfirmImport,
            _ => return SettingsOutcome::redraw(true),
        };
        SettingsOutcome::action(action)
    }

    /// Hand back `edits` as one change named `label`; a second change from the
    /// `coalesce` row within a moment joins it.
    pub(in crate::ui) fn commit_edits(
        &mut self,
        (edits, label): (Vec<Edit>, Phrase),
        coalesce: Option<RowId>,
    ) -> SettingsOutcome {
        SettingsOutcome::action(SettingsAction::Commit {
            label,
            edits,
            coalesce: coalesce.map(StepRow),
            announce: false,
        })
    }
}
