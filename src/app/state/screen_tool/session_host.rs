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
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::GRAB_DEADLINE_TIMER;
use super::active_tool::{ActiveTool, ToolKind};
use super::capture::{CaptureOutcome, CaptureWorker, GRAB_DEADLINE, GrabRequest, GrabTicket};
use super::cues::Cues;
use super::overlay::OverlayInstance;
use super::pick_input::KeptPick;
use super::before_grab::OverFullscreen;
use super::snap_boxes::SnapBoxes;
use super::snap_cut::hit_windows_now;
use super::snap_delay::Reopen;
use super::snap_start::SnapStart;
use crate::platform::{
    EscapeHotkey, ForeignWindow, ImagePixels, Monitor, ScreenRectangle, active_monitor, enumerate_monitors,
    flush_composition, mouse_button_held, return_focus,
};
use crate::screen_tools::{
    CloseReason, FrameSet, HitWindow, Loupe, SessionInput, SessionState, VirtualPoint, VirtualRect,
};
use crate::ui::copy::{Phrase, SCREENS_CHANGED};

/// A grab under way: the screens asked for, the window to give the focus
/// back to, whether a button was held at the trigger, and the tool it is for.
pub(super) struct Waiting {
    pub(super) ticket: GrabTicket,
    pub(super) monitors: Vec<Monitor>,
    pub(super) return_to: Option<ForeignWindow>,
    pub(super) held_at_open: bool,
    pub(super) kind: ToolKind,
    /// Hexsnap's: the windows at the freeze, top first, with their titles.
    pub(super) windows: (Vec<HitWindow>, Vec<String>),
    /// Hexsnap's: the screen an exclusive fullscreen app is on, taken whole
    /// with no overlay.
    pub(super) fullscreen: Option<ScreenRectangle>,
    /// Hexsnap's: the kind, mode and delay a delay's grab reopens in, kept
    /// with the grab until its session opens.
    pub(super) reopen: Option<Reopen>,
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
    /// Hexsnap's visual boxes of those frames, replaced with them.
    pub(super) boxes: SnapBoxes,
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
    /// Hexsnap's windows at the freeze, top first, and their titles.
    pub(super) windows: Vec<HitWindow>,
    pub(super) titles: Vec<String>,
}

/// Whether a session ending for `reason` gives the focus back: not when
/// another window took it, nor when the session handed it on.
fn gives_focus_back(reason: CloseReason) -> bool {
    !matches!(reason, CloseReason::FocusLost | CloseReason::HandedOn)
}

impl Waiting {
    /// The grab is dropped before any overlay showed.
    pub(super) fn give_focus_back(self) {
        self.return_to.into_iter().for_each(return_focus);
    }

    /// The kind, mode and delay Hexsnap opens in: what a delay's grab carries,
    /// else what `start` says.
    pub(super) fn snap_opening(&self, start: &SnapStart) -> Reopen {
        self.reopen.unwrap_or((start.kind, start.mode, 0))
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

    /// Hexpick's pick for an editor's ink, where the editor found Hexpick
    /// among the modules installed: Hexsnap's own program runs it too.
    pub(in crate::app::state) fn toggle_editor_pick(&mut self) {
        self.open_or_close_tool(ToolKind::Pick);
    }

    /// Open the tool `kind`, or close it while it is open or on its way; one
    /// whose module is not added is refused.
    pub(super) fn toggle_tool(&mut self, kind: ToolKind) {
        if self.refuses(kind.needs()) {
            return;
        }
        self.open_or_close_tool(kind);
    }

    fn open_or_close_tool(&mut self, kind: ToolKind) {
        if let Some(open) = self.screen_tool.session.as_ref().map(|session| session.tool.kind()) {
            let input = if open == kind { SessionInput::OwnHotkey } else { SessionInput::OtherToolHotkey };
            return self.feed_session(input);
        }
        let snap = kind == ToolKind::Snap;
        // A screen an earlier refusal named for the chip is forgotten.
        self.runs.chip.screen = None;
        if self.drop_waiting_grab() {
            return;
        }
        let Some(outcome) = self.trigger_outcome(snap) else {
            return;
        };
        let fullscreen = (outcome == OverFullscreen::TakeWhole).then(active_monitor).flatten();
        match kind {
            ToolKind::Snap => self.refresh_snap_start(),
            ToolKind::Span | ToolKind::Pick => self.read_tool_settings(),
        }
        let return_to = match self.start.visible {
            true => self.start.return_to,
            false => self.return_window(self.press_active_now().previous),
        };
        // A module's own process tracks no window: the one read at its launch.
        let return_to = return_to.or_else(|| self.screen_tool.launch_return.take());
        self.hide_transients_now();
        self.hold_bars_for_screen_tool();
        // With no compositor to answer, the grab goes ahead at once.
        let _ = flush_composition();
        let windows = if snap { hit_windows_now() } else { Default::default() };
        let fullscreen = fullscreen.map(|monitor| monitor.bounds);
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
        let held_at_open = mouse_button_held();
        let reopen = if snap { self.screen_tool.snap_reopen.take() } else { None };
        self.screen_tool.waiting = Some(Waiting { ticket, monitors, return_to, held_at_open, kind, windows, fullscreen, reopen });
        self.follow_side_gate();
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
            let outcome = match outcome {
                CaptureOutcome::Grabbed(grabbed) => grabbed,
                CaptureOutcome::Boxes { serial, indexes } => {
                    self.take_boxes(serial, indexes);
                    continue;
                }
            };
            let now = Instant::now();
            if let Some(waiting) = self.screen_tool.waiting.take_if(|waiting| waiting.ticket.takes(outcome.serial, now)) {
                self.host.handle().stop_timer(GRAB_DEADLINE_TIMER);
                self.open_session(waiting, outcome.frames);
            } else if self.screen_tool.refreezing.is_some_and(|ticket| ticket.takes(outcome.serial, now)) {
                self.end_refreeze();
                self.replace_frames(outcome.serial, outcome.frames);
            }
        }
        self.on_grab_deadline();
        self.on_hexpick_saves_finished();
        self.say_refused_history_saves();
        self.drain_snap_outputs();
        self.drain_snap_elements();
        self.drain_recording();
    }

