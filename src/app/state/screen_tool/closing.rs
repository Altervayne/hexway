//! A session's close and its short cues on the UI thread. A close the person
//! asked for (Esc, Close, the hotkey again, a copy, a pick) fades the
//! instrument bar over the frozen frame, which stays whole and then goes at
//! once with the overlays: it never fades into the live desktop. Any input but
//! a pointer move during the fade, and a lost focus or a change of screens,
//! ends the session on the spot. A new freeze lights the screen's frame and a
//! pick that keeps the session open lights the loupe's ring, each for a
//! moment, from the one timer that wakes at the soonest end; the pointer's
//! rest, for Hexsnap's question to UI Automation, rides it too.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::OVERLAY_CUE_TIMER;
use crate::platform::MouseEvent;
use crate::screen_tools::{CloseReason, SessionInput};
use crate::ui::motion::INSTRUMENTS;

/// What a pointer event on an overlay does while a close fades.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OnClose {
    /// It goes on to the overlay, which ignores it: a move, the pointer
    /// leaving.
    Heard,
    /// It ends the session instead of acting: a press, a release or the
    /// wheel, on the bar or off it.
    Hurries,
    /// Nothing: the overlays let clicks through, so a press is the screen's.
    Dropped,
}

/// What `event` does to a close under way, the overlays letting clicks
/// `through` or not.
pub(super) fn pointer_on_close(event: &MouseEvent, through: bool) -> OnClose {
    match event {
        _ if through => OnClose::Dropped,
        MouseEvent::Pressed { .. } | MouseEvent::Released { .. } | MouseEvent::Wheel { .. } => OnClose::Hurries,
        _ => OnClose::Heard,
    }
}

/// Whether a session must end before a recording's chrome shows: it is
/// still `open` and its close never began.
pub(super) fn ends_before_chrome(open: Option<bool>) -> bool {
    open == Some(true)
}

