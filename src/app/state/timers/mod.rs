//! The app-wide timers: their ids and periods, and the routing that turns a tick
//! into work. Every timer lives on the host window, so a tick is matched by the
//! window it fired on and then by its id. A one-shot timer is stopped by the work
//! its tick runs, so a tick dropped while a handler is on the stack fires again.

// Submodules.
pub(super) mod surface_timers;
#[cfg(test)]
mod timers_tests;
pub(super) mod tool_timers;

pub(super) use tool_timers::{GRAB_DEADLINE_TIMER, OVERLAY_CUE_TIMER, OVERLAY_TIP_TIMER, SNAP_CHIP_TIMER};

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::TimerId;

/// The clock's one-second timer: each bar repaints only when its time changed.
pub(super) const CLOCK_TIMER: TimerId = TimerId(1);
pub(super) const CLOCK_TICK: Duration = Duration::from_secs(1);

/// The one-shot retry of a refused appbar renewal after Explorer restarts.
pub(super) const SHELL_RENEWAL_RETRY_TIMER: TimerId = TimerId(2);
pub(super) const SHELL_RENEWAL_RETRY_DELAY: Duration = Duration::from_secs(2);

/// The one-shot settle after a display change: a burst reconciles the bars once.
pub(super) const TOPOLOGY_SETTLE_TIMER: TimerId = TimerId(3);
pub(super) const TOPOLOGY_SETTLE_DELAY: Duration = Duration::from_secs(2);

/// The repeating render-recovery timer while the render device is lost, and its
/// period: each tick tries to rebuild the device until one succeeds.
pub(super) const RENDER_RECOVERY_TIMER: TimerId = TimerId(4);
pub(super) const RENDER_RECOVERY_PERIOD: Duration = Duration::from_secs(1);

/// The one-shot end of the next surface exit under way, when it hides.
pub(super) const EXIT_TIMER: TimerId = TimerId(5);

/// The one-shot wake Start asks for: an inline confirm arming, a drag's
/// dwell, a flight or a footer line ending.
pub(super) const START_DEADLINE_TIMER: TimerId = TimerId(6);

/// The one-shot settle after the shell reports a change to the app
/// shortcuts: an installer drops many, so a burst enumerates once.
pub(super) const APPS_SETTLE_TIMER: TimerId = TimerId(7);
pub(super) const APPS_SETTLE_DELAY: Duration = Duration::from_millis(1500);

/// The one-shot wake of the routine runner: a step's timeout, a wait's end,
/// the next second the chip counts.
pub(super) const ROUTINE_TIMER: TimerId = TimerId(8);

/// The one-shot end of the wait for new windows' apps, after which they show
/// whether or not their app is known.
pub(super) const WINDOW_FACTS_TIMER: TimerId = TimerId(9);

/// The arranger's watchdog: a request unanswered when it fires marks the
/// worker stuck.
pub(super) const ARRANGER_WATCHDOG_TIMER: TimerId = TimerId(10);

/// The one-shot wake of the window list surface: its confirm arms.
pub(super) const FLYOUT_DEADLINE_TIMER: TimerId = TimerId(11);

/// The trailing wait after a window's title changed, before the lists that
/// draw titles repaint.
pub(super) const LABEL_TIMER: TimerId = TimerId(12);
pub(super) const LABEL_DELAY: Duration = Duration::from_millis(250);
/// The one-shot retry of the facts of Store frames whose app was not known.
pub(super) const FACTS_RETRY_TIMER: TimerId = TimerId(13);
/// The one-shot end of the longest launch still shown as starting.
pub(super) const STARTING_TIMER: TimerId = TimerId(14);
/// The one-shot end of the wait for a window to answer a minimize or close.
pub(super) const REQUEST_ANSWER_TIMER: TimerId = TimerId(15);
/// The one-shot second look at placed windows.
pub(super) const SETTLE_TIMER: TimerId = TimerId(16);

