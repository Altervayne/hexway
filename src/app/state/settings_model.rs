//! What the settings window is handed after every change: the settings as
//! they resolve now, which keys differ from their defaults, the band and the
//! chips it could take, each hive's hotkey, why saving is refused, the
//! folders, the history's next steps, and whether a routine runs.

// -- Crate Imports --
use super::AppState;
use super::command_content::builtin_label;
use super::hive_words::SUGGESTED_NAME;
use super::routine_plan::action_named;
use crate::config::{
    BandEntry, Details, SettingKey, TileTarget, default_config_path, default_trust_path,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{CANNOT_SAVE, save_refusal_reason};
use crate::ui::{BandChoice, BandItem, FolderKind, FolderLine, HiveHotkey, SettingsModel};

/// The built-in actions a band chip can run, in the order "+ Add" offers them.
const BUILTINS: [&str; 6] = [
    "lock",
    "show_desktop",
    "snip",
    "settings",
    "hexway_settings",
    "hexway_config",
];

impl AppState {
    /// The settings window's model now.
    pub(super) fn settings_model(&self) -> SettingsModel {
        let store = self.settings.session.store();
        let effective = &self.settings.effective;
        let band: Vec<BandChoice> = effective
            .start_band
            .iter()
            .map(|entry| self.band_choice(entry))
            .collect();
        let mut candidates: Vec<BandEntry> = BUILTINS
            .iter()
            .map(|token| BandEntry::Builtin((*token).to_owned()))
            .collect();
        let records = store.start();
        candidates.extend(
            records
                .commands()
                .iter()
                .map(|command| BandEntry::Command(command.id.clone())),
        );
        candidates.extend(
            records
                .routines()
                .iter()
                .map(|routine| BandEntry::Routine(routine.id.clone())),
        );
        let band_choices = candidates
            .iter()
            .filter(|entry| !effective.start_band.contains(entry))
            .map(|entry| self.band_choice(entry))
            .collect();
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
        SettingsModel {
            settings: effective.clone(),
            away_from_default: effective.away_from_default(),
            unread_details,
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
            save_refusal,
            config_file_exists: self.settings.config_file_bytes.is_some(),
            folders: self.folder_lines(),
            undo_label: self.settings_app.history.undo_label().cloned(),
            redo_label: self.settings_app.history.redo_label().cloned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            routine_running: self.runs.runner.is_running(),
            bar_screens: self
                .bars
                .iter()
                .map(|bar| bar.monitor_device_name.clone())
                .collect(),
            windows_language: self.language.windows_choice_name(),
            screens,
            remembered,
        }
    }

    /// A band entry as the settings window lists it.
    fn band_choice(&self, entry: &BandEntry) -> BandChoice {
        let records = self.settings.session.store().start();
        let copy_label = match entry {
            BandEntry::Builtin(token) if action_named(token).is_some() => {
                builtin_label(token).map(|(name, _)| name)
            }
            _ => None,
        };
        let (label, item) = match entry {
            BandEntry::Builtin(token) => match (action_named(token), copy_label) {
                (Some(action), Some(name)) => {
                    let label = self.catalog().text(name).to_owned();
                    let item = BandItem::Action {
                        label: label.clone(),
                        action,
                    };
                    (label, Some(item))
                }
                _ => (entry.text(), None),
            },
            BandEntry::Command(id) => {
                match records.commands().iter().find(|command| command.id == *id) {
                    Some(command) => (
                        command.name.clone(),
                        Some(BandItem::Command(TileTarget::Command(id.clone()))),
                    ),
                    None => (entry.text(), None),
                }
            }
            BandEntry::Routine(id) => {
                match records.routines().iter().find(|routine| routine.id == *id) {
                    Some(routine) => (
                        routine.name.clone(),
                        Some(BandItem::Command(TileTarget::Routine(id.clone()))),
                    ),
                    None => (entry.text(), None),
                }
            }
            BandEntry::Unreadable(text) => (text.clone(), None),
        };
        BandChoice {
            entry: entry.clone(),
            label,
            copy_label,
            item,
        }
    }

    /// The folders and files Hexway uses, as About lists them.
    fn folder_lines(&self) -> Vec<FolderLine> {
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

    /// Hand the settings window a fresh model, when it is open; it draws at
    /// its next paint.
    pub(super) fn refresh_settings_window(&mut self) {
        if self.settings_app.instance.is_none() {
            return;
        }
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let catalog = self.catalog();
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.set_catalog(catalog);
            instance.view.set_model(model);
            instance.view.set_style(style);
            instance.follow_own_icon(&self.render_device, &self.settings.palette);
            instance.handle.invalidate_all();
        }
    }
}
