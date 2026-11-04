//! A screen tool's session from its trigger to its close. The trigger reads
//! the window the person is in, hides Hexway's passing surfaces at once (no
//! fade may land in the frame), holds the bars still, waits for the desktop
//! to compose without them and asks the capture worker for every screen
//! (`open_session` takes it from there: the overlays, their first frame, the
//! keyboard). At the close the focus goes back first, then the overlays go,
//! their frames with them, and the holds are let go. Frames that are not back
//! within the grab's deadline are given up on, and an answer after it is
//! dropped. A trigger of the tool already open closes it; another tool's is
//! ignored.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::GRAB_DEADLINE_TIMER;
use super::active_tool::{ActiveTool, ToolKind};
use super::capture::{CaptureWorker, GRAB_DEADLINE, GrabRequest, GrabTicket};
use super::cues::Cues;
use super::overlay::OverlayInstance;
use super::pick_input::KeptPick;
use crate::platform::{
    EscapeHotkey, ForeignWindow, ImagePixels, Monitor, enumerate_monitors, flush_composition, mouse_button_held,
    return_focus,
};
use crate::screen_tools::{CloseReason, FrameSet, Loupe, SessionInput, SessionState, VirtualPoint, VirtualRect};
use crate::ui::copy::{Phrase, SCREENS_CHANGED, SPAN_COPIED};

/// How long a screen tool's line stays on the run chip.
const LINE_SHOWN_FOR: Duration = Duration::from_secs(5);

/// A grab under way: the screens asked for, the window to give the focus
/// back to, whether a button was held at the trigger, and the tool it is for.
pub(super) struct Waiting {
    pub(super) ticket: GrabTicket,
    pub(super) monitors: Vec<Monitor>,
    pub(super) return_to: Option<ForeignWindow>,
    pub(super) held_at_open: bool,
    pub(super) kind: ToolKind,
}

/// A session on screen. Field order is drop order: the overlays go before
/// the Esc hotkey.
pub(super) struct Session {
    pub(super) state: SessionState,
    pub(super) tool: ActiveTool,
    /// The loupe: Hexpick's always shows, Hexspan's when it is turned on.
    pub(super) loupe: Loupe,
    /// The pixel the pointer last said it was on.
    pub(super) pointer: Option<VirtualPoint>,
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
    /// The accents, and the close's fade.
    pub(super) cues: Cues,
    /// The screens showing HDR, asked for at the first pick.
    pub(super) hdr_screens: Option<Vec<VirtualRect>>,
    /// The last pick, said on the run chip when the session ends.
    pub(super) kept: Option<KeptPick>,
    /// The measurement copied, said on the run chip when the session ends.
    pub(super) copied: Option<String>,
}

impl Waiting {
    /// The grab is dropped before any overlay showed.
    pub(super) fn give_focus_back(self) {
        self.return_to.into_iter().for_each(return_focus);
    }
}

impl AppState {
    /// Hexspan's action, side panel item, routine step and hotkey.
    pub(in crate::app::state) fn toggle_measure(&mut self) {
        self.toggle_tool(ToolKind::Span);
    }

    /// Hexpick's action, side panel item, routine step and hotkey.
    pub(in crate::app::state) fn toggle_pick(&mut self) {
        self.toggle_tool(ToolKind::Pick);
    }

