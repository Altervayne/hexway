//! Hexsnap's input on its overlays: what its keys, its bar and the wheel ask
//! of its tool, and what the tool's answer does. Esc lets go of a menu, a
//! dropped corner or a held area before it reaches the session; the arrows
//! move a held area; a capture, or a Text-mode area to read, is cut from the
//! frozen frames before the session closes, which gives the focus back; a
//! delay closes the session at once and counts down on the chip; Record
//! starts a recording of the held area; the magnet's button and S flip the
//! remembered snapping mode.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::key_actions::SnapKey;
use crate::config::HexsnapKey;
use crate::platform::{ImagePixels, Key, KeyEvent, ScreenRectangle};
use crate::screen_tools::{CloseReason, Desk, Loupe, SessionInput, SnapAction, SnapTool, VirtualRect};
use crate::ui::{BarControl, SnapControl, snap_control};

/// Whether a wheel turn of `delta` steps in: toward the person, a negative
/// turn, steps in; away steps out.
pub(super) fn wheel_steps_in(delta: i32) -> bool {
    delta < 0
}

/// What the countdown field did with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FieldAnswer {
    /// The field looks different now.
    pub(super) changed: bool,
    /// Enter set this countdown.
    pub(super) set: Option<u8>,
}

/// A key while the countdown menu's field is open: digits go in, Backspace
/// takes one out, Enter sets a value of 0 to 30 and never records, and the
/// top row's digits change no mode. `None` when the field is closed or the
/// key is not its own (Esc goes on to let go of the menu).
pub(super) fn field_key(tool: &mut SnapTool, event: KeyEvent) -> Option<FieldAnswer> {
    tool.countdown_edit()?;
    let taken = |changed| Some(FieldAnswer { changed, set: None });
    match event {
        KeyEvent::Character(digit) if digit.is_ascii_digit() => taken(tool.type_countdown_digit(digit)),
        KeyEvent::Pressed { key: Key::Backspace, .. } => taken(tool.countdown_backspace()),
        KeyEvent::Pressed { key: Key::Enter, .. } => {
            let set = tool.commit_countdown_edit();
            Some(FieldAnswer { changed: set.is_some(), set })
        }
        KeyEvent::Pressed { key: Key::Digit(_), .. } => taken(false),
        _ => None,
    }
}

