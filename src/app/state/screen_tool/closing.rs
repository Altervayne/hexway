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

/// Whether a mouse event ends a close under way instead of acting: a press,
/// a release or the wheel, on the bar or off it. A move or the pointer
/// leaving is ignored.
pub(super) fn hurries_close(event: &MouseEvent) -> bool {
    matches!(event, MouseEvent::Pressed { .. } | MouseEvent::Released { .. } | MouseEvent::Wheel { .. })
}

impl AppState {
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
    use super::hurries_close;
    use crate::platform::{MouseButton, MouseEvent, PhysicalPoint, PointerModifiers};

    #[test]
    fn a_click_or_the_wheel_during_a_fade_ends_it_and_a_move_does_not() {
        let position = PhysicalPoint { x: 10, y: 10 };
        let modifiers = PointerModifiers::default();
        let released = MouseEvent::Released { button: MouseButton::Left, position, modifiers };
        assert!(hurries_close(&released), "a click on Refresh must end the fade, not act");
        assert!(hurries_close(&MouseEvent::Wheel { delta: 120, position, modifiers }));
        assert!(!hurries_close(&MouseEvent::Moved { position }));
        assert!(!hurries_close(&MouseEvent::Exited));
    }
}
