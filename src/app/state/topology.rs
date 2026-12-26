//! Display topology changes: a resolution change, a rotation, or a monitor
//! arriving or leaving. A change arms a settle timer on the host and each further
//! change pushes it back, so a burst of changes reconciles once, against a fresh
//! enumeration, after the displays have been still for the settle delay. A
//! change that begins soon after Start opened over an app in exclusive
//! fullscreen is that app leaving the mode, and its burst leaves Start open
//! (`settle_keeps_start`). A reconcile a lost render device put off runs once
//! the device is back, and one that failed otherwise after a wait
//! (`bar_retry`).

// -- Crate Imports --
use super::AppState;
use super::hive_words::STOP_SCREENS;
use super::reconcile::ReconcileCause;
use super::start_refit::settle_keeps_start;
use super::timers::{TOPOLOGY_SETTLE_DELAY, TOPOLOGY_SETTLE_TIMER};
use crate::error::Error;
use crate::platform::hold_appbar_reasserts;
use crate::ui::copy::Phrase;

// ##############
// # Settlement #
// ##############

impl AppState {
    /// A display change arrived: hold the bars' posted re-asserts and (re)arm the
    /// settle timer. Starting it again under the same id pushes the deadline
    /// back.
    pub(super) fn begin_topology_settle(&mut self) {
        // A display change ends every exit at once, an open ring's with it.
        self.close_ring();
        self.close_board(true);
        self.close_shelf_card(true);
        self.end_key_stop(true);
        self.stop_shelf_drag();
        self.finish_all_exits();
        let since_open = self.start.opened_at.map(|at| at.elapsed());
        let over_exclusive = self.start.visible && self.start.over_exclusive;
        let kept = self.settle_keeps_start;
        self.settle_keeps_start = settle_keeps_start(over_exclusive, since_open, self.topology_settling, kept);
        self.topology_settling = true;
        self.follow_side_gate();
        self.stop_switch(Phrase::new(STOP_SCREENS));
        self.end_move_for_displays();
        self.hives.outlines.clear();
        self.screens.identities.borrow_mut().clear();
        hold_appbar_reasserts(true);
        let armed = self
            .host
            .handle()
            .start_interval_timer(TOPOLOGY_SETTLE_TIMER, TOPOLOGY_SETTLE_DELAY);
        if let Err(error) = armed {
            eprintln!("hexway: display settle timer failed: {error}; reconciling now");
            self.finish_topology_settle();
        }
    }

    /// The settle timer's tick: stop the one-shot timer, release the re-asserts,
    /// and reconcile.
    pub(super) fn finish_topology_settle(&mut self) {
        self.host.handle().stop_timer(TOPOLOGY_SETTLE_TIMER);
        self.topology_settling = false;
        // A screen tool still open keeps the bars' re-asserts held.
        hold_appbar_reasserts(self.screen_tool.holds_bars());
        self.reconcile(ReconcileCause::DisplayChange);
        self.settle_keeps_start = false;
        self.catch_up_settings();
        self.reconcile_windows();
    }

    /// Run the reconcile a lost device or a failure put off, if one is owed. A
    /// display change still settling, or a device still lost, pays it with its
    /// own reconcile instead.
    pub(super) fn pay_owed_reconcile(&mut self) {
        if owed_reconcile_due(self.reconcile_owed, self.topology_settling || self.render_device_lost) {
            self.reconcile(ReconcileCause::DisplayChange);
            self.catch_up_settings();
        }
    }

    /// What a settings change put off while the displays settled or the
    /// device was lost: the language and the hotkeys follow the settings now.
    fn catch_up_settings(&mut self) {
        self.apply_language();
        self.sync_hotkeys();
    }
}

// ##################
// # Owed reconcile #
// ##################

/// Whether a failed bar build failed in rendering, which a device recovery can
/// put right.
pub(super) fn is_render_failure(error: &Error) -> bool {
    matches!(error, Error::Render(_))
}

/// Whether the owed reconcile runs now: one is owed, and `held` is false: no
/// settling displays or lost device are about to run their own.
fn owed_reconcile_due(reconcile_owed: bool, held: bool) -> bool {
    reconcile_owed && !held
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_render_failure, owed_reconcile_due};
    use crate::error::Error;

    #[test]
    fn a_render_error_is_a_render_failure_and_a_platform_error_is_not() {
        let render = Error::Render(crate::render::Error::SurfaceCreationFailed(0));
        let platform = Error::Platform(crate::platform::Error::AppbarRegistrationFailed);
        assert!(is_render_failure(&render));
        assert!(!is_render_failure(&platform));
    }

    #[test]
    fn an_owed_reconcile_runs_unless_the_displays_or_the_device_run_their_own() {
        assert!(owed_reconcile_due(true, false));
        assert!(!owed_reconcile_due(true, true));
        assert!(!owed_reconcile_due(false, false));
    }
}
