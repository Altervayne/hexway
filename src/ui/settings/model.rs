//! What the settings window shows, as the app hands it over: the settings as
//! they resolve now (each `config.ini` lock with its line), which keys
//! differ from their defaults, the side panel and its choices, each hive's hotkey,
//! the save refusal, the history's next steps, the folders, and what a quit
//! would stop. The window keeps no copy of its own: every change comes back
//! through a fresh model.

// -- Crate Imports --
use super::band_model::{BandLine, BandOffer};
use super::copy;
use super::pictures::PresetLook;
use crate::config::{
    BarKeys, BarProfile, DockEdge, EffectiveBar, EffectiveSettings, HexColour, HexpickSettings, HexsnapSettings, HotkeySetting,
    ScreenBox, SettingKey,
};
use crate::locale::TextKey;
use crate::screen_tools::SoundOffer;
use crate::ui::copy::Phrase;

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

/// A connected screen as the Screens page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenLine {
    /// Its number, from its Windows device name.
    pub number: usize,
    pub device_name: String,
    /// The monitor's own name.
    pub name: Option<String>,
    /// Where it is on the desktop, in physical pixels.
    pub bounds: ScreenBox,
    pub scale_percent: u32,
    /// Its bar, resolved, shown or not.
    pub bar: EffectiveBar,
    /// The keys its bar record writes.
    pub written: BarKeys,
    /// Whether a record could find it again.
    pub identifiable: bool,
    /// The edges the Windows taskbar holds on it, where no bar pops out.
    pub taskbar_edges: Vec<DockEdge>,
    /// Its bar was asked to pop out and another app's bar holds the edge.
    pub pop_out_refused: bool,
    /// Hexway hides the Windows taskbar, which still keeps its edges' hiding
    /// places: a bar on one of `taskbar_edges` stays visible for that.
    pub pop_out_kept_by_taskbar: bool,
    /// Its bar shows, however its settings say, so Start stays reachable.
    pub net_shown: bool,
    /// Its bar, centred, could not centre even the logo: its end reaches the
    /// middle.
    pub cannot_centre: bool,
}

/// A screen's number: the digits ending its Windows device name, as Windows
/// counts its displays, else `fallback`.
pub fn screen_number(device_name: &str, fallback: usize) -> usize {
    let digits: String = device_name
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().unwrap_or(fallback)
}

/// A screen with a setup of its own that is not connected now.
#[derive(Clone, Debug, PartialEq)]
pub struct RememberedScreen {
    /// Its screen record, by id.
    pub record: String,
    pub name: Option<String>,
    pub profile: Option<BarProfile>,
    pub edge: Option<DockEdge>,
    /// The keys its bar record writes.
    pub written: BarKeys,
}

/// What Hexpick's files hold, for the modules' pages and the colour
/// history window: its settings, the colours picked (newest first) and the
/// colours starred (in order); what Hexsnap's file holds, and how the
/// clipboard history stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenToolsFacts {
    pub settings: HexpickSettings,
    pub history: Vec<HexColour>,
    pub favourites: Vec<HexColour>,
    pub snap: SnapFacts,
    pub board: super::module_rows::BoardFacts,
}

/// The space the history's clipboard-only images take, as the history was
/// last read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardSpace {
    pub bytes: u64,
    pub images: usize,
}

