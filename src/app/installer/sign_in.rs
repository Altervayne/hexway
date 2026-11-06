//! What Setup does to Start with Windows. A fresh install turns it on when
//! the person ticks the box, and takes away the entries another copy turned
//! on when they untick it. An update or a repair points an entry turned on
//! at the installed program, as the sign-in task: one naming another copy,
//! the `Run` value naming this one, the task itself registered again. An
//! entry the person turned off stays as it is, and so stays off: a task
//! turned off leaves Start with Windows as it is, and a task registered
//! again keeps the person's off.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use crate::app::start_with_windows::{PointedBy, SignInHands, SignInReadings, point_at, remove_all};

/// What Start with Windows becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignIn {
    /// As it is.
    Leave,
    /// On, naming the installed program.
    Point,
    /// Off: the person unticked the entries another copy had turned on.
    Remove,
}

/// What a run does to Start with Windows: `fresh` for a fresh install,
/// `found` the entries as read, `ticked` for the first page's box.
pub(super) fn sign_in_for(fresh: bool, found: &SignInReadings, ticked: bool) -> SignIn {
    match (fresh, ticked) {
        (true, true) => SignIn::Point,
        (true, false) if found.any() => SignIn::Remove,
        (false, _) if found.any_on() && !found.task_turned_off() => SignIn::Point,
        _ => SignIn::Leave,
    }
}

