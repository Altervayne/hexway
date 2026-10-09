//! What the settings window shows, as the app hands it over: the settings as
//! they resolve now (each `config.ini` lock with its line), which keys
//! differ from their defaults, the band and its choices, each hive's hotkey,
//! the save refusal, the history's next steps, the folders, and what a quit
//! would stop. The window keeps no copy of its own: every change comes back
//! through a fresh model.

// -- Crate Imports --
use super::copy;
use crate::config::{BandEntry, EffectiveSettings, HotkeySetting, SettingKey};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;
use crate::ui::start::BandItem;

/// One chip on the band, or one the band could take.
#[derive(Clone, Debug, PartialEq)]
pub struct BandChoice {
    pub entry: BandEntry,
    pub label: String,
    /// A built-in chip's label as a catalog key, so a step that names the
    /// chip follows the language and not the words of the moment.
    pub copy_label: Option<TextKey>,
    /// What it runs, for its glyph; `None` for an entry this build cannot
    /// read.
    pub item: Option<BandItem>,
}

impl BandChoice {
    /// `phrase` with `{chip}` naming this chip: its copy, or its own name.
    pub(in crate::ui) fn named_in(&self, phrase: Phrase) -> Phrase {
        match self.copy_label {
            Some(copy) => phrase.with_copy("chip", copy),
            None => phrase.with("chip", self.label.clone()),
        }
    }
}

/// A hive's hotkey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveHotkey {
    pub id: String,
    pub name: String,
    pub hotkey: HotkeySetting,
}

/// Which folder a folder line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderKind {
    Settings,
    Backups,
    ConfigFile,
    Trust,
}

/// A folder Hexway uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderLine {
    pub kind: FolderKind,
    pub path: String,
}

impl FolderKind {
    /// The folder's name, as About lists it.
    pub(in crate::ui) fn name(self) -> TextKey {
        match self {
            FolderKind::Settings => copy::FOLDER_SETTINGS,
            FolderKind::Backups => copy::FOLDER_BACKUPS,
            FolderKind::ConfigFile => copy::FOLDER_CONFIG_FILE,
            FolderKind::Trust => copy::FOLDER_TRUST,
        }
    }
}

/// The settings window's model.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsModel {
    pub settings: EffectiveSettings,
    /// The keys `settings.ini` holds a value for that differs from what the
    /// key takes without it: the rows that offer a reset.
    pub away_from_default: Vec<SettingKey>,
    /// The `details` tokens `settings.ini` holds that this build cannot read.
    pub unread_details: Vec<String>,
    pub band: Vec<BandChoice>,
    /// What "+ Add" offers: the band's chips not on it now.
    pub band_choices: Vec<BandChoice>,
    pub hive_hotkeys: Vec<HiveHotkey>,
    /// Why `settings.ini` cannot be saved, when it cannot.
    pub save_refusal: Option<Phrase>,
    pub config_file_exists: bool,
    pub folders: Vec<FolderLine>,
    /// What the next Undo and Redo would walk back or forward.
    pub undo_label: Option<Phrase>,
    pub redo_label: Option<Phrase>,
    pub version: String,
    /// A routine is running, so quitting stops it.
    pub routine_running: bool,
    /// The device names of the screens with a bar, whose monitor sections
    /// can lock a bar key there.
    pub bar_screens: Vec<String>,
    /// The language following Windows shows, in its own name.
    pub windows_language: String,
}
