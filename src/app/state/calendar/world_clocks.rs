//! The world clocks on the bars: each bar with a Start button and a clock
//! shows them before its clock (a minimal bar keeps to the time), their
//! zones read from Windows' own data once a minute and after a settings or
//! display change. A bar repaints only when what it shows changed.

// -- Crate Imports --
use crate::app::state::AppState;
use crate::config::{BarLineup, BarModule};
use crate::ui::WorldReading;
use crate::ui::copy::offset_hours;

/// Whether a bar of `lineup` shows the world clocks: it has a Start button,
/// and a clock or a date to stand before.
pub(super) fn shows_world_clocks(lineup: &BarLineup) -> bool {
    lineup.contains(BarModule::StartButton)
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
        for bar in &mut self.bars {
            let shown = if shows_world_clocks(&bar.spec.lineup) {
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
