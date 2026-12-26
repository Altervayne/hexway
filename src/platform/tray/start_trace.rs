//! The start trace, on only while `HEXWAY_TRACE_SHELL=1`: one stderr line for
//! each step from the process's creation to the tray take, with the
//! milliseconds since the operating system created the process (the loader and
//! any scan before `main` included), so a sign-in reads against any other
//! process's start time. The same steps are timed without the trace, for the
//! line a slow start leaves (`start_steps`). These lines sit outside the
//! limiter, about four dozen in all, and keep their order with the other
//! trace lines. While Hexway holds the taskbar, each way the hold fails adds
//! one on the same clock: a refused take, a settle, a give-back with the
//! hold's counts, a sustained fight, a re-hide after Explorer restarts, a
//! taskbar window shown with no show event heard, and the tray demoted, which
//! alone goes through the limiter since it can come again and again. The `process`
//! line also says whether Explorer's taskbar window exists, how long before
//! this process Explorer started, the window its tray names as
//! `TaskbandHWND`, and whether the launch came from sign-in.

// -- Std Imports --
use std::io::Write;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;

// -- Crate Imports --
use super::shell_trace::{shell_trace_enabled, trace_state, write_admitted};
use super::shell_trays::ExplorerTray;
use super::start_steps::note_start_step;
use super::taskband_forward::explorer_taskband;
use crate::platform::foreign::{class_of, process_start, window_process};
use crate::platform::own_process;

/// 100 ns ticks in a millisecond.
const TICKS_PER_MS: u64 = 10_000;
/// A `FILETIME` counts from 1601; this many ticks lie between that and the
/// Unix epoch.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

/// This process's creation time in 100 ns ticks since 1601, read once; zero
/// when it cannot be read.
pub(super) fn own_start() -> u64 {
    static CREATED: OnceLock<u64> = OnceLock::new();
    *CREATED.get_or_init(|| own_process().1)
}

/// Trace one step of the start: `name`, the time since the process was
/// created, and `detail` (asked only while the trace is on, and empty for
/// none). A detail never carries a title or a path. The step is timed too,
/// traced or not, while this thread times a start; its name is fixed text, so
/// what tells two steps of one name apart goes in the detail.
pub(crate) fn trace_start(name: &'static str, detail: impl FnOnce() -> String) {
    note_start_step(name);
    if !shell_trace_enabled() {
        return;
    }
    let line = start_line(name, elapsed_ms(), &detail());
    // Held across the write, so lines from both threads keep their order.
    let Some(_order) = trace_state() else {
        return;
    };
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

/// Trace one step as `trace_start` does, but through the shell limiter: a
/// step that can come again and again while Hexway holds the taskbar.
pub(super) fn trace_start_limited(name: &str, detail: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    let elapsed = elapsed_ms();
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || start_line(name, elapsed, &detail()));
    }
}

/// The milliseconds since this process was created, `None` when its
/// creation time is unknown.
fn elapsed_ms() -> Option<u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let created = own_start();
    (created != 0).then(|| ms_since(created, now))
}

/// The `process` line's detail: Explorer's taskbar as this process starts,
/// then the sign-in mark when `sign_in`.
pub(crate) fn process_at_start(sign_in: bool) -> String {
    launch_detail(explorer_at_start(), sign_in)
}

/// `explorer`, marked when the launch came from sign-in.
fn launch_detail(explorer: String, sign_in: bool) -> String {
    if sign_in { format!("{explorer} (--sign-in)") } else { explorer }
}

/// What Explorer's taskbar looks like as this process starts.
fn explorer_at_start() -> String {
    let Some(tray) = ExplorerTray::default().find() else {
        return explorer_detail(None);
    };
    let started_before_ms = window_process(tray).and_then(|id| offset_ms(process_start(id), own_start()));
    let taskband = explorer_taskband(tray).map(|bits| (bits, class_of(HWND(bits as *mut core::ffi::c_void))));
    explorer_detail(Some(&ExplorerSeen { started_before_ms, taskband }))
}

/// Whole milliseconds from the process creation time `created_ticks` (100 ns
/// ticks since 1601) to `now_unix_ms`; zero when the clock reads earlier.
fn ms_since(created_ticks: u64, now_unix_ms: u64) -> u64 {
    let created_unix_ms = created_ticks.saturating_sub(UNIX_EPOCH_TICKS) / TICKS_PER_MS;
    now_unix_ms.saturating_sub(created_unix_ms)
}

/// Whole milliseconds from the time `from_ticks` to `to_ticks` (both 100 ns
/// ticks since 1601), negative when `to_ticks` is the earlier; `None` when
/// either is unknown (zero).
pub(super) fn offset_ms(from_ticks: u64, to_ticks: u64) -> Option<i64> {
    if from_ticks == 0 || to_ticks == 0 {
        return None;
    }
    let ticks = i128::from(to_ticks) - i128::from(from_ticks);
    i64::try_from(ticks / i128::from(TICKS_PER_MS)).ok()
}

