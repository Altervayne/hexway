//! A top bar's run and watch chips: the chip bar's top bar says the run under
//! way and the newest window watched. While the run's cell stands there, the
//! run chip stays away until a click on the cell calls it; a pause, a refused
//! second start, an end line and a fullscreen window over that bar bring it
//! out by themselves.

// -- Crate Imports --
use super::super::AppState;
use crate::config::BarPart;
use crate::locale::TemplateKey;
use crate::platform::WindowHandle;
use crate::render::TextStyle;
use crate::ui::{BAR_CHIP_TEXT, BarChip, BarChips};

const RUN_STEP: TemplateKey<3> = TemplateKey::new("run_chip.bar_step", ["name", "step", "steps"]);

/// The watch chip's line: the newest watched window's title, and how many
/// more are watched.
fn watch_line(names: &[&str]) -> Option<String> {
    let (newest, others) = names.split_last()?;
    Some(match others.len() {
        0 => (*newest).to_owned(),
        count => format!("{newest} +{count}"),
    })
}

/// Whether a sync moves the chips and notices: the run chip comes, goes or,
/// shown, says something else.
fn restacks(shows: bool, was_shown: bool, changed: bool) -> bool {
    shows != was_shown || shows && changed
}

/// What keeps the run in its cell or brings the run chip out.
#[derive(Clone, Copy)]
struct RunSeen {
    /// The person clicked the cell.
    called: bool,
    /// A step is running: no pause, no end line.
    under_way: bool,
    /// A second start was just refused.
    refusing: bool,
    /// The chip bar has laid out the run's cell.
    celled: bool,
    /// That bar stepped aside for a fullscreen window.
    covered: bool,
}

impl RunSeen {
    fn stands_in_bar(self) -> bool {
        self.under_way && self.celled && !(self.called || self.refusing || self.covered)
    }
}

impl AppState {
    /// What the chips say now.
    fn bar_chips(&self) -> BarChips {
        let catalog = self.catalog();
        let measure_context = self.render_device.text_core().measure_context();
        let measure = |text: &str| {
            let style: TextStyle = BAR_CHIP_TEXT;
            measure_context.measure_text(text, style).width
        };
        let live = self.runs.runner.editor_run(catalog).is_some_and(|run| run.running);
        let view = self.runs.runner.chip_view(std::time::Instant::now()).filter(|_| live);
        let run = view.map(|view| {
            let (step, steps) = (view.step.to_string(), view.stations.len().to_string());
            let line = catalog.fill(RUN_STEP, [&view.name.render(catalog), &step, &steps]);
            BarChip::new(line.clone(), Some(format!("{step}/{steps}")), vec![line], measure)
        });
        let names: Vec<&str> = self.watches.iter().map(|watch| watch.name.as_str()).collect();
        let watch = watch_line(&names).map(|line| {
            let titles = names.iter().rev().map(|name| (*name).to_owned()).collect();
            BarChip::new(line, None, titles, measure)
        });
        BarChips { run, watch }
    }

    /// Bring the chips on the top bars in line, drawing the bars they change.
    pub(in crate::app::state) fn sync_bar_chips(&mut self) {
        let chips = self.bar_chips();
        if chips.run.is_none() {
            self.runs.chip.called = false;
        }
        let home = self.chip_bar();
        for index in 0..self.bars.len() {
            let bar = &mut self.bars[index];
            if bar.spec.part != BarPart::TopBar {
                continue;
            }
            let shown = if Some(bar.handle) == home { chips.clone() } else { BarChips::default() };
            if bar.bar.set_chips(shown) {
                self.draw_bar_now(index);
            }
        }
    }

    /// Stand the chips and notices again, where a sync of the run chip moves
    /// them.
    pub(super) fn restand_for_run(&mut self, shows: bool, was_shown: bool, changed: bool) {
        if restacks(shows, was_shown, changed) {
            self.stand_chips();
        }
    }

    /// Whether the run shows in its top bar cell alone.
    pub(in crate::app::state) fn run_stands_in_bar(&self) -> bool {
        let run = self.runs.runner.editor_run(self.catalog());
        let view = self.runs.runner.chip_view(std::time::Instant::now());
        let home = self.chip_bar();
        RunSeen {
            called: self.runs.chip.called,
            under_way: run.is_some_and(|run| run.running && run.paused.is_none()),
            refusing: view.is_some_and(|view| view.pulsing),
            celled: self.bars.iter().any(|bar| Some(bar.handle) == home && bar.bar.run_cell().is_some()),
            covered: home.is_some_and(|home| self.runs.chip.covered.contains(&home)),
        }
        .stands_in_bar()
    }

    /// The bars now aside for a fullscreen window are `covered`; the run chip
    /// follows a change.
    pub(in crate::app::state) fn note_covered_bars(&mut self, covered: Vec<WindowHandle>) {
        if self.runs.chip.covered != covered {
            self.runs.chip.covered = covered;
            self.sync_run_chip();
        }
    }

    /// The run's cell was clicked: the run chip comes out, or goes away.
    pub(in crate::app::state) fn call_run_chip(&mut self) {
        self.runs.chip.called = !self.runs.chip.called;
        self.sync_run_chip();
    }

    /// The watch cell was clicked: the newest watched window comes forward.
    pub(in crate::app::state) fn show_watched(&mut self) {
        let newest = self.watches.last().map(|watch| watch.window);
        if let Some(bits) = newest.filter(|bits| self.windows.model.entry(*bits).is_some()) {
            self.activate_window(bits, None);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RunSeen, restacks, watch_line};

    #[test]
    fn the_run_chip_comes_out_when_its_cell_cannot_stand_for_it() {
        let seen = RunSeen { called: false, under_way: true, refusing: false, celled: true, covered: false };
        assert!(seen.stands_in_bar(), "a step running in sight of its cell");
        for out in [
            RunSeen { covered: true, ..seen },
            RunSeen { called: true, ..seen },
            RunSeen { refusing: true, ..seen },
            RunSeen { under_way: false, ..seen },
            RunSeen { celled: false, ..seen },
        ] {
            assert!(!out.stands_in_bar());
        }
    }

    #[test]
    fn the_notices_move_only_when_the_run_chip_comes_goes_or_says_something_else() {
        assert!(!restacks(false, false, false) && !restacks(false, false, true), "no chip, then no chip");
        assert!(!restacks(true, true, false), "the same chip");
        assert!(restacks(true, false, false) && restacks(false, true, false) && restacks(true, true, true));
        let source = include_str!("../run_chip.rs");
        let sync = source.split_once("fn sync_run_chip(").expect("there").1;
        let sync = sync.split_once("fn place_and_draw_chip(").expect("there").0;
        assert!(!sync.contains("self.stand_chips();"), "neither goes unasked");
        assert_eq!(sync.matches("self.restand_for_run(").count(), 2);
    }

    #[test]
    fn the_watch_chip_names_the_newest_window_and_counts_the_rest() {
        assert_eq!(watch_line(&[]), None);
        assert_eq!(watch_line(&["cargo"]).as_deref(), Some("cargo"));
        assert_eq!(watch_line(&["cargo", "Build log"]).as_deref(), Some("Build log +1"));
    }
}
