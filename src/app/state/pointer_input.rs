//! Pointer routing for the bars: a mouse event delivered to a bar, converted to
//! its logical space, folded into its ui state, and its outcome acted on; the
//! window button it rests on goes to the previews, and its left presses and
//! releases to the status window's toggle, each press and release a line of
//! the click trace with what took it. A click that took the foreground from a
//! Windows shell surface opens the bell's center only when it was not that
//! center, and one that does nothing hands the focus back. Start's pointer is
//! routed in `start_input`; the window list surface's in `flyout_input`; the
//! other buttons in `bar_other_buttons`. The pointer's shape over every
//! window is decided here.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::bar_press::in_press_order;
use super::bar_other_buttons::click_input;
use super::start_close::StartClose;
use super::start_lifecycle::StartSource;
use super::timers::{DRAG_FLIGHT, DRAG_FLIGHT_TIMER};
use crate::app::windows::clicks::ClickButton;
use crate::app::status::hands_focus_back;
use crate::platform::{
    MouseButton, MouseEvent, PhysicalPoint, PointerShape, WindowHandle, double_click_time, trace_click, traced_foreground,
};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::motion::{PANEL, second_press_closes};
use crate::ui::{PointerEvent, StatusPointer, WidgetAction};

// #################
// # Pointer input #
// #################

impl AppState {
    /// Route a pointer event delivered to a bar. Bars never take activation, so
    /// Start cannot learn of a bar click by losing focus: any press on a bar,
    /// with any button, hides an open Start at once, except a left press on a
    /// Start button. A click on the Start button Start opened from closes it; a
    /// click on another bar's Start button opens it from that bar. What was
    /// active is read at a press on a window button before anything moves the
    /// foreground; the click acts at the release.
    pub(super) fn on_bar_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        let front = self.follow_press_front(event);
        if matches!(event, MouseEvent::Pressed { .. }) {
            self.end_key_stop(true);
            self.forget_waiting_menu();
            self.click_check_saw_press(window);
        }
        let taken = if self.on_move_bar_mouse(window, event) {
            Some("move")
        } else if self.on_pop_mouse(window, event) {
            Some("pop")
        } else if self.on_tray_mouse(window, event) {
            Some("tray")
        } else {
            self.on_bar_other_button(window, event).then_some("other")
        };
        let button = matches!(event, MouseEvent::Pressed { .. } | MouseEvent::Released { .. });
        if let Some(taker) = taken {
            if button {
                trace_click(|| format!("bar {:?} {event:?}: taken by the {taker} handler", self.bar_index(window)));
            }
            return;
        }
        // Fold the event into the bar in a tight scope, so the bar's borrow ends
        // before Start or an action needs `self`.
        let (outcome, app_part) = {
            let Some(bar_instance) = self.bar_for(window) else {
                return;
            };
            let app_part = bar_instance.bar.hovered_app_part();
            // Convert the physical client point to bar-local DIPs with the surface's
            // stored DPI (not a fresh query), so the hit-test space matches the
            // drawn frame across any brief DPI-change/repaint gap. The wheel goes
            // only to a status element.
            let local = |position| bar_instance.surface.to_bar_local(position);
            let pointer_event = match event {
                MouseEvent::Moved { position } => PointerEvent::Moved {
                    position: local(position),
                },
                // Answered below, with where the pointer is.
                MouseEvent::Exited | MouseEvent::CaptureLost => PointerEvent::Exited,
                MouseEvent::Pressed {
                    button: MouseButton::Left,
                    position,
                    ..
                } => PointerEvent::Pressed {
                    position: local(position),
                },
                MouseEvent::Released {
                    button: MouseButton::Left,
                    position,
                    ..
                } => PointerEvent::Released {
                    position: local(position),
                },
                MouseEvent::Wheel { position, delta, .. } => {
                    let position = local(position);
                    let gesture = bar_instance
                        .bar
                        .on_status_pointer(StatusPointer::Wheel { position, delta });
                    if let Some(gesture) = gesture {
                        self.on_status_gesture(window, gesture);
                    }
                    return;
                }
                MouseEvent::Pressed { .. } | MouseEvent::Released { .. } => return,
            };
            let outcome = match pointer_event {
                PointerEvent::Exited => bar_instance.bar.on_leave(bar_instance.pointer_place(), event == MouseEvent::CaptureLost),
                pointer_event => bar_instance.bar.on_mouse(pointer_event),
            };
            (outcome, app_part)
        };

