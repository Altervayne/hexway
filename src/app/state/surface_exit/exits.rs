//! The exits themselves: each begins with the focus handed back when owed,
//! the window dead to the pointer and never activated, and its fade set
//! going; it is booked to end when the fade has run, then the window hides,
//! its presence goes to hidden and it takes clicks again for its next open.
//! A reopen turns an exit back or ends it first, as `reopen_plan` says.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::start_exit_flags::ExitStep;
use super::super::timers::EXIT_TIMER;
use super::{HideStep, ReopenPlan, SurfaceId, hide_steps, reopen_plan};
use crate::platform::{ForeignWindow, WindowHandle, foreground_covers_any_screen, return_focus};
use crate::render::{MotionScale, Presence, WindowSurface};

impl AppState {
    /// Begin `id`'s exit with `leave`: the focus goes back to `return_to`
    /// first, then a surface that `activates` stops taking activation;
    /// clicks pass through it, and it leaves. Returns whether the exit began;
    /// when it did not, the caller hides the surface at once.
    pub(in crate::app::state) fn begin_exit(
        &mut self,
        id: SurfaceId,
        leave: Presence,
        (activates, return_to): (bool, Option<ForeignWindow>),
    ) -> bool {
        if id == SurfaceId::Start {
            // Leaving before the focus goes, so the deactivation it brings
            // finds Start already closing.
            self.start.closing = true;
        }
        return_to.into_iter().for_each(return_focus);
        let motion = self.motion_scale;
        let left = match id {
            SurfaceId::Start => {
                self.step_start_exit(ExitStep::Begin, activates);
                let instance = &mut self.start;
                instance.start.begin_closing();
                instance
                    .surface
                    .set_presence(leave, motion)
                    .and_then(|()| instance.shadow_surface.set_presence(leave, motion))
                    .and_then(|()| instance.surface.commit())
            }
            other => {
                let Some(handle) = self.exit_handle(other) else {
                    return false;
                };
                if activates {
                    handle.set_activatable(false);
                }
                handle.set_click_through(true);
                let Some(surface) = self.exit_surface(other) else {
                    return false;
                };
                surface.set_presence(leave, motion).and_then(|()| surface.commit())
            }
        };
        self.follow_panels();
        if left.is_err() {
            return false;
        }
        let now = Instant::now();
        let Some(remaining) = self.exit_surface(id).map(|surface| surface.presence_remaining(now)) else {
            return false;
        };
        self.exits.begin(id, now + remaining);
        if id == SurfaceId::Start {
            // The Start button's open look goes as the exit starts.
            if let Some(window) = self.start.opened_from.take() {
                self.mark_start_open_on(window, false);
            }
            self.refresh_window_lists();
        }
        self.arm_exit_timer();
        true
    }

    /// Turn `id`'s exit back for a reopen: its booking goes, and it takes
    /// clicks again at once; when it `activates`, activation too.
    pub(in crate::app::state) fn cancel_exit(&mut self, id: SurfaceId, activates: bool) {
        self.exits.cancel(id);
        match id {
            SurfaceId::Start => self.step_start_exit(ExitStep::Reverse, activates),
            // It takes clicks again, and activation when it did before.
            other => self.exit_handle(other).into_iter().for_each(|handle| {
                handle.set_click_through(false);
                if activates {
                    handle.set_activatable(true);
                }
            }),
        }
        self.arm_exit_timer();
    }

    /// Before `id` opens again as `opening` while it leaves as `leaving`:
    /// the same kind turns back, another kind's exit ends first.
    pub(in crate::app::state) fn settle_exit<Kind: PartialEq>(
        &mut self,
        id: SurfaceId,
        (leaving, opening): (Option<Kind>, Kind),
        activates: bool,
    ) {
        let Some(leaving) = leaving.filter(|_| self.exits.is_leaving(id)) else {
            return;
        };
        match reopen_plan(leaving, opening) {
            ReopenPlan::Reverse => self.cancel_exit(id, activates),
            ReopenPlan::FinishThenOpen => self.finish_exit(id),
        }
    }

    /// End `id`'s exit now: it hides, or a notice chip, a banner or a
    /// ring is destroyed. Nothing happens for a surface already hidden, or shown
    /// again.
    pub(in crate::app::state) fn finish_exit(&mut self, id: SurfaceId) {
        // The notice chip, banner or ring it held, destroyed here.
        drop(self.exits.finish(id));
        let leaving = match id {
            SurfaceId::Start => self.start.visible,
            SurfaceId::Status => !self.status_flyout.visible,
            SurfaceId::Flyout => !self.flyout.visible,
            SurfaceId::Submenu => !self.flyout.submenu.visible,
            SurfaceId::RunChip => !self.runs.chip.shown,
            SurfaceId::Notice(_) | SurfaceId::Balloon(_) | SurfaceId::Ring(_) => false,
        };
        match self.exit_handle(id) {
            _ if leaving => self.hide_left(id),
            // Shown again before its exit ended: it takes clicks.
            Some(handle) => handle.set_click_through(false),
            None => {}
        }
        self.arm_exit_timer();
    }

    /// The motion an exit runs with: none while a fullscreen app is in
    /// front, so nothing fades over it.
    pub(in crate::app::state) fn exit_motion(&self) -> MotionScale {
        if foreground_covers_any_screen() { MotionScale::Off } else { self.motion_scale }
    }

