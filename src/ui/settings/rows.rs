//! Every row of the settings app as data: its page and group, its label and
//! help line, the words search finds it by (Windows' own included), the key
//! it writes, and its control. Pages, search and drawing all read this one
//! table, so a row is described once.

// -- Crate Imports --
use super::copy::{self, RowCopy};
use super::look_rows::{APPEARANCE, BAR};
use super::other_rows::{ABOUT, COMMANDS, GET_STARTED, HIVES, KEYBOARD, SETUP, START};
use super::pages::Page;
use super::screen_rows::SCREENS;
use crate::config::{BarModule, Detail, SettingKey};
use crate::locale::TextKey;

/// A row of the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum RowId {
    Preset,
    Form,
    BarStyle,
    StartStyle,
    Detail(Detail),
    Accent,
    CustomAccent,
    Thickness,
    Width,
    Motion,
    WindowButtons,
    Grouping,
    ShowPins,
    WideExpand,
    PreviewDelay,
    ClockSeconds,
    SampleInterval,
    OpenStart,
    EditLayout,
    LockLayout,
    Band,
    StartHotkey,
    HiveMode,
    Outlines,
    MemberTabs,
    PutBackHotkey,
    /// A hive's hotkey, by its place in the model's list.
    HiveHotkey(usize),
    ConfigFile,
    Locks,
    Backups,
    ResetAll,
    Folders,
    WindowsTaskbar,
    Quit,
    Language,
    /// The page's own "Reset ... to defaults" row.
    ResetPage(Page),
    ScreenMap,
    ScreenBar,
    ScreenEdge,
    ScreenThickness,
    ScreenWidth,
    ScreenForm,
    ScreenContent,
    /// A module's switch on a custom bar.
    ScreenModule(BarModule),
    ScreenWindows,
    EdgeEverywhere,
    NewScreens,
    NotConnected,
    ScreenVisibility,
    RevealDelay,
    HideDelay,
    HiddenLook,
    CorridorOnLine,
    AttentionReveal,
    /// Which windows every bar lists, unless a screen chooses its own.
    WindowScope,
    IslandsReveal,
    KeepStatusVisible,
    HotkeyScreen,
    Fullscreen,
    /// The Commands and routines page: a routine or command of the list, by
    /// its place in it, the two buttons that make one, and a row of the open
    /// record's editor.
    EditorItem(usize),
    NewRoutine,
    NewCommand,
    Editor(super::editor::EditorRow),
    /// Get started's own rows, and About's way back to it.
    Welcome,
    StartEmpty,
    OpenScreens,
    StartWithWindows,
    WayBack,
    FinishGetStarted,
    ShowGetStarted,
    /// Hand `config.ini` over to Hexway's own settings.
    Handover,
    /// Write the setup to a file, and read one in.
    ExportSetup,
    ImportSetup,
    /// The export's review: its parts, what the file would carry, and its
    /// way on or out.
    ExportParts,
    ExportLines,
    ExportSave,
    ExportCancel,
    /// The import's preview: what the file brings and leaves out, how its
    /// Start pages arrive, and its way on or out.
    ImportLines,
    ImportMode,
    ImportConfirm,
    ImportCancel,
    /// Move the pictures nothing uses aside, and put them back.
    RemoveUnusedPictures,
    RestorePictures,
    /// The Start button: Appearance's way to its page, the page's way back,
    /// how it looks, what it shows, its glyph, letters and picture, where a
    /// picture filling it sits, and the line under it.
    StartButtonPage,
    StartButtonBack,
    StartButtonCrops,
    StartButton,
    StartButtonGlyphs,
    StartButtonLetters,
    StartButtonPicture,
    StartButtonCrop,
    StartButtonUnderline,
    /// The colours: Appearance's surfaces and its way to the Colours page,
    /// that page's rows, and the person's presets by their place.
    Surfaces,
    CustomizeColours,
    ColoursBack,
    ThemePreview,
    Seed(super::colours::Seed),
    ThemeChecks,
    ObjectColours,
    AddObjectColour,
    SavePreset,
    ResetColours,
    UserPreset(usize),
    /// The hive editor: the list of hives (or the note when none), and the open hive's rows.
    NoHives,
    HiveItem(usize),
    HiveName,
    HiveColour,
    HiveOwnMode,
    HiveMember(usize),
    HiveArrangement,
    HiveSaveArrangement,
    HiveBringForward,
    HiveDelete,
    /// The Calendar page's rows, its way in and back, and the Bar page's order.
    CalendarPage,
    CalendarBack,
    CalendarFiles,
    Agenda,
    NextEvent,
    WorldClocks,
    WorldPlace,
    OnTheBar,
}

