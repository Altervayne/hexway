//! `AppState` as the message loop's `WindowEventHandler`: every platform event is
//! routed by window handle to the bar, Start, or the host it belongs to.

// -- Crate Imports --
use super::AppState;
use super::close_routing::{CloseAction, route_close_request};
use super::metrics::{MetricKind, unpack_network_rate};
use super::{start_close::StartClose, start_exit_flags::start_takes_input};
use super::timers::route_timer_tick;
use crate::app::slow_start::say_slow_start;
use crate::platform::{
    CloseSource, KeyEvent, MouseEvent, PhysicalPoint, PhysicalSize, PointerShape, SystemEvent, TimerId,
    WindowEventHandler, WindowHandle, WorkerMessage,
};

// #################
// # Event routing #
// #################

impl WindowEventHandler for AppState {
    fn on_first_message_answered(&mut self) {
        say_slow_start();
    }

    fn on_redraw(&mut self, window: WindowHandle) {
        // A lost device draws nothing until the recovery timer replaces it.
        if self.render_device_lost {
            return;
        }
        if window == self.start.handle {
            self.draw_start_now();
            return;
        }
        if let Some(pane) = self.settings_app.pane_of(window) {
            self.draw_pane(pane);
            return;
        }
        if window == self.runs.chip.handle {
            self.redraw_run_chip();
            return;
        }
        if self.redraw_notice(window)
            || self.redraw_ring(window)
            || self.redraw_screen_tool(window)
            || self.redraw_snap_editor(window)
        {
            return;
        }
        if window == self.flyout.handle || window == self.flyout.submenu.handle() {
            if self.flyout.visible {
                self.place_and_draw_flyout();
            }
            return;
        }
        if window == self.status_flyout.handle {
            if self.status_flyout.visible {
                self.place_and_draw_status();
            }
            return;
        }
        if window == self.start.shadow_handle {
            self.paint_start_shadow();
            return;
        }
        if let Some(index) = self.bars.iter().position(|bar| bar.handle == window) {
            self.paint_bar(index);
        } else if self.shelf.notch.as_ref().is_some_and(|notch| notch.handle == window) {
            self.draw_notch_now();
        }
    }

    fn on_timer(&mut self, window: WindowHandle, timer: TimerId) {
        if self.on_pop_timer(window, timer)
            || self.on_breath_timer(window, timer)
            || self.on_group_timer(window, timer)
            || self.on_magnify_timer(window, timer)
            || self.on_fullscreen_settle_timer(window, timer)
            || self.on_dock_still_timer(window, timer)
            || self.on_dock_turn_timer(window, timer)
            || self.on_picture_timer(window, timer)
            || self.on_colour_settle_timer(window, timer)
            || self.on_touch_timer(window, timer)
            || self.on_start_retry_timer(window, timer)
            || self.on_editor_follow_timer(window, timer)
            || self.on_editor_caret_timer(window, timer)
            || self.on_notch_timer(window, timer)
        {
            return;
        }
        let tick = route_timer_tick(window == self.host.handle(), timer);
        self.run_timer_tick(tick);
    }

    fn on_system_event(&mut self, event: SystemEvent) {
        self.run_system_event(event);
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
        if matches!(metric_kind, MetricKind::Network) {
            self.follow_network_rates();
        }
    }

    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if self.is_unseen_panel(window) {
            return;
        }
        if self.bars.iter().any(|bar_instance| bar_instance.handle == window) {
            self.on_bar_mouse_input(window, event);
        } else if window == self.start.handle && start_takes_input(self.start.visible, self.start.closing) {
            self.on_start_mouse_input(event);
        } else if window == self.runs.chip.handle {
            self.on_chip_mouse_input(event);
        } else if window == self.flyout.handle || window == self.flyout.submenu.handle() {
            self.on_flyout_mouse_input(window, event);
        } else if window == self.status_flyout.handle {
            self.on_status_mouse_input(event);
        } else if self.is_settings_window(window) {
            self.on_settings_mouse_input(window, event);
        } else if self.screen_tool.hears(window) {
            self.on_screen_tool_mouse(window, event);
        } else if self.snap_editors.holds(window) {
            self.on_snap_editor_mouse(window, event);
        } else if self.ring.owns(window) {
            self.on_ring_mouse(event);
        } else if !self.on_leaving_ring_mouse(window, event) && !self.on_notch_mouse(window, event) {
            self.on_notice_mouse(window, event);
        }
    }

    fn pointer_shape(&mut self, window: WindowHandle, position: PhysicalPoint) -> PointerShape {
        self.pointer_shape_at(window, position)
    }

    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent) {
        // Only Start (never while it leaves), the window list surface, the status
        // window, the settings window, an overlay, a Hexsnap editor, the notch
        // and the bars' key holder take focus; a stray key is ignored.
        if window == self.start.handle && start_takes_input(self.start.visible, self.start.closing) {
            self.on_start_key(event);
        } else if window == self.flyout.handle && self.flyout.visible {
            self.on_flyout_key(event);
        } else if window == self.status_flyout.handle && self.status_flyout.visible {
            self.on_status_key(event);
        } else if self.is_settings_window(window) {
            self.on_settings_key(window, event);
        } else if self.screen_tool.owns(window) {
            self.on_overlay_key(event);
        } else if self.snap_editors.holds(window) {
            self.on_snap_editor_key(window, event);
        } else if !self.on_shelf_key(window, event) {
            self.on_bar_key(window, event);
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
        if self.on_overlay_activation(window, becoming_active, other) || self.on_surface_activation(window, becoming_active) {
            return;
        }
        if window != self.start.handle || becoming_active || self.runs.dialog_open.get() {
            return;
        }
        if let Some(other_window) = other {
            if self.bars.iter().any(|bar_instance| bar_instance.handle == other_window) {
                return;
            }
        }
        self.on_start_lost_foreground();
    }

    fn on_close_requested(&mut self, window: WindowHandle, source: CloseSource) {
        // An exit only ends the loop; the windows are torn down as `AppState`
        // drops.
        if self.close_overlay_asked(window) {
            return;
        }
        match route_close_request(self.surface_of(window), source) {
            CloseAction::HideStart => {
                // Alt+F4 on a rebuild's own ask is its Cancel.
                if let Some(run) = self.start.start.asked_run().cloned() {
                    self.ask_cancelled(&run);
                }
                self.close_start(StartClose::Dismiss);
            }
            CloseAction::CloseFlyout => self.close_flyout(true),
            CloseAction::CloseStatus => self.close_status_flyout(true),
            CloseAction::CloseShelf => self.close_shelf_card(true),
            CloseAction::LeaveBar => self.end_key_stop(true),
            CloseAction::CloseSettings => self.close_settings(),
            CloseAction::CloseRecord => self.close_editor_window(window),
            CloseAction::CloseSnapEditor => self.close_snap_editor(window),
            CloseAction::Ignore => {}
            CloseAction::Exit => self.exit_from_outside(),
        }
    }

    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        if self.ring_resized(window, physical_size, dpi) {
            return;
        }
        if let Some(pane) = self.settings_app.pane_of(window) {
            self.on_settings_resize(pane, physical_size, dpi);
            return;
        }
        if self.snap_editors.holds(window) {
            return self.on_snap_editor_resize(window, physical_size, dpi);
        }
        // Start and its shadow are placed and sized at each open; a resize that
        // reaches them outside one only follows the window, at Start's own
        // scale, never the screen's.
        if window == self.start.handle || window == self.start.shadow_handle {
            self.on_start_resize(window, physical_size, dpi);
            return;
        }
        self.on_bar_resize(window, physical_size, dpi);
    }
}
