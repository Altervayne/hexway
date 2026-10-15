//! System broadcasts and worker signals the app acts on, decoded at the host
//! window and held as pending flags until a handler call can take them. A broadcast is a sent
//! message, so it can arrive while a handler is already on the stack (inside a
//! cross-process `SHAppBarMessage`, for one); the re-entrancy guard would drop
//! it there. Keeping it as a flag delays it to the next top-level handler call
//! instead of losing it. Each event is idempotent, so two of a kind coalesce
//! into one delivery.

// -- Std Imports --
use std::cell::Cell;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{ChangeWindowMessageFilterEx, MSGFLT_ALLOW, RegisterWindowMessageW};
use windows::core::w;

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
    /// The machine woke from sleep (`WM_POWERBROADCAST`): everything shown is
    /// read again and timers that slept are worked out from the clock.
    Resumed,
    /// The input language changed (`WM_INPUTLANGCHANGE`, or the shell hook's
    /// `HSHELL_LANGUAGE`): the indicator reads it again.
    InputLanguageChanged,
    /// The tray thread handed over new tray icons or a new badge book (a
    /// worker's signal), or Windows' switch for taskbar badges changed.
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
}

impl SystemEvent {
    /// Every event, in delivery order.
    const ALL: [SystemEvent; 30] = [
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
        SystemEvent::Resumed,
        SystemEvent::InputLanguageChanged,
        SystemEvent::TrayChanged,
        SystemEvent::TaskbarShown,
        SystemEvent::AppbarLayout,
        SystemEvent::WinChordPressed,
        SystemEvent::WinKeyHookBack,
        SystemEvent::WinKeyHookGone,
    ];

    pub(super) fn bit(self) -> u32 {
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
            SystemEvent::Resumed => 1 << 22,
            SystemEvent::InputLanguageChanged => 1 << 23,
            SystemEvent::TrayChanged => 1 << 24,
            SystemEvent::TaskbarShown => 1 << 25,
            SystemEvent::AppbarLayout => 1 << 26,
            SystemEvent::WinChordPressed => 1 << 27,
            SystemEvent::WinKeyHookBack => 1 << 28,
            SystemEvent::WinKeyHookGone => 1 << 29,
        }
    }

    /// The event a bit stands for, as a worker's signal carries it.
    pub(super) fn from_bit(bit: u32) -> Option<SystemEvent> {
        Self::ALL.into_iter().find(|event| event.bit() == bit)
    }
}

// ##################
// # Pending events #
// ##################

/// The set of events received and not yet delivered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PendingSystemEvents {
    bits: u32,
}

impl PendingSystemEvents {
    fn with(self, event: SystemEvent) -> Self {
        Self {
            bits: self.bits | event.bit(),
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

// ##################
// # TaskbarCreated #
// ##################

/// The registered `TaskbarCreated` message id, or zero when registration failed.
static TASKBAR_CREATED_MESSAGE: OnceLock<u32> = OnceLock::new();

pub(super) fn taskbar_created_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *TASKBAR_CREATED_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

static TASKBAR_BUTTON_CREATED_MESSAGE: OnceLock<u32> = OnceLock::new();

/// The `TaskbarButtonCreated` message id, zero when registration failed: an
/// app sets its overlay and progress again when its window hears it.
pub(super) fn taskbar_button_created_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *TASKBAR_BUTTON_CREATED_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) })
}

/// Whether `message` is Explorer's `TaskbarCreated` broadcast.
pub(super) fn is_taskbar_created(message: u32) -> bool {
    matches_registered_message(message, taskbar_created_message())
}

/// Whether `message` is the registered message `registered`. A zero id means the
/// registration failed and matches nothing: zero is `WM_NULL`, which must never
/// read as a broadcast.
fn matches_registered_message(message: u32, registered: u32) -> bool {
    registered != 0 && message == registered
}

/// When Hexway itself last broadcast `TaskbarCreated`, until the host hears it.
static OWN_TASKBAR_CREATED: Mutex<Option<Instant>> = Mutex::new(None);
/// How long the host takes a `TaskbarCreated` for Hexway's own broadcast.
const OWN_BROADCAST_WINDOW: Duration = Duration::from_secs(3);

/// Hexway is about to broadcast `TaskbarCreated` itself, holding the tray
/// role: the host must not take it for an Explorer restart.
pub(super) fn note_own_taskbar_created() {
    if let Ok(mut noted) = OWN_TASKBAR_CREATED.lock() {
        *noted = Some(Instant::now());
    }
}

/// Whether a `TaskbarCreated` the host just heard is Hexway's own, noted in
/// the last few seconds: each noted broadcast is heard once.
pub(super) fn take_own_taskbar_created() -> bool {
    let Ok(mut noted) = OWN_TASKBAR_CREATED.lock() else {
        return false;
    };
    noted.take().is_some_and(|at| at.elapsed() < OWN_BROADCAST_WINDOW)
}

/// Let `TaskbarCreated` reach `window` even when Hexway runs elevated, where
/// UIPI would filter it out of Explorer's unelevated broadcast. The result is
/// ignored on purpose: the call changes nothing for an unelevated process.
pub(super) fn allow_taskbar_created(window: HWND) {
    let message = taskbar_created_message();
    if message == 0 {
        return;
    }
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        PendingSystemEvents, SystemEvent, matches_registered_message, note_system_event,
        take_pending_system_events,
    };

    #[test]
    fn a_failed_registration_never_matches_the_null_message() {
        assert!(!matches_registered_message(0, 0));
    }

    #[test]
    fn a_registered_id_matches_only_itself() {
        assert!(matches_registered_message(0xC123, 0xC123));
        assert!(!matches_registered_message(0xC124, 0xC123));
    }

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
            assert_eq!(SystemEvent::from_bit(carried as u32), Some(event));
        }
        assert!(
            SystemEvent::ALL.len() < u32::BITS as usize,
            "room for more events"
        );
        assert_eq!(SystemEvent::from_bit(0), None);
    }

    #[test]
    fn the_bits_follow_the_delivery_order_with_no_gap_and_the_tray_is_the_newest() {
        let bits: Vec<u32> = SystemEvent::ALL.iter().map(|event| event.bit()).collect();
        let expected: Vec<u32> = (0..SystemEvent::ALL.len() as u32).map(|shift| 1 << shift).collect();
        assert_eq!(bits, expected);
        assert_eq!(SystemEvent::StatusChanged.bit(), 1 << 20);
        assert_eq!(SystemEvent::PowerChanged.bit(), 1 << 21);
        assert_eq!(SystemEvent::Resumed.bit(), 1 << 22);
        assert_eq!(SystemEvent::InputLanguageChanged.bit(), 1 << 23);
        assert_eq!(SystemEvent::TrayChanged.bit(), 1 << 24);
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
    fn hexway_s_own_broadcast_is_heard_once_and_never_after_its_window() {
        use super::{note_own_taskbar_created, take_own_taskbar_created};
        assert!(!take_own_taskbar_created());
        note_own_taskbar_created();
        assert!(take_own_taskbar_created());
        assert!(!take_own_taskbar_created(), "the next one is Explorer's");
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
}
