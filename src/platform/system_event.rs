//! System broadcasts and worker signals the app acts on, decoded at the host
//! window and held as pending flags until a handler call can take them. A broadcast is a sent
//! message, so it can arrive while a handler is already on the stack (inside a
//! cross-process `SHAppBarMessage`, for one); the re-entrancy guard would drop
//! it there. Keeping it as a flag delays it to the next top-level handler call
//! instead of losing it. Each event is idempotent, so two of a kind coalesce
//! into one delivery.

// -- Std Imports --
use std::cell::Cell;

// ################
// # System event #
// ################

/// A system-wide change delivered to `WindowEventHandler::on_system_event`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    /// Explorer restarted and its taskbar was recreated (`TaskbarCreated`): the
    /// new shell knows no appbar, so every reservation is gone.
    ShellRestarted,
    /// The display configuration changed (`WM_DISPLAYCHANGE`): a resolution,
    /// a rotation, or a monitor arriving or leaving.
    DisplayChanged,
    /// A watched settings file changed on disk: a worker's signal.
    WatchedFilesChanged,
    /// The settings writer finished a save: a worker's signal.
    SettingsSaveFinished,
    /// A request worker queued results for the UI thread: a worker's signal.
    WorkResultsReady,
    /// The Start hotkey was pressed (`WM_HOTKEY` on the host).
    StartHotkeyPressed,
    /// Windows turned its animations on or off (`WM_SETTINGCHANGE` with
    /// `SPI_SETCLIENTAREAANIMATION`).
    MotionSettingChanged,
    /// An activatable popup lost activation. Also delivered to the handler
    /// directly; kept here too so a loss that lands inside a handler call is
    /// still heard.
    PopupDeactivated,
    /// The shell reported a change to the folders app shortcuts live in: an
    /// install or an uninstall.
    AppsFolderChanged,
    /// Other processes' windows changed: the window dirty set has entries.
    WindowsChanged,
    /// A window list surface lost activation. Kept as a pending event so a
    /// loss that lands inside a handler call is still heard.
    FlyoutDeactivated,
    /// A numbered hotkey was pressed: its number waits in the hotkey queue.
    /// Print Screen's press, while Hexway holds the key, waits in its own
    /// flag (`take_print_screen_press`).
    HotkeyPressed,
    /// A drag from another app moved over a bar, rested, left or dropped:
    /// what it did waits in the drag-hover state.
    DragHovered,
    /// Another launch of Hexway asked this one to open its settings.
    SettingsRequested,
    /// The settings window gained or lost activation. Kept as a pending event
    /// so a change that lands inside a handler call is still heard.
    SettingsActivationChanged,
    /// The person finished moving or sizing the settings window, perhaps onto
    /// another screen.
    SettingsMoved,
    /// A fullscreen window opened or closed: bars on its screen step aside or
    /// come back.
    FullscreenChanged,
    /// Esc was pressed while a bar is being moved (`WM_HOTKEY` on the host).
    EscapePressed,
    /// The clock, the time zone or the regional format changed
    /// (`WM_TIMECHANGE`, or `WM_SETTINGCHANGE` for "intl"): dates, weeks and
    /// the agenda are worked out again.
    TimeChanged,
    /// A watched calendar file's folder changed: a worker's signal.
    CalendarFolderChanged,
    /// The sound, the media, the network or the radios changed: a worker's
    /// signal. What changed waits in the status snapshot.
    StatusChanged,
    /// The power source, the battery, energy saver or the power mode changed
    /// (`WM_POWERBROADCAST`, or the power mode's callback): the power state is
    /// read again.
    PowerChanged,
    /// The machine is going to sleep (`WM_POWERBROADCAST` with
    /// `PBT_APMSUSPEND`). Delivered before a wake pending beside it, so the
    /// wake is the last word.
    Suspending,
    /// The machine woke from sleep (`WM_POWERBROADCAST`): everything shown is
    /// read again and timers that slept are worked out from the clock.
    Resumed,
    /// The input language changed (`WM_INPUTLANGCHANGE`, or the shell hook's
    /// `HSHELL_LANGUAGE`): the indicator reads it again.
    InputLanguageChanged,
    /// The tray thread handed over new tray icons or a new badge book (a
    /// worker's signal), Windows' switch for taskbar badges changed, or the
    /// menu of an icon the hidden icons' face waits on opened or closed.
    TrayChanged,
    /// A window of the Windows taskbar showed while Hexway hides it.
    TaskbarShown,
    /// An appbar moved, docked or left, or the work area changed
    /// (`ABN_POSCHANGED`, `WM_SETTINGCHANGE` with `SPI_SETWORKAREA`): a
    /// layout pass, after which Explorer may have raised its tray window.
    AppbarLayout,
    /// The Windows key hook took a chord: what it took waits in the chord
    /// queue (`take_pressed_win_chords`).
    WinChordPressed,
    /// Windows silently removed the Windows key hook; Hexway reinstalled it
    /// once and it works again (WK-12).
    WinKeyHookBack,
    /// Windows removed the hook a second time within a minute: the shortcuts
    /// stay off until the next start (WK-12).
    WinKeyHookGone,
    /// A bar became the active window with no click of its own in flight and
    /// no button held: the focus it took goes back to the app.
    BarActivatedUnasked,
    /// The key that holds Windows' Print Screen option changed: a worker's
    /// signal. The option is read again.
    PrintScreenOptionChanged,
    /// A module's own program handed Hexway a verb: what it asks waits in
    /// the verb queue (`take_module_verbs`).
    ModuleOpenRequested,
    /// The session was locked or switched away from (`WM_WTSSESSION_CHANGE`):
    /// a recording stops before the lock screen shows.
    SessionLocked,
    /// The session was unlocked or switched back to.
    SessionUnlocked,
    /// A setup or the uninstaller asked Hexway to quit before its files
    /// change. Delivered last, after whatever else is pending.
    QuitForSetup,
}

