//! What `AppState` does when it runs as a module's own program rather than
//! as Hexway: the allow-lists its three entry points read (what starts, what
//! the system events do) and the rule that ends it. A module's process opens
//! its tool and nothing of the taskbar's: no bar, no tray, no takeover, no
//! hotkey, no settings window, and nothing written to Hexway's files. It ends
//! once nothing of its own is open or on its way.

// -- Crate Imports --
use crate::platform::{ProgramIdentity, SystemEvent};

/// Which program `AppState` runs as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppRole {
    Hexway,
    /// A module's own program, by its identity, running its tool alone.
    Module(ProgramIdentity),
}

impl AppRole {
    /// Whether it runs as a module's own program.
    pub(crate) fn is_module(self) -> bool {
        matches!(self, AppRole::Module(_))
    }

    /// Whether it opens a tool of `module`: Hexway every module's; a
    /// module's own program only its own, as another may not be installed.
    pub(crate) fn hosts(self, module: ProgramIdentity) -> bool {
        match self {
            AppRole::Hexway => true,
            AppRole::Module(own) => own == module,
        }
    }
}

/// What a system event does in a module's process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModuleEvent {
    /// What it does in Hexway.
    Run,
    /// The screens changed: the open tool hears it, and nothing is rebuilt.
    ScreensChanged,
    /// A setup or the uninstaller asked it to quit: it ends at once.
    End,
    Ignore,
}

/// What `event` does in a module's process. A second launch hands its verb
/// over (`ModuleOpenRequested`); its `Show` message, delivered as
/// `SettingsRequested`, opens nothing, as no settings window opens here.
pub(crate) fn module_event(event: SystemEvent) -> ModuleEvent {
    match event {
        SystemEvent::DisplayChanged => ModuleEvent::ScreensChanged,
        SystemEvent::WorkResultsReady
        | SystemEvent::MotionSettingChanged
        | SystemEvent::EscapePressed
        | SystemEvent::ModuleOpenRequested
        // The colour history window's own: its caption's look and its size.
        | SystemEvent::SettingsActivationChanged
        | SystemEvent::SettingsMoved => ModuleEvent::Run,
        SystemEvent::QuitForSetup => ModuleEvent::End,
        _ => ModuleEvent::Ignore,
    }
}

/// What a module's process has open or on its way, as the exit check reads
/// it on each clock tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ModuleOpen {
    /// A session, its grab under way, or a new freeze in one.
    pub(crate) session: bool,
    /// The run chip shows, or fades out.
    pub(crate) chip: bool,
    /// The colour history window, or another window of the settings' parts.
    pub(crate) window: bool,
    /// A capture's answers awaited, a delay counting down, Hexsnap's chip, or
    /// a recording.
    pub(crate) snap: bool,
}

/// What the exit check reads of a module's process, part by part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ModuleFacts {
    pub(crate) session: bool,
    pub(crate) grab_waiting: bool,
    pub(crate) refreezing: bool,
    pub(crate) chip_shown: bool,
    pub(crate) chip_leaving: bool,
    /// The colour history window, the settings window, the editor window,
    /// the modules history window.
    pub(crate) windows: [bool; 4],
    pub(crate) snap_pending: bool,
    pub(crate) snap_delay: bool,
    pub(crate) snap_chip: bool,
    /// A recording runs, or a file of one is still being finished.
    pub(crate) recording: bool,
}

impl From<ModuleFacts> for ModuleOpen {
    fn from(facts: ModuleFacts) -> ModuleOpen {
        ModuleOpen {
            session: facts.session || facts.grab_waiting || facts.refreezing,
            chip: facts.chip_shown || facts.chip_leaving,
            window: facts.windows.iter().any(|open| *open),
            snap: facts.snap_pending || facts.snap_delay || facts.snap_chip || facts.recording,
        }
    }
}

/// Whether a module's process ends now: nothing of its own is open or on
/// its way. Picks still to be written are written as their writer drops.
pub(crate) fn ends_now(open: ModuleOpen) -> bool {
    open == ModuleOpen::default()
}

/// What was in front at a module's launch, by its handle bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchFront {
    /// Nothing of another process's, or a window cloaked or on another
    /// desktop.
    Nothing,
    /// The desktop itself (`Progman`, `WorkerW`).
    Desktop,
    /// An app's dialog: a window with an owner.
    Dialog(isize),
    /// Any other window: an app's, or the Windows Start menu or search.
    Window(isize),
}

