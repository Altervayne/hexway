//! The widget contract every bar element implements: draw its content within
//! the frame the layout assigns (the bar draws plates; a widget draws content
//! only), say whether it answers the pointer, and report what a click on it
//! should do. Footprints live in the bar's metrics table, not on the widget.

// -- Crate Imports --
use crate::config::{Module, ModuleSet};
use crate::render::{Error as RenderError, RenderContext};
use crate::ui::bar::WidgetFrame;
use crate::ui::status::IndicatorKind;
use crate::ui::widgets::MediaPart;

// ################
// # Widget state #
// ################

/// The transient interaction state the bar hands a widget at draw time. The bar
/// owns hover/press; a widget only renders what it is told, staying a pure
/// `&self` drawer with no interior mutability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WidgetState {
    pub hovered: bool,
    pub pressed: bool,
    /// The Start this widget opened is on screen.
    pub open: bool,
}

// #################
// # Widget action #
// #################

/// What a completed click on a widget asks the application to do. The widget only
/// describes the intent; `app` performs it and `platform` holds the actual call,
/// so `ui` stays side-effect-free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetAction {
    None,
    /// Run one of the built-in quick actions. Carried as a small `Copy` enum
    /// rather than a target string: these are compiled behaviours, not
    /// config-driven launches.
    RunQuickAction(QuickAction),
    /// Open Start. The bar's Start button reports this: Start opens against it.
    OpenStart,
    /// Open the calendar. The bar's clock reports this: it opens against it.
    OpenCalendar,
    /// Open the quick settings panel, from the status cluster.
    OpenQuickSettings,
    /// Open the media panel, from the media controls' title area.
    OpenMedia,
    /// A media button on the bar: act on Windows' current session, with no
    /// panel and no focus.
    Media(MediaPart),
    /// Open Windows' notification center, from the Notifications element.
    OpenNotifications,
    /// Open the modules history, from the History element.
    OpenHistory,
    /// Open Windows' settings page for what a device in use's indicator shows.
    OpenPrivacy(IndicatorKind),
    /// Take the next keyboard layout, from the language's indicator.
    NextKeyboardLayout,
    /// Open the tray's hidden icons, from the chevron.
    OpenTray,
    /// A left click on a tray icon, by its id.
    TrayIcon(u64),
    /// Stop the recording, keeping its file, from the bar's red dot.
    StopRecording,
    /// Show the run chip, or put it away again, from a top bar's cell for
    /// the run.
    CallRunChip,
    /// Bring the watched window forward, from a top bar's watch cell.
    ShowWatched,
    /// A menu of the window a top bar names, from its name or one of its own
    /// entries: it opens on the press, and the click does nothing more.
    OpenAppMenu(AppMenuPart),
}

/// What of a top bar opens a menu of the window it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMenuPart {
    /// The name: the window's menu.
    Name,
    /// The entry of the app's own menu bar shown at this place.
    Entry(u8),
    /// The double arrow: the entries with no room of their own.
    Rest,
}

// ################
// # Quick action #
// ################

/// A built-in action Start can run, distinct from launching a configured
/// application. `Copy`: unlike a launch target it carries no owned string, so it
/// rides through the action pipeline by value. `app` maps each to the matching
/// `platform` call (or, for Settings and the config file, to a launch target,
/// and for Hexway's own settings, to its window); `platform` never learns the
/// words "quick action".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    /// Lock the workstation (the Win+L action).
    Lock,
    /// Open the Windows Settings app.
    OpenSettings,
    /// Open the person's own `config.ini`.
    OpenHexwayConfig,
    /// Open Hexway's settings window.
    OpenHexwaySettings,
    /// Show the desktop, or bring the windows back.
    ShowDesktop,
    /// Start a screen snip.
    Snip,
    /// Open Hexsnap in one of its modes: a region, a window, the screen, every
    /// screen together, the text on the screen; or in Video.
    SnipRegion,
    SnipWindow,
    SnipScreen,
    SnipAllScreens,
    SnipText,
    SnipVideo,
    /// Freeze the screens and measure on them with Hexspan, or close it
    /// while it is open.
    Measure,
    /// Freeze the screens and pick a colour from them with Hexpick, or close
    /// it while it is open.
    PickColour,
    /// Open Hexway's converter window, or bring it forward.
    Converter,
    /// Open Hexpick's colour history window, or bring it forward.
    ColourHistory,
    /// Open the modules' history window, or bring it forward.
    ModuleHistory,
    /// Sign out, restart, or shut down: each confirmed first.
    SignOut,
    Restart,
    ShutDown,
    TaskManager,
    FileExplorer,
    Calculator,
    /// Hexboard's clipboard history, or Windows' as Win+V opens it.
    ClipboardHistory,
    /// Hexboard keeps nothing until it is resumed, and it resumes.
    PauseClipboard,
    ResumeClipboard,
    /// Windows' emoji panel, as Win+. opens it.
    EmojiPanel,
    RecycleBin,
    /// Windows' Run dialog.
    RunDialog,
    /// The tray's icons, in a panel that takes the keyboard.
    TrayIcons,
    /// One tray icon, by its id while it lives: its app hears the keyboard's
    /// select.
    TrayIcon(u64),
    /// Quiet mode on for an hour, or off while it is on.
    QuietMode,
    /// A focus session of the length chosen last, or its end while one runs.
    FocusSession,
    /// The Windows taskbar page in Hexway's settings: it never hides the
    /// Windows taskbar by itself.
    ReplaceTaskbar,
    /// The Windows taskbar back at once, while Hexway holds its place.
    BringBackTaskbar,
    /// Windows' sign-in screen with the account tiles; the session and its
    /// apps keep running.
    SwitchUser,
    /// Sleep and hibernate: nothing is lost, so neither asks first.
    Sleep,
    Hibernate,
    /// Windows Settings at the account's own page.
    AccountSettings,
    /// The shell `[start] terminal` names, in the profile folder.
    Terminal,
    /// The same shell as administrator: Windows asks first.
    TerminalAdmin,
    ControlPanel,
    /// The person's own folders, each by Windows' name for it and never by
    /// its path: the personal folder's name is usually the account's.
    PersonalFolder,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    ThisPc,
}

