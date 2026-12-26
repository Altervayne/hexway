//! A bar's left press and release against the status window, through the
//! toggle: the press on the element that opened the panel closes it and its
//! release is swallowed, wherever it lands, so the release can never open the
//! panel again; a press on another status element hides the panel's content
//! and its release on that element shows its panel in the same window, so
//! the person's app never sees the focus bounce; any other press closes it.
//! What was in front is read at a press on a status element, before anything
//! moves the foreground; with Start in front, it is what was in front before
//! Start. Each press and release, and what the toggle made of it, is a line
//! of the click trace. The bell's click, and the focus handed back after a
//! click that took the foreground from a Windows shell surface, are here too.

// -- Crate Imports --
use super::super::AppState;
use super::StatusKind;
use crate::app::status::{BellAct, PressEffect, ReleaseEffect, bell_act, focus_back_target};
use crate::platform::{
    MouseButton, MouseEvent, ShellSurfaceKind, SystemPanel, WindowHandle, return_focus, trace_click, traced_window_of,
    window_before_shell,
};
use crate::render::{MotionScale, Presence};
use crate::ui::StartAnchor;

impl AppState {
    /// A left press on `bar`, on a status element of `kind` when it landed
    /// on one.
    pub(in crate::app::state) fn status_press(&mut self, bar: WindowHandle, kind: Option<StatusKind>) {
        if kind.is_some() {
            // Start in front at the press closes with it: the focus goes back
            // to what was in front before Start, never to Start.
            self.status_flyout.press_return = if self.start.visible {
                self.start.return_to
            } else {
                self.return_window(self.press_active_now().previous)
            };
        }
        let effect = self.status_flyout.toggle.on_press(bar, kind);
        trace_click(|| format!("bar {:?} press on {kind:?}, panel (kind, shown, held) {:?}: {effect:?}", self.bar_index(bar), self.panel_traced()));
        match effect {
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
        let effect = self.status_flyout.toggle.on_release(bar, clicked);
        trace_click(|| format!("bar {:?} release on {clicked:?}, panel (kind, shown, held) {:?}: {effect:?}", self.bar_index(bar), self.panel_traced()));
        match effect {
            ReleaseEffect::Nothing => false,
            ReleaseEffect::Swallow => true,
            ReleaseEffect::Close => {
                self.close_status_flyout(true);
                false
            }
            effect @ (ReleaseEffect::Open | ReleaseEffect::OpenInPlace) => {
                let in_place = effect == ReleaseEffect::OpenInPlace && self.status_flyout.visible;
                let Some(anchor) = anchor else {
                    trace_click(|| format!("bar {:?} release had no anchor: the panel closes", self.bar_index(bar)));
                    self.close_status_flyout(true);
                    return true;
                };
                let return_to = self.status_flyout.press_return.take();
                match clicked {
                    Some(StatusKind::Calendar) => self.open_calendar(bar, anchor, return_to, in_place),
                    Some(StatusKind::QuickSettings) => self.open_quick_settings(bar, anchor, return_to, in_place),
                    Some(StatusKind::Media) => self.open_media_panel(bar, anchor, return_to, in_place),
                    Some(StatusKind::Tray) => self.open_tray_panel(bar, anchor, return_to, (in_place, false)),
                    Some(StatusKind::History) => self.open_history_panel(bar, anchor, return_to, (in_place, false)),
                    Some(StatusKind::Hexboard) | None => self.close_status_flyout(true),
                }
                true
            }
        }
    }

    /// A bar's pointer event: a left press keeps the shell surface its click
    /// took the foreground from, and the left release that ends it takes it
    /// back. `None` for every other event.
    pub(in crate::app::state) fn follow_press_front(&mut self, event: MouseEvent) -> Option<ShellSurfaceKind> {
        match event {
            MouseEvent::Pressed { button: MouseButton::Left, front, .. } => {
                self.status_flyout.press_front = front;
                None
            }
            MouseEvent::Released { button: MouseButton::Left, .. } => self.status_flyout.press_front.take(),
            _ => None,
        }
    }

    /// The bell was clicked: it opens Windows' notification center, or, when
    /// the click took the foreground from that center, hands the focus back.
    pub(in crate::app::state) fn click_bell(&mut self, front: Option<ShellSurfaceKind>) {
        let act = bell_act(front);
        trace_click(|| format!("bell with {front:?} in front at the press: {act:?}"));
        match act {
            BellAct::OpenCenter => self.open_panel(SystemPanel::Notifications),
            BellAct::CloseOnly => self.focus_back_to_app(),
        }
    }

    /// Hand the focus back to the app, as a click on the taskbar that closes
    /// a shell surface leaves it: to the window in front before the surface
    /// when it is still listed, else to the one in front most recently.
    pub(in crate::app::state) fn focus_back_to_app(&self) {
        let entries = self.windows.model.entries().iter();
        let listed: Vec<(isize, u64)> = entries
            .filter(|entry| self.switchable(entry) && entry.window().is_alive())
            .map(|entry| (entry.bits(), entry.last_active))
            .collect();
        let target = focus_back_target(window_before_shell(), &listed);
        trace_click(|| format!("the focus goes back to {target:?}: {}", target.map_or_else(String::new, |to| traced_window_of(to.bits()))));
        if let Some(entry) = target.and_then(|to| self.windows.model.entry(to.bits())) {
            return_focus(entry.window());
        }
    }

    /// The status panel as the click trace says it: its kind, whether it
    /// shows, and whether the face is held open for an app's menu.
    pub(in crate::app::state) fn panel_traced(&self) -> (Option<StatusKind>, bool, bool) {
        let kind = self.status_flyout.opened_for.map(|(_, kind)| kind);
        (kind, self.status_flyout.visible, self.face_held_for_menu())
    }

    /// The place of `window` among the bars, as the click trace names a bar.
    pub(in crate::app::state) fn bar_index(&self, window: WindowHandle) -> Option<usize> {
        self.bars.iter().position(|bar| bar.handle == window)
    }
}