    /// End the session for `reason`: the focus goes back first unless
    /// another window took it or was handed it, then the overlays go, and
    /// the holds are let go. The last pick is said on the run chip, even when
    /// a change of screens ended the session, since it was copied; a change
    /// of screens with no pick says nothing was copied. A history save
    /// refused meanwhile is said last. UI Automation's answers and visual
    /// boxes still to come are dropped, and text read while a delay held the
    /// chip shows.
    pub(in crate::app::state) fn end_screen_tool(&mut self, reason: CloseReason) {
        let Some(mut session) = self.screen_tool.session.take() else {
            return;
        };
        self.screen_tool.refreezing = None;
        self.screen_tool.capture.iter().for_each(CaptureWorker::drop_boxes);
        self.screen_tool.snap_elements.let_go();
        if gives_focus_back(reason) {
            session.return_to.into_iter().for_each(return_focus);
        } else if reason == CloseReason::HandedOn && self.role.is_module() {
            // A lone Hexsnap gives it back once its last editor closes.
            self.screen_tool.launch_return = session.return_to.take();
        }
        for overlay in &session.overlays {
            overlay.window.hide();
            self.render_device.release_frame(overlay.frame_key);
        }
        let (kept, copied) = (session.kept.take(), session.copied.take());
        let snap = match &session.tool {
            ActiveTool::Snap(tool) => Some(((tool.kind(), tool.mode(), session.loupe.shown()), session.overlays.get(session.bar_on))),
            _ => None,
        }
        .map(|(last, overlay)| (last, overlay.map(|overlay| overlay.bounds)));
        drop(session);
        self.stop_overlay_cues();
        self.release_screen_tool_holds(Some(reason));
        if let Some((last, screen)) = snap {
            self.keep_snap_state(last);
            if reason == CloseReason::ScreensChanged {
                self.say_snap_screens_changed(screen);
            }
        } else if let Some(text) = copied {
            self.say_measure_copied(text);
        } else if let Some(kept) = kept {
            self.say_kept_pick(kept);
        } else if reason == CloseReason::ScreensChanged {
            self.say_screen_tool_line(Phrase::new(SCREENS_CHANGED));
        }
        self.say_refused_history_saves();
        self.show_parked_text();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Waiting, gives_focus_back};
    use crate::screen_tools::CloseReason;

    #[test]
    fn a_session_handed_on_gives_no_focus_back_as_one_that_lost_it_and_a_finished_one_does() {
        assert!(!gives_focus_back(CloseReason::HandedOn), "the editor asked for it while the overlay held it");
        assert!(!gives_focus_back(CloseReason::FocusLost), "another window took it");
        for reason in [CloseReason::Finished, CloseReason::Cancelled, CloseReason::ScreensChanged] {
            assert!(gives_focus_back(reason), "{reason:?}");
        }
    }
    use crate::app::state::screen_tool::active_tool::ToolKind;
    use crate::app::state::screen_tool::capture::GrabTicket;
    use crate::app::state::screen_tool::snap_start::{RecordStart, SnapStart};
    use crate::screen_tools::{SnapKind, SnapMode, Tracks};
    use std::time::Instant;

    fn waiting(reopen: Option<(SnapKind, SnapMode, u8)>) -> Waiting {
        let ticket = GrabTicket::new(1, Instant::now());
        let (monitors, windows) = (Vec::new(), Default::default());
        Waiting { ticket, monitors, return_to: None, held_at_open: false, kind: ToolKind::Snap, windows, fullscreen: None, reopen }
    }

    #[test]
    fn a_delay_s_grab_carries_its_kind_mode_and_delay_to_the_session_it_opens() {
        let start = SnapStart {
            kind: SnapKind::Photo,
            mode: SnapMode::Region,
            loupe: false,
            hotkey: None,
            save: true,
            folder: None,
            find_controls: false,
            snapping: true,
            after: crate::config::CaptureAfter::Editor,
            record: RecordStart { countdown: 3, tracks: Tracks::default(), pointer: true, clicks: false, folder: None },
        };
        let carried = waiting(Some((SnapKind::Photo, SnapMode::Window, 3)));
        assert_eq!(carried.snap_opening(&start), (SnapKind::Photo, SnapMode::Window, 3), "the bar shows 3 s");
        assert_eq!(waiting(None).snap_opening(&start), (SnapKind::Photo, SnapMode::Region, 0), "a plain trigger");
    }
}
