//! A dock that spreads out: it floats over a free desktop, and is a bar from
//! side to side of its screen while a window stands on the strip kept for it,
//! maximized or snapped down to it. The strip stays one size, so nothing here
//! touches what the dock reserves: only its plate goes from one form to the
//! other. When and how it does is decided in `turn`.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::bar_instance::BarInstance;
use super::turn::{Ground, NEAR, Turn, any_stands};
use crate::config::{BarPart, DockRoom};
use crate::platform::{TimerId, WindowHandle, is_maximized};
use crate::render::{DpiScale, Easing, LogicalPoint, Presence, Timing};

/// The middle of a fade from one form to the other: a one-shot timer on the
/// dock's window.
const TURN_TIMER: TimerId = TimerId(85);
/// Each half of it.
const FADE: Timing = Timing::new(100, Easing::Linear);

impl BarInstance {
    fn ground(&self) -> Ground {
        let work_area = self.handle.monitor_work_area().unwrap_or(self.monitor_bounds);
        Ground {
            screen: self.monitor_bounds,
            left: work_area.left,
            top: work_area.top,
            right: work_area.right,
            foot: self.band().top,
            near: DpiScale::from_dots_per_inch(self.dpi).logical_to_physical(NEAR),
        }
    }
}

impl AppState {
    /// The docks that spread out for a window, by index.
    pub(super) fn docks_spreading(&self) -> Vec<usize> {
        if self.settings.effective.dock.room != DockRoom::SpreadsOut {
            return Vec::new();
        }
        (0..self.bars.len()).filter(|index| self.bars[*index].spec.part == BarPart::Dock).collect()
    }

    /// Have each of `docks` spread or float for the windows that were just
    /// read.
    pub(super) fn weigh_spread(&mut self, docks: &[usize]) {
        for &index in docks {
            let ground = self.bars[index].ground();
            let wide = any_stands(self.dock_watch.counted.standing(), is_maximized, ground);
            let motion = self.motion_scale;
            let bar = &mut self.bars[index];
            let turn = bar.turning.weighed(bar.bar.is_spread(), wide, bar.shown, motion);
            self.take_turn(index, turn);
        }
    }

    /// The docks float again, at once, when none is to spread any more.
    pub(super) fn end_spreading(&mut self) {
        if self.settings.effective.dock.room == DockRoom::SpreadsOut {
            return;
        }
        for index in 0..self.bars.len() {
            let bar = &mut self.bars[index];
            let turn = bar.turning.ended(bar.pop.as_ref().map(|pop| pop.shown));
            self.take_turn(index, turn);
            let bar = &mut self.bars[index];
            if bar.bar.set_spread(false, false) {
                bar.handle.invalidate_all();
            }
        }
    }

    /// Have the dock at `index` do what its form asks for.
    fn take_turn(&mut self, index: usize, turn: Turn) {
        let handle = self.bars[index].handle;
        match turn {
            Turn::Stay => {}
            Turn::FadeOut => {
                self.fade_dock(index, Presence::FadeOut(FADE));
                if handle.start_interval_timer(TURN_TIMER, FADE.duration).is_err() {
                    self.turn_dock(index);
                }
            }
            Turn::ComeBack => {
                handle.stop_timer(TURN_TIMER);
                self.fade_dock(index, SHOW_AGAIN);
            }
            Turn::Take { wide, travels } => {
                self.bars[index].bar.set_spread(wide, travels);
                handle.invalidate_all();
            }
        }
    }

    /// The dock at `index` is out of sight: it takes its other form there, and
    /// comes back.
    fn turn_dock(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(TURN_TIMER);
        let Some(wide) = self.bars[index].turning.gone() else {
            return;
        };
        self.bars[index].bar.set_spread(wide, false);
        self.draw_bar_now(index);
        self.fade_dock(index, SHOW_AGAIN);
    }

    fn fade_dock(&mut self, index: usize, presence: Presence) {
        let surface = &mut self.bars[index].surface;
        let faded = surface.set_presence(presence, self.motion_scale).and_then(|()| surface.commit());
        if let Err(error) = faded {
            self.note_render_failure("dock fade failed", &error);
        }
        self.follow_bar_on_glass(index);
    }

    /// The middle of a fade is reached, when `timer` on `window` is it. Returns
    /// whether it was.
    pub(in crate::app::state) fn on_dock_turn_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != TURN_TIMER {
            return false;
        }
        if let Some(index) = self.bars.iter().position(|bar| bar.handle == window) {
            self.turn_dock(index);
        }
        true
    }
}

const SHOW_AGAIN: Presence = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: FADE };

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// The function that begins with `name` in `source`.
    fn body<'source>(source: &'source str, name: &str) -> &'source str {
        let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
        &from[..from.find("\n    }\n").expect("its end")]
    }

    #[test]
    fn the_strip_is_never_taken_again_for_it() {
        let source = include_str!("spread.rs");
        let code = &source[..source.find("// # Tests #").expect("the tests")];
        for taking in ["reassert", "stay_out", "pop_out_at", "renew", "follow_pop_outs", "appbar_reservation"] {
            assert!(!code.contains(taking), "{taking}");
        }
    }

    #[test]
    fn it_is_weighed_with_the_docks_that_move_aside_and_never_during_a_drag() {
        let place = include_str!("place.rs");
        let weigh = body(place, "fn weigh_docks(");
        let at = |text: &str| weigh.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("self.end_spreading();") < at("self.topology_settling"));
        assert!(at("self.window_in_hand()") < at("self.standing_windows()") && at("self.standing_windows()") < at("self.weigh_spread("));
        for name in ["fn on_windows_placed(", "fn follow_dock_watch("] {
            assert!(body(place, name).contains("!self.docks_follow_windows()"), "{name}");
        }
        assert!(include_str!("../../event_handler.rs").contains("self.on_dock_turn_timer(window, timer)"));
    }
}
