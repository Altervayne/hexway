//! Showing and hiding a popped-out bar. Showing draws one fresh frame when
//! the bar owes one, takes the pointer first, then slides in; hiding slides
//! out and gives the pointer back to what lies under the bar when the slide
//! ends, leaving the line on the edge. The bar stays out while anything
//! opened from it is up (Start, its window list surface, a drag on it) and
//! while the pointer is on it; the linger starts once the last of those goes.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::rules::slide_offset;
use super::{HIDE_TIMER, REST_TIMER, SHOW, SLID_TIMER};
use crate::render::{MotionScale, Presence};

impl AppState {
    /// Show the popped-out bar at `index`, from wherever it is; never under
    /// a screen tool, which holds every bar as it stands, and never a dock
    /// under an open Start, whose close asks for it again.
    pub(in crate::app::state) fn show_popped(&mut self, index: usize) {
        let held = self.screen_tool.holds_bars() || self.start_over_dock(index);
        let Some(pop) = self.bars[index].pop.as_mut().filter(|_| !held) else {
            return;
        };
        if pop.layered {
            self.show_islands(index, None);
            return;
        }
        if pop.shown || pop.aside {
            return;
        }
        pop.shown = true;
        pop.rest_from = None;
        // A dock's line fades as it comes.
        if let Some(overlay) = pop.overlay.as_mut().filter(|_| pop.dock.is_none()) {
            overlay.hide();
        }
        let handle = self.bars[index].handle;
        handle.stop_timer(SLID_TIMER);
        handle.stop_timer(REST_TIMER);
        self.dock_slides(index);
        self.apply_pop_region(index);
        self.draw_bar_now(index);
        let instance = &mut self.bars[index];
        let offset = slide_offset(instance.spec.edge, instance.spec.band_thickness_logical);
        let shown = instance
            .surface
            .set_presence(Presence::ShowFrom { offset, timing: SHOW }, self.motion_scale)
            .and_then(|()| instance.surface.commit());
        if let Err(error) = shown {
            self.note_render_failure("bar slide failed", &error);
        }
        self.follow_bar_on_glass(index);
    }

    /// Hide the popped-out bar at `index`: it slides out, and its edge takes
    /// the pointer again once the slide ends.
    pub(super) fn hide_popped(&mut self, index: usize) {
        let instance = &mut self.bars[index];
        let Some(pop) = instance.pop.as_mut() else {
            return;
        };
        if !pop.shown {
            return;
        }
        if pop.layered {
            self.hide_islands(index);
            return;
        }
        pop.shown = false;
        pop.hide_armed = false;
        let timing = pop.leave();
        let offset = slide_offset(instance.spec.edge, instance.spec.band_thickness_logical);
        let left = instance
            .surface
            .set_presence(Presence::LeaveTo { offset, timing }, self.motion_scale)
            .and_then(|()| instance.surface.commit());
        let handle = instance.handle;
        if let Err(error) = left {
            self.note_render_failure("bar slide failed", &error);
        }
        self.dock_slides(index);
        self.follow_bar_on_glass(index);
        let slide = self.motion_scale.apply(timing).duration;
        if slide.is_zero() || handle.start_interval_timer(SLID_TIMER, slide).is_err() {
            self.on_slid(index);
        }
    }

    /// The bar at `index`, just popped out, starts hidden, at once.
    pub(super) fn rest_hidden(&mut self, index: usize) {
        let instance = &mut self.bars[index];
        let Some(pop) = instance.pop.as_mut() else {
            return;
        };
        pop.shown = false;
        pop.staying = false;
        if pop.layered {
            return;
        }
        let timing = pop.leave();
        let offset = slide_offset(instance.spec.edge, instance.spec.band_thickness_logical);
        let hidden = instance
            .surface
            .set_presence(Presence::LeaveTo { offset, timing }, MotionScale::Off)
            .and_then(|()| instance.surface.commit());
        if let Err(error) = hidden {
            self.note_render_failure("bar slide failed", &error);
        }
    }

    /// A bar that hides has finished sliding: its edge takes the pointer
    /// and its line shows.
    pub(super) fn on_slid(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(SLID_TIMER);
        self.end_slide_on_glass(index);
        if self.bars[index].pop.as_ref().is_some_and(|pop| !pop.shown) {
            self.dock_slid(index);
            self.apply_pop_region(index);
            self.show_edge_line(index);
        }
    }

    /// A bar that stays visible again, at rest and drawn.
    pub(in crate::app::state) fn show_bar_at_rest(&mut self, index: usize) {
        let instance = &mut self.bars[index];
        let rest = instance
            .surface
            .set_presence(Presence::Rest(1.0), MotionScale::Off)
            .and_then(|()| instance.surface.commit());
        if let Err(error) = rest {
            self.note_render_failure("bar presence failed", &error);
        }
        self.draw_bar_now(index);
    }

    /// Start the linger before the bar at `index` hides, unless it is
    /// already under way.
    pub(in crate::app::state) fn arm_pop_hide(&mut self, index: usize) {
        let instance = &mut self.bars[index];
        let Some(pop) = instance.pop.as_mut() else {
            return;
        };
        if !pop.shown || pop.hide_armed || pop.staying {
            return;
        }
        pop.hide_armed = true;
        let linger = Duration::from_millis(u64::from(pop.settings.hide_delay_ms));
        if instance.handle.start_interval_timer(HIDE_TIMER, linger).is_err() {
            return self.on_hide_due(index);
        }
        self.dock_lingers(index);
    }

    /// The linger ended: the bar hides, unless something holds it or the
    /// pointer came back.
    pub(super) fn on_hide_due(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(HIDE_TIMER);
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.hide_armed = false;
            if pop.dock.is_some() {
                return self.dock_linger_ended(index);
            }
        }
        if !self.pop_held(index) && !self.pointer_on_bar(index) {
            self.hide_popped(index);
        }
    }
}