/// The one-shot end of a hover's rest before a preview, of the wait before a
/// preview the pointer left goes, and of a preview's arrival or fade.
pub(super) const PREVIEW_SHOW_TIMER: TimerId = TimerId(17);
pub(super) const PREVIEW_HIDE_TIMER: TimerId = TimerId(18);
pub(super) const FLYOUT_MOTION_TIMER: TimerId = TimerId(19);

/// The one-shot end of dragged buttons' flight home, and how long it takes.
pub(super) const DRAG_FLIGHT_TIMER: TimerId = TimerId(20);
pub(super) const DRAG_FLIGHT: Duration = Duration::from_millis(200);

/// The one-shot end of a drag's rest on a window button, after which its
/// window comes forward, and how long the rest is.
pub(super) const DRAG_DWELL_TIMER: TimerId = TimerId(21);
pub(super) const DRAG_DWELL: Duration = Duration::from_millis(500);
/// The one-shot end of the placement outlines' fade.
pub(super) const OUTLINE_TIMER: TimerId = TimerId(22);

/// The one-shot end of a shortcut's recording when no key comes, and how
/// long it listens; and the end of a settings line's Undo.
pub(super) const SHORTCUT_CAPTURE_TIMER: TimerId = TimerId(23);
pub(super) const SHORTCUT_CAPTURE: Duration = Duration::from_secs(10);
pub(super) const SETTINGS_STATUS_TIMER: TimerId = TimerId(24);
pub(super) const SETTINGS_STATUS: Duration = Duration::from_secs(5);
/// The one-shot retry of hotkeys that could not be registered at startup.
pub(super) const HOTKEY_RETRY_TIMER: TimerId = TimerId(25);
/// The one-shot end of Identify's numbers, then of their fade.
pub(super) const IDENTIFY_TIMER: TimerId = TimerId(26);
/// The one-shot end of a notice nobody answered.
pub(super) const NOTICE_TIMER: TimerId = TimerId(27);
/// The keep or revert countdown's second.
pub(super) const KEEP_REVERT_TIMER: TimerId = TimerId(28);
/// The one-shot end of Move bar's wait for a pickup.
pub(super) const MOVE_BAR_TIMER: TimerId = TimerId(29);
/// The one-shot second look at a hive's placed members.
pub(super) const HIVE_SETTLE_TIMER: TimerId = TimerId(30);
/// The one-shot end of a dragged button's rest over another or a hive.
pub(super) const DRAG_MERGE_TIMER: TimerId = TimerId(31);
pub(super) const DRAG_MERGE: Duration = Duration::from_millis(500);
/// The one-shot wake for a watched window's new title to have held.
pub(super) const WATCH_TIMER: TimerId = TimerId(32);
/// The one-shot wait before a calendar file another program holds is read.
pub(super) const CALENDAR_RETRY_TIMER: TimerId = TimerId(33);
/// The one-shot end of a wheel gesture, then of the volume popup's stay.
pub(super) const VOLUME_CHIP_TIMER: TimerId = TimerId(34);
/// The one-shot look at the bars' bands after Explorer's taskbar changed.
pub(super) const BAND_CHECK_TIMER: TimerId = TimerId(43);
/// The repeating look at a taskbar window shown to free a bar pushed off its
/// edge.
pub(super) const BAND_REPAIR_TIMER: TimerId = TimerId(61);
/// The one-shot look at a minimized window run as administrator that a click
/// asked to come back.
pub(super) const RESTORE_CHECK_TIMER: TimerId = TimerId(49);
/// The one-shot end of the wait for the window a pinned click switched to
/// to show, after which the pin is launched; and how long it waits.
pub(super) const CLICK_CHECK_TIMER: TimerId = TimerId(51);
pub(super) const CLICK_CHECK_WAIT: Duration = Duration::from_secs(1);
/// The repeating step of a copied format row's flash in the colour history
/// window, and the time between steps.
pub(super) const COPIED_FLASH_TIMER: TimerId = TimerId(54);
pub(super) const COPIED_FLASH_STEP: Duration = Duration::from_millis(60);
/// The one-shot ends of a converter tip's rest and stay, and of the picker's jump letters.
pub(super) const CONVERTER_TIP_TIMER: TimerId = TimerId(56);
pub(super) const CONVERTER_JUMP_TIMER: TimerId = TimerId(57);
/// The one-shot wait before Print Screen's next quiet try at registering.
pub(super) const PRINT_SCREEN_RETRY_TIMER: TimerId = TimerId(59);
/// The one-shot ends of a Hexsnap editor tip's rest and stay.
pub(super) const EDITOR_TIP_TIMER: TimerId = TimerId(62);

