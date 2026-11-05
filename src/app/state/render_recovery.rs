//! Recovery from a lost render device. Every render failure goes through one
//! check that asks the device whether it is lost; a lost device stops all
//! drawing and starts a recovery timer on the host, and each tick tries to build
//! a new device and move every surface onto it, the notice chips by the bars
//! too; Identify's numbers and the popped-out bars' edge lines are made again
//! on it.

// -- Std Imports --
use std::fmt::Display;

// -- Crate Imports --
use super::AppState;
use super::timers::{RENDER_RECOVERY_PERIOD, RENDER_RECOVERY_TIMER};
use crate::render::RenderDevice;

// ###################
// # Render recovery #
// ###################

impl AppState {
    /// Report a render failure. A failure on a lost device starts the recovery
    /// and is reported once; failures while it is under way stay quiet, and any
    /// other failure is reported as it is.
    pub(super) fn note_render_failure(&mut self, context: &str, error: &dyn Display) {
        let response = failure_response(self.render_device_lost, self.render_device.is_lost());
        match response {
            FailureResponse::Quiet => {}
            FailureResponse::Report => eprintln!("hexway: {context}: {error}"),
            FailureResponse::BeginRecovery => {
                let armed = self
                    .host
                    .handle()
                    .start_interval_timer(RENDER_RECOVERY_TIMER, RENDER_RECOVERY_PERIOD);
                match armed {
                    Ok(()) => {
                        self.render_device_lost = true;
                        eprintln!("hexway: render device lost; rebuilding");
                        // A lost device ends every exit at once.
                        self.finish_all_exits();
                    }
                    Err(timer_error) => eprintln!(
                        "hexway: render device lost and its recovery timer failed: {timer_error}"
                    ),
                }
            }
        }
    }

    /// The recovery timer's tick: build a new device, move every surface onto
    /// it, then replace the old one. Any failure leaves the timer running for
    /// the next tick, and a later attempt rebinds every surface again. The
    /// device is replaced last, so the text core never disagrees with the
    /// surfaces that draw with it.
    pub(super) fn recover_render_device(&mut self) {
        let Ok(render_device) = RenderDevice::new() else {
            return;
        };
        for bar_instance in &mut self.bars {
            if bar_instance.surface.rebind(&render_device).is_err() {
                return;
            }
        }
        if self.start.rebind(&render_device).is_err()
            || self.drag_window.surface.rebind(&render_device).is_err()
            || self.runs.chip.surface.rebind(&render_device).is_err()
            || self.flyout.surface.rebind(&render_device).is_err()
            || self.flyout.submenu.surface.rebind(&render_device).is_err()
            || self.status_flyout.surface.rebind(&render_device).is_err()
            || self.status.card.rebind(&render_device).is_err()
            || self.rebind_notices(&render_device).is_err()
            || self.rebind_banners(&render_device).is_err()
            || self.screen_tool.rebind(&render_device).is_err()
            || self
                .settings_app
                .instance
                .as_mut()
                .is_some_and(|instance| instance.surface.rebind(&render_device).is_err())
            || self
                .settings_app
                .history_window
                .as_mut()
                .is_some_and(|instance| instance.surface.rebind(&render_device).is_err())
            || self
                .settings_app
                .converter_window
                .as_mut()
                .is_some_and(|instance| instance.surface.rebind(&render_device).is_err())
            || self.settings_app.converter_tip.rebind(&render_device).is_err()
        {
            return;
        }
        self.drag_window.forget();
        // Outline windows and the volume popup are made again when next
        // needed, on the new device.
        self.hives.outlines.clear();
        self.drop_volume_chip();

        self.render_device = render_device;
        self.host.handle().stop_timer(RENDER_RECOVERY_TIMER);
        self.render_device_lost = false;
        let renderer = if self.render_device.uses_software_renderer() {
            "software"
        } else {
            "hardware"
        };
        eprintln!("hexway: render device rebuilt ({renderer} renderer)");
        self.restore_icons();
        self.request_pictures_again();
        // A rebound surface shows nothing until it draws, so every bar draws now.
        // Start draws when it next opens, or now when it is open.
        for index in 0..self.bars.len() {
            self.draw_bar_now(index);
        }
        if self.start.visible {
            self.draw_start_now();
            self.start.shadow_handle.invalidate_all();
        }
        self.redraw_run_chip();
        self.draw_settings_now();
        self.draw_pane(super::settings_window::Pane::History);
        self.draw_pane(super::settings_window::Pane::Converter);
        if self.flyout.visible {
            self.place_and_draw_flyout();
        }
        if self.status_flyout.visible {
            self.place_and_draw_status();
        }
        self.redraw_floating_surfaces();
        self.restore_screen_tool_frames();
        self.restack_banners();
        self.pay_owed_reconcile();
    }
}

// ####################
// # Failure response #
// ####################

/// What a render failure calls for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FailureResponse {
    /// The device is fine: report the failure as it is.
    Report,
    /// The device is lost: stop drawing and start the recovery.
    BeginRecovery,
    /// The recovery is already under way.
    Quiet,
}

fn failure_response(recovery_under_way: bool, device_lost: bool) -> FailureResponse {
    match (recovery_under_way, device_lost) {
        (true, _) => FailureResponse::Quiet,
        (false, true) => FailureResponse::BeginRecovery,
        (false, false) => FailureResponse::Report,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FailureResponse, failure_response};

    #[test]
    fn a_failure_on_a_healthy_device_is_reported() {
        assert_eq!(failure_response(false, false), FailureResponse::Report);
    }

    #[test]
    fn a_failure_on_a_lost_device_begins_the_recovery() {
        assert_eq!(
            failure_response(false, true),
            FailureResponse::BeginRecovery
        );
    }

    #[test]
    fn failures_during_the_recovery_stay_quiet() {
        assert_eq!(failure_response(true, true), FailureResponse::Quiet);
        assert_eq!(failure_response(true, false), FailureResponse::Quiet);
    }
}
