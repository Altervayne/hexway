//! The icon trace's lines for the icon pack: its index read as the cache
//! worker starts, each save, each lookup's answer, each image stored, and
//! what each recheck found or which job went to the recheck lane. A
//! hit or a dropped answer ends its job's wait, so its ask is let go here;
//! a miss or a lookup the pack kept waiting too long keeps it, and the
//! shell lane's line then counts the whole wait.
//! Nothing is noted while the trace is off.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::imagery_work::ImageryJob;
use super::line::{Kind, describe, source_id};
use super::tally::{Count, count};
use super::{RECORDER, locked};
use crate::config::{PackNotSaved, PackSaved};

/// How the pack answered a lookup, as the UI thread took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum PackAnswer {
    Hit,
    Miss,
    /// Dropped: the device already held a fresher image.
    Stale,
    /// Not answered in time: the job went to the shell lanes.
    Late,
}

impl PackAnswer {
    fn token(self) -> &'static str {
        match self {
            PackAnswer::Hit => "hit",
            PackAnswer::Miss => "miss",
            PackAnswer::Stale => "stale",
            PackAnswer::Late => "late",
        }
    }
}

/// Push the line `words` makes of the time since the process started.
fn push(words: impl FnOnce() -> String) {
    if let Some(recorder) = RECORDER.get() {
        let line = pack_line(recorder.at_ms(), &words());
        locked(&recorder.inner).lines.push(line);
    }
}

/// The index was read: `entries` kept, or none when the pack was `set_aside`
/// for a changed Windows build or theme, in `took`.
pub(in crate::app::state) fn loaded(entries: usize, set_aside: bool, took: Duration) {
    push(|| format!("load entries={entries} set-aside={} took={}ms", if set_aside { "yes" } else { "no" }, took.as_millis()));
}

/// The apps' theme changed since the pack was read: it is neither read nor
/// written again this session.
pub(in crate::app::state) fn theme_changed() {
    push(|| "set-aside=theme".to_owned());
}

/// A save ended with `result`, in `took`.
pub(in crate::app::state) fn saved(result: &Result<PackSaved, PackNotSaved>, took: Duration) {
    push(|| save_words(result, took.as_millis() as u64));
}

/// The pack's `answer` to `job`'s lookup was taken.
pub(in crate::app::state) fn answered(job: &ImageryJob, answer: PackAnswer) {
    let Some(recorder) = RECORDER.get() else {
        return;
    };
    let described = describe(&job.work);
    let source = described.source.as_ref().map_or_else(|| "-".to_owned(), source_id);
    let at_ms = recorder.at_ms();
    let mut inner = locked(&recorder.inner);
    let stamps = &mut inner.stamps;
    let stamp = match answer {
        PackAnswer::Miss | PackAnswer::Late => stamps.get(&job.key).map(|stamp| (stamp.at, stamp.kind)),
        PackAnswer::Hit | PackAnswer::Stale => stamps.remove(&job.key).map(|stamp| (stamp.at, stamp.kind)),
    };
    let wait_ms = stamp.map(|(at, _)| Instant::now().saturating_duration_since(at).as_millis() as u64);
    let kind = stamp.map_or(described.kind, |(_, kind)| kind);
    let line = pack_line(at_ms, &answer_words(answer, kind, wait_ms, &source, described.pixels));
    inner.lines.push(line);
    match answer {
        PackAnswer::Hit => inner.tally.add(Count::Hit),
        PackAnswer::Miss => inner.tally.add(Count::Miss),
        PackAnswer::Late => inner.tally.add(Count::Late),
        PackAnswer::Stale => {}
    }
}

/// `job`'s image was handed to the pack to keep.
pub(in crate::app::state) fn stored(job: &ImageryJob) {
    count(Count::Stored);
    push(|| {
        let described = describe(&job.work);
        let source = described.source.as_ref().map_or_else(|| "-".to_owned(), source_id);
        format!("store src={source} px={}", described.pixels)
    });
}

/// What became of a recheck, or of a job sent to the recheck lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum RecheckNote {
    /// The stamp is as kept: nothing was read again.
    Same,
    /// The icon was read again in full: its stamp changed, or not.
    Full { stamp_changed: bool },
    /// The same pixels: only the pack's stamp changed.
    Restamp,
    /// Other pixels: they replace the icon in place.
    Replaced,
    /// The source gave no icon: the pack keeps its own.
    Unread,
    /// A shell answer came since: the recheck's answer is dropped.
    Stale,
    /// A slow source's job, sent to the recheck lane.
    SlowRouted,
    /// The stamp could not be read: the pack keeps its own until next run.
    Unstamped,
}

impl RecheckNote {
    fn token(self) -> &'static str {
        match self {
            RecheckNote::Same => "same",
            RecheckNote::Full { stamp_changed: true } => "full why=stamp",
            RecheckNote::Full { stamp_changed: false } => "full why=week",
            RecheckNote::Restamp => "restamp",
            RecheckNote::Replaced => "replaced",
            RecheckNote::Unread => "unread",
            RecheckNote::Stale => "stale",
            RecheckNote::SlowRouted => "slow-routed",
            RecheckNote::Unstamped => "unstamped",
        }
    }
}

/// `note` of `job`'s recheck, or of `job` sent to the recheck lane.
pub(in crate::app::state) fn recheck(job: &ImageryJob, note: RecheckNote) {
    if let Some(recorder) = RECORDER.get() {
        let described = describe(&job.work);
        let source = described.source.as_ref().map_or_else(|| "-".to_owned(), source_id);
        let line = recheck_line(recorder.at_ms(), note, &source, described.pixels);
        let mut inner = locked(&recorder.inner);
        inner.lines.push(line);
        match note {
            RecheckNote::Same => inner.tally.add(Count::Same),
            RecheckNote::Replaced => inner.tally.add(Count::Replaced),
            _ => {}
        }
    }
}

