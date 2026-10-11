//! The colours' actions from the settings window: a held slider's colour
//! drawn on every surface without a write (the next resolve draws the file's
//! colours again), the look saved as a preset, a preset renamed or deleted,
//! and the colours taken back to Corridor. Each change is one settings step
//! with its Undo on the status line.

// -- Crate Imports --
use super::super::AppState;
use crate::app::theme_choice::palette_with_draft;
use crate::config::{
    SettingKey, StoreOperation, delete_preset, preset_entries, rename_preset, reset_operation,
    save_preset,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{SeedDraft, SettingsAction};

impl AppState {
    /// Carry out a colours action; others are not this file's. Returns
    /// whether it was one.
    pub(in crate::app::state) fn act_on_colour_action(&mut self, action: &SettingsAction) -> bool {
        match action {
            SettingsAction::PreviewSeed(draft) => self.preview_seed(*draft),
            SettingsAction::SavePreset => self.save_look_as_preset(),
            SettingsAction::RenamePreset { id, name } => {
                let label = Phrase::new(copy::STEP_PRESET_RENAMED).with("name", name.clone());
                self.commit_announced(label, rename_preset(id, name));
            }
            SettingsAction::DeletePreset(id) => {
                let store = self.settings.session.store();
                let name = store
                    .look()
                    .user_presets
                    .iter()
                    .find(|preset| &preset.id == id)
                    .and_then(|preset| preset.name.clone())
                    .unwrap_or_default();
                let operations = delete_preset(store, id);
                let label = Phrase::new(copy::STEP_PRESET_DELETED).with("name", name);
                self.commit_announced(label, operations);
            }
            SettingsAction::ResetColours => {
                let operations = [SettingKey::Accent, SettingKey::Surfaces, SettingKey::Text]
                    .into_iter()
                    .filter(|key| self.settings.session.store().setting_text(*key).is_some())
                    .map(reset_operation)
                    .collect();
                self.commit_announced(Phrase::new(copy::STEP_RESET_COLOURS), operations);
            }
            _ => return false,
        }
        true
    }

    /// Draw every surface with `draft` in place of its seed, or with the
    /// colours as they are when it is `None`.
    fn preview_seed(&mut self, draft: Option<SeedDraft>) {
        self.settings.palette = palette_with_draft(&self.settings.effective.look, draft);
        for bar_instance in &self.bars {
            bar_instance.handle.invalidate_all();
        }
        if let Some(instance) = self.settings_app.instance.as_ref() {
            instance.handle.invalidate_all();
        }
        if self.start.visible {
            self.start.handle.invalidate_all();
        }
        if self.flyout.visible {
            self.flyout.handle.invalidate_all();
        }
        self.runs.chip.handle.invalidate_all();
    }

    /// Save the look as it shows as a new preset, numbered after the ones
    /// there are; it is not chosen.
    fn save_look_as_preset(&mut self) {
        let look = &self.settings.effective.look;
        let entries = preset_entries(look);
        let store = self.settings.session.store();
        let number = (store.look().user_presets.len() + 1).to_string();
        let name = self.catalog().fill(copy::PRESET_NAMED, [&number]);
        let held = self.held_ids();
        let (_, operations) = save_preset(
            self.settings.session.store(),
            (&name, look.preset),
            &entries,
            &mut self.record_ids,
            &held,
        );
        let label = Phrase::new(copy::STEP_PRESET_SAVED).with("name", name);
        self.commit_announced(label, operations);
    }

    /// Commit `operations` as one step named `label`, said with its Undo.
    fn commit_announced(&mut self, label: Phrase, operations: Vec<StoreOperation>) {
        if operations.is_empty() {
            return;
        }
        if let Some(serial) = self.commit_settings_change(label.clone(), operations, None, None) {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
    }
}
