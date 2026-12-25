//! Building a bar a reconcile adds, and drawing one bar at once: its first
//! frame shows its window, and what follows a frame (its pictures, the
//! surfaces opened from it) runs after each.

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use super::bar_spec::BarSpec;
use super::pop_out::PopOut;
use super::screens::KnownScreen;
use super::topology::is_render_failure;
use crate::config::{BarPart, BarVisibility, EffectiveBar};

/// Whether `bar` is a dock that hides, which reserves nothing.
pub(super) fn dock_hides(bar: &EffectiveBar) -> bool {
    bar.part == BarPart::Dock && bar.pop_out.visibility == BarVisibility::PopOut
}

impl AppState {
    /// Build a bar a screen gained and draw it, a recording's red dot and
    /// History's on it from that first frame, with which they show. A failure is
    /// reported and skipped: the other bars stay up, and the bar is owed to a
    /// later reconcile, since the one it replaces is gone. A render failure goes
    /// to the device-lost check.
    pub(super) fn add_bar(&mut self, screen: &KnownScreen, bar: &EffectiveBar) {
        let spec = BarSpec::from_effective(bar, &self.settings.effective, self.status.power.battery_present());
        match BarInstance::new(&self.render_device, screen, (spec, dock_hides(bar)), self.catalog()) {
            Ok(mut bar_instance) => {
                bar_instance.show_recording(self.screen_tool.shows_dot());
                bar_instance.bar.set_history_unseen(self.history_unseen());
                self.bars.push(bar_instance);
                self.draw_bar_now(self.bars.len() - 1);
                self.sync_bar_chips();
            }
            Err(error) => {
                self.reconcile_owed = true;
                if is_render_failure(&error) {
                    self.note_render_failure("bar surface creation failed", &error);
                } else {
                    eprintln!("hexway: bar for {} could not be built: {error}", screen.monitor.device_name);
                }
            }
        }
    }

    /// Draw one bar now, in the handler that changed it, instead of waiting for
    /// a paint. A bar not yet on screen shows with the first frame that draws;
    /// one whose frame fails stays hidden, and the clock tries it again.
    pub(super) fn draw_bar_now(&mut self, index: usize) {
        if self.render_device_lost {
            return;
        }
        let bar_instance = &mut self.bars[index];
        // A hidden popped-out bar draws when it next shows.
        if bar_instance.pop.as_ref().is_some_and(|pop| pop.is_hidden()) {
            bar_instance.repaint_owed = true;
            self.draw_hidden_dock(index);
            self.follow_start_slice(index);
            return;
        }
        match bar_instance.draw(&self.render_device, &self.settings.bar_palette, self.motion_scale) {
            Ok(()) if !bar_instance.shown => {
                bar_instance.window.show();
                bar_instance.shown = true;
                self.follow_dock_frame(index);
            }
            // Islands that grew or shrank take the pointer where they now are,
            // and an island that came or went hides as the others do.
            Ok(()) if bar_instance.pop.as_ref().is_some_and(PopOut::is_dock) => self.follow_dock_frame(index),
            Ok(()) if bar_instance.pop.is_some() => {
                self.follow_island_layers(index);
                self.apply_pop_region(index);
            }
            Ok(()) => {}
            Err(error) => self.note_render_failure("frame draw failed", &error),
        }
        self.follow_bar_pictures(index);
        self.follow_list_anchors(index);
    }
}