impl AppState {
    /// Run `body` with Hexsnap's tool, what it reads and the session's loupe,
    /// while Hexsnap is open.
    pub(super) fn with_snap<Answer>(
        &mut self,
        body: impl FnOnce(&mut SnapTool, Desk<'_, ImagePixels>, &mut Loupe) -> Answer,
    ) -> Option<Answer> {
        let session = self.screen_tool.session.as_mut()?;
        let ActiveTool::Snap(tool) = &mut session.tool else {
            return None;
        };
        let desk = Desk { frames: &session.frames, windows: &session.windows, boxes: session.boxes.indexes() };
        Some(body(tool, desk, &mut session.loupe))
    }

    /// Esc, a right-click or Alt+F4 on Hexsnap: an open menu, a dropped
    /// corner or a held area is let go first, before the session hears it.
    /// Returns whether one was.
    pub(super) fn snap_lets_go(&mut self, input: SessionInput) -> bool {
        let leaving = matches!(input, SessionInput::Escape | SessionInput::RightClicked | SessionInput::CloseAsked);
        let let_go = leaving && self.with_snap(|tool, desk, _| tool.cancel(desk)) == Some(true);
        if let_go {
            self.invalidate_overlays();
        }
        let_go
    }

    /// One of Hexsnap's keys.
    pub(super) fn on_snap_key(&mut self, key: SnapKey) {
        match key {
            SnapKey::Cancel => self.feed_session(SessionInput::Escape),
            SnapKey::Take => {
                let action = self.with_snap(|tool, _, _| tool.take_shown());
                action.into_iter().for_each(|action| self.act_on_snap(action));
            }
            SnapKey::Nudge(key, modifiers) => {
                let step = if modifiers.shift { 10 } else { 1 };
                let by = match key {
                    Key::ArrowLeft => (-step, 0),
                    Key::ArrowRight => (step, 0),
                    Key::ArrowUp => (0, -step),
                    _ => (0, step),
                };
                match self.with_snap(|tool, desk, _| tool.held().then(|| tool.nudge_held(by, desk))).flatten() {
                    Some(true) => self.invalidate_overlays(),
                    Some(false) => {}
                    None => self.nudge_pointer(key, modifiers),
                }
            }
            SnapKey::ZoomIn => self.step_loupe(true),
            SnapKey::ZoomOut => self.step_loupe(false),
            SnapKey::Snapping => self.flip_snapping(),
            other => {
                let changed = self.with_snap(|tool, desk, loupe| match other {
                    SnapKey::NextMode => tool.cycle_mode(true, desk),
                    SnapKey::PreviousMode => tool.cycle_mode(false, desk),
                    SnapKey::Mode(place) => tool.mode_at(usize::from(place), desk),
                    SnapKey::Kind => tool.flip_kind(desk),
                    SnapKey::Level { inward } => tool.step(inward, desk),
                    SnapKey::Anchor => tool.anchor_here(),
                    SnapKey::Loupe => {
                        loupe.toggle();
                        true
                    }
                    _ => false,
                });
                if changed == Some(true) {
                    self.invalidate_overlays();
                }
            }
        }
    }

    /// A key on Hexsnap's overlay while the countdown menu's field is open:
    /// digits go into it, Backspace takes one out, Enter sets the value (and
    /// never records); the top row's digits change no mode meanwhile. Returns
    /// whether the field took the key.
    pub(super) fn on_countdown_field_key(&mut self, event: KeyEvent) -> bool {
        let Some(answer) = self.with_snap(|tool, _, _| field_key(tool, event)).flatten() else {
            return false;
        };
        if answer.set.is_some() {
            self.remember_pre_record_countdown();
        }
        if answer.changed {
            self.invalidate_overlays();
        }
        true
    }

    /// The magnet's button or S: snapping turns off, or on again, in the
    /// tool and in Hexsnap's settings, the mode the next session opens with.
    /// It is a plain flip whatever keys are held.
    fn flip_snapping(&mut self) {
        let Some(on) = self.with_snap(|tool, _, _| tool.toggle_snapping()) else {
            return;
        };
        self.remember_snap_snapping(on);
        self.invalidate_overlays();
    }

    /// The pre-record bar's Pointer or Clicks toggle: `flip` turns it in the
    /// tool, and the value is remembered under `key`, the one the next
    /// recording and the Settings row start from.
    fn flip_record_switch(&mut self, key: HexsnapKey, flip: fn(&mut SnapTool) -> Option<bool>) {
        let Some(on) = self.with_snap(|tool, _, _| flip(tool)).flatten() else {
            return;
        };
        self.remember_record_switch(key, on);
        self.invalidate_overlays();
    }

    /// The pre-record bar's countdown is the one Hexsnap's settings keep now.
    fn remember_pre_record_countdown(&mut self) {
        if let Some(seconds) = self.with_snap(|tool, _, _| tool.pre_record().countdown) {
            self.remember_countdown(u32::from(seconds));
        }
    }

    /// The wheel on an overlay, `inward` as `wheel_steps_in` reads it.
    pub(super) fn step_snap_level(&mut self, inward: bool) {
        if self.with_snap(|tool, desk, _| tool.step(inward, desk)) == Some(true) {
            self.invalidate_overlays();
        }
    }

    /// A click on one of Hexsnap's bar's controls.
    pub(super) fn on_snap_bar_control(&mut self, control: BarControl) {
        let Some(chosen) = self.with_snap(|tool, _, _| snap_control(control, tool)).flatten() else {
            return;
        };
        match chosen {
            SnapControl::Close | SnapControl::AllKeys => self.leave_by_bar(chosen == SnapControl::AllKeys),
            SnapControl::DelayChoice(seconds) => {
                let action = self.with_snap(|tool, _, _| tool.choose_delay(seconds));
                action.into_iter().for_each(|action| self.act_on_snap(action));
            }
            SnapControl::Take => {
                let action = self.with_snap(|tool, _, _| tool.take_shown());
                action.into_iter().for_each(|action| self.act_on_snap(action));
            }
            SnapControl::Magnet => self.flip_snapping(),
            SnapControl::Pointer => self.flip_record_switch(HexsnapKey::Pointer, SnapTool::toggle_pointer),
            SnapControl::Clicks => self.flip_record_switch(HexsnapKey::Clicks, SnapTool::toggle_clicks),
            SnapControl::CountdownChoice(place) => {
                if self.with_snap(|tool, _, _| tool.choose_countdown(place)) == Some(true) {
                    self.remember_pre_record_countdown();
                    self.invalidate_overlays();
                }
            }
            other => {
                let changed = self.with_snap(|tool, desk, loupe| match other {
                    SnapControl::Kind(kind) => tool.set_kind(kind, desk),
                    SnapControl::Mode(mode) => tool.set_mode(mode, desk),
                    SnapControl::Delay => {
                        tool.toggle_menu();
                        true
                    }
                    SnapControl::Countdown => {
                        tool.toggle_countdown_menu();
                        true
                    }
                    SnapControl::More => {
                        tool.toggle_more_menu();
                        true
                    }
                    SnapControl::Track(track) => tool.toggle_track(track),
                    SnapControl::Loupe => {
                        loupe.toggle();
                        true
                    }
                    _ => false,
                });
                if changed == Some(true) {
                    self.invalidate_overlays();
                }
            }
        }
    }

    /// Do what the tool's answer asks.
    pub(super) fn act_on_snap(&mut self, action: SnapAction) {
        match action {
            SnapAction::Nothing => {}
            SnapAction::Redraw | SnapAction::HoldArea(_) => self.invalidate_overlays(),
            SnapAction::Recognize(area) => self.recognize_from_session(area),
            SnapAction::Capture(area) => self.capture_from_session(area),
            SnapAction::Delay(seconds) => self.delay_snap(seconds),
            SnapAction::Record(area) => self.record_held(area),
        }
    }

    /// Record the held `area`, unless the pre-record bar says it is too
    /// small, in which case Enter does nothing.
    fn record_held(&mut self, area: VirtualRect) {
        let recordable = self.held_words().is_some_and(|words| !words.record_off);
        if recordable {
            self.begin_recording(area);
        }
    }

    /// A delay was chosen: the session ends now, the focus goes back, and the
    /// chip counts down to a fresh grab in the same kind and mode.
    fn delay_snap(&mut self, seconds: u8) {
        let Some((kind, mode, screen)) = self.screen_tool.session.as_ref().and_then(|session| {
            let ActiveTool::Snap(tool) = &session.tool else {
                return None;
            };
            let screen: Option<ScreenRectangle> = session.overlays.get(session.bar_on).map(|overlay| overlay.bounds);
            Some((tool.kind(), tool.mode(), screen?))
        }) else {
            return;
        };
        self.end_screen_tool(CloseReason::Cancelled);
        self.start_snap_delay(seconds, (kind, mode), screen);
    }
}