/// The line for the step `name`, `elapsed_ms` after the process was created
/// (`None` when its creation time is unknown), then `detail` when it has any.
fn start_line(name: &str, elapsed_ms: Option<u64>, detail: &str) -> String {
    let elapsed = elapsed_ms.map_or_else(|| "unknown".to_owned(), |ms| ms.to_string());
    let mut line = format!("hexway: trace: start: {name}: {elapsed} ms after process start");
    if !detail.is_empty() {
        line.push(' ');
        line.push_str(detail);
    }
    line
}

/// Explorer's taskbar window, as far as it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ExplorerSeen {
    /// How long before this process Explorer's process started, in ms.
    started_before_ms: Option<i64>,
    /// The window the tray names as `TaskbandHWND` in its own process, and
    /// that window's class.
    taskband: Option<(isize, String)>,
}

/// The `process` line's detail: `seen` is `None` when Explorer has no
/// taskbar window.
fn explorer_detail(seen: Option<&ExplorerSeen>) -> String {
    let Some(seen) = seen else {
        return "(explorer taskbar window: no)".to_owned();
    };
    let started = seen
        .started_before_ms
        .map_or_else(|| "explorer.exe start unknown".to_owned(), |ms| format!("explorer.exe started {ms} ms before this process"));
    let taskband = match &seen.taskband {
        Some((bits, class)) => format!("TaskbandHWND 0x{:X} class \"{class}\"", *bits as usize),
        None => "TaskbandHWND none in explorer's process".to_owned(),
    };
    format!("(explorer taskbar window: yes, {started}, {taskband})")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ExplorerSeen, TICKS_PER_MS, UNIX_EPOCH_TICKS, explorer_detail, launch_detail, ms_since, offset_ms, start_line,
        trace_start,
    };

    #[test]
    fn a_start_line_names_the_step_the_time_and_then_its_detail() {
        assert_eq!(
            start_line("host window", Some(412), ""),
            "hexway: trace: start: host window: 412 ms after process start"
        );
        assert_eq!(
            start_line("monitors", Some(0), "(2 monitors)"),
            "hexway: trace: start: monitors: 0 ms after process start (2 monitors)"
        );
        assert_eq!(
            start_line("bar appbar", None, "(\\\\.\\DISPLAY1)"),
            "hexway: trace: start: bar appbar: unknown ms after process start (\\\\.\\DISPLAY1)"
        );
    }

    #[test]
    fn the_time_since_creation_saturates_to_zero_when_the_clock_reads_earlier() {
        let created = UNIX_EPOCH_TICKS + 5_000 * TICKS_PER_MS;
        assert_eq!(ms_since(created, 5_000), 0);
        assert_eq!(ms_since(created, 8_250), 3_250);
        assert_eq!(ms_since(created, 4_000), 0);
        // A creation time before 1970 counts from the epoch.
        assert_eq!(ms_since(UNIX_EPOCH_TICKS - 1, 70), 70);
    }

    #[test]
    fn the_filetime_epoch_constant_is_the_gap_between_1601_and_1970() {
        assert_eq!(UNIX_EPOCH_TICKS, 11_644_473_600 * 10_000_000);
        // 2001-09-09 01:46:40 UTC is 1_000_000_000 s after the Unix epoch.
        let created = 126_444_736_000_000_000 + 2_500 * TICKS_PER_MS;
        assert_eq!(ms_since(created, 1_000_000_007_500), 5_000);
    }

    #[test]
    fn an_offset_is_negative_when_the_other_started_first_and_unknown_when_a_time_is_zero() {
        let own = UNIX_EPOCH_TICKS + 60_000 * TICKS_PER_MS;
        assert_eq!(offset_ms(own, own - 4_200 * TICKS_PER_MS), Some(-4_200));
        assert_eq!(offset_ms(own, own + 120 * TICKS_PER_MS), Some(120));
        assert_eq!(offset_ms(own, own + 9_999), Some(0));
        assert_eq!((offset_ms(0, own), offset_ms(own, 0)), (None, None));
    }

    #[test]
    fn the_process_detail_says_the_taskbar_window_when_explorer_has_one() {
        assert_eq!(explorer_detail(None), "(explorer taskbar window: no)");
        let seen = ExplorerSeen { started_before_ms: Some(8_120), taskband: Some((0x1A2B, "MSTaskSwWClass".to_owned())) };
        assert_eq!(
            explorer_detail(Some(&seen)),
            concat!(
                "(explorer taskbar window: yes, explorer.exe started 8120 ms before this process, ",
                "TaskbandHWND 0x1A2B class \"MSTaskSwWClass\")"
            )
        );
        let unread = ExplorerSeen { started_before_ms: None, taskband: None };
        assert_eq!(
            explorer_detail(Some(&unread)),
            "(explorer taskbar window: yes, explorer.exe start unknown, TaskbandHWND none in explorer's process)"
        );
    }

    #[test]
    fn the_process_detail_marks_a_launch_from_sign_in_only() {
        let explorer = || "(explorer taskbar window: no)".to_owned();
        assert_eq!(launch_detail(explorer(), true), "(explorer taskbar window: no) (--sign-in)");
        assert_eq!(launch_detail(explorer(), false), "(explorer taskbar window: no)");
    }

    #[test]
    fn a_trace_that_is_off_never_asks_for_its_detail() {
        if super::shell_trace_enabled() {
            return;
        }
        trace_start("anything", || panic!("the detail was asked for"));
    }
}