/// What a row draws as its control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Control {
    /// One of these labels.
    Segmented(&'static [TextKey]),
    Switch,
    Checkbox,
    /// The curated accents, then Custom.
    Swatches,
    /// A `#RRGGBB` field with the guard's verdict under it.
    HexField,
    /// A chord with Change and Clear.
    Hotkey,
    /// The band's chips as a list.
    BandList,
    /// A button doing what its label says.
    Button(TextKey),
    /// Lines of text with an action each: locks, folders.
    Lines,
    /// A button that opens the inline confirm.
    Confirm(TextKey),
    /// The languages, Windows' first: one per line.
    Languages,
    /// One of these, one per line.
    Radio(&'static [TextKey]),
    /// The connected screens, each with its bar, and Identify.
    ScreenMap,
    /// Four edges round a screen.
    EdgeCross,
    /// Nothing: the label and help say it all.
    Note,
    /// The editors' controls: a text field, a path field with Browse, a list
    /// to pick from, a step's glyph buttons, the kinds a new step starts
    /// from, a step's zone picker and the layout stage.
    TextField,
    PathField(crate::ui::start::PathKind),
    Choices,
    StepActions,
    KindChips,
    ZonePicker,
    LayoutStage,
    /// The colours' own controls: the preview, a seed's field and sliders,
    /// the checks, the object colours, a user preset's field and buttons.
    Theme,
    /// The hive editor's own controls: a hive's Edit, the name field, the
    /// colours, a member's buttons, the arrangement map.
    HiveEditor,
    /// The calendar files, the world clocks and the bar's order: own lines.
    Status,
}

/// One row's description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct RowSpec {
    pub(in crate::ui) id: RowId,
    pub(in crate::ui) group: TextKey,
    /// `None` when the row's label is a name it takes from the model.
    pub(in crate::ui) label: Option<TextKey>,
    pub(in crate::ui) help: Option<TextKey>,
    /// More words search finds the row by, Windows' among them.
    pub(in crate::ui) keywords: TextKey,
    /// The setting as the history names it inside a step.
    pub(in crate::ui) step: Option<TextKey>,
    pub(in crate::ui) key: Option<SettingKey>,
    pub(in crate::ui) control: Control,
}

pub(super) const fn row(
    id: RowId,
    copy: RowCopy,
    key: Option<SettingKey>,
    control: Control,
) -> RowSpec {
    RowSpec {
        id,
        group: copy.group,
        label: copy.label,
        help: copy.help,
        keywords: copy.keywords,
        step: copy.step,
        key,
        control,
    }
}

pub(super) const ON_OFF: Control = Control::Switch;
pub(super) const STYLES: Control = Control::Segmented(copy::STYLE_CHOICES);

/// The rows of `page`, in order. The Keyboard page's hive rows come from the
/// model, after these.
pub(in crate::ui) fn page_rows(page: Page) -> &'static [RowSpec] {
    match page {
        Page::GetStarted => GET_STARTED,
        Page::Appearance => APPEARANCE,
        Page::Screens => SCREENS,
        Page::Bar => BAR,
        Page::Start => START,
        Page::Commands => COMMANDS,
        Page::Hives => HIVES,
        Page::Calendar => super::status_page::CALENDAR,
        Page::Keyboard => KEYBOARD,
        Page::Setup => SETUP,
        Page::About => ABOUT,
        Page::Colours => super::colours::COLOURS,
        Page::StartButton => super::colours::START_BUTTON_PAGE,
    }
}

/// A hive's hotkey row, for the Keyboard page.
pub(in crate::ui) const HIVE_HOTKEY: RowSpec = row(
    RowId::HiveHotkey(0),
    copy::HIVE_HOTKEY,
    None,
    Control::Hotkey,
);

/// The row `id` is on its own page, or on the Keyboard page for a hive.
pub(in crate::ui) fn spec_of(id: RowId) -> Option<RowSpec> {
    if let RowId::HiveHotkey(index) = id {
        return Some(RowSpec {
            id: RowId::HiveHotkey(index),
            ..HIVE_HOTKEY
        });
    }
    if let Some(spec) = super::colours::model_spec(id) {
        return Some(spec);
    }
    Page::ALL
        .into_iter()
        .flat_map(page_rows)
        .find(|spec| spec.id == id)
        .copied()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Control, page_rows};
    use crate::ui::settings::pages::Page;

    #[test]
    fn a_row_appears_once_on_each_page_and_every_choice_has_a_label() {
        for page in Page::ALL {
            let rows = page_rows(page);
            for (index, spec) in rows.iter().enumerate() {
                assert!(
                    rows[index + 1..].iter().all(|other| other.id != spec.id),
                    "{page:?} {:?}",
                    spec.id
                );
                if let Control::Segmented(options) = spec.control {
                    assert!(options.len() >= 2, "{:?}", spec.id);
                }
                assert!(spec.label.is_some(), "{:?}", spec.id);
            }
        }
    }
}
