//! A dock's place on its screen: where it is, whether a window covers it, and
//! what it stands on. The windows are read when an event says one changed and
//! never else, from the window manager alone, so an app that hangs holds
//! nothing up.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::bar_instance::BarInstance;
use super::super::super::bar_reservation::band_on;
use super::super::super::settings_window::Pane;
use super::STILL_TIMER;
use super::covers::{CLEAR, Verdict, covers, in_hand};
use super::stand::Cause;
use crate::config::{BarPart, BarVisibility, DockRoom};
use crate::platform::{
    PlacedWatch, PopOutRefusal, ScreenRectangle, TimerId, WindowHandle, dock_ground, front_window, is_desktop_window,
    is_hexway_window, is_maximized, mouse_button_held, own_window_dragged, standing_frame, take_placed_windows,
    trace_start,
};
use crate::render::DpiScale;

impl BarInstance {
    /// Release the band and hide over `placement`, the window `overhang` pixels
    /// past it: a dock on its ground and with no auto-hide slot, any other bar
    /// with its edge's. Returns where the window stands.
    pub(in crate::app::state) fn hide_over(
        &self,
        placement: ScreenRectangle,
        overhang: i32,
    ) -> Result<ScreenRectangle, PopOutRefusal> {
        let (edge, monitor) = (self.spec.edge, self.monitor_bounds);
        if self.spec.part != BarPart::Dock {
            let popped = self.pop_placement(placement, monitor);
            return self.appbar_reservation.pop_out(edge, popped, overhang, monitor);
        }
        let band = self.dock_band(placement).ok_or(PopOutRefusal::WindowsTaskbar)?;
        Ok(self.appbar_reservation.hide_slotless(edge, band, overhang))
    }

    /// The band `placement` as a hiding dock spans it now: on its ground, and
    /// clear of a bar on either side. `None` where it cannot hide.
    fn dock_band(&self, placement: ScreenRectangle) -> Option<ScreenRectangle> {
        // The band it reserves is its own: what it hides over goes by the rest.
        let free = if self.appbar_reservation.is_popped_out() {
            self.handle.monitor_work_area().map(|work| work.bottom)
        } else {
            Some(self.band().bottom)
        };
        let ground = dock_ground(self.monitor_bounds, free)?;
        let popped = self.pop_placement(placement, self.monitor_bounds);
        Some(ScreenRectangle { top: ground - popped.height(), bottom: ground, ..popped })
    }

    /// Whether what this dock stands on moved: its ground, a bar beside it, or
    /// whether it can hide there at all.
    fn dock_ground_moved(&self) -> bool {
        let (placement, _) = band_on(&self.spec, self.monitor_bounds, self.handle.dpi());
        let reserves = !self.appbar_reservation.is_popped_out();
        ground_moved(self.dock_band(placement), self.pop.is_some().then(|| (self.band(), reserves)))
    }

    /// The dock's own rectangle on the screen: its plate at rest, down to the
    /// foot of its band. `None` before its first frame.
    fn dock_place(&self) -> Option<ScreenRectangle> {
        let plate = self.bar.dock_rest()?;
        let (window, scale) = (self.handle.screen_bounds(), DpiScale::from_dots_per_inch(self.dpi));
        Some(ScreenRectangle {
            left: window.left + scale.logical_to_physical(plate.left),
            top: window.top + scale.logical_to_physical(plate.top),
            right: window.left + scale.logical_to_physical(plate.right),
            bottom: self.band().bottom,
        })
    }
}

/// Whether a dock that would hide over `ground`, where it can at all, does not:
/// `hiding` is the band of one that hides now and whether it reserves that band
/// all the same, `None` for one that stays. A renegotiation reserves it when it
/// finds no ground, as while the Windows taskbar is still coming back.
pub(super) fn ground_moved(ground: Option<ScreenRectangle>, hiding: Option<(ScreenRectangle, bool)>) -> bool {
    match hiding {
        Some((band, reserves)) => reserves || ground != Some(band),
        None => ground.is_some(),
    }
}

