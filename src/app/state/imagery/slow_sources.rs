//! The sources whose icons were slow to come: a job out on a shell lane
//! longer than `SLOW_AFTER` is said in the icon trace, and its source is
//! noted in memory by the hash the icon pack names it by, whatever size it
//! was asked at, so a slow source's later jobs go to the recheck lane and
//! never hold up a shell lane again. The notes live for the run only: the
//! pack's format has no room for them. A job with no
//! source the pack keeps, such as a window's own icon, is said in the trace
//! only.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::icon_trace;
use super::super::imagery_work::ImageryWork;
use super::cache_source::cache_source;

/// How long a job may be out before it is noted as slow.
pub(super) const SLOW_AFTER: Duration = Duration::from_millis(1500);

/// The most slow sources kept in memory; the oldest note goes first.
const SLOW_KEPT: usize = 64;

/// A source noted as slow, and how long its job was out when last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct SlowSource {
    pub(in crate::app::state) source: u64,
    pub(in crate::app::state) out_for: Duration,
}

/// What is watched of a job while a lane holds it.
pub(super) struct SlowWatch {
    handed: Instant,
    /// Already noted as slow.
    slow: bool,
    /// The source's hash, when the pack keeps its kind.
    source: Option<u64>,
    /// What the icon trace names its source by, while the trace runs.
    traced_source: Option<String>,
}

impl SlowWatch {
    /// The watch on `work`, handed to a lane at `handed`.
    pub(super) fn new(work: &ImageryWork, handed: Instant) -> SlowWatch {
        let source = cache_source(work).map(|source| source.hash);
        SlowWatch { handed, slow: false, source, traced_source: icon_trace::traced_source(work) }
    }
}

/// The slow sources seen, the latest last.
#[derive(Default)]
pub(super) struct SlowSources {
    notes: Vec<SlowSource>,
}

impl SlowSources {
    /// Note the job `watch` follows, which `lane` holds, as slow once it
    /// has been out `SLOW_AFTER` at `now`: the first time in the trace and
    /// the notes, then by how long it has been out since.
    pub(super) fn note_if_slow(&mut self, lane: &str, watch: &mut SlowWatch, now: Instant) {
        let out_for = now.saturating_duration_since(watch.handed);
        if out_for < SLOW_AFTER {
            return;
        }
        if std::mem::replace(&mut watch.slow, true) {
            if let Some(source) = watch.source
                && let Some(noted) = self.notes.iter_mut().rev().find(|noted| noted.source == source)
            {
                noted.out_for = out_for;
            }
            return;
        }
        icon_trace::slow(lane, out_for, watch.traced_source.as_deref());
        let Some(source) = watch.source else {
            return;
        };
        self.notes.retain(|noted| noted.source != source);
        if self.notes.len() >= SLOW_KEPT {
            self.notes.remove(0);
        }
        self.notes.push(SlowSource { source, out_for });
    }

    /// The slow sources, the latest last.
    pub(super) fn notes(&self) -> &[SlowSource] {
        &self.notes
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SLOW_AFTER, SLOW_KEPT, SlowSource, SlowSources, SlowWatch};
    use crate::app::state::imagery::cache_source::cache_source;
    use crate::app::state::imagery_work::ImageryWork;
    use crate::platform::{IconPass, IconSource};
    use std::time::{Duration, Instant};

    fn path(path: &str, pixels: u32) -> ImageryWork {
        ImageryWork::Icon { source: IconSource::Path(path.into()), pixels, pass: IconPass::Cached, link_target: None }
    }

    fn source_of(work: &ImageryWork) -> u64 {
        cache_source(work).expect("a path is kept").hash
    }

    #[test]
    fn a_source_out_past_the_limit_is_noted_once_and_then_by_how_long_it_was_out() {
        assert_eq!(SLOW_AFTER, Duration::from_millis(1500));
        let (handed, work) = (Instant::now(), path(r"C:\slow.exe", 24));
        let source = source_of(&work);
        let mut slow = SlowSources::default();
        let mut held = SlowWatch::new(&work, handed);
        slow.note_if_slow("imagery", &mut held, handed + Duration::from_millis(1499));
        assert!(slow.notes().is_empty() && !held.slow, "not yet slow");
        slow.note_if_slow("imagery", &mut held, handed + SLOW_AFTER);
        assert_eq!(slow.notes(), [SlowSource { source, out_for: SLOW_AFTER }]);
        slow.note_if_slow("imagery", &mut held, handed + Duration::from_secs(15));
        assert_eq!(slow.notes(), [SlowSource { source, out_for: Duration::from_secs(15) }], "one note, kept up to date");
        let mut larger = SlowWatch::new(&path(r"C:\slow.exe", 48), handed);
        slow.note_if_slow("imagery-2", &mut larger, handed + Duration::from_secs(2));
        assert_eq!(slow.notes(), [SlowSource { source, out_for: Duration::from_secs(2) }], "the same source at another size");
    }

    #[test]
    fn the_notes_keep_the_latest_up_to_their_cap_and_a_job_with_no_kept_source_is_not_noted() {
        let handed = Instant::now();
        let mut slow = SlowSources::default();
        for index in 0..SLOW_KEPT + 3 {
            slow.note_if_slow("imagery", &mut SlowWatch::new(&path(&format!(r"C:\{index}.exe"), 24), handed), handed + SLOW_AFTER);
        }
        assert_eq!(slow.notes().len(), SLOW_KEPT);
        assert_eq!(slow.notes().first().map(|noted| noted.source), Some(source_of(&path(r"C:\3.exe", 24))), "the oldest went first");
        let mut slow = SlowSources::default();
        let mut picture = SlowWatch::new(&ImageryWork::AccountPicture { size: (1, 1) }, handed);
        slow.note_if_slow("imagery", &mut picture, handed + SLOW_AFTER);
        assert!(slow.notes().is_empty() && picture.slow, "said in the trace only");
    }
}
