//! A bar's left press and release against the status window, through the
//! toggle: the press on the element that opened the panel closes it and its
//! release is swallowed, wherever it lands, so the release can never open the
//! panel again; a press on another status element hides the panel's content
//! and its release on that element shows its panel in the same window, so
//! the person's app never sees the focus bounce; any other press closes it.
//! What was in front is read at a press on a status element, before anything
//! moves the foreground.

// -- Crate Imports --
use super::super::AppState;
use super::StatusKind;
use crate::app::status::{PressEffect, ReleaseEffect};
use crate::platform::WindowHandle;
use crate::render::{MotionScale, Presence};
use crate::ui::StartAnchor;

impl AppState {
    /// A left press on `bar`, on a status element of `kind` when it landed
    /// on one.
    pub(in crate::app::state) fn status_press(&mut self, bar: WindowHandle, kind: Option<StatusKind>) {
        if kind.is_some() {
            let previous = self.press_active_now().previous;
            self.status_flyout.press_return = self.return_window(previous);
        }
        match self.status_flyout.toggle.on_press(bar, kind) {
            PressEffect::Nothing => {}
            PressEffect::Close => self.close_status_flyout(true),
            PressEffect::HideForSwitch => {
                let surface = &mut self.status_flyout.surface;
                let _ = surface.set_presence(Presence::Hidden, MotionScale::Off);
                let _ = surface.commit();
            }
        }
    }

    /// A left release on `bar`: `clicked` names the status element when the
    /// press and the release made a click on it, opening from `anchor`.
    /// Returns whether the release was swallowed.
    pub(in crate::app::state) fn status_release(
        &mut self,
        bar: WindowHandle,
        clicked: Option<StatusKind>,
        anchor: Option<StartAnchor>,
    ) -> bool {
        match self.status_flyout.toggle.on_release(bar, clicked) {
            ReleaseEffect::Nothing => false,
            ReleaseEffect::Swallow => true,
            ReleaseEffect::Close => {
                self.close_status_flyout(true);
                false
            }
            effect @ (ReleaseEffect::Open | ReleaseEffect::OpenInPlace) => {
                let in_place = effect == ReleaseEffect::OpenInPlace && self.status_flyout.visible;
                match anchor {
                    Some(anchor) => {
                        let return_to = self.status_flyout.press_return.take();
                        self.open_calendar(bar, anchor, return_to, in_place);
                    }
                    None => self.close_status_flyout(true),
                }
                true
            }
        }
    }
}
