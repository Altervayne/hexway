//! The bars' bands after a change to Explorer's taskbar, looked at on a
//! short schedule: the docked bars on each edge of a screen must sit against
//! each other and where the work area says, the outermost flush with the
//! screen's edge while Hexway holds the taskbar. A band out of
//! place renegotiates; once all match the looks stop, and after the last one
//! a band still out of place is said once. A bar that pops out reserves no
//! band and is left out. Each look first hides any window of Explorer's
//! taskbar that shows while the hold stands, then looks for bars the shell
//! keeps raised off their edge and runs the repair step due.

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::BAND_CHECK_TIMER;
use crate::app::takeover::{BandLook, band_matches};
use crate::platform::ScreenRectangle;

impl AppState {
    /// Explorer's taskbar changed: the looks at the bands start over.
    pub(super) fn start_band_check(&mut self) {
        let now = self.takeover.clock();
        let wait = self.takeover.band_check.start(now);
        let _ = self.host.handle().start_interval_timer(BAND_CHECK_TIMER, wait);
    }

    /// A look at the bands is due.
    pub(in crate::app::state) fn on_band_check_timer(&mut self) {
        self.host.handle().stop_timer(BAND_CHECK_TIMER);
        self.look_at_taskbar_hold("bands");
        self.look_for_pushed_bars(self.takeover.band_check.due_look());
        let held = self.takeover.phase.holds();
        let docked: Vec<_> = self.bars.iter().filter(|bar| bar.pop.is_none()).collect();
        let matched = docked.iter().all(|bar| {
            let stack: Vec<ScreenRectangle> = docked
                .iter()
                .filter(|other| other.spec.edge == bar.spec.edge && other.monitor_bounds == bar.monitor_bounds)
                .map(|other| other.band())
                .collect();
            let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
            band_matches(bar.spec.edge, (bar.band(), &stack), (bar.monitor_bounds, work_area), held)
        });
        let now = self.takeover.clock();
        match self.takeover.band_check.looked(now, matched) {
            Some(BandLook::Renegotiate { next }) => {
                self.renegotiate_bands();
                let _ = self.host.handle().start_interval_timer(BAND_CHECK_TIMER, next);
            }
            Some(BandLook::GiveUp) => {
                eprintln!("hexway: a bar's reserved band still does not sit against the work area after the taskbar changed");
            }
            Some(BandLook::Settled) | None => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn every_look_at_the_bands_reads_the_band_and_never_the_window_over_it() {
        let own = include_str!("takeover_bands.rs").split("#[cfg(test)]").next().expect("the code above the tests");
        let repair = include_str!("takeover_repair.rs");
        for (name, source, bands) in [
            ("takeover_bands.rs", own, ["(bar.band(), &stack)", ".map(|other| other.band())"]),
            ("takeover_repair.rs", repair, ["self.bars[*index].band()).collect()", "window: self.bars[*index].band(),"]),
        ] {
            assert!(!source.contains("screen_bounds"), "{name} reads a window's rectangle");
            for band in bands {
                assert!(source.contains(band), "{name}: {band}");
            }
        }
    }
}
