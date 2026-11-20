//! The icon trace's running totals and the one summary line they end in: how
//! the pack answered, what it stored, what the rechecks found and how many
//! jobs were slow. Counted while the trace runs, never otherwise; the line is
//! written once, a while after the first frame and at quit, whichever comes
//! first.

use super::{RECORDER, locked};

/// What is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Count {
    Hit,
    Miss,
    Late,
    Stored,
    Same,
    Replaced,
    Slow,
}

const COUNTS: usize = 7;

#[derive(Default)]
pub(super) struct Tally {
    counts: [u32; COUNTS],
    summarized: bool,
}

impl Tally {
    pub(super) fn add(&mut self, what: Count) {
        let slot = &mut self.counts[what as usize];
        *slot = slot.saturating_add(1);
    }

    /// The summary line at `at_ms`, the first time it is asked for.
    pub(super) fn line_once(&mut self, at_ms: u64) -> Option<String> {
        (!std::mem::replace(&mut self.summarized, true)).then(|| summary_line(at_ms, &self.counts))
    }
}

/// The summary line: `at_ms` since the process started, then each total.
fn summary_line(at_ms: u64, counts: &[u32; COUNTS]) -> String {
    let [hit, miss, late, stored, same, replaced, slow] = *counts;
    format!("{at_ms}ms summary hit={hit} miss={miss} late={late} store={stored} same={same} replaced={replaced} slow={slow}")
}

/// Count one `what`, while the trace runs.
pub(in crate::app::state) fn count(what: Count) {
    if let Some(recorder) = RECORDER.get() {
        locked(&recorder.inner).tally.add(what);
    }
}

/// Write the summary line, once, and the buffer with it.
pub(in crate::app::state) fn summarize() {
    let Some(recorder) = RECORDER.get() else {
        return;
    };
    {
        let mut inner = locked(&recorder.inner);
        let Some(line) = inner.tally.line_once(recorder.at_ms()) else {
            return;
        };
        inner.lines.push(line);
    }
    recorder.flush();
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COUNTS, Count, Tally, summary_line};

    #[test]
    fn the_summary_is_one_line_of_tokens_and_comes_once() {
        let mut tally = Tally::default();
        for what in [Count::Hit, Count::Hit, Count::Miss, Count::Late, Count::Stored, Count::Same, Count::Replaced, Count::Slow] {
            tally.add(what);
        }
        let line = tally.line_once(61_000).expect("the first ask");
        assert_eq!(line, "61000ms summary hit=2 miss=1 late=1 store=1 same=1 replaced=1 slow=1");
        assert_eq!(tally.line_once(62_000), None, "once");
        assert!(line.is_ascii() && !line.contains(". "), "tokens, not prose");
    }

    #[test]
    fn a_total_never_wraps() {
        let mut tally = Tally { counts: [u32::MAX; COUNTS], summarized: false };
        tally.add(Count::Hit);
        assert!(summary_line(0, &tally.counts).contains(&format!("hit={}", u32::MAX)));
    }
}