    /// Open the tool `kind`, or close it while it is open or on its way.
    fn toggle_tool(&mut self, kind: ToolKind) {
        if let Some(open) = self.screen_tool.session.as_ref().map(|session| session.tool.kind()) {
            let input = if open == kind { SessionInput::OwnHotkey } else { SessionInput::OtherToolHotkey };
            return self.feed_session(input);
        }
        if self.drop_waiting_grab() || self.trigger_refused() {
            return;
        }
        self.read_tool_settings();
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
        if !self.ensure_capture_worker() {
            return self.abandon_grab(return_to);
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
        self.screen_tool.waiting = Some(Waiting { ticket, monitors, return_to, held_at_open: mouse_button_held(), kind });
        if self.host.handle().start_interval_timer(GRAB_DEADLINE_TIMER, GRAB_DEADLINE).is_err() {
            eprintln!("hexway: the wait for the frozen screens has no deadline");
        }
    }

    /// The capture worker is running, started now when it is not. Returns
    /// whether it is.
    pub(super) fn ensure_capture_worker(&mut self) -> bool {
        if self.screen_tool.capture.is_some() {
            return true;
        }
        match CaptureWorker::spawn(self.host.handle().worker_poster()) {
            Ok(worker) => self.screen_tool.capture = Some(worker),
            Err(error) => eprintln!("hexway: {error}"),
        }
        self.screen_tool.capture.is_some()
    }

    /// The capture worker answered: the grab still waited on opens its
    /// session, in time, and one asked for by an open session replaces its
    /// frames; one asked for by a trigger already gone, or late, is dropped.
    /// The saves of the pick history that were refused are said too, and
    /// what the writer of Hexpick's settings reports is taken in.
    pub(in crate::app::state) fn drain_screen_grabs(&mut self) {
        let answered = self.screen_tool.capture.as_ref().map(CaptureWorker::answered).unwrap_or_default();
        for outcome in answered {
            let now = Instant::now();
            if let Some(waiting) = self.screen_tool.waiting.take_if(|waiting| waiting.ticket.takes(outcome.serial, now)) {
                self.host.handle().stop_timer(GRAB_DEADLINE_TIMER);
                self.open_session(waiting, outcome.frames);
            } else if self.screen_tool.refreezing.is_some_and(|ticket| ticket.takes(outcome.serial, now)) {
                self.screen_tool.refreezing = None;
                self.replace_frames(outcome.frames);
            }
        }
        self.on_grab_deadline();
        self.on_hexpick_saves_finished();
        self.say_refused_history_saves();
    }

    /// End the session for `reason`: the focus goes back first unless
    /// another window took it, then the overlays and their frames go, and
    /// the holds are let go. The last pick is said on the run chip, even when
    /// a change of screens ended the session, since it was copied; a change
    /// of screens with no pick says nothing was copied. A history save
    /// refused meanwhile is said last.
    pub(in crate::app::state) fn end_screen_tool(&mut self, reason: CloseReason) {
        let Some(mut session) = self.screen_tool.session.take() else {
            return;
        };
        self.screen_tool.refreezing = None;
        if reason != CloseReason::FocusLost {
            session.return_to.into_iter().for_each(return_focus);
        }
        for overlay in &session.overlays {
            overlay.window.hide();
            self.render_device.release_frame(overlay.frame_key);
        }
        let (kept, copied) = (session.kept.take(), session.copied.take());
        drop(session);
        self.stop_overlay_cues();
        self.release_screen_tool_holds();
        if let Some(text) = copied {
            self.say_screen_tool_line(Phrase::new(SPAN_COPIED).with("value", text));
        } else if let Some(kept) = kept {
            self.say_kept_pick(kept);
        } else if reason == CloseReason::ScreensChanged {
            self.say_screen_tool_line(Phrase::new(SCREENS_CHANGED));
        }
        self.say_refused_history_saves();
    }

    /// The grab failed before any overlay showed, as the error stream just
    /// said: give the focus back and let go of the holds.
    pub(super) fn abandon_grab(&mut self, return_to: Option<ForeignWindow>) {
        return_to.into_iter().for_each(return_focus);
        self.release_screen_tool_holds();
    }

    /// Say `line` on the run chip.
    pub(in crate::app::state) fn say_screen_tool_line(&mut self, line: Phrase) {
        self.runs.runner.note_line(line, None, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Say `line` on the run chip with a colour's `swatch` before it and
    /// `note` under it.
    pub(super) fn say_colour_line(&mut self, line: Phrase, swatch: (u8, u8, u8), note: Option<Phrase>) {
        self.runs.runner.note_colour_line((line, swatch, note), LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }
}
