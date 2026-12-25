//! Which window a top bar names: the one in front when it is on the bar's
//! screen, else the one last in front there. Hexway's own windows never come
//! forward in the model, so the name stays while one of its surfaces is in
//! front, as it does while the desktop is; its own app windows are kept beside
//! the model (`own_fronts`).

// -- Crate Imports --
use super::model::WindowEntry;
use crate::platform::ForeignWindow;

/// The one of `entries` a bar on `screen` names, `active` being in front by
/// its handle bits; a window kept off the bars, as `hidden` says, is never
/// named, nor one minimized, on another desktop, or whose app is not known
/// yet. Before any window of the screen came forward, `topmost` tells which
/// of them stands over the others.
pub(in crate::app) fn named_window<'model>(
    entries: &'model [WindowEntry],
    active: Option<isize>,
    screen: &str,
    hidden: impl Fn(ForeignWindow) -> bool,
    topmost: impl FnOnce(&[isize]) -> Option<isize>,
) -> Option<&'model WindowEntry> {
    let here: Vec<&WindowEntry> = entries
        .iter()
        .filter(|entry| entry.is_listed() && !entry.held && !entry.reading.flags.minimized)
        .filter(|entry| entry.reading.screen.as_deref().is_some_and(|own| own.eq_ignore_ascii_case(screen)))
        .filter(|entry| !hidden(entry.window()))
        .collect();
    let named = |bits: isize| here.iter().copied().find(|entry| entry.bits() == bits);
    if let Some(front) = active.and_then(named) {
        return Some(front);
    }
    let latest = here.iter().copied().max_by_key(|entry| entry.last_active)?;
    if latest.last_active > 0 || here.len() == 1 {
        return Some(latest);
    }
    let bits: Vec<isize> = here.iter().map(|entry| entry.bits()).collect();
    topmost(&bits).and_then(named).or(Some(latest))
}

/// Which of a screen's windows stands over the others, kept for as long as
/// they are the same windows: reading the order goes through every window
/// there is. One pass over the bars asks; an answer the next pass does not
/// ask for again is dropped.
#[derive(Default)]
pub(in crate::app) struct StandingOrder {
    kept: Vec<(Vec<isize>, Option<isize>)>,
    asked: Vec<(Vec<isize>, Option<isize>)>,
}

impl StandingOrder {
    /// The one of `windows` on top, read through `read` only when they are not
    /// the ones read before.
    pub(in crate::app) fn topmost(&mut self, windows: &[isize], read: impl FnOnce(&[isize]) -> Option<isize>) -> Option<isize> {
        let known = self.kept.iter().chain(&self.asked).find(|(of, _)| of == windows).map(|(_, top)| *top);
        let top = known.unwrap_or_else(|| read(windows));
        self.asked.push((windows.to_vec(), top));
        top
    }

