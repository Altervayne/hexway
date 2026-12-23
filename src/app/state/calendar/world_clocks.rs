//! The world clocks on the bars: each bar with a clock, on a screen whose
//! bars show a Start button, shows them before its clock (a minimal bar
//! keeps to the time), their zones read from Windows' own data once a minute
//! and after a settings or display change. A bar repaints only when what it
//! shows changed.

// -- Crate Imports --
use crate::app::state::AppState;
use crate::app::state::bar_parts::part_showing;
use crate::config::{BarLineup, BarModule};
use crate::ui::WorldReading;
use crate::ui::copy::offset_hours;

/// Whether a bar of `lineup` shows the world clocks: `start_beside`, the bar
/// of its screen that shows the Start button if one does, has it, and `lineup`
/// a clock or a date to stand before.
pub(super) fn shows_world_clocks(lineup: &BarLineup, start_beside: &BarLineup) -> bool {
    start_beside.contains(BarModule::StartButton)
        && (lineup.contains(BarModule::Clock) || lineup.contains(BarModule::Date))
}

impl AppState {
    /// Give every bar the world clocks it shows now.
    pub(in crate::app::state) fn refresh_world_clocks(&mut self) {
        let readings: Vec<WorldReading> = self
            .world_clock_lines()
            .into_iter()
            .map(|line| WorldReading {
                time: format!("{:02}:{:02}", line.time.wall.hour(), line.time.wall.minute()),
                offset: offset_hours(line.from_local, self.catalog()),
                place: line.name,
            })
            .collect();
        for index in 0..self.bars.len() {
            let start_beside = self.bars[part_showing(&self.bars, index, BarModule::StartButton)].spec.lineup;
            let bar = &mut self.bars[index];
            let shown = if shows_world_clocks(&bar.spec.lineup, &start_beside) {
                readings.clone()
            } else {
                Vec::new()
            };
            if bar.bar.set_world_clocks(shown) {
                bar.handle.invalidate_all();
            }
        }
    }
}
