//! A Hexspan session from its trigger to its close. The trigger reads the
//! window the person is in, hides Hexway's passing surfaces at once (no fade
//! may land in the frame), holds the bars still, waits for the desktop to
//! compose without them and asks the capture worker for every screen. With
//! the frames back, one overlay per screen draws its first frame, opaque,
//! and shows; the one under the pointer takes the keyboard, and when Windows
//! refuses it the foreground, Esc is taken as a hotkey for the session. At
//! the close the focus goes back first, then the overlays go, their frames
//! with them, and the holds are let go. Frames that are not back within the
//! grab's deadline are given up on, and an answer after it is dropped.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::GRAB_DEADLINE_TIMER;
use super::capture::{CaptureWorker, GRAB_DEADLINE, GrabRequest, GrabTicket};
use super::overlay::OverlayInstance;
use crate::platform::{
    EscapeHotkey, ForeignWindow, GrabFailure, ImagePixels, Monitor, cursor_position, enumerate_monitors,
    flush_composition, mouse_button_held, return_focus,
};
use crate::screen_tools::{CloseReason, Frame, FrameSet, SessionInput, SessionState, SpanTool, VirtualPoint, drag_threshold};
use crate::ui::copy::{Phrase, SCREENS_CHANGED};

/// How long a screen tool's line stays on the run chip.
const LINE_SHOWN_FOR: Duration = Duration::from_secs(5);

/// A grab under way: the screens asked for, the window to give the focus
/// back to, and whether a button was held at the trigger.
pub(super) struct Waiting {
    pub(super) ticket: GrabTicket,
    monitors: Vec<Monitor>,
    return_to: Option<ForeignWindow>,
    held_at_open: bool,
}

/// A session on screen. Field order is drop order: the overlays go before
/// the Esc hotkey.
pub(super) struct Session {
    pub(super) state: SessionState,
    pub(super) tool: SpanTool,
    /// Every screen's frame, kept for the tool and to upload again on a new
    /// render device.
    pub(super) frames: FrameSet<ImagePixels>,
    /// One per frame, in the same order.
    pub(super) overlays: Vec<OverlayInstance>,
    pub(super) return_to: Option<ForeignWindow>,
    pub(super) escape: Option<EscapeHotkey>,
    /// Whether an overlay has held the foreground: only then does losing it
    /// end the session.
    pub(super) activated: bool,
    /// The overlay the bar shows on, by its place.
    pub(super) bar_on: usize,
    /// The first frames are drawing: the bar fades in.
    pub(super) entering: bool,
}

impl Waiting {
    /// The grab is dropped before any overlay showed.
    pub(super) fn give_focus_back(self) {
        self.return_to.into_iter().for_each(return_focus);
    }
}

/// The device key of one screen's frame in one session.
fn frame_key(serial: u64, index: usize) -> u64 {
    (serial << 8) | index as u64
}

impl AppState {
    /// Hexspan's action, side panel item, routine step and hotkey: open it,
    /// or close it while it is open or on its way.
    pub(in crate::app::state) fn toggle_measure(&mut self) {
        if self.screen_tool.session.is_some() {
            return self.feed_session(SessionInput::OwnHotkey);
        }
        if self.drop_waiting_grab() || self.trigger_refused() {
            return;
        }
        self.read_ruler_settings();
        let return_to = match self.start.visible {
            true => self.start.return_to,
            false => self.return_window(self.press_active_now().previous),
        };
        self.hide_transients_now();
        self.hold_bars_for_screen_tool();
        // With no compositor to answer, the grab goes ahead at once.
        let _ = flush_composition();
        let monitors = match enumerate_monitors() {
            Ok(monitors) if !monitors.is_empty() => monitors,
            _ => {
                eprintln!("hexway: no screen was found to freeze");
                return self.abandon_grab(return_to);
            }
        };
        if self.screen_tool.capture.is_none() {
            match CaptureWorker::spawn(self.host.handle().worker_poster()) {
                Ok(worker) => self.screen_tool.capture = Some(worker),
                Err(error) => {
                    eprintln!("hexway: {error}");
                    return self.abandon_grab(return_to);
                }
            }
        }
        self.screen_tool.serial += 1;
        let serial = self.screen_tool.serial;
        let request = GrabRequest { serial, screens: monitors.iter().map(|monitor| monitor.bounds).collect() };
        if !self.screen_tool.capture.as_ref().is_some_and(|worker| worker.request(request)) {
            eprintln!("hexway: the capture worker stopped");
            self.screen_tool.capture = None;
            return self.abandon_grab(return_to);
        }
        let ticket = GrabTicket::new(serial, Instant::now());
        self.screen_tool.waiting = Some(Waiting { ticket, monitors, return_to, held_at_open: mouse_button_held() });
        if self.host.handle().start_interval_timer(GRAB_DEADLINE_TIMER, GRAB_DEADLINE).is_err() {
            eprintln!("hexway: the wait for the frozen screens has no deadline");
        }
    }

    /// The capture worker answered: the grab still waited on opens its
    /// session, in time; one asked for by a trigger already gone, or late,
    /// is dropped.
    pub(in crate::app::state) fn drain_screen_grabs(&mut self) {
        let answered = self.screen_tool.capture.as_ref().map(CaptureWorker::answered).unwrap_or_default();
        for outcome in answered {
            let now = Instant::now();
            if let Some(waiting) = self.screen_tool.waiting.take_if(|waiting| waiting.ticket.takes(outcome.serial, now)) {
                self.host.handle().stop_timer(GRAB_DEADLINE_TIMER);
                self.open_session(waiting, outcome.frames);
            }
        }
        self.on_grab_deadline();
    }

