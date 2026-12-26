//! The bars on glass. Glass is placed by hand, never by a curve of its own
//! compositor, so whatever moves on a bar with glass moves once per composed
//! frame, bar and glass in one handler right after the frame before: both
//! commits then have a whole frame to meet the next one. A bar at rest asks
//! for no frame.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_frame::BarColours;
use super::super::pop_out::PopOut;
use super::bar_steps::{self, Slid, Standing, SteppedBars};
use crate::platform::WindowHandle;
use crate::render::{GlassMotion, GlassState};

impl AppState {
    /// Draw the bar at `index` in its colours, on glass when it may.
    pub(in crate::app::state) fn draw_bar_in_colours(&mut self, index: usize) -> Result<(), crate::error::Error> {
        let stood = !self.glass.studio.has_failed();
        let glass = self.settings.bar_glass.as_ref().filter(|_| self.bar_may_have_glass(index));
        let colours = BarColours { palette: &self.settings.bar_palette, glass: glass.map(|look| (look, &self.glass.studio)) };
        let bar = &mut self.bars[index];
        let drawn = bar.draw(&self.render_device, colours, self.motion_scale);
        self.follow_bar_on_glass(index);
        self.follow_bar_ground(index);
        self.cover_after_loss(stood);
        drawn
    }

    /// The glass `stood` before this handler's last call. Lost since, it goes
    /// from every window only once the handler is done, so an opaque frame of
    /// every other window still comes before that.
    pub(in crate::app::state) fn cover_after_loss(&mut self, stood: bool) {
        if stood && self.glass.studio.has_failed() {
            self.cover_lost_windows();
        }
    }

    /// Whether the window of the bar at `index` may have glass. Islands that
    /// come and go one by one are layers their compositor slides, where no
    /// glass can follow: they stay opaque.
    fn bar_may_have_glass(&self, index: usize) -> bool {
        self.glass.state == Some(GlassState::Glass) && !self.pop_layered(index)
    }

    /// A bar's window asked to paint. One in motion on glass is drawn with
    /// the next composed frame instead.
    pub(in crate::app::state) fn paint_bar(&mut self, index: usize) {
        bar_steps::paint(self, index, Instant::now());
    }

    /// Have the bar at `index` step with the composed frames while something
    /// of it moves, when it has glass. Call it after every presence set on a
    /// bar's surface; without glass its compositor plays the motion, and this
    /// does nothing.
    pub(in crate::app::state) fn follow_bar_on_glass(&self, index: usize) {
        bar_steps::follow(self, index, Instant::now());
    }

    /// The time of the slide of the bar at `index` is over: it is set where it
    /// ends, should no composed frame have done so yet.
    pub(in crate::app::state) fn end_slide_on_glass(&mut self, index: usize) {
        bar_steps::step(self, index, Instant::now());
    }

    /// The pointer went along a grown dock.
    pub(in crate::app::state) fn follow_magnified_pointer(&mut self, window: WindowHandle) {
        let Some(index) = self.bars.iter().position(|bar| bar.handle == window) else {
            return;
        };
        if self.bars[index].surface.has_glass() {
            self.follow_bar_on_glass(index);
        } else {
            self.bars[index].ask_magnified_frame();
        }
    }

    /// Every window on glass that may have none now, or has lost it, covers
    /// it.
    pub(super) fn cover_lost_windows(&mut self) {
        self.cover_lost_bars();
        self.cover_lost_notch();
        self.cover_lost_panels();
    }

    /// Draw every bar on glass that may have none now, or has lost it, opaque
    /// at once: what it stands on goes with the handler this runs in.
    fn cover_lost_bars(&mut self) {
        for index in 0..self.bars.len() {
            let bar = &self.bars[index];
            // One that stands on the notch's glass is covered with it.
            if bar.lent.is_none() && bar.bar.is_on_glass() && !(bar.surface.has_glass() && self.bar_may_have_glass(index)) {
                self.draw_bar_now(index);
            }
        }
    }

    /// A frame was composed: every bar and panel that moves takes its next
    /// step, and one whose glass went is drawn opaque.
    pub(super) fn step_on_glass(&mut self) {
        // A lost device draws every window again once it is replaced.
        if !self.render_device_lost {
            let stood = !self.glass.studio.has_failed();
            bar_steps::step_all(self, Instant::now);
            self.step_notch();
            self.step_panels();
            self.cover_after_loss(stood);
        }
    }
}

impl SteppedBars for AppState {
    fn count(&self) -> usize {
        self.bars.len()
    }

    fn standing(&self, index: usize, now: Instant) -> Standing {
        let bar = &self.bars[index];
        Standing {
            glass: self.glass.state == Some(GlassState::Glass) && bar.surface.has_glass(),
            hidden: bar.pop.as_ref().is_some_and(PopOut::draws_nothing),
            slides: bar.surface.slide_is_owed(),
            lags: bar.lags_on_glass(now),
            waits: bar.waits_for_glass(),
            due: bar_steps::leaves_room(bar.bar.last_frame(), now),
            failing: bar_steps::is_failing(bar.frame_failed(), now),
        }
    }

    fn slide(&mut self, index: usize, now: Instant) -> Slid {
        match self.bars[index].surface.step_presence(now) {
            Ok(GlassMotion::Lost) => Slid::Lost,
            Ok(GlassMotion::Moving | GlassMotion::Rested) => Slid::Set,
            Err(error) => {
                self.note_render_failure("bar step failed", &error);
                Slid::Failed
            }
        }
    }

    fn owe_frame(&mut self, index: usize) {
        self.bars[index].glass.owed = true;
    }

    fn draw_frame(&mut self, index: usize) {
        self.draw_bar_now(index);
    }

    fn beat_until(&self, end: Instant) {
        self.glass.beat_until(end);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// Every slide of a bar goes on by hand on glass, and every paint of one
    /// that moves waits for the composed frame.
    #[test]
    fn a_slide_and_a_paint_of_a_moving_bar_go_with_the_composed_frames() {
        let reveal = include_str!("../pop_out/reveal.rs");
        let slides = reveal.matches("}, self.motion_scale)").count();
        assert_eq!((slides, reveal.matches("self.follow_bar_on_glass(index);").count()), (2, 2));
        assert!(include_str!("../event_handler.rs").contains("self.paint_bar(index);"));
        assert!(include_str!("mod.rs").contains("GlassNews::Frame => self.step_on_glass(),"));
    }

    /// A dock that is away draws in the same colours, on the same glass, as one
    /// that shows; its slide ends before its window is cut to its edge.
    #[test]
    fn a_hidden_dock_draws_on_its_glass_and_is_cut_to_its_edge_once_its_slide_is_set_at_its_end() {
        let edge = include_str!("../pop_out/dock/edge.rs");
        let hidden = &edge[edge.find("fn draw_hidden_dock(").expect("the function")..];
        assert!(hidden.contains("self.draw_bar_in_colours(index)"));
        let reveal = include_str!("../pop_out/reveal.rs");
        let slid = &reveal[reveal.find("fn on_slid(").expect("the function")..];
        let place = |text: &str| slid.find(text).expect("a call");
        assert!(place("self.end_slide_on_glass(index);") < place("self.apply_pop_region(index);"));
    }

    #[test]
    fn bars_and_panels_are_covered_before_the_glass_goes_from_under_them() {
        let source = include_str!("mod.rs");
        let follow = &source[source.find("fn follow_glass(").expect("the function")..];
        assert!(follow.find("self.cover_lost_windows();").expect("the cover") < follow.find("self.glass.studio.clear();").expect("the glass"));
    }
}