/// What Hexsnap's settings and Windows say, for Hexsnap's rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapFacts {
    pub settings: HexsnapSettings,
    /// The clipboard-only images' space; `None` until the history has been
    /// read.
    pub clipboard_space: Option<ClipboardSpace>,
    /// A module's own program, which reaches the history window only from
    /// its chips: the row that opens it is not drawn.
    pub history_link_hidden: bool,
    /// Windows' own option gives the Print Screen key to its Snipping Tool,
    /// so Hexsnap's switch cannot take it.
    pub windows_holds_print_screen: bool,
    /// Where captures go now: the chosen folder as written, else the
    /// Screenshots folder; empty when neither is known.
    pub save_folder: String,
    /// The same for recordings.
    pub record_folder: String,
    /// The folder written in the file is one Hexsnap cannot use, so captures
    /// (or recordings) go to the default folder; the text above is what is
    /// written.
    pub save_folder_refused: bool,
    pub record_folder_refused: bool,
    /// The sound tracks recordings can carry: each one's row is live, the
    /// microphone's saying why it is not.
    pub sound: SoundOffer,
    /// The countdown's own field is open, asked for by its last choice; the
    /// window sets it, the application never does.
    pub countdown_field: bool,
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
    /// The `[quick_settings] icons` tokens `settings.ini` holds that this build
    /// cannot read.
    pub unread_icons: Vec<String>,
    /// The side panel's items as lines.
    pub band: Vec<BandLine>,
    /// What "+ Add" offers: the entries the panel does not hold.
    pub band_choices: Vec<BandOffer>,
    pub hive_hotkeys: Vec<HiveHotkey>,
    /// Every shortcut the Keyboard page lists, and how that page narrows them.
    pub shortcuts: super::ShortcutsModel,
    /// Why `settings.ini` cannot be saved, when it cannot.
    pub save_refusal: Option<Phrase>,
    pub config_file_exists: bool,
    /// `settings.ini` is on disk, so the status line may say it is saved.
    pub settings_file_exists: bool,
    pub folders: Vec<FolderLine>,
    /// What the next Undo and Redo would walk back or forward.
    pub undo_label: Option<Phrase>,
    pub redo_label: Option<Phrase>,
    /// Hexpick's settings, its history and its favourites: a file of its own.
    pub screen_tools: ScreenToolsFacts,
    /// Which modules are added, and how their list in the rail was left.
    pub modules: super::ModulesModel,
    /// Hexway's version, as About's version row says it.
    pub version: String,
    /// This copy is the one Setup installed: About's uninstall row acts.
    pub installed: bool,
    /// What About's Licences group opens.
    pub licences: super::LicenceFacts,
    /// What About says of updates; `None` while nothing looks for them.
    pub updates: Option<super::UpdatesFacts>,
    /// A routine is running, so quitting stops it.
    pub routine_running: bool,
    /// The device names of the screens with a bar, whose monitor sections
    /// can lock a bar key there.
    pub bar_screens: Vec<String>,
    /// The language following Windows shows, in its own name.
    pub windows_language: String,
    /// The connected screens, in Windows' order, and the remembered ones.
    pub screens: Vec<ScreenLine>,
    pub remembered: Vec<RememberedScreen>,
    /// The routines and quick commands, for their page and editors.
    pub editor: super::editor::EditorModel,
    /// Get started shows: the first run, or asked for again from About.
    pub get_started: bool,
    /// Whether Hexway starts with Windows; `None` when that cannot be read.
    pub start_with_windows: Option<bool>,
    /// Another copy of Hexway starts at sign-in too.
    pub start_with_windows_other: bool,
    /// Start shows its first tiles, with no layout of its own yet.
    pub start_seed: bool,
    /// What `config.ini` holds that a handover moves; `None` when it holds
    /// nothing to move.
    pub handover: Option<HandoverFacts>,
    /// The hives, for the hive editor.
    pub hives: Vec<super::editor::HiveLine>,
    /// The person's own presets, in file order.
    pub user_presets: Vec<crate::config::UserPreset>,
    /// The look choosing each preset gives: the built-in ones, then these.
    pub preset_looks: Vec<PresetLook>,
    /// What a preset sets that was set by hand, in `settings.ini` or
    /// `config.ini`, and stays when another is chosen.
    pub set_by_hand: Vec<SettingKey>,
    /// Both grounds of the look, and the one the Colours page previews.
    pub colours: super::colours::ColoursModel,
    /// The export being reviewed, and the import being previewed.
    pub export_review: Option<ExportReview>,
    pub import_preview: Option<ImportPreview>,
    /// The calendar files' states and the world clocks' zones.
    pub calendar: super::status_page::CalendarModel,
    /// Where replacing the Windows taskbar stands.
    pub taskbar: super::taskbar_page::TaskbarFacts,
    /// The person as Start's footer shows them.
    pub account: crate::ui::AccountView,
    /// The shells Terminal can open on this PC, and the one chosen.
    pub terminal: super::TerminalModel,
    /// The main bar's Start button as it last laid it out, for the Start
    /// button page's preview; `None` before it drew or without a main bar.
    pub start_slice: Option<crate::ui::bar::StartSlice>,
    /// The quick ring's items, what one can be made of, and where the person
    /// is among them.
    pub ring: super::ring_page::RingPageModel,
    /// What keeps a dock's icons from growing, beside the settings.
    pub magnify_rest: Option<super::MagnifyRest>,
    /// Why glass shows as solid colour now, while the style is glass.
    pub glass_solid: Option<crate::render::SolidReason>,
}

/// An export before its Save dialog: each part with whether the file takes
/// it, and what the file would carry, worded by the application.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReview {
    pub parts: Vec<(crate::config::BundlePart, bool)>,
    pub lines: Vec<super::ReviewLine>,
}

/// An import before anything is written: what the file brings and leaves
/// out, worded by the application, whether it brings Start pages, and
/// whether they replace the person's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPreview {
    pub lines: Vec<super::ReviewLine>,
    pub has_pages: bool,
    pub replace: bool,
    /// The person's pages and tiles replacing takes out, worded as a list;
    /// empty when it takes nothing, and then Import asks no question.
    pub removes: String,
    /// It brings something: else everything stays out, and only its lines
    /// show, saying why.
    pub can_import: bool,
}

/// What a handover of `config.ini` would move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandoverFacts {
    pub settings: usize,
    pub launchers: usize,
    /// It sets a screen's own bar, so it is not handed over.
    pub screens: bool,
    /// The lines it holds that a handover cannot read, which stay behind.
    pub stays: usize,
}