// #################
// # Timer routing #
// #################

/// The work a timer tick asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TimerTick {
    /// The clock ticked: every bar repaints with the new time.
    Clock,
    /// The renewal retry is due.
    ShellRenewalRetry,
    /// The displays have been still for the settle delay.
    TopologySettled,
    /// Another attempt to rebuild the lost render device is due.
    RenderRecovery,
    /// A surface's exit ended.
    Exit,
    /// Start asked to be woken.
    StartDeadline,
    /// The app shortcuts have been still for the settle delay.
    AppsSettled,
    /// The routine runner asked to be woken.
    Routine,
    /// The wait for new windows' apps ended.
    WindowFacts,
    /// The arranger's oldest request may be stuck.
    ArrangerWatchdog,
    /// The window list surface asked to be woken.
    FlyoutDeadline,
    /// The trailing wait for title changes ended.
    Label,
    /// Store frames' facts are due to be asked again.
    FactsRetry,
    /// A launch shown as starting may have run out its wait.
    Starting,
    /// A minimize or close may have gone unanswered.
    RequestAnswer,
    /// Placed windows are due a second look.
    Settle,
    /// A hover rested long enough for a preview.
    PreviewShow,
    /// A preview the pointer left may go.
    PreviewHide,
    /// A preview finished arriving or fading.
    FlyoutMotion,
    /// Dragged buttons finished flying home.
    DragFlight,
    /// A drag from another app rested on a window button.
    DragDwell,
    /// The placement outlines finished fading.
    Outline,
    /// A shortcut being recorded heard no key in time.
    ShortcutCapture,
    /// A settings line's Undo has had its time.
    SettingsStatus,
    /// Hotkeys that could not be registered at startup are tried again.
    HotkeyRetry,
    /// Identify's numbers have had their time, or finished fading.
    Identify,
    /// A notice nobody answered has had its time.
    Notice,
    /// A second of the keep or revert countdown passed.
    KeepOrRevert,
    /// Move bar waited long enough for a pickup.
    MoveBar,
    /// A hive's placed members are due a second look.
    HiveSettle,
    /// A dragged button rested long enough over another or a hive.
    DragMerge,
    /// A watched window's new title may have held.
    Watch,
    /// A calendar file another program held is due to be read again.
    CalendarRetry,
    /// A wheel gesture ended, or the volume popup has had its time.
    VolumeChip,
    /// A look at the bars' bands after Explorer's taskbar changed is due.
    BandCheck,
    /// A look at a taskbar window shown to free a pushed bar is due.
    BandRepair,
    /// A minimized window run as administrator is due a look at its restore.
    RestoreCheck,
    /// The window a pinned click switched to has had its time to show.
    ClickCheck,
    /// A step of a copied row's flash in the colour history window.
    CopiedFlash,
    /// A timer of the screen tools'.
    Tool(tool_timers::ToolTick),
    /// A tip of the converter window was rested on, or its stay ended.
    ConverterTip,
    /// The picker's jump letters may have run out their time.
    ConverterJump,
    PrintScreenRetry,
    /// A tip of a Hexsnap editor was rested on, or its stay ended.
    EditorTip,
    /// A timer of the hover card's or the tray's own surfaces.
    Surface(surface_timers::SurfaceTick),
    /// No timer of ours: an unknown id or a tick on another window; ignored.
    Unrecognized,
}