impl SystemEvent {
    /// Every event, in delivery order.
    const ALL: [SystemEvent; 37] = [
        SystemEvent::ShellRestarted,
        SystemEvent::DisplayChanged,
        SystemEvent::WatchedFilesChanged,
        SystemEvent::SettingsSaveFinished,
        SystemEvent::WorkResultsReady,
        SystemEvent::StartHotkeyPressed,
        SystemEvent::MotionSettingChanged,
        SystemEvent::PopupDeactivated,
        SystemEvent::AppsFolderChanged,
        SystemEvent::WindowsChanged,
        SystemEvent::FlyoutDeactivated,
        SystemEvent::HotkeyPressed,
        SystemEvent::DragHovered,
        SystemEvent::SettingsRequested,
        SystemEvent::SettingsActivationChanged,
        SystemEvent::SettingsMoved,
        SystemEvent::FullscreenChanged,
        SystemEvent::EscapePressed,
        SystemEvent::TimeChanged,
        SystemEvent::CalendarFolderChanged,
        SystemEvent::StatusChanged,
        SystemEvent::PowerChanged,
        SystemEvent::Suspending,
        SystemEvent::Resumed,
        SystemEvent::InputLanguageChanged,
        SystemEvent::TrayChanged,
        SystemEvent::TaskbarShown,
        SystemEvent::AppbarLayout,
        SystemEvent::WinChordPressed,
        SystemEvent::WinKeyHookBack,
        SystemEvent::WinKeyHookGone,
        SystemEvent::BarActivatedUnasked,
        SystemEvent::PrintScreenOptionChanged,
        SystemEvent::ModuleOpenRequested,
        SystemEvent::SessionLocked,
        SystemEvent::SessionUnlocked,
        SystemEvent::QuitForSetup,
    ];

    pub(super) fn bit(self) -> u64 {
        match self {
            SystemEvent::ShellRestarted => 1 << 0,
            SystemEvent::DisplayChanged => 1 << 1,
            SystemEvent::WatchedFilesChanged => 1 << 2,
            SystemEvent::SettingsSaveFinished => 1 << 3,
            SystemEvent::WorkResultsReady => 1 << 4,
            SystemEvent::StartHotkeyPressed => 1 << 5,
            SystemEvent::MotionSettingChanged => 1 << 6,
            SystemEvent::PopupDeactivated => 1 << 7,
            SystemEvent::AppsFolderChanged => 1 << 8,
            SystemEvent::WindowsChanged => 1 << 9,
            SystemEvent::FlyoutDeactivated => 1 << 10,
            SystemEvent::HotkeyPressed => 1 << 11,
            SystemEvent::DragHovered => 1 << 12,
            SystemEvent::SettingsRequested => 1 << 13,
            SystemEvent::SettingsActivationChanged => 1 << 14,
            SystemEvent::SettingsMoved => 1 << 15,
            SystemEvent::FullscreenChanged => 1 << 16,
            SystemEvent::EscapePressed => 1 << 17,
            SystemEvent::TimeChanged => 1 << 18,
            SystemEvent::CalendarFolderChanged => 1 << 19,
            SystemEvent::StatusChanged => 1 << 20,
            SystemEvent::PowerChanged => 1 << 21,
            SystemEvent::Suspending => 1 << 22,
            SystemEvent::Resumed => 1 << 23,
            SystemEvent::InputLanguageChanged => 1 << 24,
            SystemEvent::TrayChanged => 1 << 25,
            SystemEvent::TaskbarShown => 1 << 26,
            SystemEvent::AppbarLayout => 1 << 27,
            SystemEvent::WinChordPressed => 1 << 28,
            SystemEvent::WinKeyHookBack => 1 << 29,
            SystemEvent::WinKeyHookGone => 1 << 30,
            SystemEvent::BarActivatedUnasked => 1 << 31,
            SystemEvent::PrintScreenOptionChanged => 1 << 32,
            SystemEvent::ModuleOpenRequested => 1 << 33,
            SystemEvent::SessionLocked => 1 << 34,
            SystemEvent::SessionUnlocked => 1 << 35,
            SystemEvent::QuitForSetup => 1 << 36,
        }
    }

