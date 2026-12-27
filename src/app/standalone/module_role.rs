//! What `AppState` does when it runs as a module's own program rather than
//! as Hexway: the allow-lists its three entry points read (what starts, what
//! the system events do) and the rule that ends it. A module's process opens
//! its tool and nothing of the taskbar's: no bar, no tray, no takeover, no
//! hotkey, no settings window, and nothing written to Hexway's files. It ends
//! once nothing of its own is open or on its way.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{Module, ModuleSet};
use crate::platform::{HEXPICK, HEXSNAP, HEXSPAN, ProgramIdentity, SystemEvent};
use crate::ui::ModuleLogo;

/// The modules with a program of their own, by its identity.
const PROGRAM_MODULES: [(ProgramIdentity, Module); 3] =
    [(HEXPICK, Module::Hexpick), (HEXSNAP, Module::Hexsnap), (HEXSPAN, Module::Hexspan)];

/// The module whose own program `identity` is.
pub(crate) fn module_of(identity: ProgramIdentity) -> Option<Module> {
    PROGRAM_MODULES.iter().find(|(own, _)| *own == identity).map(|(_, module)| *module)
}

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

    /// The logo of the module's program this runs as; `None` as Hexway.
    pub(crate) fn logo(self) -> Option<ModuleLogo> {
        match self {
            AppRole::Hexway => None,
            AppRole::Module(own) if own == HEXPICK => Some(ModuleLogo::Hexpick),
            AppRole::Module(own) if own == HEXSNAP => Some(ModuleLogo::Hexsnap),
            AppRole::Module(own) if own == HEXSPAN => Some(ModuleLogo::Hexspan),
            AppRole::Module(_) => None,
        }
    }

    /// The modules that run in this process, of those `installed`: a module's
    /// own program is there to run its own, whatever the install lists.
    pub(crate) fn modules(self, installed: ModuleSet) -> ModuleSet {
        match self {
            AppRole::Hexway => installed,
            AppRole::Module(own) => module_of(own).map_or(ModuleSet::NONE, |module| ModuleSet::NONE.with(module)),
        }
    }

    /// The programs whose verbs this process takes while `modules` run in it.
    pub(crate) fn hosted_programs(self, modules: ModuleSet) -> Vec<ProgramIdentity> {
        PROGRAM_MODULES.iter().filter(|(_, module)| modules.has(*module)).map(|(program, _)| *program).collect()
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
        // The colour history and history windows' own: their caption's look,
        // their size, and the history read again as its window comes forward.
        | SystemEvent::SettingsActivationChanged
        | SystemEvent::SettingsMoved
        // Windows' light or dark switch: the module's windows follow it too.
        | SystemEvent::ColourSetChanged
        // Whether the person presents: no editor opens by itself then.
        | SystemEvent::PresentingRead
        // Hexsnap's video editor: its player's frames.
        | SystemEvent::PlayerFrameReady => ModuleEvent::Run,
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
    /// The colour history window, the history window, or another window of
    /// the settings' parts.
    pub(crate) window: bool,
    /// A capture's answers awaited, text being read or copied, a delay
    /// counting down, Hexsnap's chip, or a recording.
    pub(crate) snap: bool,
    /// A Recycle Bin request, a copy, or a launch handed to its worker and
    /// not answered yet.
    pub(crate) work: bool,
}

/// The longest work handed to a worker holds a module's process open: a
/// shell call that hangs never keeps the program alive for good.
pub(crate) const WORK_CAP: Duration = Duration::from_secs(30);

/// Work handed to a worker whose answer a module's process waits for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Awaited {
    /// When the oldest work not answered yet was handed over.
    pub(crate) asked: Option<Instant>,
    /// The worker that owes the answer has ended, so none will come.
    pub(crate) worker_ended: bool,
}

impl Awaited {
    /// Whether it still holds the process at `now`: unanswered, by a worker
    /// that runs, for less than `WORK_CAP`.
    pub(crate) fn holds(self, now: Instant) -> bool {
        self.asked.is_some_and(|asked| now < asked + WORK_CAP) && !self.worker_ended
    }