    /// The pass is over. Its answers are kept only when the order is
    /// `settled`: not while a hive switch is stacking windows.
    pub(in crate::app) fn end_pass(&mut self, settled: bool) {
        self.kept = std::mem::take(&mut self.asked);
        if !settled {
            self.kept.clear();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StandingOrder, named_window};
    use std::cell::Cell;
    use crate::app::windows::model::{WindowEntry, WindowModel};
    use crate::app::windows::model_tests::entry_of;

    const FIRST: &str = "\\\\.\\DISPLAY1";
    const SECOND: &str = "\\\\.\\DISPLAY2";

    fn on(bits: isize, screen: &str, last_active: u64) -> WindowEntry {
        let mut entry = entry_of(bits, "C:\\app.exe");
        entry.reading.screen = Some(screen.to_owned());
        (entry.last_active, entry.held) = (last_active, false);
        entry
    }

    fn named(entries: &[WindowEntry], active: Option<isize>, screen: &str) -> Option<isize> {
        named_window(entries, active, screen, |_| false, |_| None).map(WindowEntry::bits)
    }

    #[test]
    fn each_screen_names_its_own_window_and_keeps_it_while_another_screen_is_in_front() {
        let entries = [on(1, FIRST, 3), on(2, SECOND, 9), on(3, FIRST, 7)];
        assert_eq!(named(&entries, Some(2), SECOND), Some(2));
        assert_eq!(named(&entries, Some(2), FIRST), Some(3), "the one last in front there");
        assert_eq!(named(&entries, Some(1), FIRST), Some(1), "the one in front, whatever came later");
        assert_eq!(named(&entries, None, FIRST), Some(3), "the desktop or one of Hexway's in front");
        assert_eq!(named(&entries, Some(2), "\\\\.\\DISPLAY3"), None, "a screen with no window");
        assert_eq!(named(&entries, Some(2), "\\\\.\\display2"), Some(2));
    }

    #[test]
    fn a_window_out_of_sight_is_never_named() {
        let mut entries = [on(1, FIRST, 3), on(2, FIRST, 9)];
        entries[1].reading.flags.minimized = true;
        assert_eq!(named(&entries, Some(2), FIRST), Some(1), "minimized: the next one down");
        entries[1].reading.flags.minimized = false;
        entries[1].reading.cloaked = true;
        assert_eq!(named(&entries, None, FIRST), Some(1), "on another desktop");
        entries[1].reading.cloaked = false;
        entries[1].held = true;
        assert_eq!(named(&entries, Some(2), FIRST), Some(1), "its app is not known yet");
        entries[1].held = false;
        let kept_off = named_window(&entries, Some(2), FIRST, |window| window.bits() == 2, |_| None);
        assert_eq!(kept_off.map(WindowEntry::bits), Some(1));
        assert_eq!(named(&[], None, FIRST), None);
    }

    #[test]
    fn before_any_came_forward_the_one_on_top_is_named_and_asked_for_only_then() {
        let entries = [on(1, FIRST, 0), on(2, FIRST, 0), on(3, SECOND, 0)];
        let top = named_window(&entries, None, FIRST, |_| false, |bits| {
            assert_eq!(bits, [1, 2]);
            Some(1)
        });
        assert_eq!(top.map(WindowEntry::bits), Some(1));
        let never = |_: &[isize]| -> Option<isize> { panic!("one window needs no order") };
        assert_eq!(named_window(&entries, None, SECOND, |_| false, never).map(WindowEntry::bits), Some(3));
        let seen = [on(1, FIRST, 0), on(2, FIRST, 4)];
        assert_eq!(named_window(&seen, None, FIRST, |_| false, never).map(WindowEntry::bits), Some(2));
    }

    #[test]
    fn the_order_is_read_again_only_when_the_windows_change() {
        let mut order = StandingOrder::default();
        let reads = Cell::new(0);
        let mut pass = |screens: &[&[isize]]| {
            let tops: Vec<Option<isize>> = screens
                .iter()
                .map(|windows| {
                    order.topmost(windows, |of| {
                        reads.set(reads.get() + 1);
                        of.last().copied()
                    })
                })
                .collect();
            order.end_pass(true);
            (tops, reads.get())
        };
        assert_eq!(pass(&[&[1, 2], &[3, 4]]), (vec![Some(2), Some(4)], 2));
        for _ in 0..50 {
            assert_eq!(pass(&[&[1, 2], &[3, 4]]), (vec![Some(2), Some(4)], 2), "nothing changed");
        }
        assert_eq!(pass(&[&[1, 2, 5], &[3, 4]]), (vec![Some(5), Some(4)], 3), "one screen's changed");
        assert_eq!(pass(&[&[3, 4]]).1, 3);
        assert_eq!(pass(&[&[1, 2, 5]]).1, 4, "not kept past the pass that needs it");
    }

    #[test]
    fn the_order_read_while_a_hive_switch_stacks_windows_is_not_kept() {
        let mut order = StandingOrder::default();
        assert_eq!(order.topmost(&[1, 2], |_| Some(1)), Some(1));
        order.end_pass(false);
        assert_eq!(order.topmost(&[1, 2], |_| Some(2)), Some(2), "read again once the switch ended");
        order.end_pass(true);
        assert_eq!(order.topmost(&[1, 2], |_| panic!("kept")), Some(2));
    }

    #[test]
    fn a_hung_windows_ghost_keeps_the_name_where_it_stood() {
        let mut model = WindowModel::default();
        let entry = on(1, FIRST, 0);
        let other = on(5, FIRST, 0);
        let ghost = on(9, FIRST, 0);
        for reading in [entry.reading, other.reading, ghost.reading] {
            model.take_reading(reading, &mut |_| Default::default());
        }
        model.release_held();
        model.came_forward(5);
        model.came_forward(1);
        model.replaced(1, 9);
        assert!(model.remove(1));
        assert_eq!(named(model.entries(), model.active().map(WindowEntry::bits), FIRST), Some(9));
    }
}