    /// The event a bit stands for, as a worker's signal carries it.
    pub(super) fn from_bit(bit: u64) -> Option<SystemEvent> {
        Self::ALL.into_iter().find(|event| event.bit() == bit)
    }
}

// ##################
// # Pending events #
// ##################

/// The set of events received and not yet delivered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PendingSystemEvents {
    bits: u64,
}

impl PendingSystemEvents {
    pub(super) fn with(self, event: SystemEvent) -> Self {
        Self {
            bits: self.bits | event.bit(),
        }
    }

    /// Only what another program asked for: the settings, a module's verb,
    /// Setup's quit. Every other event tells of a state a later read sees.
    pub(super) fn requests_only(self) -> Self {
        let requests = [SystemEvent::SettingsRequested, SystemEvent::ModuleOpenRequested, SystemEvent::QuitForSetup];
        Self {
            bits: self.bits & requests.iter().fold(0, |bits, event| bits | event.bit()),
        }
    }

    /// The pending events, in delivery order.
    pub(super) fn events(self) -> impl Iterator<Item = SystemEvent> {
        SystemEvent::ALL
            .into_iter()
            .filter(move |event| self.bits & event.bit() != 0)
    }
}

thread_local! {
    static PENDING_SYSTEM_EVENTS: Cell<PendingSystemEvents> =
        const { Cell::new(PendingSystemEvents { bits: 0 }) };
}

/// Record a received event until the next top-level handler call takes it.
pub(super) fn note_system_event(event: SystemEvent) {
    PENDING_SYSTEM_EVENTS.with(|pending| pending.set(pending.get().with(event)));
}

/// Take every pending event, leaving none.
pub(super) fn take_pending_system_events() -> PendingSystemEvents {
    PENDING_SYSTEM_EVENTS.with(|pending| pending.replace(PendingSystemEvents::default()))
}

/// The most rounds one delivery takes, so two events that keep noting each
/// other cannot hold the loop; what is left waits for the next handler call.
const MAXIMUM_DELIVERY_ROUNDS: usize = 8;

