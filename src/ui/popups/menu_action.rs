//! What a window list surface's action rows do: a window's, an app's or a
//! hive's menu, the bar's own menu, the run chip's, the Quick Link menu's,
//! the menu of the window a top bar names, and the capture panel's and the
//! naming popover's buttons.

// -- Crate Imports --
use super::app_menu::WindowAct;
use super::quick_link::QuickLinkItem;
use crate::locale::TextKey;
use crate::ui::RunChipAction;

/// What a menu row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    NewWindow,
    PinToBar,
    UnpinFromBar,
    /// Point the pin, whose app is gone, at the app its program is listed
    /// under now.
    UpdatePin,
    PinToStart,
    /// Show the app's program in its folder, selected, in Explorer.
    OpenFileLocation,
    /// The icon Hexway shows for the app, wherever it shows it.
    AppIcon,
    CloseWindow,
    /// Asks first when it would close two or more windows.
    CloseAll,
    /// A hive's menu: bring it forward in its mode, or in the other once.
    BringForward,
    BringForwardOther,
    PutBack,
    SaveArrangement,
    /// The naming popover over the hive's plate.
    RenameHive,
    EditHive,
    /// A member window's menu: the editor of the hive whose button key is
    /// this.
    EditHiveOf(u64),
    DeleteHive,
    HiveIcon,
    /// A window's menu: make a hive of it, or of the windows the capture
    /// panel ticks; add the window the menu showed (`window`, by handle bits,
    /// of the process `process`) to the hive whose button key is `hive`, or
    /// take it out of that hive.
    NewHiveFromWindow,
    NewHiveFromOpen,
    AddToHive {
        hive: u64,
        window: isize,
        process: u32,
    },
    RemoveFromHive {
        hive: u64,
        window: isize,
        process: u32,
    },
    /// Open the editor of that hive with the name field of the member the
    /// window stands for open.
    NameInHive {
        hive: u64,
        window: isize,
        process: u32,
    },
    /// A hive card's: open the installed app of the closed member whose key
    /// within the hive is this, or pick the window a guessed one is.
    OpenMember(u64),
    PickMember(u64),
    /// The bar's menu: Task Manager, Hexway's settings, moving the bar.
    OpenTaskManager,
    OpenHexwaySettings,
    MoveBar,
    /// A hive of every window on the bar's screen.
    HiveAllOnScreen,
    /// The status cluster's menu: Windows' network, sound and power settings,
    /// and its volume per app.
    NetworkSettings,
    SoundSettings,
    /// Windows' language settings, from the language's indicator.
    LanguageSettings,
    PowerSettings,
    VolumeMixer,
    /// The media controls' menu: the player's window, or the player kept off
    /// the bar.
    GoToPlayer,
    HidePlayer,
    /// The capture panel's and the naming popover's own buttons.
    CreateHive,
    Done,
    Cancel,
    /// A window's menu: show the watch's choices, or a button's windows to
    /// pick one from; show the choices for the window with handle bits
    /// `window`; watch it until it closes or until its title changes, or
    /// stop watching it; and go back a level.
    Watch,
    WatchWindow(isize),
    WatchUntilCloses(isize),
    WatchUntilTitle(isize),
    StopWatching(isize),
    WatchBack,
    /// The Notifications element's menu: show Quiet mode's lengths, turn it
    /// on for the one at this place, or off; show Focus's lengths, start it
    /// for these minutes, or end it; open Windows' notification settings;
    /// and go back a level.
    QuietChoices,
    QuietFor(u8),
    QuietOff,
    FocusChoices,
    FocusFor(u32),
    FocusEnd,
    NotificationSettings,
    LevelBack,
    /// Hexway's own menu for a tray icon: put it on the bar or among the
    /// hidden icons, give one of Windows' own icons back its default place,
    /// or open the tray's settings.
    TrayShowOnBar,
    TrayMoveHidden,
    TrayUseDefault,
    TraySettings,
    /// The run chip's menu: answer the run as the chip's own buttons do, or
    /// open the routine's editor, on the paused step while the run waits.
    AnswerRun(RunChipAction),
    EditRunRoutine,
    /// The Quick Link menu's: one of its items.
    QuickLink(QuickLinkItem),
    /// A window button menu's jump list item, by its place among the items
    /// the menu shows; the "more" row of its section at this place, which
    /// opens the rest beside it; and an item's own "Remove from this list".
    JumpItem(u16),
    JumpMore(u8),
    JumpRemove(u16),
    /// The menu of the window a top bar names: one of its rows.
    Window(WindowAct),
    /// A line of one of the app's own menus, by its place among the lines the
    /// menu knows: one that does something, and one that opens a submenu.
    AppLine(u16),
    AppSubmenu(u16),
}

impl MenuAction {
    /// The question the row asks with Shift held, naming Windows' other
    /// way; none for a row Shift does not change.
    pub(super) fn shifted_question(self) -> Option<TextKey> {
        match self {
            MenuAction::QuickLink(item) => item.shifted_question(),
            _ => None,
        }
    }

    /// What the accept button of the row's confirm says, when not "Close
    /// all".
    pub(super) fn accept_word(self) -> Option<TextKey> {
        match self {
            MenuAction::QuickLink(item) => item.verb(),
            _ => None,
        }
    }

    /// Whether the row opens a submenu beside the menu.
    pub fn opens_submenu(self) -> bool {
        matches!(self, MenuAction::QuickLink(QuickLinkItem::ShutDownOrSignOut) | MenuAction::JumpMore(_) | MenuAction::AppSubmenu(_))
    }
}
