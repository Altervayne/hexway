//! A screen tool's session from open to close, as a pure state machine: every
//! input the overlays hear folds into the phase and comes back as one intent
//! the host carries out, so a tool hosted inside Hexway and one hosted alone
//! behave alike. A button already held when the session opens is ignored,
//! with every press, until all buttons are up, so a press that began before
//! the overlay existed never becomes a gesture. Esc, a right-click and Alt+F4 first drop a drag in
//! progress and keep the overlay; with no drag they close it. The tool's own
//! hotkey closes it at once, another tool's is ignored, and a lost foreground
//! or a change of screens ends it.

// -- Crate Imports --
use super::frame_set::VirtualPoint;

/// How far, in DIPs, a press travels before it is a drag.
const DRAG_THRESHOLD: u32 = 4;

/// The drag threshold on a screen of `dpi`, in its pixels.
pub fn drag_threshold(dpi: u32) -> i32 {
    ((DRAG_THRESHOLD * dpi + 48) / 96) as i32
}

/// Why a session closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    /// Esc, a right-click or Alt+F4 with no drag, the Close button, or the
    /// tool's hotkey pressed again.
    Cancelled,
    /// The tool did its work: a copy, a pick.
    Finished,
    /// Another window took the foreground.
    FocusLost,
    /// A screen was plugged, unplugged, rescaled or rotated: the frames no
    /// longer match the desktop.
    ScreensChanged,
    /// The capture went on to a window of its own, which asked for the
    /// foreground while the overlay held it: nothing is given back.
    HandedOn,
}

/// Where a session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A button is held that no gesture of this session pressed: input waits
    /// until it comes up.
    WaitingForRelease,
    /// The pointer moves with no button held.
    Aiming,
    /// The main button went down at `at` and has not moved past the drag
    /// threshold yet.
    Pressed { at: VirtualPoint, shift: bool },
    Dragging { from: VirtualPoint },
    Closed(CloseReason),
}

/// What the overlays heard, in desktop pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionInput {
    /// The pointer moved; `buttons_held` says whether any button is down now.
    Moved { point: VirtualPoint, buttons_held: bool },
    /// The main button went down, with Shift held or not.
    Pressed { point: VirtualPoint, shift: bool },
    /// The main button came up; `buttons_held` says whether another is
    /// still down.
    Released { point: VirtualPoint, buttons_held: bool },
    RightClicked,
    Escape,
    /// Alt+F4, or a close asked from outside.
    CloseAsked,
    /// The bar's Close button.
    CloseButton,
    /// The tool's own hotkey, pressed again.
    OwnHotkey,
    /// Another screen tool's hotkey.
    OtherToolHotkey,
    FocusLost,
    ScreensChanged,
    /// The tool finished its work and the session ends.
    Finished,
    /// The tool's work goes on in a window of its own: the session closes
    /// first, so the foreground leaving for that window ends nothing more.
    HandedOn,
}

/// What the host does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Nothing changed.
    Nothing,
    /// The tool aims at `at`: redraw what follows the pointer.
    Aim { at: VirtualPoint },
    /// The main button went down while aiming, before anything says whether
    /// it will drag.
    Press { at: VirtualPoint, shift: bool },
    /// A press and release with no drag between.
    Click { at: VirtualPoint, shift: bool },
    DragStarted { from: VirtualPoint, to: VirtualPoint },
    DragMoved { from: VirtualPoint, to: VirtualPoint },
    DragEnded { from: VirtualPoint, to: VirtualPoint },
    /// The drag in progress was dropped; the overlay stays.
    DragDropped,
    /// End the session: the overlays go and the foreground goes back.
    Close(CloseReason),
}

/// One session's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionState {
    phase: Phase,
    /// How far, in desktop pixels on either axis, a press moves before it is
    /// a drag.
    drag_threshold: i32,
}

