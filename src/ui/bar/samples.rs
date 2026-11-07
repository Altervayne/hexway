//! What the application samples into a bar: the load and the network's
//! rates, the clock's tick, the language, the Start button's attention count
//! and picture, and whether the bar floats. Each setter reports whether what
//! the bar shows changed, so the caller repaints only then.

// -- Crate Imports --
use super::Bar;
use super::spec::Orientation;
use crate::locale::Catalog;
use crate::ui::widgets::{ClockReading, StartPicture, clock_lines};

impl Bar {
    pub fn set_cpu_load(&self, percent: u8) -> bool {
        self.telemetry.set_cpu(percent)
    }

    pub fn set_memory_load(&self, percent: u8) -> bool {
        self.telemetry.set_memory(percent)
    }

    /// The network rates show only on a horizontal console bar.
    pub fn set_network_rates(&self, received: u64, sent: u64) -> bool {
        let shown = self.spec.is_console() && self.spec.orientation() == Orientation::Horizontal;
        self.telemetry.set_network(received, sent, shown)
    }

    /// The clock ticked: whether the time shown changed, or a lane of
    /// unknown length moved.
    pub fn on_clock_tick(&self, reading: ClockReading) -> bool {
        let previous = self.clock.replace(Some(reading));
        let lane_moved = self.badge_tick(reading.second);
        clock_lines(previous, &self.spec, self.catalog) != clock_lines(Some(reading), &self.spec, self.catalog) || lane_moved
    }

    /// Draw in `catalog`'s language from the next frame.
    pub fn set_catalog(&mut self, catalog: &'static Catalog) {
        self.catalog = catalog;
    }

    /// How many windows want attention with no button on any bar.
    pub fn set_start_attention(&self, count: usize) -> bool {
        self.start_attention.replace(count) != count
    }

    /// What the Start button shows in place of the logo.
    pub fn set_start_picture(&self, picture: Option<StartPicture>) -> bool {
        let changed = *self.start_picture.borrow() != picture;
        self.start_picture.replace(picture);
        changed
    }

    /// Mark whether the bar floats over windows, popped out.
    pub fn set_floating(&mut self, floating: bool) -> bool {
        let changed = self.floating != floating;
        self.floating = floating;
        changed
    }
}
