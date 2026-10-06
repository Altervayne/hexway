//! `AppState` as the message loop's `WindowEventHandler`: every platform event is
//! routed by window handle to the bar, the hub, or the host it belongs to.

// -- Crate Imports --
use super::AppState;
use super::close_routing::{CloseAction, route_close_request};
use super::metrics::{MetricKind, unpack_network_rate};
use super::timers::{TimerTick, clock_reading, route_timer_tick};
use crate::error::Error;
use crate::platform::{
    CloseSource, Key, KeyEvent, MouseEvent, PhysicalSize, SystemEvent, TimerId, WindowEventHandler,
    WindowHandle, WorkerMessage, request_exit,
};
use crate::ui::{HubKey, HubKeyEvent, WidgetAction};

// #################
// # Event routing #
// #################

impl WindowEventHandler for AppState {
    fn on_redraw(&mut self, window: WindowHandle) {
        // A lost device draws nothing until the recovery timer replaces it.
        if self.render_device_lost {
            return;
        }
        // Take the device borrow first, then locate the target by direct field
        // access. These are disjoint field borrows of `self`; routing both
        // through a single `&mut self` accessor would not compile. The hub is
        // checked after the bars; a paint for its window draws its list.
        let render_device = &self.render_device;
        let palette = &self.settings.palette;
        let drawn =
            if let Some(bar_instance) = self.bars.iter_mut().find(|bar| bar.handle == window) {
                bar_instance
                    .draw(render_device, palette)
                    .map_err(|error| ("frame draw failed", error))
            } else if window == self.hub.handle {
                self.hub
                    .draw(render_device, palette)
                    .map_err(|error| ("hub draw failed", error))
            } else {
                Ok(())
            };
        if let Err((context, error)) = drawn {
            self.note_render_failure(context, &error);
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
            TimerTick::Unrecognized => {}
        }
    }

    fn on_system_event(&mut self, event: SystemEvent) {
        match event {
            SystemEvent::ShellRestarted => self.renew_after_shell_restart(),
            SystemEvent::DisplayChanged => self.begin_topology_settle(),
            SystemEvent::WatchedFilesChanged => self.on_watched_files_changed(),
            SystemEvent::SettingsSaveFinished => self.on_settings_save_finished(),
        }
    }

    fn on_worker_message(&mut self, _window: WindowHandle, message: WorkerMessage) {
        // Route by the metric kind the code names; an unrecognized code is a
        // message for a metric this build does not handle, and is dropped. The
        // posting window is the host, which draws nothing: a system-global
        // metric fans out to every bar.
        let Some(metric_kind) = MetricKind::from_code(message.code) else {
            return;
        };
        // Fan out to every bar: decode the payload into the metric's setter, and
        // repaint a bar only when the value it shows changed. The setters take
        // raw scalars, so no `ui` sample type reaches `app`.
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
        // A click on a bar routes to that bar; otherwise, if it is the hub, to the
        // hub. Splitting the two keeps each `self` borrow disjoint and short.
        if self.bars.iter().any(|bar_instance| bar_instance.handle == window) {
            self.on_bar_mouse_input(window, event);
        } else if window == self.hub.handle {
            self.on_hub_mouse_input(event);
        }
    }

    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent) {
        // Only the focused hub receives keys; a stray key for any other window has
        // no text target and is ignored.
        if window != self.hub.handle {
            return;
        }
        // Translate the platform key event into the hub's own ui-level vocabulary,
        // so `ui` never learns a windows-rs type. `app` is the translation seam.
        let hub_event = match event {
            KeyEvent::Character(character) => HubKeyEvent::Character(character),
            KeyEvent::Pressed(key) => HubKeyEvent::Pressed(hub_key_from(key)),
        };
        let outcome = self.hub.hub.on_key(hub_event);
        if outcome.needs_redraw {
            self.hub.handle.invalidate_all();
        }
        if outcome.dismiss {
            self.hide_hub();
            return;
        }
        if outcome.action != WidgetAction::None {
            // Hide before running the action, so the panel is gone before a
            // launch's `ShellExecuteExW` pumps messages behind it.
            self.hide_hub();
            self.dispatch_action(outcome.action);
        }
    }

    fn on_activation_changed(
        &mut self,
        window: WindowHandle,
        becoming_active: bool,
        other: Option<WindowHandle>,
    ) {
        // Only the hub auto-hides, and only when it loses activation.
        if window != self.hub.handle || becoming_active {
            return;
        }
        // Activation handed to one of our own bars leaves the hub to that bar's
        // pointer routing, which hides, toggles, or moves it on the press and
        // the click.
        if let Some(other_window) = other {
            if self.bars.iter().any(|bar_instance| bar_instance.handle == other_window) {
                return;
            }
        }
        self.hide_hub();
    }

    fn on_close_requested(&mut self, window: WindowHandle, source: CloseSource) {
        // An exit only ends the loop; the windows are torn down as `AppState`
        // drops.
        match route_close_request(window == self.hub.handle, source) {
            CloseAction::HideHub => self.hide_hub(),
            CloseAction::Exit => request_exit(),
        }
    }

    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        // The hub is checked before the bars: its surface simply resizes to the new
        // client size and draws. It carries no appbar reservation, so none of the
        // bar's DPI/reserve dance applies. A resized surface is staged, so it
        // draws now rather than at the next paint.
        if window == self.hub.handle {
            let resized = self.hub.surface.resize(physical_size, dpi);
            self.hub.dpi = dpi;
            if let Err(error) = resized {
                self.note_render_failure("hub surface resize failed", &error);
            }
            if !self.render_device_lost {
                let drawn = self.hub.draw(&self.render_device, &self.settings.palette);
                if let Err(error) = drawn {
                    self.note_render_failure("hub draw failed", &error);
                }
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

// ###################
// # Key translation #
// ###################

/// Translate a platform command key into the hub's own ui-level key, keeping the
/// windows-rs vocabulary out of `ui`.
fn hub_key_from(key: Key) -> HubKey {
    match key {
        Key::Escape => HubKey::Escape,
        Key::Enter => HubKey::Enter,
        Key::ArrowUp => HubKey::ArrowUp,
        Key::ArrowDown => HubKey::ArrowDown,
        Key::Backspace => HubKey::Backspace,
    }
}