impl SessionState {
    /// A session opening with a button `held_at_open` or not.
    pub fn new(held_at_open: bool, drag_threshold: i32) -> SessionState {
        let phase = if held_at_open { Phase::WaitingForRelease } else { Phase::Aiming };
        SessionState {
            phase,
            drag_threshold: drag_threshold.max(0),
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Fold `input` into the session and say what the host does.
    pub fn handle(&mut self, input: SessionInput) -> Intent {
        if matches!(self.phase, Phase::Closed(_)) {
            return Intent::Nothing;
        }
        match input {
            SessionInput::Moved { point, buttons_held } => self.moved(point, buttons_held),
            // While waiting, a press is ignored too: the button held before
            // may be another one, still down under it.
            SessionInput::Pressed { point, shift } => {
                if self.phase != Phase::Aiming {
                    return Intent::Nothing;
                }
                self.phase = Phase::Pressed { at: point, shift };
                Intent::Press { at: point, shift }
            }
            SessionInput::Released { point, buttons_held } => self.released(point, buttons_held),
            SessionInput::RightClicked | SessionInput::Escape | SessionInput::CloseAsked => self.escaped(),
            SessionInput::CloseButton | SessionInput::OwnHotkey => self.close(CloseReason::Cancelled),
            SessionInput::OtherToolHotkey => Intent::Nothing,
            SessionInput::FocusLost => self.close(CloseReason::FocusLost),
            SessionInput::ScreensChanged => self.close(CloseReason::ScreensChanged),
            SessionInput::Finished => self.close(CloseReason::Finished),
            SessionInput::HandedOn => self.close(CloseReason::HandedOn),
        }
    }

    fn moved(&mut self, point: VirtualPoint, buttons_held: bool) -> Intent {
        match self.phase {
            Phase::WaitingForRelease if buttons_held => Intent::Nothing,
            Phase::Pressed { at, .. } if buttons_held => {
                let travelled = (point.x - at.x).abs().max((point.y - at.y).abs());
                if travelled <= self.drag_threshold {
                    return Intent::Nothing;
                }
                self.phase = Phase::Dragging { from: at };
                Intent::DragStarted { from: at, to: point }
            }
            Phase::Dragging { from } if buttons_held => Intent::DragMoved { from, to: point },
            // A release the overlay never heard: the drag ends where the
            // pointer is.
            Phase::Dragging { from } => {
                self.phase = Phase::Aiming;
                Intent::DragEnded { from, to: point }
            }
            _ => {
                self.phase = Phase::Aiming;
                Intent::Aim { at: point }
            }
        }
    }

    fn released(&mut self, point: VirtualPoint, buttons_held: bool) -> Intent {
        let intent = match self.phase {
            Phase::WaitingForRelease if buttons_held => return Intent::Nothing,
            Phase::WaitingForRelease => Intent::Aim { at: point },
            Phase::Pressed { at, shift } => Intent::Click { at, shift },
            Phase::Dragging { from } => Intent::DragEnded { from, to: point },
            _ => return Intent::Nothing,
        };
        self.phase = Phase::Aiming;
        intent
    }

    /// Esc, a right-click or Alt+F4: a held press or drag is dropped and the
    /// overlay stays until its button comes up; otherwise the session closes.
    fn escaped(&mut self) -> Intent {
        match self.phase {
            Phase::Dragging { .. } => {
                self.phase = Phase::WaitingForRelease;
                Intent::DragDropped
            }
            Phase::Pressed { .. } => {
                self.phase = Phase::WaitingForRelease;
                Intent::Nothing
            }
            _ => self.close(CloseReason::Cancelled),
        }
    }

    fn close(&mut self, reason: CloseReason) -> Intent {
        self.phase = Phase::Closed(reason);
        Intent::Close(reason)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CloseReason, Intent, Phase, SessionInput, SessionState, drag_threshold};
    use crate::screen_tools::test_support::point;

    const THRESHOLD: i32 = 4;

    fn moved(x: i32, y: i32, buttons_held: bool) -> SessionInput {
        SessionInput::Moved { point: point(x, y), buttons_held }
    }

    fn pressed(x: i32, y: i32) -> SessionInput {
        SessionInput::Pressed { point: point(x, y), shift: false }
    }

    /// The main button up, with no other button left down.
    fn released(x: i32, y: i32) -> SessionInput {
        SessionInput::Released { point: point(x, y), buttons_held: false }
    }

    /// A session with a drag under way from (10, 10) to (50, 10).
    fn dragging() -> SessionState {
        let mut session = SessionState::new(false, THRESHOLD);
        session.handle(pressed(10, 10));
        assert_eq!(session.handle(moved(50, 10, true)), Intent::DragStarted { from: point(10, 10), to: point(50, 10) });
        session
    }

    #[test]
    fn a_button_held_at_open_is_ignored_until_it_comes_up() {
        let mut session = SessionState::new(true, THRESHOLD);
        assert_eq!(session.phase(), Phase::WaitingForRelease);
        assert_eq!(session.handle(moved(100, 100, true)), Intent::Nothing, "no drag from the old press");
        assert_eq!(session.handle(moved(300, 200, true)), Intent::Nothing);
        assert_eq!(session.handle(released(300, 200)), Intent::Aim { at: point(300, 200) });
        assert_eq!(session.phase(), Phase::Aiming);
        let mut unheard = SessionState::new(true, THRESHOLD);
        assert_eq!(unheard.handle(moved(5, 5, false)), Intent::Aim { at: point(5, 5) }, "a release heard elsewhere");
        unheard.handle(pressed(7, 7));
        assert_eq!(unheard.handle(released(7, 7)), Intent::Click { at: point(7, 7), shift: false }, "once aiming");
    }

    #[test]
    fn a_left_press_under_another_held_button_starts_no_gesture() {
        // The right or middle button was down at open; the left goes down and
        // up while it still is.
        let mut session = SessionState::new(true, THRESHOLD);
        assert_eq!(session.handle(pressed(20, 20)), Intent::Nothing);
        assert_eq!(session.handle(moved(80, 20, true)), Intent::Nothing, "no drag");
        let up_under = SessionInput::Released { point: point(80, 20), buttons_held: true };
        assert_eq!(session.handle(up_under), Intent::Nothing, "no click");
        assert_eq!(session.phase(), Phase::WaitingForRelease, "the other button is still down");
        assert_eq!(session.handle(moved(81, 20, false)), Intent::Aim { at: point(81, 20) }, "every button up");
        session.handle(pressed(81, 20));
        assert_eq!(session.handle(released(81, 20)), Intent::Click { at: point(81, 20), shift: false });
    }

    #[test]
    fn a_press_that_stays_within_the_threshold_is_a_click() {
        let mut session = SessionState::new(false, THRESHOLD);
        assert_eq!(session.handle(moved(10, 10, false)), Intent::Aim { at: point(10, 10) });
        let press = session.handle(SessionInput::Pressed { point: point(10, 10), shift: true });
        assert_eq!(press, Intent::Press { at: point(10, 10), shift: true }, "the press is heard as it happens");
        assert_eq!(session.handle(moved(14, 6, true)), Intent::Nothing, "four pixels is still a click");
        let released = session.handle(released(14, 6));
        assert_eq!(released, Intent::Click { at: point(10, 10), shift: true });
        assert_eq!(session.phase(), Phase::Aiming);
    }

    #[test]
    fn a_drag_starts_past_the_threshold_follows_and_ends_on_release() {
        let mut session = dragging();
        assert_eq!(session.handle(moved(60, 20, true)), Intent::DragMoved { from: point(10, 10), to: point(60, 20) });
        let ended = session.handle(released(61, 21));
        assert_eq!(ended, Intent::DragEnded { from: point(10, 10), to: point(61, 21) });
        assert_eq!(session.phase(), Phase::Aiming);
        let mut unheard = dragging();
        assert_eq!(unheard.handle(moved(70, 30, false)), Intent::DragEnded { from: point(10, 10), to: point(70, 30) });
    }

    #[test]
    fn esc_drops_a_drag_first_and_closes_the_second_time() {
        for escape in [SessionInput::Escape, SessionInput::RightClicked, SessionInput::CloseAsked] {
            let mut session = dragging();
            assert_eq!(session.handle(escape), Intent::DragDropped, "{escape:?} during a drag");
            assert_eq!(session.phase(), Phase::WaitingForRelease, "{escape:?}: the overlay stays");
            assert_eq!(session.handle(moved(80, 10, true)), Intent::Nothing, "the dropped drag's button");
            assert_eq!(session.handle(escape), Intent::Close(CloseReason::Cancelled), "{escape:?} again");
            let mut aiming = SessionState::new(false, THRESHOLD);
            assert_eq!(aiming.handle(escape), Intent::Close(CloseReason::Cancelled), "{escape:?} with nothing held");
        }
        let mut pressed_only = SessionState::new(false, THRESHOLD);
        pressed_only.handle(pressed(1, 1));
        assert_eq!(pressed_only.handle(SessionInput::Escape), Intent::Nothing, "a held press is dropped");
        assert_eq!(pressed_only.handle(released(1, 1)), Intent::Aim { at: point(1, 1) });
        let mut waiting = SessionState::new(true, THRESHOLD);
        assert_eq!(waiting.handle(SessionInput::Escape), Intent::Close(CloseReason::Cancelled), "nothing to drop");
    }

    #[test]
    fn the_own_hotkey_toggles_the_session_closed_and_another_tool_s_is_ignored() {
        let mut session = dragging();
        assert_eq!(session.handle(SessionInput::OtherToolHotkey), Intent::Nothing);
        assert_eq!(session.phase(), Phase::Dragging { from: point(10, 10) }, "the drag goes on");
        assert_eq!(session.handle(SessionInput::OwnHotkey), Intent::Close(CloseReason::Cancelled), "even mid-drag");
        assert_eq!(session.handle(SessionInput::OwnHotkey), Intent::Nothing, "a closed session hears nothing");
        let mut aiming = SessionState::new(false, THRESHOLD);
        assert_eq!(aiming.handle(SessionInput::CloseButton), Intent::Close(CloseReason::Cancelled));
    }

    #[test]
    fn a_press_becomes_a_drag_past_four_dip_at_the_screen_s_own_scale() {
        assert_eq!((drag_threshold(96), drag_threshold(120), drag_threshold(144), drag_threshold(192)), (4, 5, 6, 8));
    }

    #[test]
    fn focus_loss_a_screen_change_and_a_finished_tool_end_the_session_with_their_reason() {
        let cases = [
            (SessionInput::FocusLost, CloseReason::FocusLost),
            (SessionInput::ScreensChanged, CloseReason::ScreensChanged),
            (SessionInput::Finished, CloseReason::Finished),
            (SessionInput::HandedOn, CloseReason::HandedOn),
        ];
        for (input, reason) in cases {
            let mut session = dragging();
            assert_eq!(session.handle(input), Intent::Close(reason));
            assert_eq!(session.phase(), Phase::Closed(reason));
            assert_eq!(session.handle(moved(1, 1, false)), Intent::Nothing);
            assert_eq!(session.handle(SessionInput::Escape), Intent::Nothing);
            assert_eq!(session.handle(SessionInput::FocusLost), Intent::Nothing, "{reason:?}: a closed session ends once");
        }
    }
}
