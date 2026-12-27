//! What the settings window is handed after every change: the settings as
//! they resolve now, which keys differ from their defaults, the side panel
//! and what it could take, each hive's hotkey, why saving is refused, the
//! folders, the history's next steps, whether a routine runs, and the look
//! on both grounds.

// -- Crate Imports --
use super::AppState;
use super::bar_parts::bar_screens;
use super::settings_window::Pane;
use super::hive_words::SUGGESTED_NAME;
use crate::app::licence_beside::licence_facts;
use crate::app::theme_choice::{colours_model, preset_samples};
use crate::app::uninstall::is_installed_copy;
use crate::config::{Details, SettingKey, StatusIcons, default_config_path, default_trust_path, set_by_hand};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{CANNOT_SAVE, save_refusal_reason};
use crate::ui::{FolderKind, FolderLine, HiveHotkey, ModulesModel, RecordOpen, SettingsModel, ShortcutsModel};

impl AppState {
    /// The settings window's model now.
    pub(super) fn settings_model(&self) -> SettingsModel {
        let store = self.settings.session.store();
        let effective = &self.settings.effective;
        let (band, band_choices) = self.settings_side();
        let unread_details = store
            .setting_text(SettingKey::Details)
            .map(|raw| Details::unread_tokens(&raw))
            .unwrap_or_default();
        let save_refusal = self
            .settings
            .session
            .save_refusal()
            .or_else(|| self.settings.writer_refusal.clone())
            .map(|refusal| {
                Phrase::new(CANNOT_SAVE).with_phrase("reason", save_refusal_reason(&refusal))
            });
        let (screens, remembered) = self.screen_lines();
        let (undo_label, redo_label) = self.newest_step_labels();
        SettingsModel {
            settings: effective.clone(),
            away_from_default: effective.away_from_default(),
            unread_details,
            unread_icons: store
                .setting_text(SettingKey::QuickIcons)
                .map(|raw| StatusIcons::unread_tokens(&raw))
                .unwrap_or_default(),
            band,
            band_choices,
            hive_hotkeys: store
                .hives()
                .iter()
                .map(|hive| HiveHotkey {
                    id: hive.id.clone(),
                    name: hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
                    hotkey: hive.hotkey,
                })
                .collect(),
            shortcuts: ShortcutsModel::new(self.shortcut_lines()),
            save_refusal,
            config_file_exists: self.settings.config_file_bytes.is_some(),
            settings_file_exists: self.settings.session.has_file(),
            folders: self.folder_lines(),
            undo_label,
            redo_label,
            screen_tools: self.screen_tools_facts(),
            modules: ModulesModel::new(self.modules, self.screens.state.modules_list_closed, self.record_unread),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            routine_running: self.runs.runner.is_running(),
            installed: is_installed_copy(),
            licences: licence_facts(),
            updates: self.update_facts(),
            bar_screens: bar_screens(&self.bars),
            windows_language: self.language.windows_choice_name(),
            screens,
            remembered,
            editor: self.editor_model(),
            get_started: self.settings_app.get_started,
            start_with_windows: self.settings_app.sign_in.starts(),
            start_with_windows_other: self.settings_app.sign_in.other_starts(),
            start_seed: store.start().shows_seed(),
            handover: self.handover_facts(),
            user_presets: store.look().user_presets.clone(),
            preset_looks: preset_samples(&self.settings.config_file.look, store.look(), self.settings.system_uses_light),
            set_by_hand: set_by_hand(&self.settings.config_file.look, store.look(), &effective.look),
            colours: colours_model(&effective.look, None),
            hives: self.hive_lines(),
            export_review: self.export_review(),
            import_preview: self.import_preview(),
            taskbar: self.taskbar_facts(),
            calendar: self.calendar_settings_model(),
            account: self.account_view(),
            terminal: self.terminal_model(),
            start_slice: self.main_start_slice(),
            magnify_rest: self.magnify_rest,
            glass_solid: self.glass.solid_said(),
            ring: self.ring_page_model(),
        }
    }

    /// The folders and files Hexway uses, as About lists them.
    pub(super) fn folder_lines(&self) -> Vec<FolderLine> {
        let line = |kind: FolderKind, path: Option<std::path::PathBuf>| {
            path.map(|path| FolderLine {
                kind,
                path: path.to_string_lossy().into_owned(),
            })
        };
        let paths = self.settings.paths.as_ref();
        [
            line(
                FolderKind::Settings,
                paths.and_then(|paths| paths.folder().map(std::path::Path::to_path_buf)),
            ),
            line(
                FolderKind::Backups,
                paths.and_then(|paths| paths.backup_directory.clone()),
            ),
            line(
                FolderKind::ConfigFile,
                default_config_path()
                    .and_then(|path| path.parent().map(std::path::Path::to_path_buf)),
            ),
            line(
                FolderKind::Trust,
                default_trust_path()
                    .and_then(|path| path.parent().map(std::path::Path::to_path_buf)),
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Hand the settings window and the editor window a fresh model, each
    /// that is open; they draw at their next paint. The editor window holding
    /// a hive names the bar's history in its caption, which its Undo walks.
    pub(super) fn refresh_settings_window(&mut self) {
        if Pane::ALL.into_iter().all(|pane| self.settings_app.pane(pane).is_none()) {
            return;
        }
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let catalog = self.catalog();
        let bar_undo = self.windows.bar_history.undo_label().cloned();
        for pane in Pane::ALL {
            let Some(instance) = self.settings_app.pane_mut(pane) else {
                continue;
            };
            let mut model = model.clone();
            if matches!(instance.view.record_open(), Some(RecordOpen::Hive(_))) {
                model.undo_label = bar_undo.clone();
                model.redo_label = None;
            }
            instance.view.set_catalog(catalog);
            instance.view.set_model(model);
            instance.view.set_style(style);
            instance.handle.invalidate_all();
        }
        self.retitle_record_window();
        self.refresh_modules_window(false);
    }
}
