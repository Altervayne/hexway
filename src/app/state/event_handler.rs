//! `AppState` as the message loop's `WindowEventHandler`: every platform event is
//! routed by window handle to the bar, the hub, or the host it belongs to.

// -- Crate Imports --
use super::AppState;
use super::close_routing::{CloseAction, route_close_request};
use super::metrics::MetricKind;
use super::placement::docked_placement;
use super::timers::{TimerTick, route_timer_tick};
use crate::platform::{
    CloseSource, Key, KeyEvent, MouseEvent, PhysicalSize, TimerId, WindowEventHandler,
    WindowHandle, WorkerMessage, request_exit,
};
use crate::render::DpiScale;
use crate::ui::{HubKey, HubKeyEvent, WidgetAction};

// #################
// # Event routing #
// #################

impl WindowEventHandler for AppState {
    fn on_redraw(&mut self, window: WindowHandle) {
        // Take the text-core borrow first, then locate the target by direct field
        // access. These are disjoint field borrows of `self`; routing both
        // through a single `&mut self` accessor would not compile.
        let text_core = self.render_device.text_core();
        if let Some(bar_instance) = self.bars.iter_mut().find(|bar| bar.handle == window) {
            if let Err(error) = bar_instance.draw(text_core) {
                // Diagnostics go to stderr.
                eprintln!("hexway: frame draw failed: {error}");
            }
            return;
        }
        // The hub is checked after the bars; a paint for its window draws its list.
        if window == self.hub.handle {
            if let Err(error) = self.hub.draw(text_core) {
                eprintln!("hexway: hub draw failed: {error}");
            }
        }
    }

    fn on_timer(&mut self, window: WindowHandle, timer: TimerId) {
        match route_timer_tick(window == self.host.handle(), timer) {
            TimerTick::Clock => {
                for bar_instance in &self.bars {
                    bar_instance.handle.invalidate_all();
                }
            }
            TimerTick::Unrecognized => {}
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
        // Fan out to every bar that shows the metric: decode the payload into the
        // metric's typed setter, then repaint each bar so the new value appears
        // next frame. The setters take raw scalars, so `ui`'s metric-sample type
        // stays out of `app`.
        for bar_instance in &self.bars {
            match metric_kind {
                MetricKind::Cpu => bar_instance.bar.set_cpu_load(message.payload as u8),
                MetricKind::MemoryLoad => bar_instance.bar.set_memory_load(message.payload as u8),
                MetricKind::Network => {
                    bar_instance.bar.set_network_rate(message.payload as u64)
                }
            }
            bar_instance.handle.invalidate_all();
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
        // The toggle race: activation-on-mouse-down reaches here before the Start
        // button's click completes on mouse-up. When the activation went to one of
        // our own bars, that pending click will toggle the hub, so hiding now would
        // fight it. Suppress the auto-hide and let the click decide.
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
        // client size and repaints. It carries no appbar reservation, so none of
        // the bar's DPI/reserve dance applies.
        if window == self.hub.handle {
            if let Err(error) = self.hub.surface.resize(physical_size, dpi) {
                eprintln!("hexway: hub surface resize failed: {error}");
            }
            self.hub.dpi = dpi;
            window.invalidate_all();
            return;
        }

        let Some(bar_instance) = self.bar_for(window) else {
            return;
        };

        let resized = if bar_instance.dpi != dpi {
            // DPI changed: rescale the thickness from the logical constant and
            // re-assert the reserved appbar space, then recreate the surface to
            // the granted size. `reassert`'s `SetWindowPos` fires a nested
            // `WM_SIZE` that the re-entrancy guard drops, so we size the surface
            // from the rectangle it returns instead.
            let scale = DpiScale::from_dots_per_inch(dpi);
            let thickness = scale.logical_to_physical(bar_instance.thickness_logical);
            let placement = docked_placement(bar_instance.monitor_bounds, bar_instance.edge, thickness);
            let reserved = bar_instance
                .appbar_reservation
                .reassert(bar_instance.edge, placement);
            bar_instance.dpi = dpi;
            let reserved_size = PhysicalSize {
                width: reserved.width() as u32,
                height: reserved.height() as u32,
            };
            bar_instance.surface.resize(reserved_size, dpi)
        } else {
            bar_instance.surface.resize(physical_size, dpi)
        };

        if let Err(error) = resized {
            eprintln!("hexway: surface resize failed: {error}");
        }
        // Repaint the freshly sized surface (posts WM_PAINT; no nested dispatch).
        window.invalidate_all();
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
