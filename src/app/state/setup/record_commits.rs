//! The editors' changes committed: each record edit is built against the
//! file as it is now, refused whole when it would leave a usable routine or
//! command unable to run (said on the status line, nothing written), and
//! otherwise committed as one step of the settings history through the
//! same funnel as every other change. A routine or command made from Start's
//! "+ Add" lands as a tile in the same step, and one made from the side
//! panel's "+ Add" (in Start or Settings) at the panel's end. A record made in the editor is
//! trusted as made: the person wrote every key of it. A routine made from a
//! command takes the command's verdict, never more. A delete closes the
//! editor window and says so on the bar with its Undo. A tile's Rename of a
//! routine or command renames the record, as a step of Start's history.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::LineUndo;
use crate::config::{
    Edit, EditLabel, ItemAddress, ItemName, LayoutEdit, RecordEdit, RecordRefusal, StoreOperation, TerminalChoice,
    TileTarget, arrange_shown, record_operations,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// Where a record an editor change makes goes too, in the same step: a tile
/// on a page, the side panel's end, Terminal's quick command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app::state) struct MadeFor {
    pub(in crate::app::state) pin_page: Option<usize>,
    pub(in crate::app::state) to_side: bool,
    pub(in crate::app::state) for_terminal: bool,
}
use crate::ui::{Landing, SettingsView, StepRow};