impl AppState {
    /// Close the session for a recording's start. Its overlays let every
    /// click through while they fade, so the screen under them takes the
    /// pointer at once; a session still open and not closing after that ends
    /// now, so the chrome never shows over it.
    pub(super) fn close_for_recording(&mut self) {
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.cues.let_through();
            session.overlays.iter().for_each(|overlay| overlay.handle.set_click_through(true));
        }
        self.feed_session(SessionInput::Finished);
        let open = self.screen_tool.session.as_ref().map(|session| session.cues.closing().is_none());
        if ends_before_chrome(open) {
            eprintln!("hexway: the screen tool did not close at the recording's start, so it ends now");
            self.end_screen_tool(CloseReason::Finished);
        }
    }

    /// A pointer event on an overlay: whether a close under way took it.
    pub(super) fn close_took_pointer(&mut self, event: &MouseEvent) -> bool {
        let session = self.screen_tool.session.as_ref();
        let Some((reason, through)) = session.and_then(|session| session.cues.closing().map(|reason| (reason, session.cues.through()))) else {
            return false;
        };
        match pointer_on_close(event, through) {
            OnClose::Heard => false,
            OnClose::Dropped => true,
            OnClose::Hurries => {
                self.end_screen_tool(reason);
                true
            }
        }
    }

    /// The session reached a close for `reason`: a close asked for fades the
    /// chrome first when animations are on, the rest end now.
    pub(super) fn close_screen_tool(&mut self, reason: CloseReason) {
        let fade = self.motion_scale.apply(INSTRUMENTS.exit).duration;
        let asked = matches!(reason, CloseReason::Cancelled | CloseReason::Finished);
        let Some(session) = self.screen_tool.session.as_mut().filter(|_| asked && !fade.is_zero()) else {
            return self.end_screen_tool(reason);
        };
        session.cues.begin_close(reason, Instant::now(), fade);
        self.drop_overlay_tip();
        self.invalidate_overlays();
        self.arm_overlay_cues();
    }

    /// `input` came while a close fades: whether it was heard here. A pointer
    /// move is ignored, a lost focus or a change of screens ends the session
    /// for that reason, and anything else ends it for the close under way.
    pub(super) fn hurry_close(&mut self, input: SessionInput) -> bool {
        let Some(closing) = self.screen_tool.session.as_ref().and_then(|session| session.cues.closing()) else {
            return false;
        };
        match input {
            SessionInput::Moved { .. } => {}
            SessionInput::FocusLost => self.end_screen_tool(CloseReason::FocusLost),
            SessionInput::ScreensChanged => self.end_screen_tool(CloseReason::ScreensChanged),
            _ => self.end_screen_tool(closing),
        }
        true
    }

    /// A key came while a close fades: it ends the session now.
    pub(super) fn hurry_close_on_key(&mut self) -> bool {
        let closing = self.screen_tool.session.as_ref().and_then(|session| session.cues.closing());
        closing.is_some_and(|reason| {
            self.end_screen_tool(reason);
            true
        })
    }

    /// A new freeze landed: the frame wears the accent for a moment.
    pub(super) fn flash_frame(&mut self) {
        let motion = self.motion_scale;
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.cues.flash_frame(Instant::now(), motion);
        }
        self.arm_overlay_cues();
    }

    /// A pick kept the session open: the loupe's ring wears the accent.
    pub(super) fn pulse_ring(&mut self) {
        let motion = self.motion_scale;
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.cues.pulse_ring(Instant::now(), motion);
        }
        self.arm_overlay_cues();
    }

    /// The timer wakes at the soonest end among the cues, or stops with none.
    /// With no timer to wake it, a close under way ends at once and the
    /// accents and the rest awaited let go.
    pub(super) fn arm_overlay_cues(&mut self) {
        let wake = self.screen_tool.session.as_ref().and_then(|session| session.cues.next_wake(Instant::now()));
        let Some(wait) = wake else {
            return self.host.handle().stop_timer(OVERLAY_CUE_TIMER);
        };
        if self.host.handle().start_interval_timer(OVERLAY_CUE_TIMER, wait).is_ok() {
            return;
        }
        eprintln!("hexway: the screen tool's cues have no timer");
        let closing = self.screen_tool.session.as_mut().and_then(|session| {
            session.cues.clear_accents();
            session.cues.closing()
        });
        match closing {
            Some(reason) => self.end_screen_tool(reason),
            None => self.invalidate_overlays(),
        }
    }

    /// A cue ended: an accent lets go and the overlays draw again, the
    /// pointer at rest asks what is under it, or the fade has run and the
    /// session ends.
    pub(in crate::app::state) fn on_overlay_cue_timer(&mut self) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return self.host.handle().stop_timer(OVERLAY_CUE_TIMER);
        };
        let settled = session.cues.settle(Instant::now());
        if let Some(reason) = settled.close {
            return self.end_screen_tool(reason);
        }
        if settled.rested {
            self.ask_snap_elements();
        }
        if settled.repaint {
            self.invalidate_overlays();
        }
        self.arm_overlay_cues();
    }

    /// The session is over: its timers stop and its tip goes.
    pub(super) fn stop_overlay_cues(&mut self) {
        self.host.handle().stop_timer(OVERLAY_CUE_TIMER);
        self.drop_overlay_tip();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OnClose, ends_before_chrome, pointer_on_close};
    use crate::platform::{MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers};

    #[test]
    fn a_click_or_the_wheel_during_a_fade_ends_it_and_a_move_does_not() {
        let position = PhysicalPoint { x: 10, y: 10 };
        let modifiers = PointerModifiers::default();
        let released = MouseEvent::Released { button: MouseButton::Left, position, modifiers };
        assert_eq!(pointer_on_close(&released, false), OnClose::Hurries, "a click on Refresh must end the fade, not act");
        assert_eq!(pointer_on_close(&MouseEvent::Wheel { delta: 120, position, modifiers }, false), OnClose::Hurries);
        assert_eq!(pointer_on_close(&MouseEvent::Moved { position }, false), OnClose::Heard);
        assert_eq!(pointer_on_close(&MouseEvent::Exited, false), OnClose::Heard);
    }

    #[test]
    fn a_close_from_recording_lets_every_press_through_and_never_hurries() {
        let position = PhysicalPoint { x: 10, y: 10 };
        let modifiers = PointerModifiers::default();
        let pressed = MouseEvent::Pressed { button: MouseButton::Left, position, modifiers, kind: PointerKind::Mouse, front: None };
        let released = MouseEvent::Released { button: MouseButton::Left, position, modifiers };
        for event in [pressed, released, MouseEvent::Wheel { delta: 120, position, modifiers }, MouseEvent::Moved { position }] {
            assert_eq!(pointer_on_close(&event, true), OnClose::Dropped, "{event:?}: the screen's, not the close's");
        }
    }

    #[test]
    fn the_chrome_shows_only_once_the_session_is_closing_or_gone() {
        assert!(ends_before_chrome(Some(true)), "open and not closing: it ends first");
        assert!(!ends_before_chrome(Some(false)), "its fade runs under the chrome, letting clicks through");
        assert!(!ends_before_chrome(None), "already gone");
    }
}
