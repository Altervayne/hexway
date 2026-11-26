//! The colours' actions from the settings window: a held slider's colour
//! drawn on every surface without a write (the next resolve draws the file's
//! colours again), the look saved as a preset, a preset renamed or deleted,
//! and the colours taken back to Corridor on the dark ground. Each change is
//! one settings step with its Undo on the status line.

// -- Crate Imports --
use super::super::AppState;
use crate::app::theme_choice::{colours_model, live_ground, palette_with_draft};
use crate::config::{
    SettingKey, SettingsStore, StoreOperation, delete_preset, preset_entries, rename_preset, reset_operation,
    save_preset,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{SeedDraft, SettingsAction};

/// The keys Reset colours takes out: the accent, both grounds' surfaces and
/// text, and the mode.
const RESET_KEYS: [SettingKey; 6] = [
    SettingKey::Accent,
    SettingKey::Surfaces,
    SettingKey::Text,
    SettingKey::Mode,
    SettingKey::LightSurfaces,
    SettingKey::LightText,
];

/// The operations taking out the colour keys `store` holds.
fn reset_colours(store: &SettingsStore) -> Vec<StoreOperation> {
    RESET_KEYS
        .into_iter()
        .filter(|key| store.setting_text(*key).is_some())
        .map(reset_operation)
        .collect()
}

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
                let operations = reset_colours(self.settings.session.store());
                self.commit_announced(Phrase::new(copy::STEP_RESET_COLOURS), operations);
            }
            _ => return false,
        }
        true
    }

    /// Draw every surface with `draft` in place of its seed, or with the
    /// colours as they are when it is `None`. A draft of the ground not drawn
    /// now shows only in the Colours page's preview.
    fn preview_seed(&mut self, draft: Option<SeedDraft>) {
        let look = &self.settings.effective.look;
        self.settings.palette = palette_with_draft(look, draft, live_ground(look));
        let colours = colours_model(look, draft);
        for bar_instance in &self.bars {
            bar_instance.handle.invalidate_all();
        }
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.set_colours(colours);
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::reset_colours;
    use crate::config::{StoreOperation, store_from_text};

    #[test]
    fn reset_takes_out_the_mode_and_both_grounds_seeds_in_one_step_and_keeps_tile_colours() {
        let store = store_from_text(
            "[colors]\naccent = ion\nmode = light\nlight_surfaces = fog\nlight_text = #1F1B16\nobject_colors = #3F6B66\n",
        );
        let removed: Vec<String> = reset_colours(&store)
            .into_iter()
            .map(|operation| match operation {
                StoreOperation::RemoveKey { key, .. } => key,
                other => panic!("only removals: {other:?}"),
            })
            .collect();
        assert_eq!(removed, ["accent", "mode", "light_surfaces", "light_text"]);
        assert!(reset_colours(&store_from_text("")).is_empty(), "nothing to take out");
    }
}