/// The modules an action opens a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    One(Module),
    /// Any one of these.
    Any(ModuleSet),
}

impl Needs {
    /// The one module this waits for, `not_added` being those not added.
    pub fn lacks(self, not_added: ModuleSet) -> Option<Module> {
        match self {
            Needs::One(module) if not_added.has(module) => Some(module),
            Needs::Nothing | Needs::One(_) | Needs::Any(_) => None,
        }
    }

    /// Whether this runs while `not_added` are not added.
    pub fn met(self, not_added: ModuleSet) -> bool {
        match self {
            Needs::Any(modules) => not_added.others().shares(modules),
            Needs::Nothing | Needs::One(_) => self.lacks(not_added).is_none(),
        }
    }
}

impl QuickAction {
    /// The modules without which this action does not run. Every action is
    /// named, so a new one does not build without its answer. A snip and the
    /// clipboard history need none: without theirs, Windows' own opens.
    pub fn needs(self) -> Needs {
        match self {
            QuickAction::PickColour | QuickAction::ColourHistory => Needs::One(Module::Hexpick),
            QuickAction::Measure => Needs::One(Module::Hexspan),
            QuickAction::SnipRegion
            | QuickAction::SnipWindow
            | QuickAction::SnipScreen
            | QuickAction::SnipAllScreens
            | QuickAction::SnipText
            | QuickAction::SnipVideo => Needs::One(Module::Hexsnap),
            QuickAction::PauseClipboard | QuickAction::ResumeClipboard => Needs::One(Module::Hexboard),
            QuickAction::ModuleHistory => Needs::Any(ModuleSet::WITH_HISTORY),
            QuickAction::Snip
            | QuickAction::ClipboardHistory
            | QuickAction::Lock
            | QuickAction::OpenSettings
            | QuickAction::OpenHexwayConfig
            | QuickAction::OpenHexwaySettings
            | QuickAction::ShowDesktop
            | QuickAction::Converter
            | QuickAction::SignOut
            | QuickAction::Restart
            | QuickAction::ShutDown
            | QuickAction::TaskManager
            | QuickAction::FileExplorer
            | QuickAction::Calculator
            | QuickAction::EmojiPanel
            | QuickAction::RecycleBin
            | QuickAction::RunDialog
            | QuickAction::TrayIcons
            | QuickAction::TrayIcon(_)
            | QuickAction::QuietMode
            | QuickAction::FocusSession
            | QuickAction::ReplaceTaskbar
            | QuickAction::BringBackTaskbar
            | QuickAction::SwitchUser
            | QuickAction::Sleep
            | QuickAction::Hibernate
            | QuickAction::AccountSettings
            | QuickAction::Terminal
            | QuickAction::TerminalAdmin
            | QuickAction::ControlPanel
            | QuickAction::PersonalFolder
            | QuickAction::Downloads
            | QuickAction::Documents
            | QuickAction::Pictures
            | QuickAction::Music
            | QuickAction::Videos
            | QuickAction::ThisPc => Needs::Nothing,
        }
    }
}

// ##########
// # Widget #
// ##########

pub trait Widget {
    /// Whether the widget answers the pointer. Only one that does gets a hit
    /// area and a hover plate.
    fn is_interactive(&self) -> bool {
        false
    }

    /// Draw the widget's content within `frame.bounds` (bar-local DIPs), in
    /// the frame's look and state. The bar clips it to those bounds.
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError>;

    /// What a completed click on this widget should do. Non-interactive widgets
    /// inherit the default and report nothing.
    fn on_click(&self) -> WidgetAction {
        WidgetAction::None
    }
}
