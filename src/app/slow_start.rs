//! The line a slow start of Hexway leaves in `shell-bands.log`: its three
//! longest steps, by name and length, once the message loop has answered its
//! first message. A start with no long step leaves nothing and touches no
//! file. The line holds step names and times only.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::takeover::{BandsLog, LOG_FILE_NAME, unix_now};
use crate::config::default_restore_path;
use crate::platform::{StartSteps, end_start_timing, look_at_explorer};

/// A start is slow once the time between two of its steps reaches this.
const SLOW_STEP: Duration = Duration::from_secs(2);

/// The start is over: say which of its steps took the time when it was slow.
/// Nothing when this thread timed no start, as in a module's own program.
pub(in crate::app) fn say_slow_start() {
    let Some(steps) = end_start_timing().filter(is_slow) else {
        return;
    };
    let explorer_age = look_at_explorer().and_then(|look| look.age);
    let path = default_restore_path().map(|record| record.with_file_name(LOG_FILE_NAME));
    BandsLog::default().write(path.as_deref(), &[slow_start_line(&steps, explorer_age, unix_now())]);
}

/// Whether the longest gap between two of `steps` is a slow one.
fn is_slow(steps: &StartSteps) -> bool {
    steps.longest[0].is_some_and(|gap| gap.length >= SLOW_STEP)
}

/// The line for the slow start `steps`, `explorer_age` being how long ago
/// Explorer started, at `at`, in seconds since 1970 UTC.
fn slow_start_line(steps: &StartSteps, explorer_age: Option<Duration>, at: i64) -> String {
    let gaps: Vec<String> = steps
        .longest
        .iter()
        .flatten()
        .map(|gap| format!("{} from \"{}\" to \"{}\"", seconds(gap.length), gap.from, gap.to))
        .collect();
    let explorer = explorer_age.map_or_else(|| "none".to_owned(), |age| format!("{}s", age.as_secs()));
    format!(
        "hexway: slow start: {} in all, the longest: {} (explorer_age={explorer}) (unix time {at})",
        seconds(steps.total),
        gaps.join(", ")
    )
}

/// `length` in seconds, to a tenth, never rounded up.
fn seconds(length: Duration) -> String {
    let tenths = length.as_millis() / 100;
    format!("{}.{} s", tenths / 10, tenths % 10)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_slow, seconds, slow_start_line};
    use crate::platform::StartSteps;
    use std::time::Duration;

    fn steps(noted: &[(&'static str, u64)]) -> StartSteps {
        let mut steps = StartSteps::default();
        for &(name, at) in noted {
            steps.note(name, Duration::from_millis(at));
        }
        steps
    }

    #[test]
    fn a_start_is_slow_from_one_gap_of_two_seconds_and_never_from_many_short_ones() {
        assert!(!is_slow(&steps(&[])));
        assert!(!is_slow(&steps(&[("a", 9_000)])));
        assert!(!is_slow(&steps(&[("a", 0), ("b", 1_999), ("c", 3_998), ("d", 5_997)])));
        assert!(is_slow(&steps(&[("a", 0), ("b", 100), ("c", 2_100), ("d", 2_200)])));
    }

    #[test]
    fn the_line_names_the_three_longest_with_their_lengths() {
        let slow = steps(&[
            ("tray first checked", 1_000),
            ("old probe icon deleted", 5_650),
            ("probe icon added", 10_250),
            ("probe place read", 10_260),
            ("windows read", 12_060),
        ]);
        assert_eq!(
            slow_start_line(&slow, Some(Duration::from_millis(31_900)), 1_798_312_002),
            concat!(
                "hexway: slow start: 11.0 s in all, the longest: ",
                "4.6 s from \"tray first checked\" to \"old probe icon deleted\", ",
                "4.6 s from \"old probe icon deleted\" to \"probe icon added\", ",
                "1.8 s from \"probe place read\" to \"windows read\" ",
                "(explorer_age=31s) (unix time 1798312002)"
            )
        );
    }

    #[test]
    fn a_line_with_one_gap_names_it_alone() {
        let slow = steps(&[("message loop", 0), ("first message taken", 2_000)]);
        assert_eq!(
            slow_start_line(&slow, None, 5),
            "hexway: slow start: 2.0 s in all, the longest: 2.0 s from \"message loop\" to \"first message taken\" \
             (explorer_age=none) (unix time 5)"
        );
    }

    #[test]
    fn a_length_is_cut_to_a_tenth() {
        assert_eq!(seconds(Duration::from_millis(1_999)), "1.9 s");
        assert_eq!(seconds(Duration::from_millis(62_050)), "62.0 s");
    }

    #[test]
    fn the_start_is_timed_from_its_first_step_to_the_first_message_answered() {
        let run = include_str!("../lib.rs");
        let at = |text: &str| run.find(text).unwrap_or_else(|| panic!("{text} is gone from lib.rs"));
        assert!(at("pub fn run_hexway(") < at("begin_start_timing();") && at("begin_start_timing();") < at("trace_start(\"process\""));
        assert_eq!(run.matches("begin_start_timing();").count(), 1, "a module's own program times nothing");
        let handler = include_str!("state/event_handler.rs");
        assert!(handler.contains("fn on_first_message_answered(&mut self) {\n        say_slow_start();"));
        let main_loop = include_str!("../platform/message_loop.rs");
        let dispatched = main_loop.find("DispatchMessageW(&message);").expect("the loop dispatches");
        let answered = main_loop.find("with_current_handler(|handler| handler.on_first_message_answered());").expect("the loop tells");
        assert!(dispatched < answered);
    }
}