/// Route a tick by the window it fired on, then by its id. Only the host owns
/// timers, so the same id on any other window is not ours.
pub(super) fn route_timer_tick(fired_on_host: bool, timer: TimerId) -> TimerTick {
    if !fired_on_host {
        return TimerTick::Unrecognized;
    }
    match timer {
        CLOCK_TIMER => TimerTick::Clock,
        SHELL_RENEWAL_RETRY_TIMER => TimerTick::ShellRenewalRetry,
        TOPOLOGY_SETTLE_TIMER => TimerTick::TopologySettled,
        RENDER_RECOVERY_TIMER => TimerTick::RenderRecovery,
        EXIT_TIMER => TimerTick::Exit,
        START_DEADLINE_TIMER => TimerTick::StartDeadline,
        APPS_SETTLE_TIMER => TimerTick::AppsSettled,
        ROUTINE_TIMER => TimerTick::Routine,
        WINDOW_FACTS_TIMER => TimerTick::WindowFacts,
        ARRANGER_WATCHDOG_TIMER => TimerTick::ArrangerWatchdog,
        FLYOUT_DEADLINE_TIMER => TimerTick::FlyoutDeadline,
        LABEL_TIMER => TimerTick::Label,
        FACTS_RETRY_TIMER => TimerTick::FactsRetry,
        STARTING_TIMER => TimerTick::Starting,
        REQUEST_ANSWER_TIMER => TimerTick::RequestAnswer,
        SETTLE_TIMER => TimerTick::Settle,
        PREVIEW_SHOW_TIMER => TimerTick::PreviewShow,
        PREVIEW_HIDE_TIMER => TimerTick::PreviewHide,
        FLYOUT_MOTION_TIMER => TimerTick::FlyoutMotion,
        DRAG_FLIGHT_TIMER => TimerTick::DragFlight,
        DRAG_DWELL_TIMER => TimerTick::DragDwell,
        OUTLINE_TIMER => TimerTick::Outline,
        SHORTCUT_CAPTURE_TIMER => TimerTick::ShortcutCapture,
        SETTINGS_STATUS_TIMER => TimerTick::SettingsStatus,
        HOTKEY_RETRY_TIMER => TimerTick::HotkeyRetry,
        IDENTIFY_TIMER => TimerTick::Identify,
        NOTICE_TIMER => TimerTick::Notice,
        KEEP_REVERT_TIMER => TimerTick::KeepOrRevert,
        MOVE_BAR_TIMER => TimerTick::MoveBar,
        HIVE_SETTLE_TIMER => TimerTick::HiveSettle,
        DRAG_MERGE_TIMER => TimerTick::DragMerge,
        WATCH_TIMER => TimerTick::Watch,
        CALENDAR_RETRY_TIMER => TimerTick::CalendarRetry,
        VOLUME_CHIP_TIMER => TimerTick::VolumeChip,
        BAND_CHECK_TIMER => TimerTick::BandCheck,
        BAND_REPAIR_TIMER => TimerTick::BandRepair,
        RESTORE_CHECK_TIMER => TimerTick::RestoreCheck,
        CLICK_CHECK_TIMER => TimerTick::ClickCheck,
        COPIED_FLASH_TIMER => TimerTick::CopiedFlash,
        CONVERTER_TIP_TIMER => TimerTick::ConverterTip,
        CONVERTER_JUMP_TIMER => TimerTick::ConverterJump,
        PRINT_SCREEN_RETRY_TIMER => TimerTick::PrintScreenRetry,
        EDITOR_TIP_TIMER => TimerTick::EditorTip,
        other => tool_timers::tool_tick(other).map(TimerTick::Tool).unwrap_or_else(|| {
            surface_timers::surface_tick(other).map_or(TimerTick::Unrecognized, TimerTick::Surface)
        }),
    }
}
