//! The app-wide timers: their ids and periods, and the routing that turns a tick
//! into work. Every timer lives on the host window, so a tick is matched by the
//! window it fired on and then by its id. A one-shot timer is stopped by the work
//! its tick runs, not on receipt, so a tick dropped while a handler is on the
//! stack simply fires again.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::platform::{TimerId, current_local_time};
use crate::ui::ClockReading;

/// The clock's repeating timer on the host, and its one-second period. One tick
/// reaches every bar, each repainting only when its shown time changed, so a
/// bar never owns a timer of its own.
pub(super) const CLOCK_TIMER: TimerId = TimerId(1);
pub(super) const CLOCK_TICK: Duration = Duration::from_secs(1);

/// The one-shot retry of the appbar renewal after Explorer restarts, and its
/// delay: a shell that refused the first renewal gets this long to finish
/// starting.
pub(super) const SHELL_RENEWAL_RETRY_TIMER: TimerId = TimerId(2);
pub(super) const SHELL_RENEWAL_RETRY_DELAY: Duration = Duration::from_secs(2);

/// The one-shot settle timer after a display change, and how long the displays
/// must stay still before the bars are reconciled. Each further change restarts
/// it, so a burst of changes reconciles once.
pub(super) const TOPOLOGY_SETTLE_TIMER: TimerId = TimerId(3);
pub(super) const TOPOLOGY_SETTLE_DELAY: Duration = Duration::from_secs(2);

/// The repeating render-recovery timer while the render device is lost, and its
/// period: each tick tries to rebuild the device until one attempt succeeds.
pub(super) const RENDER_RECOVERY_TIMER: TimerId = TimerId(4);
pub(super) const RENDER_RECOVERY_PERIOD: Duration = Duration::from_secs(1);

/// The one-shot end of Start's close fade, when it hides.
pub(super) const START_CLOSE_TIMER: TimerId = TimerId(5);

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

/// The local time as the bars read it.
pub(super) fn clock_reading() -> ClockReading {
    let time = current_local_time();
    ClockReading {
        hour: time.hour,
        minute: time.minute,
        second: time.second,
        day: time.day,
        month: time.month,
        day_of_week: time.day_of_week,
    }
}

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
    /// Start's close fade ended.
    StartClosed,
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
    /// No timer of ours: an unknown id, or a tick on a window other than the
    /// host. It is ignored.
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
        START_CLOSE_TIMER => TimerTick::StartClosed,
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
        _ => TimerTick::Unrecognized,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        APPS_SETTLE_TIMER, ARRANGER_WATCHDOG_TIMER, CLOCK_TIMER, FACTS_RETRY_TIMER,
        FLYOUT_DEADLINE_TIMER, LABEL_TIMER, RENDER_RECOVERY_TIMER, REQUEST_ANSWER_TIMER,
        ROUTINE_TIMER, SHELL_RENEWAL_RETRY_TIMER, START_CLOSE_TIMER, START_DEADLINE_TIMER,
        STARTING_TIMER, TOPOLOGY_SETTLE_TIMER, TimerTick, WINDOW_FACTS_TIMER, route_timer_tick,
    };
    use crate::platform::TimerId;

    /// Every timer id with the work it routes to on the host.
    const HOST_TIMERS: [(TimerId, TimerTick); 15] = [
        (CLOCK_TIMER, TimerTick::Clock),
        (SHELL_RENEWAL_RETRY_TIMER, TimerTick::ShellRenewalRetry),
        (TOPOLOGY_SETTLE_TIMER, TimerTick::TopologySettled),
        (RENDER_RECOVERY_TIMER, TimerTick::RenderRecovery),
        (START_CLOSE_TIMER, TimerTick::StartClosed),
        (START_DEADLINE_TIMER, TimerTick::StartDeadline),
        (APPS_SETTLE_TIMER, TimerTick::AppsSettled),
        (ROUTINE_TIMER, TimerTick::Routine),
        (WINDOW_FACTS_TIMER, TimerTick::WindowFacts),
        (ARRANGER_WATCHDOG_TIMER, TimerTick::ArrangerWatchdog),
        (FLYOUT_DEADLINE_TIMER, TimerTick::FlyoutDeadline),
        (LABEL_TIMER, TimerTick::Label),
        (FACTS_RETRY_TIMER, TimerTick::FactsRetry),
        (STARTING_TIMER, TimerTick::Starting),
        (REQUEST_ANSWER_TIMER, TimerTick::RequestAnswer),
    ];

    #[test]
    fn the_clock_timer_on_the_host_is_a_clock_tick() {
        assert_eq!(route_timer_tick(true, CLOCK_TIMER), TimerTick::Clock);
    }

    #[test]
    fn every_host_timer_routes_to_its_own_work() {
        for (timer, tick) in HOST_TIMERS {
            assert_eq!(route_timer_tick(true, timer), tick);
        }
    }

    #[test]
    fn a_host_timer_id_on_another_window_is_ignored() {
        for (timer, _) in HOST_TIMERS {
            assert_eq!(route_timer_tick(false, timer), TimerTick::Unrecognized);
        }
    }

    #[test]
    fn an_unknown_id_on_the_host_is_ignored() {
        let highest = HOST_TIMERS
            .iter()
            .map(|(timer, _)| timer.0)
            .max()
            .unwrap_or(0);
        let unknown = TimerId(highest + 1);
        assert_eq!(route_timer_tick(true, unknown), TimerTick::Unrecognized);
    }
}
