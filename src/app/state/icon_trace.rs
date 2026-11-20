//! The icon trace: a file that says, for one run of Hexway, how long each
//! icon job waited and ran, on which lane, who asked for it, which pass it
//! was, and how it ended, with a line at each milestone of the start and for
//! each job out long enough to be slow. It is off unless the person switches
//! it on (`log_file`), and changes nothing of how icons load: each imagery
//! worker's `serve` is wrapped, never altered. A worker pushes each line to
//! a buffer under a short lock; the UI thread writes the buffer to the file
//! after each batch of answers, at each milestone and at quit, so a line
//! never holds the worker up on the disk. A source is named by a short hash
//! and its drive kind, never by a path or a name (`line`).

// Submodules.
pub(super) mod cache_lines;
mod line;
mod log_file;
pub(super) mod tally;
#[cfg(test)]
mod trace_tests;

// -- Std Imports --
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::imagery_work::{ImageryJob, ImageryOutcome};
use crate::app::{LaunchMode, launch_mode};
use crate::platform::{current_local_time, milliseconds_since_boot, own_process};
use line::{JobLine, describe, header_line, job_line, milestone_line, pass_token, process_age_ms, result_token, slow_line, source_facts};
pub(super) use line::{Kind, traced_source};

/// A moment of the start the trace marks once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Milestone {
    FirstFrame,
    BarIconsSettled,
    StartFirstPageSettled,
    AppsListLanded,
    Quit,
}

const MILESTONES: usize = 5;

impl Milestone {
    fn name(self) -> &'static str {
        match self {
            Milestone::FirstFrame => "first-frame",
            Milestone::BarIconsSettled => "bar-icons-settled",
            Milestone::StartFirstPageSettled => "start-first-page-settled",
            Milestone::AppsListLanded => "apps-list-landed",
            Milestone::Quit => "quit",
        }
    }
}

/// The trace of this run; set once when it is on.
static RECORDER: OnceLock<Recorder> = OnceLock::new();

/// A job's ask, noted on the UI thread when it was handed to the worker.
struct Stamp {
    at: Instant,
    kind: Kind,
    /// Asked for under an app's own key after the installed apps landed.
    rekey: bool,
    /// The jobs waiting when it was asked for.
    depth: usize,
}

#[derive(Default)]
struct Inner {
    stamps: HashMap<u64, Stamp>,
    lines: Vec<String>,
    done: [bool; MILESTONES],
    tally: tally::Tally,
}

/// The file's side: what it holds and whether it is still taking lines.
struct Sink {
    path: PathBuf,
    written: u64,
    full: bool,
    failed: bool,
}