/// Carry out `sign_in` through `hands` for the installed `program`: the line
/// Setup's report gains, none when nothing changes.
pub(super) fn apply_sign_in(hands: &mut dyn SignInHands, sign_in: SignIn, program: &Path) -> Option<String> {
    let changed = match sign_in {
        SignIn::Leave => return None,
        SignIn::Point => point_at(hands, program, true, false).map(|pointed| match pointed {
            PointedBy::Task => "hexway: Start with Windows: the sign-in task starts the installed program".to_owned(),
            PointedBy::TaskBesideRun(error) => format!(
                "hexway: Start with Windows: the sign-in task starts the installed program; another program's Run \
                 value stays: {error}"
            ),
            PointedBy::RunKept(error) => {
                format!("hexway: Start with Windows: the Run value could not go ({error}), so it alone starts Hexway")
            }
            PointedBy::Run => "hexway: Start with Windows: the Run value starts the installed program".to_owned(),
            PointedBy::RunInstead { refused, stale_kept: None } => format!(
                "hexway: Start with Windows: the sign-in task was refused ({refused}), so the Run value starts the \
                 installed program"
            ),
            PointedBy::RunInstead { refused, stale_kept: Some(error) } => format!(
                "hexway: Start with Windows: the sign-in task was refused ({refused}), so the Run value starts the \
                 installed program; the task from before stays: {error}"
            ),
        }),
        SignIn::Remove => remove_all(hands).map(|()| "hexway: Start with Windows: off".to_owned()),
    };
    Some(changed.unwrap_or_else(|error| format!("hexway: Start with Windows was not changed: {error}")))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SignIn, apply_sign_in, sign_in_for};
    use crate::app::start_with_windows::SignInReadings;
    use crate::app::start_with_windows::sign_in_harness::{FakeEntries, FakeSignIn, TASK_REFUSED, task_for};
    use std::path::Path;

    const HERE: &str = r"C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe";
    const OTHER: &str = r"D:\Old\Hexway\hexway.exe";

    fn readings(run: Option<&str>, run_off: bool, task: Option<&str>, task_off: bool) -> SignInReadings {
        let task = task.map(|program| {
            let mut task = task_for(program);
            task.enabled = !task_off;
            task
        });
        SignInReadings { run: run.map(|program| format!("\"{program}\"")), run_turned_off: run_off, task, unread: None }
    }

    #[test]
    fn a_fresh_install_follows_the_box_and_an_update_points_every_entry_turned_on_here() {
        let none = readings(None, false, None, false);
        assert_eq!(sign_in_for(true, &none, true), SignIn::Point, "ticked: on");
        assert_eq!(sign_in_for(true, &none, false), SignIn::Leave, "unticked with none on: nothing");
        for found in [readings(Some(OTHER), false, None, false), readings(None, false, Some(OTHER), true)] {
            assert_eq!(sign_in_for(true, &found, false), SignIn::Remove, "unticked: another copy's entry goes");
        }
        let cases = [
            (readings(Some(OTHER), false, None, false), SignIn::Point, "the Run value of another copy: pointed here"),
            (readings(Some(HERE), false, None, false), SignIn::Point, "the Run value naming this copy: the task"),
            (readings(Some(HERE), true, None, false), SignIn::Leave, "turned off in Task Manager: stays off"),
            (readings(Some(OTHER), true, None, false), SignIn::Leave, "another copy's, turned off: stays off"),
            (readings(None, false, Some(HERE), false), SignIn::Point, "the task: registered again"),
            (readings(None, false, Some(OTHER), false), SignIn::Point, "another copy's task: pointed here"),
            (readings(None, false, Some(HERE), true), SignIn::Leave, "the task turned off: stays off"),
            (readings(Some(HERE), true, Some(HERE), false), SignIn::Point, "the task on beside a value off"),
            (readings(Some(HERE), false, Some(HERE), true), SignIn::Leave, "a value on beside the task turned off"),
            (none, SignIn::Leave, "none on: as it is"),
        ];
        for (found, sign_in, case) in cases {
            assert_eq!(sign_in_for(false, &found, false), sign_in, "{case}");
            assert_eq!(sign_in_for(false, &found, true), sign_in, "{case}: an update has no box");
        }
    }

    #[test]
    fn pointing_writes_the_task_then_removes_the_run_value_and_its_twin() {
        let hands = FakeSignIn::with(FakeEntries { run: Some(format!("\"{OTHER}\"")), run_turned_off: true, ..FakeEntries::default() });
        let line = apply_sign_in(&mut hands.clone(), SignIn::Point, Path::new(HERE));
        assert_eq!(line.as_deref(), Some("hexway: Start with Windows: the sign-in task starts the installed program"));
        let entries = hands.entries();
        assert_eq!((entries.task.clone(), entries.run.clone(), entries.run_turned_off), (Some(task_for(HERE)), None, false));
        let calls = [format!("write task {HERE} on false"), "remove twin".to_owned(), "write run None".to_owned()];
        assert_eq!(entries.calls, calls, "Setup never turns on a task the person turned off");
    }

    #[test]
    fn a_task_refused_falls_back_to_the_run_value_with_the_sign_in_argument_and_the_report_says_why() {
        let hands = FakeSignIn::with(FakeEntries { task_refused: true, ..FakeEntries::default() });
        let line = apply_sign_in(&mut hands.clone(), SignIn::Point, Path::new(HERE)).expect("a line");
        assert!(line.contains("the sign-in task was refused") && line.contains(TASK_REFUSED), "{line}");
        assert!(!line.contains("from before"), "no stale task: {line}");
        let entries = hands.entries();
        assert_eq!((entries.task.clone(), entries.run.clone()), (None, Some(format!("\"{HERE}\" --sign-in"))));
    }

    #[test]
    fn removing_takes_the_twin_the_run_value_and_the_task_and_leaving_touches_nothing() {
        let entries = FakeEntries { run: Some(format!("\"{OTHER}\"")), task: Some(task_for(OTHER)), ..FakeEntries::default() };
        let hands = FakeSignIn::with(entries);
        assert_eq!(apply_sign_in(&mut hands.clone(), SignIn::Leave, Path::new(HERE)), None);
        assert!(hands.entries().calls.is_empty());
        let line = apply_sign_in(&mut hands.clone(), SignIn::Remove, Path::new(HERE));
        assert_eq!(line.as_deref(), Some("hexway: Start with Windows: off"));
        let entries = hands.entries();
        assert_eq!((entries.run.clone(), entries.task.clone()), (None, None));
        assert_eq!(entries.calls, ["remove twin", "write run None", "delete task"]);
    }
}
