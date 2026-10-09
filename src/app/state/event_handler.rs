//! `AppState` as the message loop's `WindowEventHandler`: every platform event is
//! routed by window handle to the bar, Start, or the host it belongs to.

// -- Crate Imports --
use super::AppState;
use super::close_routing::{CloseAction, route_close_request};
use super::metrics::{MetricKind, unpack_network_rate};
use super::timers::{START_DEADLINE_TIMER, TimerTick, clock_reading, route_timer_tick};
use crate::error::Error;
use crate::platform::{
    CloseSource, KeyEvent, MouseEvent, PhysicalSize, SystemEvent, TimerId, WindowEventHandler,
    WindowHandle, WorkerMessage, request_exit,
};

// #################
// # Event routing #
// #################

impl WindowEventHandler for AppState {
    fn on_redraw(&mut self, window: WindowHandle) {
        // A lost device draws nothing until the recovery timer replaces it.
        if self.render_device_lost {
            return;
        }
        if window == self.start.handle {
            self.draw_start_now();
            return;
        }
        if window == self.runs.chip.handle {
            self.redraw_run_chip();
            return;
        }
        if window == self.flyout.handle {
            if self.flyout.visible {
                self.place_and_draw_flyout();
            }
            return;
        }
        if window == self.start.shadow_handle {
            if self.start.visible {
                let style = self.settings.effective.look.start_style;
                if let Err(error) =
                    self.start
                        .draw_shadow(&self.render_device, &self.settings.palette, style)
                {
                    self.note_render_failure("Start shadow draw failed", &error);
                }
            }
            return;
        }
        if let Some(index) = self.bars.iter().position(|bar| bar.handle == window) {
            self.draw_bar_now(index);
        }
    }

    fn on_timer(&mut self, window: WindowHandle, timer: TimerId) {
        match route_timer_tick(window == self.host.handle(), timer) {
            TimerTick::Clock => {
                // A bar repaints when the time it shows changed, or when its
                // last frame failed and it still shows an older one. A bar
                // whose first frame failed is hidden and gets no paints: it
                // draws here instead, and shows once a frame succeeds.
                let reading = clock_reading();
                for index in 0..self.bars.len() {
                    let changed = self.bars[index].bar.on_clock_tick(reading);
                    if !self.bars[index].shown {
                        self.draw_bar_now(index);
                    } else if changed || self.bars[index].repaint_owed {
                        self.bars[index].handle.invalidate_all();
                    }
                }
            }
            TimerTick::ShellRenewalRetry => self.retry_shell_renewal(),
            TimerTick::TopologySettled => self.finish_topology_settle(),
            TimerTick::RenderRecovery => self.recover_render_device(),
            TimerTick::StartClosed => self.hide_start_now(),
            TimerTick::StartDeadline => {
                self.host.handle().stop_timer(START_DEADLINE_TIMER);
                self.on_start_deadline();
            }
            TimerTick::AppsSettled => self.on_apps_settled(),
            TimerTick::Routine => self.on_routine_timer(),
            TimerTick::WindowFacts => self.on_window_facts_wait_ended(),
            TimerTick::ArrangerWatchdog => self.on_arranger_watchdog(),
            TimerTick::FlyoutDeadline => self.on_flyout_deadline(),
            TimerTick::Label => self.on_label_timer(),
            TimerTick::FactsRetry => self.on_facts_retry(),
            TimerTick::Starting => self.on_starting_timer(),
            TimerTick::RequestAnswer => self.on_request_answer_timer(),
            TimerTick::Settle => self.on_settle_timer(),
            TimerTick::PreviewShow => self.on_preview_show_timer(),
            TimerTick::PreviewHide => self.on_preview_hide_timer(),
            TimerTick::FlyoutMotion => self.on_flyout_motion_timer(),
            TimerTick::DragFlight => self.on_drag_flight_timer(),
            TimerTick::Unrecognized => {}
        }
    }

    fn on_system_event(&mut self, event: SystemEvent) {
        match event {
            SystemEvent::ShellRestarted => self.renew_after_shell_restart(),
            SystemEvent::DisplayChanged => self.begin_topology_settle(),
            SystemEvent::WatchedFilesChanged => self.on_watched_files_changed(),
            SystemEvent::SettingsSaveFinished => self.on_settings_save_finished(),
            SystemEvent::WorkResultsReady => self.drain_work_results(),
            SystemEvent::StartHotkeyPressed => self.on_start_hotkey(),
            SystemEvent::MotionSettingChanged => self.read_motion_settings(),
            SystemEvent::PopupDeactivated => self.on_start_deactivated(),
            SystemEvent::AppsFolderChanged => self.on_apps_folder_changed(),
            SystemEvent::WindowsChanged => self.on_windows_changed(),
            SystemEvent::FlyoutDeactivated => self.on_flyout_deactivated(),
        }
    }

