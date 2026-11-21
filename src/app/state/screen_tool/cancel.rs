//! What ends a session from outside it: the foreground going to a window
//! that is no overlay, a display plugged, unplugged, rotated or rescaled
//! (the frames no longer match the desktop), frames not back by the grab's
//! deadline, and Start opening, which sits
//! over the window the person was in, never over a frozen screen. Esc taken
//! as a hotkey and a close asked of an overlay go to the session as its own
//! keys would. The bar's link to every shortcut ends the session for the
//! Settings window it opens.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_lifecycle::SettingsOpening;
use super::super::timers::GRAB_DEADLINE_TIMER;
use super::active_tool::ToolKind;
use super::snap_delay::DelayEvent;
use crate::platform::{WindowHandle, active_monitor};
use crate::screen_tools::{CloseReason, FlowEvent, SessionInput};
use crate::ui::ListGroup;
use crate::ui::copy::{GRAB_TOO_SLOW, Phrase};

impl AppState {
    /// An overlay gained or lost activation: whether `window` is one. A loss
    /// to a window that is no overlay ends the session, once one held the
    /// foreground.
    pub(in crate::app::state) fn on_overlay_activation(
        &mut self,
        window: WindowHandle,
        becoming_active: bool,
        other: Option<WindowHandle>,
    ) -> bool {
        if !self.screen_tool.owns(window) {
            return false;
        }
        let to_overlay = other.is_some_and(|other| self.screen_tool.owns(other));
        let Some(session) = self.screen_tool.session.as_mut() else {
            return true;
        };
        if becoming_active {
            session.activated = true;
            session.escape = None;
        } else if session.activated && !to_overlay {
            self.feed_session(SessionInput::FocusLost);
        }
        true
    }

    /// The displays changed: a grab under way is dropped, an open session
    /// ends and says so, Hexsnap's delay and a recording's countdown stop
    /// and say so, and a recording whose screen changed stops and keeps its
    /// file.
    pub(in crate::app::state) fn screen_tool_screens_changed(&mut self) {
        if self.drop_waiting_grab() {
            eprintln!("hexway: the screens changed while the grab was pending, so it was dropped and the screen tool stays closed");
        }
        if self.screen_tool.session.is_some() {
            eprintln!("hexway: the screens changed, so the open screen tool session ends");
        }
        self.feed_session(SessionInput::ScreensChanged);
        self.on_delay(DelayEvent::ScreensChanged);
        self.on_record_flow(FlowEvent::ScreensChanged);
        self.check_recorded_screen();
    }

    /// Drop a grab under way, if any, before its overlays show: the focus
    /// goes back and the holds go. Returns whether one was.
    pub(super) fn drop_waiting_grab(&mut self) -> bool {
        let Some(waiting) = self.screen_tool.waiting.take() else {
            return false;
        };
        self.host.handle().stop_timer(GRAB_DEADLINE_TIMER);
        waiting.give_focus_back();
        self.release_screen_tool_holds(None);
        true
    }

    /// The grab's deadline may have passed: a grab still waited on then is
    /// given up on and the run chip says so; one not yet due is waited for
    /// again until it is. A new freeze under an open session is settled the
    /// same way.
    pub(in crate::app::state) fn on_grab_deadline(&mut self) {
        let now = Instant::now();
        let refreezing = self.settle_refreeze(now);
        let Some(ticket) = self.screen_tool.waiting.as_ref().map(|waiting| waiting.ticket) else {
            if !refreezing {
                self.host.handle().stop_timer(GRAB_DEADLINE_TIMER);
            }
            return;
        };
        if !ticket.expired(now) {
            let wait = ticket.remaining(now).max(Duration::from_millis(1));
            if self.host.handle().start_interval_timer(GRAB_DEADLINE_TIMER, wait).is_ok() {
                return;
            }
        }
        eprintln!(
            "hexway: the screens were not frozen in time, so the screen tool stays closed; its chip goes to {:?}",
            self.chip_screen_name()
        );
        self.drop_waiting_grab();
        self.say_screen_tool_line(Phrase::new(GRAB_TOO_SLOW));
    }

    /// The name of the screen the run chip goes to now, for the error stream.
    fn chip_screen_name(&self) -> Option<String> {
        let started = self.runs.started_from.and_then(|window| self.bars.iter().find(|bar| bar.handle == window));
        match started.or_else(|| self.bars.first()) {
            Some(bar) => Some(bar.monitor_device_name.clone()),
            None => self.runs.chip.screen.clone().or_else(active_monitor).map(|monitor| monitor.device_name),
        }
    }

    /// Whether the screen under the overlay at `index` took another scale,
    /// which ends the session.
    pub(super) fn overlay_rescaled(&mut self, index: usize) -> bool {
        let overlay = self.screen_tool.session.as_ref().and_then(|session| session.overlays.get(index));
        let rescaled = overlay.is_some_and(|overlay| overlay.handle.dpi() != overlay.dpi);
        if rescaled {
            eprintln!("hexway: a screen took another scale, so the open screen tool session ends");
            self.feed_session(SessionInput::ScreensChanged);
        }
        rescaled
    }

    /// Start is opening: a session ends first and gives the focus back.
    pub(in crate::app::state) fn end_screen_tool_for_start(&mut self) {
        self.drop_waiting_grab();
        self.end_screen_tool(CloseReason::Cancelled);
    }

    /// A click on a tool bar's Close, or on its hint's link to every
    /// shortcut: Close closes as Esc does; the link ends the session at once
    /// and opens Settings on the Keyboard page at that tool's shortcut.
    pub(super) fn leave_by_bar(&mut self, all_keys: bool) {
        if !all_keys {
            return self.feed_session(SessionInput::CloseButton);
        }
        let tool = match self.screen_tool.session.as_ref().map(|session| session.tool.kind()) {
            Some(ToolKind::Pick) => ListGroup::Hexpick,
            Some(ToolKind::Snap) => ListGroup::Hexsnap,
            Some(ToolKind::Span) | None => ListGroup::Hexspan,
        };
        self.end_screen_tool(CloseReason::Cancelled);
        self.open_settings(SettingsOpening::Requested);
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.go_to_tool_shortcuts(tool);
            instance.handle.invalidate_all();
        }
    }

    /// Esc came as the hotkey taken while no overlay could hold the focus:
    /// whether a session heard it.
    pub(in crate::app::state) fn escape_screen_tool(&mut self) -> bool {
        let held = self.screen_tool.session.as_ref().is_some_and(|session| session.escape.is_some());
        if held {
            self.feed_session(SessionInput::Escape);
        }
        held
    }

    /// Alt+F4, or a close asked from outside: whether `window` is an
    /// overlay, whose session heard it.
    pub(in crate::app::state) fn close_overlay_asked(&mut self, window: WindowHandle) -> bool {
        let owned = self.screen_tool.owns(window);
        if owned {
            self.feed_session(SessionInput::CloseAsked);
        }
        owned
    }
}
