//! The name of every row of the settings app: what the row table, the
//! targets, the values and the drawing all refer to a row by.

// -- Crate Imports --
use super::super::pages::Page;
use crate::config::{BarModule, Detail};

/// A row of the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum RowId {
    Preset,
    Form,
    BarStyle,
    StartStyle,
    Material,
    Detail(Detail),
    Accent,
    CustomAccent,
    Thickness,
    Width,
    Motion,
    /// Where Start and the windows sit on every top or bottom bar, and on the
    /// selected screen's.
    Alignment,
    ScreenAlignment,
    /// Where the media controls sit on a left-aligned and on a centred bar.
    MediaPlace,
    CentredMediaPlace,
    WindowButtons,
    Grouping,
    ShowPins,
    WideExpand,
    PreviewDelay,
    MinimizedPreviews,
    ClockSeconds,
    /// The bar's far corner is the Show desktop button.
    ShowDesktopButton,
    SampleInterval,
    OpenStart,
    EditLayout,
    LockLayout,
    /// The side of Start the side panel runs down, and its items.
    PanelSide,
    Band,
    /// The shell Terminal opens, and the last line of its list: a quick
    /// command of the person's own, with its Change.
    TerminalOpens,
    TerminalCustom,
    StartHotkey,
    HiveMode,
    Outlines,
    MemberTabs,
    PutBackHotkey,
    /// A hive's hotkey, by its place in the model's list, and what the
    /// Keyboard page says while there is no hive.
    HiveHotkey(usize),
    HiveHotkeysEmpty,
    /// The Keyboard page's list: the search-only row that stands for it, a
    /// shortcut with no row of its own by its place in the model's lines,
    /// the search field, Find by keys, the filter, and Clear.
    ShortcutList,
    Shortcut(usize),
    ShortcutSearch,
    ShortcutFind,
    ShortcutFilter,
    ShortcutClear,
    ConfigFile,
    Locks,
    Backups,
    ResetAll,
    Folders,
    Quit,
    /// About's Installation group: Hexway's version, and the uninstaller.
    Version,
    Uninstall,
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
    Editor(super::super::editor::EditorRow),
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
    /// The Quick settings page: the Bar page's way to it, the cluster's
    /// icons, the network's name and the Bluetooth guard, the volume's
    /// gestures and mixer, the media controls on the bar, their titles and
    /// stay, and the players kept off the bar.
    QuickSettingsPage,
    /// The Tray page: the Bar page's way to it, and the icons with their
    /// moves.
    TrayPage,
    TrayIcons,
    /// The Windows taskbar page: Get started's way to it, the switch, the
    /// flow's rows, the trial's answers, the way back and Windows' own
    /// taskbar settings.
    TaskbarPage,
    ReplaceTaskbar,
    TaskbarChanges,
    TaskbarChecklist,
    ReplaceNow,
    NotNow,
    KeepTaskbar,
    BringTaskbarBack,
    TaskbarWayBack,
    TaskbarWindows,
    VolumeWheel,
    MiddleClick,
    VolumePerApp,
    MediaControls,
    MediaTitles,
    MediaLinger,
    HiddenPlayers,
    StatusIcon(crate::config::StatusIcon),
    NetworkName,
    BluetoothGuard,
    /// The personality: the living mark, the calm on energy saver, and the startup reveal.
    LivingMark,
    CalmOnSaver,
    StartupReveal,
    /// Where Start sits on a screen in dock form, whether the dock's icons
    /// grow under the pointer, and what it does for a window.
    DockStart,
    Magnification,
    DockRoom,
    Shelf,
    /// The indicators name the apps; Quiet mode while presenting, its shortcut, and the way to Windows' Do not disturb.
    IndicatorApps,
    QuietPresenting,
    QuietHotkey,
    QuietWindows,
    /// The shortcuts to the tray's panel, through a dock's screen, and to the modules' history.
    TrayHotkey,
    StepHotkey,
    HistoryHotkey,
    /// The shortcut that opens the quick ring; its page's side button and which one,
    /// items, shape, size, and the filter and name field of its sheet.
    RingHotkey,
    RingSideButton,
    RingSideChoice,
    RingItems,
    RingShape,
    RingSize,
    RingFilter,
    RingName,
    /// The Screen tools page: Hexpick's shortcut and copy format, Hexspan's
    /// shortcut, unit and edge snapping.
    PickHotkey,
    CopyFormat,
    MeasureHotkey,
    RulerUnit,
    SnapToEdges,
    /// Hexsnap's rows: its shortcut, Print Screen and the Windows page that
    /// holds it, what Snip opens, whether captures are saved and where, what
    /// a capture opens after it, smart selection's controls, edge snapping; and the recording rows: the folder, the
    /// countdown, the two sound switches and the pointer.
    SnapHotkey,
    PrintScreen,
    PrintScreenWindows,
    SnipOpens,
    SaveCaptures,
    SaveFolder,
    AfterCapture,
    FindControls,
    HexsnapSnapToEdges,
    RecordFolder,
    Countdown,
    Microphone,
    SystemSound,
    Pointer,
    Clicks,
    /// The History group: whether text read from the screen is kept, the space
    /// the clipboard-only images take, and the way to the history window.
    KeepHistoryText,
    ClipboardImages,
    ManageHistory,
    /// The Windows key switches: the key alone opens Hexway's Start, and the
    /// Win chords follow Hexway's bar; on the Windows taskbar page and the
    /// Keyboard page alike. The apps that keep the key.
    WinKeyStart,
    WinKeyShortcuts,
    LeaveWinKeyTo,
    /// Start's mirror of the name and picture its footer shows, the layout
    /// they sit in, and the notch's picture size.
    AccountName,
    AccountPicture,
    AccountLayout,
    NotchSize,
    /// The Start button: Appearance's way to its page, the preview, what it
    /// shows, the line under it and the search field, its glyph, letters and
    /// picture, whether a picture fills it, and where a filling one sits.
    StartButtonPage,
    StartButtonPreview,
    StartButton,
    StartButtonUnderline,
    StartButtonSearch,
    StartButtonGlyphs,
    StartButtonLetters,
    StartButtonPicture,
    StartButtonFill,
    StartButtonCrop,
    /// The colours: Appearance's surfaces and its way to the Colours page,
    /// that page's mode and other rows, and the person's presets by their
    /// place.
    Surfaces,
    Mode,
    CustomizeColours,
    ThemePreview,
    Seed(super::super::colours::Seed),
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
    HiveDelete,
    /// The editor window's own hive rows: its mark and Icon..., "+ Add an
    /// open window" and the windows it lists, the routine that reopens its
    /// closed windows and the routines to pick from, and the line a hive
    /// gone from the file leaves. Its shortcut is its `HiveHotkey` row.
    HiveIcon,
    HiveAddWindow,
    HiveWindows,
    HiveReopens,
    HiveReopensList,
    HiveGone,
    /// The Calendar page's rows, its way in, and the Bar page's order.
    CalendarPage,
    CalendarFiles,
    Agenda,
    NextEvent,
    WorldClocks,
    WorldPlace,
    /// The world clock cities, browsed and narrowed by the place field.
    WorldCities,
    OnTheBar,
}
