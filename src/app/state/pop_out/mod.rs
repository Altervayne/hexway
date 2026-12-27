//! Pop out: a bar that reserves nothing and hides on its edge until the
//! pointer rests there, a press lands on its edge, or Start opens from it.
//! The bar window keeps its place and size; its window region decides what
//! takes the pointer (the outermost rows while it hides, the bar or its
//! islands while it shows), and the bar slides in and out on the compositor;
//! an islands bar may instead show its islands one by one, or keep its
//! status island out.
//! While it hides it repaints nothing, and a click-through strip draws the
//! line it leaves on the edge. Its timers live on the bar's own window, so a
//! bar the reconcile removes takes them with it.

// Submodules.
mod dock;
mod edge_parts;
mod first_line;
mod follow;
mod fullscreen_settle;
mod holds;
mod island_rules;
mod islands;
mod overlay;
mod pointer;
mod rest;
#[cfg(test)]
mod rest_tests;
mod reveal;
mod rules;

// -- Crate Imports --
use crate::config::PopOutSettings;
use crate::platform::{ScreenRectangle, TimerId};
use crate::render::{Easing, Timing};
use overlay::EdgeOverlay;
use rest::Rest;

pub(super) use dock::{DockWatch, Turning};
pub(super) use rules::{pop_band, region_to_edge};

/// The next look at a rest on the edge before the bar shows, the linger after the pointer
/// leaves it, and the end of the slide that hides it: one-shot timers on the
/// bar's window.
const REST_TIMER: TimerId = TimerId(40);
const HIDE_TIMER: TimerId = TimerId(41);
const SLID_TIMER: TimerId = TimerId(42);

/// How a bar, or an island, slides in, and how it leaves.
const SHOW: Timing = Timing::new(150, Easing::Decelerate);
const LEAVE: Timing = Timing::new(200, Easing::Accelerate);
/// How a dock leaves: as fast as it comes, with its line.
const DOCK_LEAVE: Timing = Timing::new(150, Easing::Accelerate);

/// What a popped-out bar keeps.
pub(super) struct PopOut {
    pub(super) settings: PopOutSettings,
    /// Whether the bar shows.
    pub(super) shown: bool,
    /// The rest under way on the edge: a pointer's, or a dragged file's. A
    /// dock keeps its pointer's own.
    rest: Option<Rest>,
    /// Whether the linger before hiding is under way.
    hide_armed: bool,
    /// A bar that just popped out stays out until the pointer first leaves
    /// it, so the person sees where it went.
    staying: bool,
    /// Whether a fullscreen window on its screen put it aside.
    aside: bool,
    /// The line it leaves on the edge while it hides.
    overlay: Option<EdgeOverlay>,
    /// Whether a file dragged from another app is over it.
    dragged_over: bool,
    /// Whether its islands are layers of their own, showing one by one or
    /// keeping one out; and, while it shows, the islands out, `None` being
    /// every island.
    layered: bool,
    out: Option<Vec<usize>>,
    /// The parts of its window that take the pointer, in window pixels;
    /// `None` for the whole band.
    region: Option<Vec<ScreenRectangle>>,
    /// What a dock keeps besides.
    dock: Option<dock::DockHiding>,
}

impl PopOut {
    fn new(settings: PopOutSettings) -> PopOut {
        PopOut {
            settings,
            shown: true,
            rest: None,
            hide_armed: false,
            staying: true,
            aside: false,
            overlay: None,
            dragged_over: false,
            layered: false,
            out: None,
            region: None,
            dock: None,
        }
    }

    /// Whether the bar is a dock that hides.
    pub(super) fn is_dock(&self) -> bool {
        self.dock.is_some()
    }

    /// How the bar leaves.
    fn leave(&self) -> Timing {
        if self.dock.is_some() { DOCK_LEAVE } else { LEAVE }
    }

    /// Whether the bar hides as a whole now, so it repaints nothing. A bar
    /// whose islands are layers always draws: a hidden island paints nothing,
    /// and a kept one keeps its clock.
    pub(super) fn is_hidden(&self) -> bool {
        !self.shown && !self.layered
    }

    /// Whether it draws no frame at all now: a dock draws where nobody sees,
    /// but not under a film.
    pub(super) fn draws_nothing(&self) -> bool {
        self.is_hidden() && (self.dock.is_none() || self.aside)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PopOut, dock::DockHiding};
    use crate::config::{BarKeys, DockRoom};

    #[test]
    fn a_dock_that_is_away_draws_but_not_under_a_film_and_any_other_hidden_bar_draws_nothing() {
        let settings = BarKeys::default().pop_out.over(BarKeys::default().pop_out);
        let mut pop = PopOut::new(settings);
        assert!(!pop.draws_nothing(), "out");
        pop.shown = false;
        assert!(pop.is_hidden() && pop.draws_nothing());
        pop.dock = Some(DockHiding::new(DockRoom::MovesAside));
        assert!(pop.is_hidden() && !pop.draws_nothing(), "its line and its place follow its icons");
        pop.aside = true;
        assert!(pop.draws_nothing());
    }
}