    /// Whether it was given up on at `now`: unanswered past `WORK_CAP` by a
    /// worker that still runs.
    pub(crate) fn overdue(self, now: Instant) -> bool {
        self.asked.is_some_and(|asked| now >= asked + WORK_CAP) && !self.worker_ended
    }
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
    /// the modules history window, any Hexsnap editor.
    pub(crate) windows: [bool; 5],
    pub(crate) snap_pending: bool,
    /// Text mode's recognition, or the clipboard's answer for its text,
    /// awaited: its history entry and its chip are still to come.
    pub(crate) snap_text: bool,
    pub(crate) snap_delay: bool,
    pub(crate) snap_chip: bool,
    /// A recording runs, or a file of one is still being finished.
    pub(crate) recording: bool,
    /// An editor's save or clipboard copy, handed on as it closed, not yet
    /// answered.
    pub(crate) snap_edit: bool,
    /// From the history window and the chips: a file sent to the Recycle
    /// Bin, a still or kept text being copied, a launch (Open, Show in
    /// folder) not yet run: each while its `Awaited` holds.
    pub(crate) history_work: [bool; 3],
}

impl From<ModuleFacts> for ModuleOpen {
    fn from(facts: ModuleFacts) -> ModuleOpen {
        ModuleOpen {
            session: facts.session || facts.grab_waiting || facts.refreezing,
            chip: facts.chip_shown || facts.chip_leaving,
            window: facts.windows.iter().any(|open| *open),
            snap: facts.snap_pending || facts.snap_text || facts.snap_delay || facts.snap_chip || facts.recording || facts.snap_edit,
            work: facts.history_work.iter().any(|holds| *holds),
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
        AppRole, Awaited, LaunchFront, ModuleEvent, ModuleFacts, ModuleOpen, WORK_CAP, ends_now, launch_front,
        launch_return, module_event,
    };
    use std::time::{Duration, Instant};
    use crate::config::{Module, ModuleSet};
    use crate::platform::{GUARDIAN, HEXPICK, HEXSNAP, HEXSPAN, ProgramIdentity, SystemEvent};
    use crate::ui::ModuleLogo;

    #[test]
    fn hexway_hosts_the_programs_of_the_modules_added_and_a_module_itself() {
        let hosted = |role: AppRole, installed| role.hosted_programs(role.modules(installed));
        let none: [ProgramIdentity; 0] = [];
        assert_eq!(hosted(AppRole::Hexway, ModuleSet::ALL), [HEXPICK, HEXSNAP, HEXSPAN]);
        assert_eq!(hosted(AppRole::Hexway, ModuleSet::NONE.with(Module::Hexsnap).with(Module::Hexboard)), [HEXSNAP]);
        assert_eq!(hosted(AppRole::Hexway, ModuleSet::NONE), none, "each program then runs alone");
        for own in [HEXPICK, HEXSNAP, HEXSPAN] {
            assert_eq!(hosted(AppRole::Module(own), ModuleSet::NONE), [own], "whatever the record lists");
            assert!(!AppRole::Module(own).modules(ModuleSet::ALL).has(Module::Hexboard));
        }
        assert_eq!(AppRole::Module(GUARDIAN).modules(ModuleSet::ALL), ModuleSet::NONE);
    }

    #[test]
    fn a_module_s_program_wears_its_logo_and_hexway_none() {
        assert_eq!(AppRole::Hexway.logo(), None);
        assert_eq!(AppRole::Module(HEXSNAP).logo(), Some(ModuleLogo::Hexsnap));
        assert_eq!(AppRole::Module(HEXPICK).logo(), Some(ModuleLogo::Hexpick));
        assert_eq!(AppRole::Module(HEXSPAN).logo(), Some(ModuleLogo::Hexspan));
    }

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
            SystemEvent::ColourSetChanged,
            SystemEvent::PlayerFrameReady,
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
            SystemEvent::GuardianEnded,
            SystemEvent::HoldGivenBack,
            SystemEvent::RecordFolderChanged,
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
            SessionLocked, SessionUnlocked, Suspending, ColourSetChanged, PlayerFrameReady, GuardianEnded, HoldGivenBack,
            RecordFolderChanged, RingInput, ClipboardCaptured, PresentingRead, ClipboardWritten,
            GlassSignalsChanged, FrameComposed, WindowsPlaced, QuitForSetup,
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
                | ColourSetChanged | PlayerFrameReady | GuardianEnded | HoldGivenBack
                | RecordFolderChanged | RingInput | ClipboardCaptured | PresentingRead | ClipboardWritten
                | GlassSignalsChanged | FrameComposed | WindowsPlaced | QuitForSetup => {}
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
            SystemEvent::ColourSetChanged,
            SystemEvent::PlayerFrameReady,
            SystemEvent::PresentingRead,
        ];
        let every = every_event();
        assert_eq!(every.len(), 49, "every event, once");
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
        assert!(!ends(ModuleFacts { windows: [false, false, true, false, false], ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { windows: [false, false, false, true, false], ..ModuleFacts::default() }), "the history window keeps it alive");
        assert!(!ends(ModuleFacts { windows: [false, false, false, false, true], ..ModuleFacts::default() }), "a Hexsnap editor keeps it alive");
        for open in 0..5 {
            let mut windows = [false; 5];
            windows[open] = true;
            assert!(ModuleOpen::from(ModuleFacts { windows, ..ModuleFacts::default() }).window, "{open}");
        }
        assert!(!ends(ModuleFacts { snap_text: true, ..ModuleFacts::default() }), "text read is noted and shown first");
        assert!(!ends(ModuleFacts { snap_delay: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { snap_chip: true, ..ModuleFacts::default() }));
        assert!(!ends(ModuleFacts { recording: true, ..ModuleFacts::default() }), "a lone Hexsnap records on");
    }

    #[test]
    fn a_lone_hexsnap_stays_while_an_edited_image_is_open_or_its_save_or_copy_is_on_its_way() {
        let ends = |facts: ModuleFacts| ends_now(ModuleOpen::from(facts));
        let dirty = ModuleFacts { windows: [false, false, false, false, true], ..ModuleFacts::default() };
        assert!(!ends(dirty), "a dirty editor is open: it stays");
        assert!(!ends(ModuleFacts { snap_edit: true, ..ModuleFacts::default() }), "closed, its save still writes");
        assert!(ModuleOpen::from(ModuleFacts { snap_edit: true, ..ModuleFacts::default() }).snap, "counted with the stills");
    }

    #[test]
    fn a_module_ends_once_nothing_of_its_own_is_open_or_on_its_way() {
        assert!(ends_now(ModuleOpen::default()));
        let each = [
            ModuleOpen { session: true, ..ModuleOpen::default() },
            ModuleOpen { chip: true, ..ModuleOpen::default() },
            ModuleOpen { window: true, ..ModuleOpen::default() },
            ModuleOpen { snap: true, ..ModuleOpen::default() },
            ModuleOpen { work: true, ..ModuleOpen::default() },
        ];
        for open in each {
            assert!(!ends_now(open), "{open:?}");
        }
    }

    #[test]
    fn a_recycle_a_copy_or_a_launch_keeps_the_module_open_until_answered_or_its_worker_ended() {
        let now = Instant::now();
        let ends = |work: [Awaited; 3]| {
            let history_work = work.map(|work| work.holds(now));
            ends_now(ModuleOpen::from(ModuleFacts { history_work, ..ModuleFacts::default() }))
        };
        for index in 0..3 {
            let mut work = [Awaited::default(); 3];
            work[index] = Awaited { asked: Some(now), worker_ended: false };
            assert!(!ends(work), "{index}: the answer is still to come");
            work[index] = Awaited { asked: None, worker_ended: false };
            assert!(ends(work), "{index}: answered");
            work[index] = Awaited { asked: Some(now), worker_ended: true };
            assert!(ends(work), "{index}: its worker ended, so no answer will come");
        }
    }

    #[test]
    fn work_unanswered_past_the_cap_no_longer_holds_the_module() {
        let asked = Instant::now();
        let work = Awaited { asked: Some(asked), worker_ended: false };
        let young = asked + WORK_CAP - Duration::from_millis(1);
        assert!(work.holds(young) && !work.overdue(young), "a younger wait holds it");
        assert!(!work.holds(asked + WORK_CAP) && work.overdue(asked + WORK_CAP), "past the cap: given up, and said");
        let ended = Awaited { worker_ended: true, ..work };
        assert!(!ended.overdue(asked + WORK_CAP), "a worker that ended is no loss to say");
        assert_eq!(WORK_CAP, Duration::from_secs(30));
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