    /// End every exit under way at once: the surfaces hide, and the notice
    /// chips, banners and rings leaving are destroyed.
    pub(in crate::app::state) fn finish_all_exits(&mut self) {
        for id in self.exits.take_all() {
            self.finish_exit(id);
        }
    }

    /// As `finish_all_exits`, before a picture of the screen: a ring with a
    /// mouse button still down on it stays, unseen, so that button's release
    /// reaches no app.
    pub(in crate::app::state) fn finish_exits_for_picture(&mut self) {
        for id in self.exits.take_all() {
            match id {
                SurfaceId::Ring(serial) if self.keep_ring_unseen(serial) => self.book_ring_exit(serial),
                id => self.finish_exit(id),
            }
        }
    }

    /// The exit timer fired: every exit that ran its course hides.
    pub(in crate::app::state) fn on_exit_timer(&mut self) {
        self.host.handle().stop_timer(EXIT_TIMER);
        for id in self.exits.due(Instant::now()) {
            self.finish_exit(id);
        }
        self.arm_exit_timer();
    }

    /// Wake for the next exit to end, or not at all once none is under way.
    pub(super) fn arm_exit_timer(&mut self) {
        let host = self.host.handle();
        match self.exits.next_wake(Instant::now()) {
            // With no timer to end them, the exits end now.
            Some(wait) if host.start_interval_timer(EXIT_TIMER, wait.max(Duration::from_millis(1))).is_err() => {
                self.finish_all_exits();
            }
            Some(_) => {}
            None => host.stop_timer(EXIT_TIMER),
        }
    }

    /// Hide the window of `id`, which has left: it takes clicks again, and
    /// its presence goes to hidden, the status window's layers with it.
    pub(in crate::app::state) fn hide_left(&mut self, id: SurfaceId) {
        match id {
            SurfaceId::Start => return self.hide_start_now(),
            // Destroyed rather than hidden.
            SurfaceId::Notice(_) | SurfaceId::Balloon(_) | SurfaceId::Ring(_) => return self.finish_exit(id),
            SurfaceId::Status | SurfaceId::Flyout | SurfaceId::Submenu | SurfaceId::RunChip => {}
        }
        let mut hidden = Ok(());
        for step in hide_steps(id == SurfaceId::Status) {
            match step {
                HideStep::TakeClicks => self.exit_handle(id).into_iter().for_each(|handle| handle.set_click_through(false)),
                HideStep::Hide => match id {
                    SurfaceId::Status => self.status_flyout.window.hide(),
                    SurfaceId::Flyout => self.flyout.window.hide(),
                    SurfaceId::Submenu => self.flyout.submenu.window.hide(),
                    SurfaceId::RunChip => self.runs.chip.window.hide(),
                    _ => {}
                },
                HideStep::ClearPresence | HideStep::ReleaseLayers => {
                    let Some(surface) = self.exit_surface(id) else {
                        continue;
                    };
                    hidden = hidden.and_then(|()| match step {
                        HideStep::ClearPresence => surface.set_presence(Presence::Hidden, MotionScale::Off),
                        _ => surface.release_layers(),
                    });
                }
            }
        }
        let hidden = hidden.and_then(|()| self.put_panel_glass_away(id));
        let committed = hidden.and_then(|()| self.exit_surface(id).map_or(Ok(()), |surface| surface.commit()));
        if let Err(error) = committed {
            self.note_render_failure("a surface's hide failed", &error);
        }
    }

    /// The window of `id`, while it has one.
    fn exit_handle(&self, id: SurfaceId) -> Option<WindowHandle> {
        match id {
            SurfaceId::Start => Some(self.start.handle),
            SurfaceId::Status => Some(self.status_flyout.handle),
            SurfaceId::Flyout => Some(self.flyout.handle),
            SurfaceId::Submenu => Some(self.flyout.submenu.handle()),
            SurfaceId::RunChip => Some(self.runs.chip.handle),
            SurfaceId::Notice(serial) => self.exits.notices.get(serial).map(|notice| notice.handle),
            SurfaceId::Balloon(serial) => self.exits.banners.get(serial).map(|banner| banner.handle),
            SurfaceId::Ring(serial) => self.exits.rings.get(serial).map(|ring| ring.handle),
        }
    }

    /// The surface whose presence carries `id`'s exit, while it has one.
    fn exit_surface(&mut self, id: SurfaceId) -> Option<&mut WindowSurface> {
        match id {
            SurfaceId::Start => Some(&mut self.start.surface),
            SurfaceId::Status => Some(&mut self.status_flyout.surface),
            SurfaceId::Flyout => Some(&mut self.flyout.surface),
            SurfaceId::Submenu => Some(&mut self.flyout.submenu.surface),
            SurfaceId::RunChip => Some(&mut self.runs.chip.surface),
            SurfaceId::Notice(serial) => self.exits.notices.get_mut(serial).map(|notice| &mut notice.surface),
            SurfaceId::Balloon(serial) => self.exits.banners.get_mut(serial).map(|banner| &mut banner.surface),
            SurfaceId::Ring(serial) => self.exits.rings.get_mut(serial).map(|ring| &mut ring.surface),
        }
    }
}