impl AppState {
    /// Whether Start is open over the place of the hiding dock at `index`; not
    /// one on its way out.
    pub(in crate::app::state::pop_out) fn start_over_dock(&self, index: usize) -> bool {
        let bar = &self.bars[index];
        let hides = bar.pop.as_ref().is_some_and(|pop| pop.dock.is_some());
        hides
            && self.start.visible
            && !self.start.closing
            && bar.dock_place().is_some_and(|place| covers(&[self.start.handle.screen_bounds()], place, 0, true))
    }

    /// The docks that leave for a window, by index.
    fn docks_moving_aside(&self) -> Vec<usize> {
        let aside = |bar: &BarInstance| {
            bar.pop.as_ref().and_then(|pop| pop.dock.as_ref()).is_some_and(|hiding| hiding.room == DockRoom::MovesAside)
        };
        (0..self.bars.len()).filter(|index| aside(&self.bars[*index])).collect()
    }

    /// Whether any dock follows where windows are.
    pub(super) fn docks_follow_windows(&self) -> bool {
        !(self.docks_moving_aside().is_empty() && self.docks_spreading().is_empty())
    }

    /// Every window that counts: each one listed on this desktop, whichever
    /// screen it is on, and Hexway's own app windows, which no list holds.
    pub(super) fn windows_that_count(&self) -> Vec<isize> {
        let listed = self.windows.model.entries().iter().filter(|entry| entry.is_listed()).map(|entry| entry.bits());
        let panes = Pane::ALL.into_iter().filter_map(|pane| self.settings_app.pane(pane)).map(|pane| pane.handle);
        listed.chain(panes.chain(self.snap_editors.windows()).map(WindowHandle::bits)).collect()
    }

    /// Where each of them stands.
    fn standing_windows(&mut self) -> Vec<ScreenRectangle> {
        let windows = self.windows_that_count();
        self.dock_watch.counted.read(windows, &self.dock_watch.stillness, standing_frame)
    }

    /// Whether a person drags or sizes a window now.
    pub(super) fn window_in_hand(&self) -> bool {
        in_hand(&self.windows.moving, Instant::now(), own_window_dragged(), mouse_button_held)
    }

    /// Whether a window covers the place of the dock at `index` now; `None`
    /// before the dock has one.
    pub(super) fn reads_covered(&mut self, index: usize) -> Option<bool> {
        let place = self.bars[index].dock_place()?;
        let frames = self.standing_windows();
        let covered = self.is_covered(index, place, &frames);
        if let Some(hiding) = self.bars[index].pop.as_mut().and_then(|pop| pop.dock.as_mut()) {
            hiding.weighed = Some(place);
        }
        Some(covered)
    }

    fn is_covered(&self, index: usize, place: ScreenRectangle, frames: &[ScreenRectangle]) -> bool {
        let clear = DpiScale::from_dots_per_inch(self.bars[index].dpi).logical_to_physical(CLEAR);
        let was = self.bars[index].pop.as_ref().and_then(|pop| pop.dock.as_ref()).is_some_and(|hiding| hiding.covered);
        covers(frames, place, clear, was)
    }

    /// Look at the windows and have each dock leave or come back, or spread or
    /// float; nothing while one is moved by hand, or while the displays settle.
    pub(in crate::app::state) fn weigh_docks(&mut self) {
        self.end_spreading();
        let (docks, spreading) = (self.docks_moving_aside(), self.docks_spreading());
        if self.topology_settling {
            return;
        }
        if !self.docks_follow_windows() {
            return self.weigh_notch_alone();
        }
        if self.window_in_hand() {
            // The drop asks again; this does for a drop nobody hears of.
            let Verdict { wait, .. } = self.dock_watch.stillness.due(Instant::now(), true);
            if let Some(wait) = wait {
                let _ = self.host.handle().start_interval_timer(STILL_TIMER, wait);
            }
            return;
        }
        let frames = self.standing_windows();
        self.weigh_notch();
        self.weigh_spread(&spreading);
        for index in docks {
            let Some(place) = self.bars[index].dock_place() else {
                continue;
            };
            let covered = self.is_covered(index, place, &frames);
            let Some(hiding) = self.bars[index].pop.as_mut().and_then(|pop| pop.dock.as_mut()) else {
                continue;
            };
            hiding.weighed = Some(place);
            if std::mem::replace(&mut hiding.covered, covered) != covered {
                self.settle_dock(index, Cause::Sent);
            }
        }
    }

