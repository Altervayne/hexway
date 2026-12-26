//! What the notch hears of other programs' windows: it lies flat over a
//! maximized one on its screen. Beside a dock that follows windows it goes by
//! what was read for that. By itself it needs far less: only a window that
//! became maximized, stopped being so or went to another screen, and nothing
//! of a program while its window is dragged, which the drop settles. A drop
//! nobody hears of is looked for once the longest drag is over.

// -- Crate Imports --
use super::super::super::AppState;
use super::STILL_TIMER;
use crate::app::windows::tracking_rules::MOVING_LIMIT;
use crate::platform::{PlacedWatch, is_maximized, standing_frame};

/// `listed`, each a window's process and its bits, as the processes to hear:
/// none of those with a window among `dragged`.
fn heard(listed: &[(u32, isize)], dragged: &[isize]) -> Vec<u32> {
    let held = |process: u32| listed.iter().any(|(of, window)| *of == process && dragged.contains(window));
    let mut processes: Vec<u32> = listed.iter().map(|(process, _)| *process).filter(|process| !held(*process)).collect();
    processes.sort_unstable();
    processes.dedup();
    processes
}

impl AppState {
    /// Have the notch lie flat or hang by the windows last read for a dock.
    pub(super) fn weigh_notch(&mut self) {
        let standing = self.dock_watch.counted.standing().iter();
        let maximized: Vec<_> = standing.filter(|(window, _)| is_maximized(*window)).map(|(_, frame)| *frame).collect();
        self.flatten_notch(&maximized);
    }

    /// Have it do so where no dock follows windows: where the maximized ones
    /// stand is all that is read.
    pub(super) fn weigh_notch_alone(&mut self) {
        self.follow_notch_drag();
        if self.shelf.notch.is_none() || self.window_in_hand() {
            return;
        }
        let maximized = self.windows_that_count().into_iter().filter(|window| is_maximized(*window));
        let maximized: Vec<_> = maximized.filter_map(standing_frame).collect();
        self.flatten_notch(&maximized);
    }

    /// Hear, where no dock follows windows, what the notch needs of them, and
    /// no program without one.
    pub(super) fn follow_notch_watch(&mut self) {
        let dragged = self.dragged_now();
        let turned = self.dock_watch.dragged != dragged;
        self.dock_watch.dragged = dragged;
        if self.shelf.notch.is_none() {
            self.dock_watch.placed = None;
            return;
        }
        if turned && self.dock_watch.dragged.is_empty() {
            self.host.handle().stop_timer(STILL_TIMER);
        } else if turned {
            let _ = self.host.handle().start_interval_timer(STILL_TIMER, MOVING_LIMIT);
        }
        let entries = self.windows.model.entries().iter();
        let listed: Vec<(u32, isize)> = entries.map(|entry| (entry.window().process_id(), entry.bits())).collect();
        let windows = self.windows_that_count();
        let watch = self.dock_watch.placed.get_or_insert_with(PlacedWatch::default);
        watch.follow(&heard(&listed, &self.dock_watch.dragged));
        // After the hooks: what changes from here on is heard.
        watch.heed_maximized(&windows);
    }

    /// A drag began or ended since the hooks were last set: they follow it.
    fn follow_notch_drag(&mut self) {
        let alone = self.shelf.notch.is_some() && !self.docks_follow_windows();
        if alone && self.dragged_now() != self.dock_watch.dragged {
            self.follow_notch_watch();
        }
    }

    /// The windows a person drags or sizes now.
    fn dragged_now(&self) -> Vec<isize> {
        if !self.window_in_hand() {
            return Vec::new();
        }
        self.windows.moving.iter().map(|(window, _)| *window).collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::heard;

    /// The function that begins with `name` in `source`.
    fn body<'source>(source: &'source str, name: &str) -> &'source str {
        let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
        &from[..from.find("\n    }\n").expect("its end")]
    }

    #[test]
    fn a_program_is_not_heard_while_its_window_is_dragged() {
        let listed = [(7, 1), (4, 2), (7, 3), (9, 4)];
        assert_eq!(heard(&listed, &[]), [4, 7, 9]);
        assert_eq!(heard(&listed, &[3]), [4, 9]);
        assert_eq!(heard(&listed, &[5]), [4, 7, 9]);
    }

    #[test]
    fn a_notch_by_itself_waits_only_for_a_drag_to_end_and_hears_first_and_reads_after() {
        let (own, place) = (include_str!("notch.rs"), include_str!("place.rs"));
        let alone = &own[..own.find("// # Tests #").expect("the tests")];
        assert!(alone.matches("start_interval_timer(").count() == 1 && !alone.contains("stillness"));
        let before = |text: &str, one: &str, other: &str| {
            let at = |call: &str| text.find(call).unwrap_or_else(|| panic!("{call}"));
            assert!(at(one) < at(other), "{one} before {other}");
        };
        let watch = body(own, "fn follow_notch_watch(");
        before(watch, "watch.follow(", "watch.heed_maximized(");
        before(watch, "let turned =", "} else if turned {");
        before(watch, "} else if turned {", "start_interval_timer(STILL_TIMER, MOVING_LIMIT)");
        before(body(own, "fn weigh_notch_alone("), "self.follow_notch_drag();", "self.window_in_hand()");
        // The end of that wait looks at the windows, whoever armed it.
        before(body(place, "fn on_dock_still_timer("), ".due(", "self.follow_verdict(verdict);");
        before(body(place, "fn weigh_docks("), "self.weigh_notch_alone()", "STILL_TIMER");
        before(body(place, "fn on_windows_placed("), "self.weigh_notch_alone()", "stillness");
        before(body(place, "fn follow_dock_watch("), "self.follow_notch_watch()", "watch.heed_all();");
        assert!(!body(place, "fn docks_follow_windows(").contains("notch"));
    }
}