    /// Make an overlay per frame, draw each one's first frame, show them all
    /// and give the one under the pointer the keyboard. With the render
    /// device lost nothing could draw: the trigger is given up.
    fn open_session(&mut self, waiting: Waiting, grabbed: Vec<Result<ImagePixels, GrabFailure>>) {
        let Waiting { ticket, monitors, return_to, held_at_open } = waiting;
        let serial = ticket.serial;
        if self.render_device_lost {
            eprintln!("hexway: the render device is lost, so Hexspan stays closed");
            return self.abandon_grab(return_to);
        }
        let mut frames = Vec::with_capacity(monitors.len());
        for (monitor, grab) in monitors.iter().zip(grabbed) {
            let origin = VirtualPoint { x: monitor.bounds.left, y: monitor.bounds.top };
            let pixels = match grab {
                Ok(pixels) => pixels,
                Err(failure) => {
                    eprintln!("hexway: a screen could not be frozen: {failure}");
                    return self.abandon_grab(return_to);
                }
            };
            let (width, height) = (pixels.width(), pixels.height());
            match Frame::new(origin, width, height, monitor.dpi, pixels) {
                Some(frame) => frames.push(frame),
                None => {
                    eprintln!("hexway: a frozen screen was not whole");
                    return self.abandon_grab(return_to);
                }
            }
        }
        let frames = FrameSet::new(frames);
        let mut overlays: Vec<OverlayInstance> = Vec::with_capacity(monitors.len());
        for (index, (monitor, frame)) in monitors.iter().zip(frames.frames()).enumerate() {
            match OverlayInstance::new(&self.render_device, monitor, frame_key(serial, index), frame.pixels()) {
                Ok(overlay) => overlays.push(overlay),
                Err(error) => {
                    eprintln!("hexway: an overlay could not be made: {error}");
                    overlays.iter().for_each(|overlay| self.render_device.release_frame(overlay.frame_key));
                    self.render_device.release_frame(frame_key(serial, index));
                    return self.abandon_grab(return_to);
                }
            }
        }
        let pointer = cursor_position().map(|point| VirtualPoint { x: point.x, y: point.y });
        let bar_on = pointer.and_then(|at| overlays.iter().position(|overlay| overlay.screen().contains(at))).unwrap_or(0);
        let ruler = self.screen_tool.ruler;
        self.screen_tool.session = Some(Session {
            state: SessionState::new(held_at_open, drag_threshold(overlays[bar_on].dpi)),
            tool: SpanTool::new(ruler.mode, ruler.unit, ruler.snapping),
            frames,
            overlays,
            return_to,
            escape: None,
            activated: false,
            bar_on,
            entering: true,
        });
        if let Some(point) = pointer {
            self.feed_session(SessionInput::Moved { point, buttons_held: held_at_open });
        }
        for index in 0..monitors.len() {
            self.draw_overlay(index);
        }
        self.show_overlays();
    }

    /// Show every overlay, the one the bar is on last and activated.
    fn show_overlays(&mut self) {
        let host = self.host.handle();
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        session.entering = false;
        for (index, overlay) in session.overlays.iter().enumerate() {
            if index != session.bar_on {
                overlay.window.show();
            }
        }
        let front = &session.overlays[session.bar_on];
        front.window.show_activated();
        front.handle.take_keyboard_focus();
        session.activated = front.handle.is_foreground();
        if !session.activated {
            session.escape = EscapeHotkey::register(host).ok();
            eprintln!("hexway: the overlay could not take the focus; the pointer, Close and Esc still close it");
        }
    }

    /// End the session for `reason`: the focus goes back first unless
    /// another window took it, then the overlays and their frames go, and
    /// the holds are let go. A change of screens is said on the run chip.
    pub(in crate::app::state) fn end_screen_tool(&mut self, reason: CloseReason) {
        let Some(session) = self.screen_tool.session.take() else {
            return;
        };
        if reason != CloseReason::FocusLost {
            session.return_to.into_iter().for_each(return_focus);
        }
        for overlay in &session.overlays {
            overlay.window.hide();
            self.render_device.release_frame(overlay.frame_key);
        }
        drop(session);
        self.release_screen_tool_holds();
        if reason == CloseReason::ScreensChanged {
            self.say_screen_tool_line(Phrase::new(SCREENS_CHANGED));
        }
    }

    /// The grab failed before any overlay showed, as the error stream just
    /// said: give the focus back and let go of the holds.
    fn abandon_grab(&mut self, return_to: Option<ForeignWindow>) {
        return_to.into_iter().for_each(return_focus);
        self.release_screen_tool_holds();
    }

    /// Say `line` on the run chip.
    pub(in crate::app::state) fn say_screen_tool_line(&mut self, line: Phrase) {
        self.runs.runner.note_line(line, None, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::frame_key;

    #[test]
    fn each_screen_of_each_session_has_its_own_frame_key() {
        assert_ne!(frame_key(1, 0), frame_key(1, 1));
        assert_ne!(frame_key(1, 0), frame_key(2, 0));
        assert_eq!(frame_key(3, 2), 0x302);
    }
}
