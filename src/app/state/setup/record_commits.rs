//! The editors' changes committed: each record edit is built against the
//! file as it is now, refused whole when it would leave a usable routine or
//! command unable to run (said on the status line, nothing written), and
//! otherwise committed as one step of the settings history through the
//! same funnel as every other change. A routine or command made from Start's
//! "+ Add" lands as a tile in the same step. A record made in the editor is
//! trusted as made: the person wrote every key of it. A routine made from a
//! command takes the command's verdict, never more.

// -- Crate Imports --
use super::super::AppState;
use crate::config::{
    Edit, LayoutEdit, RecordEdit, RecordRefusal, TerminalChoice, TileTarget, arrange, record_operations,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{SettingsView, StepRow};

impl AppState {
    /// Commit one editor change named `label`; a record it makes opens in
    /// the editor, lands as a tile on `pin_page` when one is given, and a
    /// quick command made `for_terminal` becomes the one Terminal opens, in
    /// the same step.
    pub(in crate::app::state) fn commit_record(
        &mut self,
        (edit, label): (RecordEdit, Phrase),
        coalesce: Option<StepRow>,
        announce: bool,
        (pin_page, for_terminal): (Option<usize>, bool),
    ) {
        let held = self.held_ids();
        let built = record_operations(
            self.settings.session.store(),
            &edit,
            &mut self.record_ids,
            &held,
        );
        let step = match built {
            Ok(step) => step,
            Err(RecordRefusal::NothingChanged) => return,
            Err(refusal) => {
                let reason = self.refusal_words(&refusal);
                self.announce_in_settings(reason, None);
                self.refresh_settings_window();
                return;
            }
        };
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
        if let (true, Some(("command", id))) = (for_terminal, step.created.as_deref().and_then(|made| made.split_once('.'))) {
            operations.push(Edit::StartTerminal(TerminalChoice::Command(id.to_owned())).operation());
        }
        let Some(serial) =
            self.commit_settings_change(label.clone(), operations, coalesce, step.pin)
        else {
            return;
        };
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
        if let Some(created) = step
            .created
            .filter(|section| !section.starts_with("routine_step."))
        {
            self.with_view(|view| view.open_record(&created));
        }
        if announce {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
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
        };
        arrange(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
            &edit,
            &mut self.record_ids,
            &held,
            &|parsing_name| apps.app_name(parsing_name),
        )
        .map(|arrangement| arrangement.operations)
        .unwrap_or_default()
    }

    /// Why an editor change was refused, as the status line says it.
    fn refusal_words(&self, refusal: &RecordRefusal) -> Phrase {
        let name_of = |section: &str| {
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
        };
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

    /// Work on the settings window's view when it is open, and draw it.
    pub(in crate::app::state) fn with_view(&mut self, act: impl FnOnce(&mut SettingsView)) {
        if let Some(instance) = self.settings_app.instance.as_mut() {
            act(&mut instance.view);
            instance.handle.invalidate_all();
        }
    }
}
