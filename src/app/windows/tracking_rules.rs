//! The window tracking's rules, apart from any window: how a batch of changes
//! repaints the lists (a title alone waits for a trailing timer, so a window
//! rewriting its title many times a second costs a few frames, not one each),
//! how often a Store frame whose app is not known yet is asked again, and
//! which foreground changes name another process's window.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::model::WindowModel;
use crate::platform::WindowReading;

/// The first and second retry of a Store frame's facts; there is no third.
const RETRY_WAITS: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(2)];

/// How a batch of changes repaints the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Repaint {
    Now,
    /// Only titles changed: repaint when the trailing wait ends.
    Trailing,
    Nothing,
}

/// What a batch of changes did to the lists so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct ListChanges {
    changed: bool,
    retitled: bool,
}

impl ListChanges {
    /// A window was read again: `title_only` when its title alone changed,
    /// `shown_changed` when what its button shows did.
    pub(in crate::app) fn read(&mut self, title_only: bool, shown_changed: bool) {
        if title_only {
            self.retitled = true;
        } else {
            self.changed |= shown_changed;
        }
    }

    /// Something other than a reading changed what the lists show, when
    /// `changed`.
    pub(in crate::app) fn note(&mut self, changed: bool) {
        self.changed |= changed;
    }

    pub(in crate::app) fn repaint(self) -> Repaint {
        if self.changed {
            Repaint::Now
        } else if self.retitled {
            Repaint::Trailing
        } else {
            Repaint::Nothing
        }
    }
}

/// The window with `bits` redrew: its icon revision moves, which is free. Its
/// own icon may have changed with nothing else shown changing, so the lists
/// repaint after the trailing wait only when `on_surface`: an open surface
/// draws that window's own icon.
pub(in crate::app) fn note_redraw(on_surface: bool, model: &mut WindowModel, lists: &mut ListChanges, bits: isize) {
    lists.retitled |= model.redrawn(bits) && on_surface;
}

/// How long the retry `attempt` (from one) of a Store frame's facts waits, or
/// `None` once the retries are spent.
pub(in crate::app) fn retry_wait(attempt: u8) -> Option<Duration> {
    let index = usize::from(attempt).checked_sub(1)?;
    RETRY_WAITS.get(index).copied()
}

// #########
// # Tests #
// #########

/// How long a drag is believed without word that it ended: a lost end event
/// never leaves a window counted as moving for good.
pub(in crate::app) const MOVING_LIMIT: Duration = Duration::from_secs(10);

/// Whether the window with `bits` is being dragged at `now`, by `moving`
/// (each with when its drag began); drags older than the limit are dropped.
pub(in crate::app) fn still_moving(
    moving: &mut Vec<(isize, Instant)>,
    bits: isize,
    now: Instant,
) -> bool {
    moving.retain(|(_, began)| now.saturating_duration_since(*began) < MOVING_LIMIT);
    moving.iter().any(|(window, _)| *window == bits)
}

/// Whether any window of `moving` is being dragged at `now`: one whose drag is
/// older than the limit only while a mouse button is `held`.
pub(in crate::app) fn any_moving(moving: &[(isize, Instant)], now: Instant, held: bool) -> bool {
    moving.iter().any(|(_, began)| held || now.saturating_duration_since(*began) < MOVING_LIMIT)
}

/// Whether `reading` differs from what `model` knows of its window by its
/// title alone.
pub(in crate::app) fn is_title_only_change(model: &WindowModel, reading: &WindowReading) -> bool {
    model.entry_of(reading.window).is_some_and(|entry| {
        entry.reading.title != reading.title
            && WindowReading {
                title: reading.title.clone(),
                ..entry.reading.clone()
            } == *reading
    })
}

/// Whether `reading` shows a window coming back to this desktop: `model` holds
/// it cloaked and the reading is not.
pub(in crate::app) fn is_uncloaking(model: &WindowModel, reading: &WindowReading) -> bool {
    !reading.cloaked && model.entry_of(reading.window).is_some_and(|entry| entry.reading.cloaked)
}

/// The windows that came forward, without Hexway's own and without "no
/// window": neither a surface of ours in front nor an activation of nothing
/// replaces the last foreign window in front.
pub(in crate::app) fn foreign_foreground(
    foreground: Vec<isize>,
    is_ours: impl Fn(isize) -> bool,
) -> Vec<isize> {
    foreground
        .into_iter()
        .filter(|bits| *bits != 0 && !is_ours(*bits))
        .collect()
}

/// Whether facts asked for start the wait that shows held windows
/// regardless: something is held and no wait runs yet, so a later request
/// never pushes a running wait back.
pub(in crate::app) fn starts_facts_wait(wait_armed: bool, holds: bool) -> bool {
    holds && !wait_armed
}