    /// The dock at `index` drew: its place may have grown or shrunk with its
    /// apps.
    pub(in crate::app::state) fn weigh_drawn_dock(&mut self, index: usize) {
        let place = self.bars[index].dock_place();
        let hiding = self.bars[index].pop.as_ref().and_then(|pop| pop.dock.as_ref());
        if hiding.is_some_and(|hiding| hiding.room == DockRoom::MovesAside && hiding.weighed != place) {
            self.weigh_docks();
        }
    }

    /// Other programs' windows opened, closed, came forward or were dropped.
    pub(in crate::app::state) fn docks_saw_windows(&mut self) {
        let front = front_window();
        let new_front = std::mem::replace(&mut self.dock_watch.front, front) != front;
        if new_front && front != 0 && !is_hexway_window(front) && !is_desktop_window(front) {
            self.send_lingering_docks();
        }
        self.weigh_docks();
    }

    /// Windows changed place, none of them saying so in any other way.
    pub(in crate::app::state) fn on_windows_placed(&mut self) {
        let placed: Vec<(isize, bool)> =
            take_placed_windows().into_iter().map(|window| (window, is_maximized(window))).collect();
        self.own_windows_placed(&placed);
        if !self.docks_follow_windows() {
            return self.weigh_notch_alone();
        }
        let by_hand = self.window_in_hand();
        let verdict = self.dock_watch.stillness.moved(Instant::now(), by_hand, &placed);
        self.follow_verdict(verdict);
    }

    fn follow_verdict(&mut self, mut verdict: Verdict) {
        if let Some(wait) = verdict.wait
            && self.host.handle().start_interval_timer(STILL_TIMER, wait).is_err()
        {
            // Nothing would end the wait: every window counts where it is.
            self.dock_watch.stillness = Default::default();
            verdict.weigh = true;
        }
        if verdict.weigh {
            self.weigh_docks();
        }
    }

    /// The wait for windows to be still is over, when `timer` on `window` is
    /// it. Returns whether it was.
    pub(in crate::app::state) fn on_dock_still_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != STILL_TIMER || window != self.host.handle() {
            return false;
        }
        window.stop_timer(STILL_TIMER);
        let by_hand = self.window_in_hand();
        let verdict = self.dock_watch.stillness.due(Instant::now(), by_hand);
        self.follow_verdict(verdict);
        true
    }

    /// Hear the listed windows' programs move them while a dock leaves or
    /// spreads for windows, and no program otherwise.
    pub(in crate::app::state) fn follow_dock_watch(&mut self) {
        if !self.docks_follow_windows() {
            return self.follow_notch_watch();
        }
        let mut processes: Vec<u32> =
            self.windows.model.entries().iter().map(|entry| entry.window().process_id()).collect();
        processes.sort_unstable();
        processes.dedup();
        let watch = self.dock_watch.placed.get_or_insert_with(PlacedWatch::default);
        watch.heed_all();
        watch.follow(&processes);
    }

    /// A layout pass: the Windows taskbar may have come, gone or grown under a
    /// dock that hides, or that would where it could.
    pub(in crate::app::state) fn follow_dock_ground(&mut self) {
        if self.topology_settling {
            return;
        }
        let hides: Vec<String> = self
            .settings
            .effective
            .bars
            .iter()
            .filter(|bar| bar.part == BarPart::Dock && bar.pop_out.visibility == BarVisibility::PopOut)
            .filter_map(|bar| self.settings.screens.get(bar.screen_index))
            .map(|screen| screen.monitor.device_name.clone())
            .collect();
        let moved = self.bars.iter().any(|bar| {
            bar.spec.part == BarPart::Dock && hides.contains(&bar.monitor_device_name) && bar.dock_ground_moved()
        });
        if moved {
            trace_start("dock ground moved", String::new);
            self.follow_pop_outs();
        }
    }
}
