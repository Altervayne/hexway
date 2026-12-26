//! How long the steps of a start took. While a start is timed, `trace_start`
//! notes each of its steps here, traced or not: the longest gaps between two
//! steps are kept, no list grows and no text is built. Only the thread that
//! began the timing is timed, so the tray's threads and every worker add
//! nothing and nothing is shared or waited on.

// -- Std Imports --
use std::cell::Cell;
use std::time::{Duration, Instant};

/// How many of the longest gaps are kept.
pub(crate) const KEPT_GAPS: usize = 3;

thread_local! {
    /// The start this thread is timing, `None` outside one.
    static TIMED: Cell<Option<Timing>> = const { Cell::new(None) };
}

/// A start being timed: when it began, and its steps on that clock.
#[derive(Clone, Copy)]
struct Timing {
    began: Instant,
    steps: StartSteps,
}

/// The time between one step and the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StepGap {
    pub(crate) from: &'static str,
    pub(crate) to: &'static str,
    pub(crate) length: Duration,
}

/// The steps of a start so far, their times counted from its beginning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StartSteps {
    /// The step last noted, and when.
    last: Option<(&'static str, Duration)>,
    /// From the first step to the last one.
    pub(crate) total: Duration,
    /// The longest gaps, the longest first; of two equal ones, the earlier.
    pub(crate) longest: [Option<StepGap>; KEPT_GAPS],
}

impl StartSteps {
    /// The step `name` was reached at `at`.
    pub(crate) fn note(&mut self, name: &'static str, at: Duration) {
        if let Some((from, since)) = self.last.replace((name, at)) {
            let length = at.saturating_sub(since);
            self.total += length;
            self.keep(StepGap { from, to: name, length });
        }
    }

    /// Put `gap` in its place among the longest, the shortest falling out.
    fn keep(&mut self, gap: StepGap) {
        let mut moving = gap;
        for place in &mut self.longest {
            match place {
                Some(kept) if kept.length >= moving.length => {}
                Some(kept) => std::mem::swap(kept, &mut moving),
                None => {
                    *place = Some(moving);
                    return;
                }
            }
        }
    }
}

/// Time the start that begins now on this thread, until `end_start_timing`.
pub(crate) fn begin_start_timing() {
    TIMED.set(Some(Timing { began: Instant::now(), steps: StartSteps::default() }));
}

/// End the timing on this thread. Returns its steps, `None` when it times no
/// start.
pub(crate) fn end_start_timing() -> Option<StartSteps> {
    TIMED.take().map(|timing| timing.steps)
}

/// The step `name` was reached now, when this thread is timing a start.
pub(super) fn note_start_step(name: &'static str) {
    if let Some(mut timing) = TIMED.get() {
        timing.steps.note(name, timing.began.elapsed());
        TIMED.set(Some(timing));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartSteps, StepGap, begin_start_timing, end_start_timing};
    use crate::platform::tray::trace_start;
    use std::time::Duration;

    fn steps(noted: &[(&'static str, u64)]) -> StartSteps {
        let mut steps = StartSteps::default();
        for &(name, at) in noted {
            steps.note(name, Duration::from_millis(at));
        }
        steps
    }

    fn gap(from: &'static str, to: &'static str, length: u64) -> Option<StepGap> {
        Some(StepGap { from, to, length: Duration::from_millis(length) })
    }

    #[test]
    fn the_three_longest_gaps_are_kept_longest_first() {
        let timed = steps(&[("a", 100), ("b", 400), ("c", 3_400), ("d", 3_500), ("e", 5_500), ("f", 6_500)]);
        assert_eq!(timed.longest, [gap("b", "c", 3_000), gap("d", "e", 2_000), gap("e", "f", 1_000)]);
        assert_eq!(timed.total, Duration::from_millis(6_400), "from the first step, not from the beginning");
    }

    #[test]
    fn of_two_equal_gaps_the_earlier_comes_first_and_the_last_falls_out() {
        let timed = steps(&[("a", 0), ("b", 10), ("c", 20), ("d", 30), ("e", 40)]);
        assert_eq!(timed.longest, [gap("a", "b", 10), gap("b", "c", 10), gap("c", "d", 10)]);
    }

    #[test]
    fn a_start_of_no_step_or_of_one_has_no_gap() {
        assert_eq!(steps(&[]), StartSteps::default());
        let one = steps(&[("a", 9_000)]);
        assert_eq!((one.longest, one.total), ([None; 3], Duration::ZERO));
    }

    #[test]
    fn only_the_thread_that_times_a_start_adds_steps_and_only_until_it_ends() {
        trace_start("before", String::new);
        assert_eq!(end_start_timing(), None, "nothing is timed until it begins");
        begin_start_timing();
        trace_start("a", String::new);
        std::thread::spawn(|| {
            trace_start("another thread", String::new);
            assert_eq!(end_start_timing(), None);
        })
        .join()
        .expect("the other thread ends");
        trace_start("b", String::new);
        let timed = end_start_timing().expect("a start was timed");
        let named = timed.longest.map(|gap| gap.map(|gap| (gap.from, gap.to)));
        assert_eq!(named, [Some(("a", "b")), None, None]);
        trace_start("after", String::new);
        assert_eq!(end_start_timing(), None, "said once");
    }
}