/// Deliver every pending event to `deliver`, and again whatever the delivery
/// itself noted (a window event heard inside a call that pumps), so nothing
/// noted meanwhile waits for an unrelated message to come along.
pub(super) fn deliver_pending_system_events(mut deliver: impl FnMut(SystemEvent)) {
    for _ in 0..MAXIMUM_DELIVERY_ROUNDS {
        let pending = take_pending_system_events();
        if pending.bits == 0 {
            return;
        }
        pending.events().for_each(&mut deliver);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        MAXIMUM_DELIVERY_ROUNDS, PendingSystemEvents, SystemEvent, deliver_pending_system_events,
        note_system_event, take_pending_system_events,
    };

    #[test]
    fn a_noted_event_is_pending_once_however_often_it_arrives() {
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::ShellRestarted)
            .with(SystemEvent::ShellRestarted);
        assert_eq!(
            pending.events().collect::<Vec<_>>(),
            [SystemEvent::ShellRestarted]
        );
        assert_eq!(PendingSystemEvents::default().events().count(), 0);
    }

    #[test]
    fn different_events_are_each_delivered() {
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::DisplayChanged)
            .with(SystemEvent::ShellRestarted);
        assert_eq!(
            pending.events().collect::<Vec<_>>(),
            [SystemEvent::ShellRestarted, SystemEvent::DisplayChanged]
        );
    }

    #[test]
    fn every_event_is_delivered_once_in_a_fixed_order_and_its_bit_round_trips() {
        let pending = SystemEvent::ALL
            .into_iter()
            .rev()
            .chain(SystemEvent::ALL)
            .fold(PendingSystemEvents::default(), PendingSystemEvents::with);
        assert_eq!(pending.events().collect::<Vec<_>>(), SystemEvent::ALL);
        for event in SystemEvent::ALL {
            assert_eq!(SystemEvent::from_bit(event.bit()), Some(event));
            assert_eq!(event.bit().count_ones(), 1, "{event:?}");
            let carried = usize::try_from(event.bit()).expect("fits a wparam");
            assert_eq!(SystemEvent::from_bit(carried as u64), Some(event));
        }
        assert!(
            SystemEvent::ALL.len() < u64::BITS as usize,
            "room for more events"
        );
        assert_eq!(SystemEvent::from_bit(0), None);
    }

    #[test]
    fn the_bits_follow_the_delivery_order_with_no_gap_and_the_tray_is_the_newest() {
        let bits: Vec<u64> = SystemEvent::ALL.iter().map(|event| event.bit()).collect();
        let expected: Vec<u64> = (0..SystemEvent::ALL.len() as u32).map(|shift| 1 << shift).collect();
        assert_eq!(bits, expected);
        assert_eq!(SystemEvent::StatusChanged.bit(), 1 << 20);
        assert_eq!(SystemEvent::PowerChanged.bit(), 1 << 21);
        assert_eq!(SystemEvent::Suspending.bit(), 1 << 22);
        assert_eq!(SystemEvent::Resumed.bit(), 1 << 23);
        assert_eq!(SystemEvent::InputLanguageChanged.bit(), 1 << 24);
        assert_eq!(SystemEvent::TrayChanged.bit(), 1 << 25);
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::InputLanguageChanged)
            .with(SystemEvent::Resumed)
            .with(SystemEvent::StatusChanged)
            .with(SystemEvent::PowerChanged)
            .with(SystemEvent::CalendarFolderChanged)
            .with(SystemEvent::PowerChanged);
        assert_eq!(
            pending.events().collect::<Vec<_>>(),
            [
                SystemEvent::CalendarFolderChanged,
                SystemEvent::StatusChanged,
                SystemEvent::PowerChanged,
                SystemEvent::Resumed,
                SystemEvent::InputLanguageChanged
            ]
        );
    }

    #[test]
    fn a_sleep_and_a_wake_pending_together_deliver_the_sleep_first() {
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::Resumed)
            .with(SystemEvent::SessionUnlocked)
            .with(SystemEvent::Suspending)
            .with(SystemEvent::SessionLocked);
        assert_eq!(
            pending.events().collect::<Vec<_>>(),
            [SystemEvent::Suspending, SystemEvent::Resumed, SystemEvent::SessionLocked, SystemEvent::SessionUnlocked],
            "the wake and the unlock are the last word"
        );
    }

    #[test]
    fn a_quit_for_setup_is_delivered_after_everything_else_pending() {
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::QuitForSetup)
            .with(SystemEvent::SettingsSaveFinished)
            .with(SystemEvent::WinKeyHookGone);
        assert_eq!(
            pending.events().last(),
            Some(SystemEvent::QuitForSetup)
        );
        assert_eq!(SystemEvent::ALL.last(), Some(&SystemEvent::QuitForSetup));
    }

    #[test]
    fn an_event_noted_while_others_are_delivered_is_delivered_in_the_same_call() {
        take_pending_system_events();
        note_system_event(SystemEvent::WorkResultsReady);
        let mut delivered = Vec::new();
        deliver_pending_system_events(|event| {
            if event == SystemEvent::WorkResultsReady {
                note_system_event(SystemEvent::WindowsChanged);
            }
            delivered.push(event);
        });
        assert_eq!(delivered, [SystemEvent::WorkResultsReady, SystemEvent::WindowsChanged]);
        assert_eq!(take_pending_system_events().events().count(), 0);
    }

    #[test]
    fn two_events_that_keep_noting_each_other_end_after_the_rounds() {
        take_pending_system_events();
        note_system_event(SystemEvent::TrayChanged);
        let mut rounds = 0;
        deliver_pending_system_events(|_| {
            rounds += 1;
            note_system_event(SystemEvent::TrayChanged);
        });
        assert_eq!(rounds, MAXIMUM_DELIVERY_ROUNDS);
        assert_eq!(take_pending_system_events().events().count(), 1, "left for the next call");
    }

    #[test]
    fn taking_the_pending_events_leaves_none() {
        note_system_event(SystemEvent::ShellRestarted);
        assert_eq!(
            take_pending_system_events().events().collect::<Vec<_>>(),
            [SystemEvent::ShellRestarted]
        );
        assert_eq!(take_pending_system_events().events().count(), 0);
    }

    #[test]
    fn only_the_requests_of_other_programs_survive_and_every_broadcast_goes() {
        let every = SystemEvent::ALL.into_iter().fold(PendingSystemEvents::default(), PendingSystemEvents::with);
        assert_eq!(
            every.requests_only().events().collect::<Vec<_>>(),
            [SystemEvent::SettingsRequested, SystemEvent::ModuleOpenRequested, SystemEvent::QuitForSetup]
        );
        let broadcasts = PendingSystemEvents::default()
            .with(SystemEvent::ShellRestarted)
            .with(SystemEvent::DisplayChanged)
            .with(SystemEvent::AppbarLayout)
            .with(SystemEvent::MotionSettingChanged);
        assert_eq!(broadcasts.requests_only(), PendingSystemEvents::default());
    }
}