struct Recorder {
    begun: Instant,
    /// How old the process was when the trace began.
    age_at_begin: u64,
    inner: Mutex<Inner>,
    sink: Mutex<Sink>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Recorder {
    /// Milliseconds since the operating system created the process.
    fn at_ms(&self) -> u64 {
        self.age_at_begin + self.begun.elapsed().as_millis() as u64
    }

    /// Write the buffered lines to the file, unless it is full.
    fn flush(&self) {
        let lines = std::mem::take(&mut locked(&self.inner).lines);
        if lines.is_empty() {
            return;
        }
        let mut sink = locked(&self.sink);
        if sink.full {
            return;
        }
        let (text, full) = log_file::fit_to_cap(&lines, sink.written, log_file::LOG_CAP);
        sink.full = full;
        match log_file::append(&sink.path, &text) {
            Ok(()) => sink.written += text.len() as u64,
            Err(error) => {
                if !std::mem::replace(&mut sink.failed, true) {
                    eprintln!("hexway: the icon trace could not be written: {error}");
                }
            }
        }
    }

    /// Say one finished job, which `lane` served.
    fn note_served(&self, lane: &'static str, outcome: &ImageryOutcome, stamp: Option<Stamp>, started: Instant) {
        let (at_ms, call_ms) = (self.at_ms(), started.elapsed().as_millis() as u64);
        let described = describe(&outcome.job.work);
        let (source, drive) = described.source.as_ref().map_or_else(|| ("-".to_owned(), "unknown"), source_facts);
        let line = job_line(&JobLine {
            at_ms,
            lane,
            wait_ms: stamp.as_ref().map(|stamp| started.saturating_duration_since(stamp.at).as_millis() as u64),
            call_ms,
            kind: stamp.as_ref().map_or(described.kind, |stamp| stamp.kind),
            pass: pass_token(described.pass, stamp.as_ref().is_some_and(|stamp| stamp.rekey)),
            result: result_token(&outcome.result),
            drive,
            source,
            pixels: described.pixels,
            depth: stamp.map(|stamp| stamp.depth),
        });
        locked(&self.inner).lines.push(line);
    }
}

/// Start the trace when it is switched on: the log starts over with its
/// first line. Called once, before the first frame.
pub(in crate::app) fn begin() {
    let Some(folder) = log_file::trace_folder() else {
        return;
    };
    let variable = std::env::var(log_file::SWITCH_VARIABLE).ok();
    if !log_file::is_on(variable.as_deref(), log_file::switch_file_present(&folder)) {
        return;
    }
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let age = process_age_ms(own_process().1, now_ms);
    let local = current_local_time();
    let started = [local.year.into(), local.month.into(), local.day.into(), local.hour.into(), local.minute.into(), local.second.into()];
    let sign_in = launch_mode(std::env::args_os()) == LaunchMode::SignIn;
    let first = header_line(env!("CARGO_PKG_VERSION"), started, sign_in, milliseconds_since_boot(), age);
    match log_file::start_over(&folder, &first) {
        Ok(written) => {
            let sink = Sink { path: folder.join(log_file::LOG_FILE), written, full: false, failed: false };
            let recorder = Recorder { begun: Instant::now(), age_at_begin: age, inner: Mutex::default(), sink: Mutex::new(sink) };
            let _ = RECORDER.set(recorder);
        }
        Err(error) => eprintln!("hexway: the icon trace could not start: {error}"),
    }
}

/// Whether the trace runs.
pub(in crate::app) fn is_on() -> bool {
    RECORDER.get().is_some()
}

/// Note that a job for `key` is handed to the worker now, for `kind`;
/// `app_key` when it asks for an installed app by its own key.
pub(super) fn stamp(key: u64, kind: Kind, app_key: bool) {
    let Some(recorder) = RECORDER.get() else {
        return;
    };
    let mut inner = locked(&recorder.inner);
    let rekey = kind == Kind::Bar && app_key && inner.done[Milestone::AppsListLanded as usize];
    let depth = inner.stamps.len();
    inner.stamps.insert(key, Stamp { at: Instant::now(), kind, rekey, depth });
}

/// Whether `milestone` is still to be marked, while the trace runs.
pub(in crate::app) fn wants(milestone: Milestone) -> bool {
    RECORDER.get().is_some_and(|recorder| !locked(&recorder.inner).done[milestone as usize])
}

/// Mark `milestone` once, with the jobs still waiting, and write the buffer.
pub(in crate::app) fn milestone(milestone: Milestone) {
    let Some(recorder) = RECORDER.get() else {
        return;
    };
    {
        let mut inner = locked(&recorder.inner);
        if std::mem::replace(&mut inner.done[milestone as usize], true) {
            return;
        }
        let line = milestone_line(recorder.at_ms(), milestone.name(), inner.stamps.len());
        inner.lines.push(line);
        let summary = (milestone == Milestone::Quit).then(|| inner.tally.line_once(recorder.at_ms())).flatten();
        inner.lines.extend(summary);
    }
    recorder.flush();
}

/// Write the buffered lines now.
pub(super) fn flush() {
    if let Some(recorder) = RECORDER.get() {
        recorder.flush();
    }
}

/// Note that the job `lane` holds has been out `out_for`, which counts as
/// slow; `source` is its source's id, when known.
pub(super) fn slow(lane: &str, out_for: Duration, source: Option<&str>) {
    if let Some(recorder) = RECORDER.get() {
        let line = slow_line(recorder.at_ms(), lane, out_for.as_millis() as u64, source.unwrap_or("-"));
        let mut inner = locked(&recorder.inner);
        inner.lines.push(line);
        inner.tally.add(tally::Count::Slow);
    }
}

/// `serve` on the worker `lane`, timed and told to the trace when it runs;
/// its answers are exactly `serve`'s.
pub(super) fn traced<Serve>(lane: &'static str, mut serve: Serve) -> impl FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static
where
    Serve: FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static,
{
    move |job, stop| {
        let Some(recorder) = RECORDER.get() else {
            return serve(job, stop);
        };
        let started = Instant::now();
        let stamp = locked(&recorder.inner).stamps.remove(&job.key);
        let outcome = serve(job, stop);
        recorder.note_served(lane, &outcome, stamp, started);
        outcome
    }
}
