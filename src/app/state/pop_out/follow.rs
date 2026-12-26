//! Bringing each bar in line with its visibility: a bar set to pop out
//! releases its band and claims its edge's auto-hide slot, or stays visible
//! when the Windows taskbar or another app holds that edge; a bar set back
//! to always visible reserves its band again. A fullscreen window in front
//! on a bar's screen puts it aside, its line gone and its edge deaf, until
//! it leaves the front there; a second look after a window comes forward
//! catches an app that fills its screen only once active.

// -- Crate Imports --
use super::super::AppState;
use super::PopOut;
use super::dock::DockHiding;
use crate::config::{BarPart, BarVisibility};
use crate::platform::{BandCause, PopOutRefusal, WindowHandle, check_bar_band, follow_fullscreen};

impl AppState {
    /// Pop the bar at `index` out, or keep it in, as its screen's settings
    /// say. Returns why it stays visible when it was asked to pop out.
    pub(in crate::app::state) fn follow_pop_out(&mut self, index: usize) -> Option<PopOutRefusal> {
        let device = self.bars.get(index)?.monitor_device_name.clone();
        let screen = self
            .settings
            .screens
            .iter()
            .position(|screen| screen.monitor.device_name.eq_ignore_ascii_case(&device))?;
        let part = self.bars[index].spec.part;
        let shown = &self.settings.effective.bars;
        let bar = *shown.iter().find(|bar| (bar.screen_index, bar.part) == (screen, part))?;
        let monitor = self.settings.screens[screen].monitor.bounds;
        let instance = &mut self.bars[index];
        let dpi = instance.handle.dpi();
        if bar.pop_out.visibility == BarVisibility::Always {
            if instance.pop.take().is_some() || instance.appbar_reservation.is_popped_out() {
                instance.leave_pop_region();
                instance.handle.stop_timer(super::HIDE_TIMER);
                instance.handle.stop_timer(super::REST_TIMER);
                if let Err(error) = instance.stay_out_at(monitor, dpi) {
                    self.note_render_failure("bar resize failed", &error);
                }
                self.follow_island_layers(index);
                self.show_bar_at_rest(index);
            }
            return None;
        }
        match instance.pop_out_at(monitor, dpi) {
            Ok(Ok(())) => {
                let first = instance.pop.is_none();
                match instance.pop.as_mut() {
                    Some(pop) => pop.settings = bar.pop_out,
                    None => instance.pop = Some(PopOut::new(bar.pop_out)),
                }
                if bar.part == BarPart::Dock {
                    if let Some(pop) = instance.pop.as_mut().filter(|_| first) {
                        pop.dock = Some(DockHiding::new(self.settings.effective.dock.room));
                    }
                    self.follow_dock_room(index, first);
                    return None;
                }
                if first && self.pop_out_seen(index) {
                    self.rest_hidden(index);
                }
                self.follow_island_layers(index);
                self.apply_pop_region(index);
                self.show_edge_line(index);
                if first {
                    self.offer_pop_out_line(index);
                }
                None
            }
            Ok(Err(refusal)) => {
                if instance.pop.take().is_some() || instance.appbar_reservation.is_popped_out() {
                    instance.leave_pop_region();
                    if let Err(error) = instance.stay_out_at(monitor, dpi) {
                        self.note_render_failure("bar resize failed", &error);
                    }
                    self.follow_island_layers(index);
                    self.show_bar_at_rest(index);
                }
                Some(refusal)
            }
            Err(error) => {
                self.note_render_failure("bar resize failed", &error);
                None
            }
        }
    }

    /// Bring every bar in line with fullscreen windows: a bar whose screen
    /// shows one steps aside, and a popped-out one there neither shows its
    /// line nor hears its edge. A bar left in the band that is found below
    /// an ordinary window goes back into it; `cause` names what asked.
    pub(in crate::app::state) fn follow_fullscreen(&mut self, cause: BandCause) {
        self.follow_fullscreen_with(None, cause);
    }

    /// The same, with a Hexway surface about to take the foreground over the
    /// bar `bar`: that bar stays in the band, so it is in place before the
    /// surface shows, and the bars on other screens follow their own.
    pub(in crate::app::state) fn follow_fullscreen_for_hexway(&mut self, bar: Option<WindowHandle>) {
        self.follow_fullscreen_with(bar, BandCause::StartOpening);
    }

    fn follow_fullscreen_with(&mut self, hexway_bar: Option<WindowHandle>, cause: BandCause) {
        self.follow_side_gate();
        // A screen tool's overlay in front holds the bars where they stand.
        if self.screen_tool.holds_bars() {
            return self.keep_overlays_on_top();
        }
        let mut covered = Vec::new();
        for index in 0..self.bars.len() {
            let handle = self.bars[index].handle;
            let aside = follow_fullscreen(handle, hexway_bar == Some(handle));
            if aside {
                covered.push(handle);
            }
            check_bar_band(handle, cause);
            let Some(pop) = self.bars[index].pop.as_mut() else {
                continue;
            };
            if pop.aside != aside {
                pop.aside = aside;
                let dock = pop.dock.is_some();
                self.apply_pop_region(index);
                // An empty region loses the paints asked for while it holds.
                if !aside {
                    handle.invalidate_all();
                }
                if dock {
                    self.show_edge_line(index);
                    self.resettle_dock(index);
                }
            }
        }
        self.keep_notch_under_its_bar();
        self.close_covered_shelf(&covered);
        self.note_covered_bars(covered);
        self.end_lost_key_stop();
    }
}

impl AppState {
    /// Bring every bar in line with its visibility, and keep why a bar
    /// asked to pop out stays visible, for the Screens page.
    pub(in crate::app::state) fn follow_pop_outs(&mut self) {
        let mut refusals = Vec::new();
        for index in 0..self.bars.len() {
            if let Some(refusal) = self.follow_pop_out(index) {
                refusals.push((self.bars[index].monitor_device_name.clone(), refusal));
            }
            let instance = &mut self.bars[index];
            if instance.bar.set_floating(instance.pop.is_some()) {
                instance.handle.invalidate_all();
            }
        }
        self.screens.pop_refusals = refusals;
        self.follow_notch();
        self.follow_fullscreen(BandCause::BarsLaidOut);
        self.follow_pop_out_line();
        self.follow_dock_watch();
        self.weigh_docks();
    }

    /// The window lists changed: a hidden bar's line follows its beads, and
    /// a bar whose surface closed may hide.
    pub(in crate::app::state) fn after_pop_lists(&mut self) {
        for index in 0..self.bars.len() {
            if self.bars[index].pop.is_none() {
                continue;
            }
            let called = self.bars[index].bar.newly_called();
            if called {
                self.dock_called(index);
            }
            self.show_for_attention(index, called);
            if self.bars[index].pop.as_ref().is_some_and(|pop| pop.is_hidden() || pop.layered) {
                self.show_edge_line(index);
            }
        }
        self.release_pop_holds();
        self.follow_dock_watch();
        self.weigh_docks();
    }
}