impl AppState {
    /// Commit one editor change named `label`; a record it makes opens in
    /// the editor and goes where `made` says, in the same step.
    pub(in crate::app::state) fn commit_record(
        &mut self,
        (edit, label): (RecordEdit, Phrase),
        coalesce: Option<StepRow>,
        announce: bool,
        made: MadeFor,
    ) -> Option<String> {
        let MadeFor { pin_page, to_side, for_terminal } = made;
        let held = self.held_ids();
        let built = record_operations(
            self.settings.session.store(),
            &edit,
            &mut self.record_ids,
            &held,
        );
        let step = match built {
            Ok(step) => step,
            Err(RecordRefusal::NothingChanged) => return None,
            Err(refusal) => {
                let reason = self.refusal_words(&refusal);
                self.announce_in_settings(reason, None);
                self.refresh_settings_window();
                return None;
            }
        };
        let deleted = self.deleted_line(&edit);
        let made_from = match &edit {
            RecordEdit::CommandToRoutine { command } => Some((
                command.clone(),
                self.settings.session.store().start().clone(),
            )),
            _ => None,
        };
        let mut operations = step.operations;
        if let (Some(page), Some(created)) = (pin_page, step.created.as_deref()) {
            operations.extend(self.tile_for(created, page));
        }
        if let (true, Some(created)) = (to_side, step.created.as_deref()) {
            operations.extend(self.side_item_for(created));
        }
        if let (true, Some(("command", id))) = (for_terminal, step.created.as_deref().and_then(|made| made.split_once('.'))) {
            operations.push(Edit::StartTerminal(TerminalChoice::Command(id.to_owned())).operation());
        }
        let serial = self.commit_settings_change(label.clone(), operations, coalesce, step.pin)?;
        // A delete from the editor window closes it; the bar's line says it,
        // with the Undo of its step.
        if let Some(line) = deleted {
            self.close_record_window();
            self.note_hive_line(line, Some(LineUndo::SettingsEdit(serial)));
            return None;
        }
        let made = matches!(
            edit,
            RecordEdit::NewRoutine { .. } | RecordEdit::NewCommand { .. }
        );
        if let (true, Some(created)) = (made, step.created.as_deref()) {
            self.grant_record_trust(created);
        }
        if let (Some((command, before)), Some(created)) = (made_from, step.created.as_deref()) {
            self.carry_made_routine(&before, &command, created);
        }
        match step.created.as_deref() {
            Some(section) if section.starts_with("routine_step.") => self.with_view(|view| view.expand_step(section)),
            Some(section) => self.with_view(|view| view.open_record(section)),
            None => {}
        }
        if announce {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
        step.created
    }

    /// The bar's line a delete of a routine or quick command says.
    fn deleted_line(&self, edit: &RecordEdit) -> Option<Phrase> {
        let (section, line) = match edit {
            RecordEdit::DeleteRoutine { routine } => (routine, copy::DELETED_ROUTINE),
            RecordEdit::DeleteCommand { command } => (command, copy::DELETED_COMMAND),
            _ => return None,
        };
        Some(Phrase::new(line).with("name", self.record_name_of(section)))
    }

    /// The tile record putting `section` at the end of `page`.
    fn tile_for(&mut self, section: &str, page: usize) -> Vec<crate::config::StoreOperation> {
        let target = match section.split_once('.') {
            Some(("routine", id)) => TileTarget::Routine(id.to_owned()),
            Some(("command", id)) => TileTarget::Command(id.to_owned()),
            _ => return Vec::new(),
        };
        let mut held = self.held_ids();
        held.extend(section.split_once('.').map(|(_, id)| id.to_owned()));
        let apps = &self.apps;
        let edit = LayoutEdit::Pin {
            target,
            target_path: None,
            label: String::new(),
            page,
            cell: None,
        };
        // The page is the one Start shows, so the tile lands in its rows.
        arrange_shown(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
            &edit,
            self.start.start.shown_rows(),
            &mut self.record_ids,
            &held,
            &|parsing_name| apps.app_name(parsing_name),
        )
        .map(|arrangement| arrangement.operations)
        .unwrap_or_default()
    }

    /// A tile's or a side panel item's Rename on the routine or quick
    /// command `target`: the record takes the name, and the tile at `item`
    /// lets go of a label of its own, so every place it shows says the new
    /// name. One step of Start's history, as the tile's rename was.
    pub(in crate::app::state) fn rename_record(&mut self, target: &TileTarget, item: Option<ItemAddress>, name: &str) {
        let section = target.to_text();
        let old = self.record_name_of(&section);
        let held = self.held_ids();
        let apps = &self.apps;
        let store = self.settings.session.store();
        let launchers = &self.settings.effective.launcher.entries;
        let named = |parsing_name: &str| apps.app_name(parsing_name);
        // `item` addresses the layout as Start shows it, in its rows.
        let rows = self.start.start.shown_rows();
        let mut operations = item
            .map(|item| LayoutEdit::RenameItem { item, name: String::new() })
            .and_then(|unlabel| {
                arrange_shown(store.start(), launchers, &unlabel, rows, &mut self.record_ids, &held, &named).ok()
            })
            .map(|arrangement| arrangement.operations)
            .unwrap_or_default();
        operations.push(StoreOperation::SetKey { section, key: "name".to_owned(), value: name.trim().to_owned() });
        let label = EditLabel::Rename(ItemName::Own(old));
        self.commit_start_step(operations, None, label, &[], Landing::default());
    }

    /// The name of the routine or command written as `section`.
    fn record_name_of(&self, section: &str) -> String {
        let records = self.settings.session.store().start();
        let id = section.split_once('.').map_or("", |(_, id)| id);
        records
            .routines()
            .iter()
            .find(|routine| routine.id == id)
            .map(|routine| crate::ui::copy::routine_name(&routine.name, self.catalog()))
            .or_else(|| {
                records
                    .commands()
                    .iter()
                    .find(|command| command.id == id)
                    .map(|command| command.name.clone())
            })
            .unwrap_or_else(|| section.to_owned())
    }

    /// Why an editor change was refused, as the status line says it.
    fn refusal_words(&self, refusal: &RecordRefusal) -> Phrase {
        let name_of = |section: &str| self.record_name_of(section);
        match refusal {
            RecordRefusal::WouldBreak(section) => {
                Phrase::new(copy::REFUSED_BREAKS).with("name", name_of(section))
            }
            RecordRefusal::InUse(section) => {
                Phrase::new(copy::REFUSED_IN_USE).with("name", name_of(section))
            }
            RecordRefusal::NotAllowed => Phrase::new(copy::REFUSED_SEARCH),
            RecordRefusal::Missing | RecordRefusal::NothingChanged => {
                Phrase::new(copy::REFUSED_MISSING)
            }
        }
    }

    /// Work on the view of the window acting when it is open, and draw it.
    pub(in crate::app::state) fn with_view(&mut self, act: impl FnOnce(&mut SettingsView)) {
        if let Some(instance) = self.settings_app.acting_mut() {
            act(&mut instance.view);
            instance.handle.invalidate_all();
        }
    }
}