#[cfg(test)]
mod tests {
    use super::{ListChanges, Repaint, note_redraw, retry_wait, starts_facts_wait};
    use std::time::Duration;

    #[test]
    fn the_facts_wait_starts_once_and_only_for_a_held_window() {
        assert!(starts_facts_wait(false, true), "a new window is held");
        assert!(!starts_facts_wait(true, true), "a running wait is never pushed back");
        assert!(!starts_facts_wait(false, false), "a folder read again holds nothing");
    }

    #[test]
    fn a_title_alone_waits_and_anything_else_repaints_at_once() {
        let mut titles = ListChanges::default();
        titles.read(true, true);
        assert_eq!(titles.repaint(), Repaint::Trailing);
        titles.read(false, true);
        assert_eq!(titles.repaint(), Repaint::Now);
        let mut quiet = ListChanges::default();
        quiet.read(false, false);
        quiet.note(false);
        assert_eq!(quiet.repaint(), Repaint::Nothing);
        quiet.note(true);
        assert_eq!(quiet.repaint(), Repaint::Now);
    }

    #[test]
    fn a_redraw_moves_the_revision_and_repaints_only_for_a_surface_that_draws_the_window_s_icon() {
        use crate::app::windows::model::WindowModel;
        use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
        let reading = WindowReading {
            window: ForeignWindow::for_test(5, 100),
            cloaked: false,
            title: String::new(),
            class_name: String::new(),
            flags: WindowFlags::default(),
            screen: None,
        };
        let mut model = WindowModel::default();
        model.take_reading(reading, &mut |_| ProcessFacts { image_path: "a.exe".to_owned(), start_time: 1 });
        let revision = |model: &WindowModel| model.entry(5).map(|entry| entry.icon_revision);
        let mut quiet = ListChanges::default();
        note_redraw(false, &mut model, &mut quiet, 5);
        assert_eq!(revision(&model), Some(1), "the bump never waits for a surface");
        assert_eq!(quiet.repaint(), Repaint::Nothing, "no surface draws it: nothing repaints");
        let mut shown = ListChanges::default();
        shown.read(false, false);
        note_redraw(true, &mut model, &mut shown, 5);
        assert_eq!(revision(&model), Some(2));
        assert_eq!(shown.repaint(), Repaint::Trailing, "an open surface draws it");
        let mut lost = ListChanges::default();
        note_redraw(true, &mut model, &mut lost, 6);
        assert_eq!(lost.repaint(), Repaint::Nothing, "a window the model lost");
    }

    #[test]
    fn a_window_is_uncloaking_only_when_the_model_holds_it_cloaked_and_the_reading_is_not() {
        use super::is_uncloaking;
        use crate::app::windows::model::WindowModel;
        use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
        let reading = |bits, cloaked| WindowReading {
            window: ForeignWindow::for_test(bits, 100),
            cloaked,
            title: String::new(),
            class_name: String::new(),
            flags: WindowFlags::default(),
            screen: None,
        };
        let mut model = WindowModel::default();
        let facts = |_: u32| ProcessFacts::default();
        model.take_reading(reading(5, true), &mut { facts });
        model.take_reading(reading(6, false), &mut { facts });
        assert!(is_uncloaking(&model, &reading(5, false)), "it came back to this desktop");
        assert!(!is_uncloaking(&model, &reading(5, true)), "still away");
        assert!(!is_uncloaking(&model, &reading(6, false)), "never away");
        assert!(!is_uncloaking(&model, &reading(7, false)), "a window the model does not hold is new, not back");
        model.take_reading(reading(5, false), &mut { facts });
        assert!(!is_uncloaking(&model, &reading(5, false)), "once per transition: it is back now");
    }

    #[test]
    fn a_store_frame_is_asked_again_twice_and_no_more() {
        assert_eq!(retry_wait(0), None);
        assert_eq!(retry_wait(1), Some(Duration::from_millis(500)));
        assert_eq!(retry_wait(2), Some(Duration::from_secs(2)));
        assert_eq!(retry_wait(3), None);
    }

    #[test]
    fn a_drag_with_no_end_stops_counting_after_the_limit() {
        use super::{MOVING_LIMIT, still_moving};
        use std::time::{Duration, Instant};
        let began = Instant::now();
        let mut moving = vec![(7, began), (8, began + Duration::from_secs(5))];
        assert!(still_moving(&mut moving, 7, began + Duration::from_secs(1)));
        assert!(
            !still_moving(&mut moving, 7, began + MOVING_LIMIT),
            "the end was lost"
        );
        assert_eq!(moving.len(), 1, "the stale drag is cleared");
        assert!(still_moving(&mut moving, 8, began + MOVING_LIMIT));
    }
}