/// One of the pack's lines: `at_ms` since the process started, then `words`.
pub(super) fn pack_line(at_ms: u64, words: &str) -> String {
    format!("{at_ms}ms cache {words}")
}

/// A recheck's line: `at_ms` since the process started, the note, the
/// source's id and the box.
pub(super) fn recheck_line(at_ms: u64, note: RecheckNote, source: &str, pixels: u32) -> String {
    format!("{at_ms}ms recheck {} src={source} px={pixels}", note.token())
}

/// The words of an answer: who asked, how long it waited since it was
/// asked, the source's id and the box.
pub(super) fn answer_words(answer: PackAnswer, kind: Kind, wait_ms: Option<u64>, source: &str, pixels: u32) -> String {
    let wait = wait_ms.map_or_else(|| "-".to_owned(), |wait| format!("{wait}ms"));
    format!("{} kind={} wait={wait} src={source} px={pixels}", answer.token(), kind.token())
}

/// The words of a save that ended with `result`, in `took_ms`.
pub(super) fn save_words(result: &Result<PackSaved, PackNotSaved>, took_ms: u64) -> String {
    match result {
        Ok(saved) => format!("save=done kept={} dropped={} took={took_ms}ms", saved.kept, saved.dropped),
        Err(PackNotSaved::Refused(error)) => {
            let code = error.raw_os_error().map_or_else(|| "-".to_owned(), |code| code.to_string());
            format!("save=refused os-error={code} took={took_ms}ms")
        }
        Err(PackNotSaved::Unwritten(_)) => format!("save=failed took={took_ms}ms"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::tally::{Count, count, summarize};
    use super::{ImageryJob, Kind, PackAnswer, RecheckNote, answer_words, answered, pack_line, push, recheck, recheck_line, save_words, stored};
    use crate::app::state::imagery_work::ImageryWork;
    use crate::config::{PackNotSaved, PackSaved};
    use crate::platform::{IconPass, IconSource};

    #[test]
    fn a_trace_that_is_off_formats_nothing_counts_nothing_and_writes_nothing() {
        let source = IconSource::App("Contoso.App".to_owned());
        let job = ImageryJob { key: 7, work: ImageryWork::Icon { source, pixels: 24, pass: IconPass::Cached, link_target: None } };
        push(|| unreachable!("a line is formatted only while the trace runs"));
        answered(&job, PackAnswer::Hit);
        stored(&job);
        recheck(&job, RecheckNote::Same);
        count(Count::Hit);
        summarize();
        assert!(!super::super::is_on(), "no recorder, so no file was ever begun");
    }

    #[test]
    fn a_recheck_says_what_it_found_by_a_token_and_the_source_s_id_only() {
        assert_eq!(recheck_line(15_204, RecheckNote::Same, "9f3a01c2", 24), "15204ms recheck same src=9f3a01c2 px=24");
        let full = recheck_line(9, RecheckNote::Full { stamp_changed: true }, "a", 48);
        assert_eq!(full, "9ms recheck full why=stamp src=a px=48");
        let week = recheck_line(9, RecheckNote::Full { stamp_changed: false }, "a", 48);
        assert_eq!(week, "9ms recheck full why=week src=a px=48");
        let tokens = [RecheckNote::Restamp, RecheckNote::Replaced, RecheckNote::Unread, RecheckNote::Stale, RecheckNote::SlowRouted, RecheckNote::Unstamped];
        let words: Vec<String> = tokens.iter().map(|note| recheck_line(1, *note, "-", 16)).collect();
        let expected = ["restamp", "replaced", "unread", "stale", "slow-routed", "unstamped"].map(|token| format!("1ms recheck {token} src=- px=16"));
        assert_eq!(words, expected);
    }

    #[test]
    fn an_answer_says_who_asked_how_long_it_waited_and_the_source_s_id_only() {
        let hit = pack_line(812, &answer_words(PackAnswer::Hit, Kind::Bar, Some(14), "9f3a01c2", 24));
        assert_eq!(hit, "812ms cache hit kind=bar wait=14ms src=9f3a01c2 px=24");
        let miss = answer_words(PackAnswer::Miss, Kind::StartTile, None, "-", 48);
        assert_eq!(miss, "miss kind=start-tile wait=- src=- px=48");
        assert!(answer_words(PackAnswer::Stale, Kind::Other, Some(3), "a", 16).starts_with("stale kind=other"));
    }

    #[test]
    fn a_save_says_what_it_kept_or_why_the_old_file_stands() {
        assert_eq!(save_words(&Ok(PackSaved { kept: 120, dropped: 4 }), 31), "save=done kept=120 dropped=4 took=31ms");
        let refused = Err(PackNotSaved::Refused(std::io::Error::other("held")));
        assert_eq!(save_words(&refused, 2), "save=refused os-error=- took=2ms");
        let held = Err(PackNotSaved::Refused(std::io::Error::from_raw_os_error(32)));
        assert_eq!(save_words(&held, 2), "save=refused os-error=32 took=2ms", "another program holds the pack");
        let failed = Err(PackNotSaved::Unwritten(std::io::Error::other("full")));
        assert_eq!(save_words(&failed, 2), "save=failed took=2ms");
    }
}