/// The window the focus goes back to when the module's tool closes, read
/// at its launch; `shown` are the windows a taskbar would list that show
/// now, top of the z-order first. The desktop gets nothing back; a dialog
/// gets the focus, not its owner; an app in front keeps it; anything else,
/// as the Windows Start menu when a shortcut there launched it, gives way to
/// the top window that shows.
pub(crate) fn launch_return(front: LaunchFront, shown: &[isize]) -> Option<isize> {
    match front {
        LaunchFront::Desktop => None,
        LaunchFront::Dialog(bits) => Some(bits),
        LaunchFront::Window(bits) if shown.contains(&bits) => Some(bits),
        LaunchFront::Window(_) | LaunchFront::Nothing => shown.first().copied(),
    }
}

/// What a front window is, from its class name and whether it has an owner
/// and is cloaked.
pub(crate) fn launch_front(bits: isize, class_name: &str, owned: bool, cloaked: bool) -> LaunchFront {
    match () {
        _ if cloaked => LaunchFront::Nothing,
        _ if class_name == "Progman" || class_name == "WorkerW" => LaunchFront::Desktop,
        _ if owned => LaunchFront::Dialog(bits),
        _ => LaunchFront::Window(bits),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        AppRole, LaunchFront, ModuleEvent, ModuleFacts, ModuleOpen, ends_now, launch_front, launch_return, module_event,
    };
    use crate::platform::{HEXPICK, HEXSNAP, HEXSPAN, SystemEvent};

    #[test]
    fn hexway_opens_every_module_s_tool_and_a_module_only_its_own() {
        assert!(AppRole::Hexway.hosts(HEXPICK) && AppRole::Hexway.hosts(HEXSPAN) && AppRole::Hexway.hosts(HEXSNAP));
        assert!(AppRole::Module(HEXSNAP).hosts(HEXSNAP) && !AppRole::Module(HEXSNAP).hosts(HEXPICK));
        assert!(!AppRole::Module(HEXPICK).hosts(HEXSNAP) && !AppRole::Module(HEXSPAN).hosts(HEXSNAP));
        assert!(AppRole::Module(HEXPICK).hosts(HEXPICK) && !AppRole::Module(HEXPICK).hosts(HEXSPAN));
        assert!(AppRole::Module(HEXSPAN).hosts(HEXSPAN) && !AppRole::Module(HEXSPAN).hosts(HEXPICK));
    }

    #[test]
    fn a_module_hears_only_its_own_events_and_never_rebuilds_for_the_screens() {
        assert!(AppRole::Module(HEXPICK).is_module() && !AppRole::Hexway.is_module());
        assert_eq!(module_event(SystemEvent::DisplayChanged), ModuleEvent::ScreensChanged);
        for event in [
            SystemEvent::WorkResultsReady,
            SystemEvent::MotionSettingChanged,
            SystemEvent::EscapePressed,
            SystemEvent::ModuleOpenRequested,
        ] {
            assert_eq!(module_event(event), ModuleEvent::Run, "{event:?}");
        }
        assert_eq!(module_event(SystemEvent::QuitForSetup), ModuleEvent::End, "a setup ends it");
        for event in [
            SystemEvent::SettingsRequested,
            SystemEvent::ShellRestarted,
            SystemEvent::StartHotkeyPressed,
            SystemEvent::HotkeyPressed,
            SystemEvent::TrayChanged,
            SystemEvent::TaskbarShown,
            SystemEvent::AppbarLayout,
            SystemEvent::WatchedFilesChanged,
            SystemEvent::SettingsSaveFinished,
            SystemEvent::WinChordPressed,
            SystemEvent::FullscreenChanged,
        ] {
            assert_eq!(module_event(event), ModuleEvent::Ignore, "{event:?}");
        }
    }

    /// Every system event. The match has no catch-all: a new event does not
    /// build until it is listed here, and the test below then sorts it.
    fn every_event() -> Vec<SystemEvent> {
        use SystemEvent::*;
        let every = vec![
            ShellRestarted, DisplayChanged, WatchedFilesChanged, SettingsSaveFinished, WorkResultsReady,
            StartHotkeyPressed, MotionSettingChanged, PopupDeactivated, AppsFolderChanged, WindowsChanged,
            FlyoutDeactivated, HotkeyPressed, DragHovered, SettingsRequested, SettingsActivationChanged,
            SettingsMoved, FullscreenChanged, EscapePressed, TimeChanged, CalendarFolderChanged, StatusChanged,
            PowerChanged, Resumed, InputLanguageChanged, TrayChanged, TaskbarShown, AppbarLayout, WinChordPressed,
            WinKeyHookBack, WinKeyHookGone, BarActivatedUnasked, PrintScreenOptionChanged, ModuleOpenRequested,
            SessionLocked, SessionUnlocked, Suspending, QuitForSetup,
        ];
        for event in &every {
            match event {
                ShellRestarted | DisplayChanged | WatchedFilesChanged | SettingsSaveFinished | WorkResultsReady
                | StartHotkeyPressed | MotionSettingChanged | PopupDeactivated | AppsFolderChanged | WindowsChanged
                | FlyoutDeactivated | HotkeyPressed | DragHovered | SettingsRequested | SettingsActivationChanged
                | SettingsMoved | FullscreenChanged | EscapePressed | TimeChanged | CalendarFolderChanged
                | StatusChanged | PowerChanged | Resumed | InputLanguageChanged | TrayChanged | TaskbarShown
                | AppbarLayout | WinChordPressed | WinKeyHookBack | WinKeyHookGone | BarActivatedUnasked
                | PrintScreenOptionChanged | ModuleOpenRequested | SessionLocked | SessionUnlocked | Suspending
                | QuitForSetup => {}
            }
        }
        every
    }

    #[test]
    fn of_every_event_only_the_module_s_own_pass_and_the_rest_are_refused() {
        let allowed = [
            SystemEvent::WorkResultsReady,
            SystemEvent::MotionSettingChanged,
            SystemEvent::EscapePressed,
            SystemEvent::ModuleOpenRequested,
            SystemEvent::SettingsActivationChanged,
            SystemEvent::SettingsMoved,
        ];
        let every = every_event();
        assert_eq!(every.len(), 37, "every event, once");
        for event in every {
            let expected = match event {
                SystemEvent::DisplayChanged => ModuleEvent::ScreensChanged,
                SystemEvent::QuitForSetup => ModuleEvent::End,
                _ if allowed.contains(&event) => ModuleEvent::Run,
                _ => ModuleEvent::Ignore,
            };
            assert_eq!(module_event(event), expected, "{event:?}");
        }
    }

    #[test]
    fn a_chip_still_fading_or_a_new_freeze_keeps_the_module_running() {
        let ends = |facts: ModuleFacts| ends_now(ModuleOpen::from(facts));
        assert!(ends(ModuleFacts::default()));
        assert!(!ends(ModuleFacts { chip_leaving: true, ..ModuleFacts::default() }), "the chip fades out first");
        assert!(!ends(ModuleFacts { refreezing: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { grab_waiting: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { windows: [false, false, true, false], ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { windows: [false, false, false, true], ..ModuleFacts::default() }), "the history window keeps it alive");
        assert!(!ends(ModuleFacts { snap_delay: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { snap_chip: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { recording: true, ..ModuleFacts::default() }), "a lone Hexsnap records on");
    }

    #[test]
    fn a_module_ends_once_nothing_of_its_own_is_open_or_on_its_way() {
        assert!(ends_now(ModuleOpen::default()));
        let each = [
            ModuleOpen { session: true, ..ModuleOpen::default() },
            ModuleOpen { chip: true, ..ModuleOpen::default() },
            ModuleOpen { window: true, ..ModuleOpen::default() },
            ModuleOpen { snap: true, ..ModuleOpen::default() },
        ];
        for open in each {
            assert!(!ends_now(open), "{open:?}");
        }
    }

    #[test]
    fn the_focus_goes_back_to_the_app_under_the_start_menu_a_dialog_or_nothing_from_the_desktop() {
        let shown = [30, 20, 10];
        assert_eq!(launch_return(LaunchFront::Window(20), &shown), Some(20), "an app in front stays the one");
        assert_eq!(launch_return(LaunchFront::Window(99), &shown), Some(30), "Start in front: the app under it");
        assert_eq!(launch_return(LaunchFront::Nothing, &shown), Some(30), "cloaked or nothing: the top one");
        assert_eq!(launch_return(LaunchFront::Desktop, &shown), None, "the desktop gets nothing back");
        assert_eq!(launch_return(LaunchFront::Dialog(77), &shown), Some(77), "the dialog, not its owner");
        assert_eq!(launch_return(LaunchFront::Window(99), &[]), None, "nothing shows");
    }

    #[test]
    fn the_front_window_reads_as_the_desktop_a_dialog_or_a_window_and_cloaked_as_nothing() {
        assert_eq!(launch_front(5, "Progman", false, false), LaunchFront::Desktop);
        assert_eq!(launch_front(5, "WorkerW", false, false), LaunchFront::Desktop);
        assert_eq!(launch_front(5, "#32770", true, false), LaunchFront::Dialog(5));
        assert_eq!(launch_front(5, "Notepad", false, false), LaunchFront::Window(5));
        assert_eq!(launch_front(5, "#32770", true, true), LaunchFront::Nothing, "another desktop's dialog");
        let start = launch_front(5, "Windows.UI.Core.CoreWindow", false, false);
        assert_eq!(launch_return(start, &[9]), Some(9), "Start never gets the focus back");
    }
}