    fn on_worker_message(&mut self, _window: WindowHandle, message: WorkerMessage) {
        // Route by the metric kind the code names; an unrecognized code is a
        // message for a metric this build does not handle, and is dropped. The
        // posting window is the host, which draws nothing: a system-global
        // metric fans out to every bar, which repaints only when the value it
        // shows changed.
        let Some(metric_kind) = MetricKind::from_code(message.code) else {
            return;
        };
        for bar_instance in &self.bars {
            let changed = match metric_kind {
                MetricKind::Cpu => bar_instance.bar.set_cpu_load(message.payload as u8),
                MetricKind::MemoryLoad => bar_instance.bar.set_memory_load(message.payload as u8),
                MetricKind::Network => {
                    let (received, sent) = unpack_network_rate(message.payload);
                    bar_instance.bar.set_network_rates(received, sent)
                }
            };
            if changed {
                bar_instance.handle.invalidate_all();
            }
        }
    }

    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if self
            .bars
            .iter()
            .any(|bar_instance| bar_instance.handle == window)
        {
            self.on_bar_mouse_input(window, event);
        } else if window == self.start.handle && self.start.visible {
            self.on_start_mouse_input(event);
        } else if window == self.runs.chip.handle {
            self.on_chip_mouse_input(event);
        } else if window == self.flyout.handle {
            self.on_flyout_mouse_input(event);
        }
    }

    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent) {
        // Only Start takes focus; a stray key for any other window is ignored.
        if window == self.start.handle && self.start.visible {
            self.on_start_key(event);
        } else if window == self.flyout.handle && self.flyout.visible {
            self.on_flyout_key(event);
        }
    }

    fn on_activation_changed(
        &mut self,
        window: WindowHandle,
        becoming_active: bool,
        other: Option<WindowHandle>,
    ) {
        // Only Start hides on losing activation, and at once: the other app is
        // in front, and a fade over it would catch its clicks. Activation
        // handed to one of our own bars leaves Start to that bar's pointer
        // routing, which hides, toggles, or moves it.
        if window == self.flyout.handle && !becoming_active {
            self.on_flyout_deactivated();
            return;
        }
        if window != self.start.handle || becoming_active || self.runs.dialog_open.get() {
            return;
        }
        if let Some(other_window) = other {
            if self
                .bars
                .iter()
                .any(|bar_instance| bar_instance.handle == other_window)
            {
                return;
            }
        }
        self.hide_start_now();
    }

    fn on_close_requested(&mut self, window: WindowHandle, source: CloseSource) {
        // An exit only ends the loop; the windows are torn down as `AppState`
        // drops.
        match route_close_request(self.surface_of(window), source) {
            CloseAction::HideStart => self.close_start(true),
            CloseAction::CloseFlyout => self.close_flyout(true),
            CloseAction::Ignore => {}
            CloseAction::Exit => request_exit(),
        }
    }

    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        // Start and its shadow are placed and sized at each open; a resize that
        // reaches them outside one only follows the window.
        if window == self.start.handle || window == self.start.shadow_handle {
            let surface = if window == self.start.handle {
                &mut self.start.surface
            } else {
                &mut self.start.shadow_surface
            };
            if let Err(error) = surface.resize(physical_size, dpi) {
                self.note_render_failure("Start surface resize failed", &error);
            }
            if self.start.visible {
                window.invalidate_all();
            }
            return;
        }

        let settling = self.topology_settling;
        let Some(index) = self.bars.iter().position(|bar| bar.handle == window) else {
            return;
        };
        let bar_instance = &mut self.bars[index];

        // While the displays settle, the stored bounds may name a monitor that is
        // gone, so only the surface follows the window; the reconcile re-asserts
        // every bar once the displays are still.
        let resized = if bar_instance.dpi != dpi && !settling {
            // DPI changed: rescale the thickness from the logical constant and
            // re-assert the reserved appbar space at the new scale.
            let monitor_bounds = bar_instance.monitor_bounds;
            bar_instance.reassert_at(monitor_bounds, dpi)
        } else {
            bar_instance
                .surface
                .resize(physical_size, dpi)
                .map_err(Error::from)
        };

        if let Err(error) = resized {
            self.note_render_failure("surface resize failed", &error);
        }
        self.draw_bar_now(index);
    }
}
