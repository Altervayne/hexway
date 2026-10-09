//! The runner's window steps on an injected clock: a step waits for its
//! window and has it placed before the run goes on, a window that beats word
//! of its launch is kept for that attempt, one that never comes fails the
//! step and one that comes late is never placed, `if_open` uses or skips an
//! open window without launching, a placement that never answers lets the run
//! go on, and the last line names the windows that went elsewhere and brings
//! the run's window forward.

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::time::{Duration, Instant};

    // -- Crate Imports --
    use crate::app::routine::{
        Effect, FoundWindow, LaunchReport, PLACE_LIMIT, Phase, PlaceReport, PlannedStep,
        RoutineRunner, RunPlan, StepWork, Ticket, WindowWork,
    };
    use crate::app::windows::matcher::{DerivedIdentity, StepMatcher};
    use crate::config::{IfOpen, OnFailure, ScreenChoice, WindowPlace, WindowState};
    use crate::locale::Catalog;
    use crate::platform::{ForeignWindow, LaunchRequest};
    use crate::ui::copy::Phrase;
    use crate::ui::{RunChipMode, StationState};

    /// A phrase in English.
    fn english(phrase: &Phrase) -> String {
        phrase.render(Catalog::english())
    }

    fn matcher() -> StepMatcher {
        StepMatcher {
            derived: DerivedIdentity {
                process_name: Some("code.exe".to_owned()),
                ..DerivedIdentity::default()
            },
            ..StepMatcher::default()
        }
    }

    fn place() -> WindowPlace {
        WindowPlace {
            screen: ScreenChoice::Main,
            frame: None,
            state: WindowState::Normal,
        }
    }

    fn step(label: &str, if_open: IfOpen, placed: bool) -> PlannedStep {
        PlannedStep {
            label: Phrase::verbatim(label),
            work: StepWork::Launch {
                request: LaunchRequest::open("code.exe"),
                watch_exit: false,
            },
            on_failure: OnFailure::Ask,
            timeout: Duration::from_secs(15),
            window: Some(WindowWork {
                if_open,
                matcher: matcher(),
                place: placed.then(place),
            }),
        }
    }

    fn plan(steps: Vec<PlannedStep>, finish_on: Option<usize>) -> RunPlan {
        RunPlan {
            routine: "work".to_owned(),
            name: Phrase::verbatim("Work"),
            steps,
            finish_on,
        }
    }

    fn window(bits: isize) -> FoundWindow {
        FoundWindow {
            window: ForeignWindow::for_test(bits, 9),
            generation: 1,
        }
    }

    fn launch_ticket(effects: &[Effect]) -> Ticket {
        effects
            .iter()
            .find_map(|effect| match effect {
                Effect::Launch { ticket, .. } => Some(*ticket),
                _ => None,
            })
            .expect("a launch")
    }

    fn phase(runner: &RoutineRunner) -> Phase {
        runner.run.as_ref().expect("a run").phase.clone()
    }

    fn ended_line(runner: &RoutineRunner, now: Instant) -> String {
        match runner.chip_view(now).map(|view| view.mode) {
            Some(RunChipMode::Ended { line, .. }) => english(&line),
            other => panic!("expected an ended run, got {other:?}"),
        }
    }

    #[test]
    fn a_step_waits_for_its_window_and_has_it_placed_before_the_run_goes_on() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![step("Code", IfOpen::Another, true)], None), start)
            .expect("starts");
        assert!(matches!(effects[0], Effect::WatchWindows { .. }));
        let ticket = launch_ticket(&effects);
        assert!(
            runner
                .on_launch(ticket, LaunchReport::Started, start)
                .is_empty()
        );
        assert_eq!(phase(&runner), Phase::WaitingWindow);
        let later = start + Duration::from_secs(4);
        let line = match runner.chip_view(later).map(|view| view.mode) {
            Some(RunChipMode::Running { line }) => english(&line),
            other => panic!("running, got {other:?}"),
        };
        assert_eq!(line, "waiting for Code (4 s)");
        let placed = runner.on_window_found(ticket, window(5), later);
        assert!(matches!(placed[..], [Effect::Place { window: found, .. }] if found == window(5)));
        assert_eq!(
            runner.run.as_ref().unwrap().stations[0],
            StationState::Running
        );
        let ended = runner.on_placed(ticket, PlaceReport::Placed, later);
        assert!(matches!(ended[..], [Effect::FinishOn(found)] if found == window(5)));
        assert_eq!(ended_line(&runner, later), "Done");
    }

    #[test]
    fn a_window_that_beats_word_of_its_launch_is_kept_for_that_attempt() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![step("Code", IfOpen::Another, true)], None), start)
            .expect("starts");
        let ticket = launch_ticket(&effects);
        assert!(runner.on_window_found(ticket, window(5), start).is_empty());
        let placed = runner.on_launch(ticket, LaunchReport::Started, start);
        assert!(matches!(placed[..], [Effect::Place { .. }]));
    }

    #[test]
    fn a_window_that_never_comes_fails_the_step_and_a_late_one_is_never_placed() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![step("Code", IfOpen::Another, true)], None), start)
            .expect("starts");
        let ticket = launch_ticket(&effects);
        runner.note_open_existed(ticket);
        runner.on_launch(ticket, LaunchReport::Started, start);
        runner.tick(start + Duration::from_secs(15));
        match phase(&runner) {
            Phase::Paused { reason, .. } => assert_eq!(
                english(&reason),
                "Code did not open a window within 15 s; it may have used an open one"
            ),
            other => panic!("expected a pause, got {other:?}"),
        }
        let late = start + Duration::from_secs(16);
        assert!(runner.on_window_found(ticket, window(5), late).is_empty());
        assert!(matches!(phase(&runner), Phase::Paused { .. }));
    }

    #[test]
    fn if_open_uses_or_skips_an_open_window_and_launches_only_when_none_is_open() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![step("Code", IfOpen::Use, true)], None), start)
            .expect("starts");
        let [Effect::FindOpen { ticket, .. }] = effects[..] else {
            panic!("asks first, got {effects:?}");
        };
        let used = runner.on_open_window(ticket, Some(window(3)), start);
        assert!(matches!(used[..], [Effect::Place { window: found, .. }] if found == window(3)));

        let mut skipping = RoutineRunner::default();
        let effects = skipping
            .start(plan(vec![step("Code", IfOpen::Skip, true)], None), start)
            .expect("starts");
        let [Effect::FindOpen { ticket, .. }] = effects[..] else {
            panic!("asks first");
        };
        assert!(
            skipping
                .on_open_window(ticket, Some(window(3)), start)
                .is_empty()
        );
        assert_eq!(ended_line(&skipping, start), "Done");

        let mut launching = RoutineRunner::default();
        let effects = launching
            .start(plan(vec![step("Code", IfOpen::Use, true)], None), start)
            .expect("starts");
        let [Effect::FindOpen { ticket, .. }] = effects[..] else {
            panic!("asks first");
        };
        let launched = launching.on_open_window(ticket, None, start);
        assert_eq!(launch_ticket(&launched), ticket);
    }

    #[test]
    fn a_placement_that_never_answers_lets_the_run_go_on_and_says_so() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let steps = vec![
            step("Code", IfOpen::Another, true),
            step("Notes", IfOpen::Another, true),
        ];
        let effects = runner.start(plan(steps, Some(0)), start).expect("starts");
        let first = launch_ticket(&effects);
        runner.on_launch(first, LaunchReport::Started, start);
        runner.on_window_found(first, window(5), start);
        let next = runner.tick(start + PLACE_LIMIT);
        let second = launch_ticket(&next);
        runner.on_launch(second, LaunchReport::Started, start + PLACE_LIMIT);
        runner.on_window_found(second, window(6), start + PLACE_LIMIT);
        let screen = Phrase::verbatim("Display 2");
        let ended = runner.on_placed(
            second,
            PlaceReport::OnMainScreen(screen),
            start + PLACE_LIMIT,
        );
        assert!(
            matches!(ended[..], [Effect::FinishOn(found)] if found == window(5)),
            "finish_on names the first step"
        );
        assert_eq!(
            ended_line(&runner, start + PLACE_LIMIT),
            "Done; Code did not answer in time, so it was not placed; 1 window went to the main \
             screen: Display 2 is not connected."
        );
    }

    #[test]
    fn a_wait_written_to_wait_for_a_window_watches_without_launching() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let mut waiting = step("Notes", IfOpen::Another, false);
        waiting.work = StepWork::Wait(Duration::ZERO);
        let effects = runner
            .start(plan(vec![waiting], None), start)
            .expect("starts");
        let [Effect::WatchWindows { ticket, .. }] = effects[..] else {
            panic!("only watches, got {effects:?}");
        };
        assert_eq!(phase(&runner), Phase::WaitingWindow);
        let ended = runner.on_window_found(ticket, window(8), start);
        assert!(matches!(ended[..], [Effect::FinishOn(_)]));
    }

    #[test]
    fn a_step_naming_no_window_launches_without_asking_what_is_open() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let mut unnamed = step("Notes", IfOpen::Use, false);
        if let Some(window) = &mut unnamed.window {
            window.matcher = StepMatcher::default();
        }
        let effects = runner
            .start(plan(vec![unnamed], None), start)
            .expect("starts");
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Launch { .. }))
        );
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::FindOpen { .. }))
        );
    }

    #[test]
    fn a_placement_report_counts_only_while_placing_and_the_last_window_finishes() {
        let start = Instant::now();
        let mut runner = RoutineRunner::default();
        let steps = vec![
            step("Code", IfOpen::Another, false),
            step("Notes", IfOpen::Another, true),
        ];
        let effects = runner.start(plan(steps, None), start).expect("starts");
        let first = launch_ticket(&effects);
        runner.on_launch(first, LaunchReport::Started, start);
        assert!(
            runner
                .on_placed(first, PlaceReport::Placed, start)
                .is_empty()
        );
        assert_eq!(
            phase(&runner),
            Phase::WaitingWindow,
            "nothing was being placed"
        );
        let next = runner.on_window_found(first, window(5), start);
        let second = launch_ticket(&next);
        runner.on_launch(second, LaunchReport::Started, start);
        runner.on_window_found(second, window(6), start);
        let ended = runner.on_placed(second, PlaceReport::Placed, start);
        assert!(
            matches!(ended[..], [Effect::FinishOn(found)] if found == window(6)),
            "with no finish_on, the last window found comes forward"
        );
    }

    #[test]
    fn a_step_uses_an_open_window_only_when_something_names_it() {
        let named = step("Code", IfOpen::Use, false).window.expect("a window");
        assert!(named.asks_what_is_open() && named.uses_open_window());
        let unnamed = WindowWork {
            matcher: StepMatcher::default(),
            ..named.clone()
        };
        assert!(!unnamed.asks_what_is_open() && !unnamed.uses_open_window());
        let another = WindowWork {
            if_open: IfOpen::Another,
            ..named.clone()
        };
        assert!(!another.uses_open_window());
        let skips = WindowWork {
            if_open: IfOpen::Skip,
            ..named
        };
        assert!(skips.asks_what_is_open() && !skips.uses_open_window());
    }

    #[test]
    fn a_held_start_shows_on_the_chip_refuses_another_routine_and_gives_way_to_itself() {
        let start = Instant::now();
        let until = start + Duration::from_secs(2);
        let mut runner = RoutineRunner::default();
        assert!(runner.starting("work", Phrase::verbatim("Work"), until, start));
        assert!(runner.is_starting("work"));
        let line = match runner.chip_view(start).map(|view| view.mode) {
            Some(RunChipMode::Running { line }) => english(&line),
            other => panic!("running, got {other:?}"),
        };
        assert_eq!(line, "Starting...");
        let mut other = plan(vec![step("Mail", IfOpen::Another, false)], None);
        other.routine = "mail".to_owned();
        assert!(runner.start(other, start).is_none(), "one run at a time");
        assert!(runner.chip_view(start).is_some_and(|view| view.pulsing));
        assert!(!runner.starting("mail", Phrase::verbatim("Mail"), until, start));
        let effects = runner
            .start(
                plan(vec![step("Code", IfOpen::Another, false)], None),
                start,
            )
            .expect("the held routine starts for real");
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::Launch { .. }))
        );
        assert!(!runner.is_starting("work"));
        let mut lapsed = RoutineRunner::default();
        lapsed.starting("work", Phrase::verbatim("Work"), until, start);
        lapsed.tick(until);
        assert!(lapsed.run.is_none(), "a hold never outlives its wait");
    }
}