        // Repaint only on a visual transition, keeping idle input churn-free; a
        // dock grown under the pointer follows it at its own pace.
        if outcome.needs_redraw {
            window.invalidate_all();
        } else if outcome.magnified {
            self.follow_magnified_pointer(window);
        }
        let hovered = self
            .bar_for(window)
            .and_then(|instance| instance.bar.hovered_window_button());
        match event {
            MouseEvent::Moved { .. } | MouseEvent::Exited => self.on_bar_hover(window, hovered),
            MouseEvent::Pressed { .. } => self.cancel_preview_wait(),
            _ => {}
        }
        self.follow_card_hover(window, matches!(event, MouseEvent::Pressed { .. }));
        if let MouseEvent::Moved { .. } = event {
            self.slide_app_menu(window, app_part);
        } else if let MouseEvent::Released { button: MouseButton::Left, .. } = event {
            self.release_waiting_menu(window);
        }
        let (dragging, aimed) = self.bar_for(window).map_or((false, false), |instance| {
            (instance.bar.is_dragging(), instance.bar.merge_aim().is_some())
        });
        self.hold_escape_while_dragging();
        if outcome.merge_rest {
            self.on_merge_rest(window);
        } else if !aimed && self.merge_tip_shown() {
            self.end_merge_tip();
        }
        if dragging && self.preview_showing().is_some() && !self.merge_tip_shown() {
            self.close_flyout(false);
        }

        if button {
            trace_click(|| format!("bar {:?} {event:?} over {}: opens {:?}, acts {:?}, press {:?}, click {:?}", self.bar_index(window), traced_foreground(), outcome.pressed_opens, outcome.action, outcome.window_press, outcome.window_click));
        }
        if matches!(outcome.pressed_opens, Some(WidgetAction::OpenAppMenu(_))) {
            self.own_window_took_front();
        }
        let read = |state: &Self| state.app_menu_press(window, outcome.pressed_opens);
        if in_press_order(self, read, |state| state.close_for_press(window, event, &outcome), |state, press| state.open_app_menu(window, press)) {
            return;
        }
        if outcome.flying_home {
            let _ = self
                .host
                .handle()
                .start_interval_timer(DRAG_FLIGHT_TIMER, DRAG_FLIGHT);
        }
        if let Some(drop) = outcome.merge {
            self.on_merge_drop(window, drop);
            return;
        }
        if let Some((key, index)) = outcome.reorder {
            self.reorder_slot(window, key, index);
            return;
        }
        if let (Some(hit), MouseEvent::Released { modifiers, .. }) = (outcome.window_click, event) {
            self.on_window_button_click(window, hit, click_input(ClickButton::Primary, modifiers));
            return;
        }
        // The Start button toggles Start against its own rect; every other
        // click hands its intent to the single dispatch site.
        match outcome.action {
            WidgetAction::OpenStart
                if self.start.visible && self.start.opened_from == Some(window) =>
            {
                // A double-click's second press while Start enters opens it once.
                let entry = self.motion_scale.apply(PANEL.enter).duration;
                if second_press_closes(self.start.opened_at, Instant::now(), double_click_time(), entry) {
                    self.close_start(StartClose::GiveBack);
                }
            }
            WidgetAction::Media(part) => self.on_media_button(window, part),
            WidgetAction::TrayIcon(id) => self.on_tray_click(window, id),
            WidgetAction::OpenStart => {
                // Open on another bar it moves there, entering anew; leaving,
                // it turns back where this press asks.
                if self.start.visible && !self.start.closing {
                    self.hide_start_now();
                }
                self.close_flyout(true);
                if let Some(anchor) = outcome.anchor {
                    self.open_start(StartSource::Bar { window, anchor });
                }
            }
            WidgetAction::OpenNotifications => self.click_bell(front),
            WidgetAction::OpenAppMenu(part) => self.run_bar_command(window, part),
            WidgetAction::None if hands_focus_back(front, false) => self.focus_back_to_app(),
            action => self.dispatch_action(action),
        }
    }
}

// #################
// # Pointer shape #
// #################

impl AppState {
    /// The pointer's shape at `position` over `window`: a screen tool's
    /// overlay and a Hexsnap editor say their own (`overlay_shape_at`,
    /// `snap_editor_shape_at`), the text cursor shows over a field that takes
    /// typing in Start, the hive naming popover, the clipboard history, Settings and the windows on
    /// its frame; the arrow everywhere else, the bars included.
    pub(super) fn pointer_shape_at(&self, window: WindowHandle, position: PhysicalPoint) -> PointerShape {
        if let Some(shape) = self.overlay_shape_at(window, position).or_else(|| self.snap_editor_shape_at(window, position)) { return shape; }
        let takes_text = if window == self.start.handle {
            self.start.visible && self.start.start.takes_text_at(self.start.surface.to_bar_local(position))
        } else if window == self.flyout.handle {
            let scale = DpiScale::from_dots_per_inch(window.dpi());
            let point = LogicalPoint { x: scale.physical_to_logical(position.x), y: scale.physical_to_logical(position.y) };
            self.flyout.visible && self.flyout.flyout.as_ref().is_some_and(|flyout| flyout.takes_text_at(point))
        } else if window == self.status_flyout.handle {
            let scale = DpiScale::from_dots_per_inch(window.dpi());
            self.board_takes_text_at(LogicalPoint { x: scale.physical_to_logical(position.x), y: scale.physical_to_logical(position.y) })
        } else if let Some(instance) = self.settings_app.pane_of(window).and_then(|pane| self.settings_app.pane(pane)) {
            instance.view.takes_text_at(instance.surface.to_bar_local(position))
        } else {
            false
        };
        if takes_text { PointerShape::Text } else { PointerShape::Arrow }
    }
}
