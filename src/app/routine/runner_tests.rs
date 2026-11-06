//! The runner on an injected clock with made-up outcomes: steps run in order,
//! a launch that never answers times out, a late or stale outcome changes
//! nothing, a hidden run's exit code decides its step even when it comes
//! before word that the run started, waits are fixed, failures pause, skip or
//! stop as the step says, the pause counts down and stops on its own after
//! 30 s, Retry, Skip and Stop each do only what they say, an ended run and a
//! notice leave the chip on their own, and a failed stop marks its routine
//! until it runs again.

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::time::{Duration, Instant};

    // -- Crate Imports --
    use crate::app::routine::{
        Answer, DONE_SHOWN_FOR, Effect, LaunchReport, PAUSE_LIMIT, Phase, PlannedStep,
        RoutineRunner, RunPlan, StepWork, Ticket,
    };
    use crate::config::OnFailure;
    use crate::locale::Catalog;
    use crate::platform::LaunchRequest;
    use crate::ui::copy::Phrase;
    use crate::ui::{LineOffer, QuickAction, RunChipMode, StationState};

    fn launch(label: &str, on_failure: OnFailure) -> PlannedStep {
        PlannedStep {
            label: Phrase::verbatim(label),
            work: StepWork::Launch {
                request: LaunchRequest::open("winver.exe"),
                watch_exit: false,
            },
            on_failure,
            timeout: Duration::from_secs(15),
            window: None,
        }
    }

    fn hidden(label: &str) -> PlannedStep {
        PlannedStep {
            work: StepWork::Launch {
                request: LaunchRequest::open("cmd.exe"),
                watch_exit: true,
            },
            ..launch(label, OnFailure::Ask)
        }
    }

    fn wait(milliseconds: u64) -> PlannedStep {
        PlannedStep {
            work: StepWork::Wait(Duration::from_millis(milliseconds)),
            ..launch("wait", OnFailure::Ask)
        }
    }

    fn plan(steps: Vec<PlannedStep>) -> RunPlan {
        RunPlan {
            routine: "work".to_owned(),
            name: Phrase::verbatim("Work"),
            steps,
            finish_on: None,
        }
    }

    /// The ticket of the one launch or action in `effects`.
    fn ticket(effects: &[Effect]) -> Ticket {
        match effects {
            [Effect::Launch { ticket, .. }] | [Effect::Action { ticket, .. }] => *ticket,
            other => panic!("expected one launch, got {other:?}"),
        }
    }

    fn phase(runner: &RoutineRunner) -> Phase {
        runner.run.as_ref().expect("a run").phase.clone()
    }

    /// A phrase in English.
    fn english(phrase: &Phrase) -> String {
        phrase.render(Catalog::english())
    }

    /// Why the run paused, which it must have.
    fn paused_reason(runner: &RoutineRunner) -> String {
        match phase(runner) {
            Phase::Paused { reason, .. } => reason.render(Catalog::english()),
            other => panic!("expected a pause, got {other:?}"),
        }
    }

    /// The line the run ended on, which it must have.
    fn ended_line(runner: &RoutineRunner) -> String {
        match phase(runner) {
            Phase::Ended { line, .. } => line.render(Catalog::english()),
            other => panic!("expected the run to have ended, got {other:?}"),
        }
    }

    #[test]
    fn steps_run_in_order_and_a_wait_holds_for_its_time() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("one", OnFailure::Ask),
                    wait(500),
                    launch("two", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let first = ticket(&effects);
        assert!(
            runner
                .on_launch(first, LaunchReport::Started, now)
                .is_empty()
        );
        assert!(matches!(phase(&runner), Phase::Waiting { .. }));
        assert_eq!(
            runner.next_wake(now),
            Some(now + Duration::from_millis(500))
        );
        assert!(runner.tick(now + Duration::from_millis(499)).is_empty());
        let second = ticket(&runner.tick(now + Duration::from_millis(500)));
        assert_ne!(first, second);
        runner.on_launch(second, LaunchReport::Started, now);
        assert!(matches!(phase(&runner), Phase::Ended { failed: false, .. }));
        assert!(!runner.is_running());
        let stations = &runner.run.as_ref().unwrap().stations;
        assert!(
            stations
                .iter()
                .all(|station| *station == StationState::Done)
        );
    }

    #[test]
    fn a_launch_that_never_answers_fails_at_its_timeout_and_its_late_outcome_is_ignored() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![launch("code", OnFailure::Ask)]), now)
            .unwrap();
        let late = ticket(&effects);
        assert!(runner.tick(now + Duration::from_secs(14)).is_empty());
        runner.tick(now + Duration::from_secs(15));
        assert!(paused_reason(&runner).contains("did not start within 15 s"));
        assert!(
            runner
                .on_launch(late, LaunchReport::Started, now)
                .is_empty()
        );
        assert!(
            matches!(phase(&runner), Phase::Paused { .. }),
            "the late outcome changed nothing"
        );
    }

    #[test]
    fn a_hidden_run_waits_for_its_exit_code() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![hidden("build"), hidden("test")]), now)
            .unwrap();
        let first = ticket(&effects);
        runner.on_launch(first, LaunchReport::Watching, now);
        assert_eq!(phase(&runner), Phase::WaitingExit);
        let second = ticket(&runner.on_exit(first, Some(0), now));
        runner.on_launch(second, LaunchReport::Watching, now);
        runner.on_exit(second, Some(1), now);
        assert_eq!(paused_reason(&runner), "test ended with code 1");
    }

    #[test]
    fn a_hidden_run_still_going_at_its_timeout_counts_as_started() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner.start(plan(vec![hidden("server")]), now).unwrap();
        runner.on_launch(ticket(&effects), LaunchReport::Watching, now);
        runner.tick(now + Duration::from_secs(15));
        assert!(matches!(phase(&runner), Phase::Ended { failed: false, .. }));
    }

    #[test]
    fn failures_skip_or_stop_as_the_step_says() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("a", OnFailure::Skip),
                    launch("b", OnFailure::Stop),
                    launch("c", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let second = ticket(&runner.on_launch(
            ticket(&effects),
            LaunchReport::Failed(Phrase::verbatim("a is missing")),
            now,
        ));
        assert!(
            runner
                .on_launch(second, LaunchReport::Declined, now)
                .is_empty()
        );
        match phase(&runner) {
            Phase::Ended { line, failed, .. } => {
                let line = english(&line);
                assert!(failed);
                assert!(line.contains("step 2 of 3"));
                assert!(line.contains("administrator prompt was declined"));
                assert!(line.contains("nothing was opened"));
            }
            other => panic!("expected the run to stop, got {other:?}"),
        }
        assert_eq!(
            runner.progress().map(|progress| progress.failed),
            Some(true)
        );
    }

    #[test]
    fn the_pause_stops_on_its_own_and_says_what_stays_open() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("a", OnFailure::Ask),
                    launch("b", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let second = ticket(&runner.on_launch(ticket(&effects), LaunchReport::Started, now));
        runner.on_launch(
            second,
            LaunchReport::Failed(Phrase::verbatim("b is missing")),
            now,
        );
        match runner
            .chip_view(now + Duration::from_secs(10))
            .map(|view| view.mode)
        {
            Some(RunChipMode::Paused {
                seconds_left,
                notice,
            }) => {
                assert_eq!(seconds_left, 20);
                assert_eq!(
                    english(&notice),
                    "Work paused at step 2 of 2: b is missing."
                );
            }
            other => panic!("expected the pause notice, got {other:?}"),
        }
        runner.tick(now + PAUSE_LIMIT - Duration::from_millis(1));
        assert!(matches!(phase(&runner), Phase::Paused { .. }));
        runner.tick(now + PAUSE_LIMIT);
        match phase(&runner) {
            Phase::Ended {
                line, failed: true, ..
            } => assert!(english(&line).contains("what opened stays open")),
            other => panic!("expected a stop, got {other:?}"),
        }
    }

    #[test]
    fn retry_sends_the_step_again_with_a_new_ticket_and_skip_moves_on() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("a", OnFailure::Ask),
                    launch("b", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let first = ticket(&effects);
        runner.on_launch(first, LaunchReport::Failed(Phrase::verbatim("gone")), now);
        let retried = ticket(&runner.on_answer(Answer::Retry, now));
        assert_ne!(retried, first);
        assert!(
            runner
                .on_launch(first, LaunchReport::Started, now)
                .is_empty(),
            "the old attempt is stale"
        );
        runner.on_launch(retried, LaunchReport::Failed(Phrase::verbatim("gone")), now);
        let skipped = ticket(&runner.on_answer(Answer::Skip, now));
        runner.on_launch(skipped, LaunchReport::Started, now);
        let stations = &runner.run.as_ref().unwrap().stations;
        assert_eq!(stations, &[StationState::Failed, StationState::Done]);
    }

    #[test]
    fn stop_during_a_wait_drops_the_rest_and_a_late_outcome_never_starts_it_again() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("a", OnFailure::Ask),
                    wait(3000),
                    launch("b", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let first = ticket(&effects);
        runner.on_launch(first, LaunchReport::Started, now);
        assert!(runner.on_answer(Answer::Stop, now).is_empty());
        assert_eq!(runner.live_ticket(), None);
        assert!(runner.tick(now + Duration::from_secs(5)).is_empty());
        assert!(
            runner
                .on_launch(first, LaunchReport::Started, now)
                .is_empty()
        );
        match phase(&runner) {
            Phase::Ended {
                line,
                failed: false,
                ..
            } => {
                assert_eq!(
                    english(&line),
                    "Stopped at step 2 of 3; what opened stays open."
                );
            }
            other => panic!("expected a stop, got {other:?}"),
        }
    }

    #[test]
    fn a_second_start_is_refused_while_one_runs_and_the_chip_pulses() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        runner
            .start(plan(vec![launch("a", OnFailure::Ask)]), now)
            .unwrap();
        assert!(
            runner
                .start(plan(vec![launch("b", OnFailure::Ask)]), now)
                .is_none()
        );
        assert!(runner.chip_view(now).unwrap().pulsing);
        assert_eq!(
            english(&runner.run.as_ref().unwrap().plan.steps[0].label),
            "a"
        );
    }

    #[test]
    fn an_action_step_runs_and_moves_on() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let step = PlannedStep {
            work: StepWork::Action(QuickAction::Lock),
            ..launch("Lock", OnFailure::Ask)
        };
        let effects = runner.start(plan(vec![step]), now).unwrap();
        assert!(matches!(
            effects.as_slice(),
            [Effect::Action {
                action: QuickAction::Lock,
                ..
            }]
        ));
        runner.on_action_done(ticket(&effects), now);
        assert!(matches!(phase(&runner), Phase::Ended { failed: false, .. }));
    }

    #[test]
    fn the_chip_counts_the_wait_from_three_seconds() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        runner
            .start(plan(vec![launch("Code", OnFailure::Ask)]), now)
            .unwrap();
        let line = |at: Duration| match runner.chip_view(now + at).map(|view| view.mode) {
            Some(RunChipMode::Running { line }) => english(&line),
            other => panic!("expected a running chip, got {other:?}"),
        };
        assert_eq!(line(Duration::from_secs(2)), "Code");
        assert_eq!(line(Duration::from_secs(5)), "waiting for Code (5 s)");
        assert_eq!(runner.next_wake(now), Some(now + Duration::from_secs(3)));
        assert_eq!(
            runner.next_wake(now + Duration::from_millis(4500)),
            Some(now + Duration::from_secs(5))
        );
    }

    #[test]
    fn an_exit_that_comes_before_word_of_its_start_still_decides_the_step() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner.start(plan(vec![hidden("build")]), now).unwrap();
        let first = ticket(&effects);
        assert!(runner.on_exit(first, Some(101), now).is_empty());
        runner.on_launch(first, LaunchReport::Watching, now);
        assert_eq!(paused_reason(&runner), "build ended with code 101");
        let retried = ticket(&runner.on_answer(Answer::Retry, now));
        assert!(
            runner.on_exit(first, Some(0), now).is_empty(),
            "an exit of the earlier attempt is not kept for the new one"
        );
        runner.on_launch(retried, LaunchReport::Watching, now);
        assert_eq!(phase(&runner), Phase::WaitingExit);
    }

    #[test]
    fn a_hidden_run_with_no_exit_code_goes_through() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner.start(plan(vec![hidden("server")]), now).unwrap();
        let first = ticket(&effects);
        runner.on_launch(first, LaunchReport::Watching, now);
        runner.on_exit(first, None, now);
        assert!(matches!(phase(&runner), Phase::Ended { failed: false, .. }));
    }

    #[test]
    fn retry_and_skip_do_nothing_unless_the_run_is_paused() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(
                plan(vec![
                    launch("a", OnFailure::Ask),
                    launch("b", OnFailure::Ask),
                ]),
                now,
            )
            .unwrap();
        let first = ticket(&effects);
        assert!(runner.on_answer(Answer::Retry, now).is_empty());
        assert!(runner.on_answer(Answer::Skip, now).is_empty());
        assert_eq!(runner.live_ticket(), Some(first));
        assert_eq!(runner.run.as_ref().unwrap().index, 0);
        let second = ticket(&runner.on_launch(first, LaunchReport::Started, now));
        runner.on_launch(second, LaunchReport::Started, now);
        assert!(runner.on_answer(Answer::Retry, now).is_empty());
        assert!(runner.on_answer(Answer::Skip, now).is_empty());
        assert!(matches!(phase(&runner), Phase::Ended { ref line, .. } if english(line) == "Done"));
    }

    #[test]
    fn stop_after_the_run_ended_keeps_its_last_line() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![launch("a", OnFailure::Ask)]), now)
            .unwrap();
        runner.on_launch(ticket(&effects), LaunchReport::Started, now);
        assert!(runner.on_answer(Answer::Stop, now).is_empty());
        match phase(&runner) {
            Phase::Ended { line, failed, .. } => {
                assert_eq!(english(&line), "Done");
                assert!(!failed);
            }
            other => panic!("expected the run to have ended, got {other:?}"),
        }
    }

    #[test]
    fn an_action_is_not_counted_as_something_opened() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let lock = PlannedStep {
            work: StepWork::Action(QuickAction::Lock),
            ..launch("Lock", OnFailure::Ask)
        };
        let effects = runner.start(plan(vec![lock, wait(3000)]), now).unwrap();
        runner.on_action_done(ticket(&effects), now);
        runner.on_answer(Answer::Stop, now);
        assert_eq!(
            ended_line(&runner),
            "Stopped at step 2 of 2; nothing was opened."
        );
    }

    #[test]
    fn a_failed_stop_marks_the_routine_until_it_runs_again() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![launch("a", OnFailure::Stop)]), now)
            .unwrap();
        runner.on_launch(
            ticket(&effects),
            LaunchReport::Failed(Phrase::verbatim("gone")),
            now,
        );
        assert_eq!(runner.last_failed.as_deref(), Some("work"));
        runner.tick(now + Duration::from_secs(60));
        assert!(runner.run.is_none());
        assert_eq!(
            runner
                .progress()
                .map(|progress| (progress.routine, progress.failed)),
            Some(("work".to_owned(), true))
        );
        runner
            .start(plan(vec![launch("a", OnFailure::Stop)]), now)
            .unwrap();
        assert_eq!(runner.last_failed, None);
    }

    #[test]
    fn an_ended_run_leaves_the_chip_once_its_line_has_shown() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![launch("a", OnFailure::Ask)]), now)
            .unwrap();
        runner.on_launch(ticket(&effects), LaunchReport::Started, now);
        assert_eq!(runner.next_wake(now), Some(now + DONE_SHOWN_FOR));
        runner.tick(now + DONE_SHOWN_FOR - Duration::from_millis(1));
        assert!(runner.chip_view(now).is_some());
        runner.tick(now + DONE_SHOWN_FOR);
        assert!(runner.run.is_none());
        assert!(runner.chip_view(now).is_none());
    }

    #[test]
    fn the_pause_wakes_each_second_to_count_down() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let effects = runner
            .start(plan(vec![launch("a", OnFailure::Ask)]), now)
            .unwrap();
        runner.on_launch(
            ticket(&effects),
            LaunchReport::Failed(Phrase::verbatim("gone")),
            now,
        );
        assert_eq!(
            runner.next_wake(now + Duration::from_millis(500)),
            Some(now + Duration::from_secs(1))
        );
        assert_eq!(
            runner.next_wake(now + Duration::from_millis(10_200)),
            Some(now + Duration::from_secs(11))
        );
        assert_eq!(
            runner.next_wake(now + Duration::from_millis(29_500)),
            Some(now + PAUSE_LIMIT)
        );
    }

    #[test]
    fn a_line_keeps_its_one_button_and_goes_only_when_it_offers_the_one_asked() {
        use crate::ui::LineOffer;
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        runner.note_line(Phrase::verbatim("Bluetooth"), Some(LineOffer::KeepOff), Duration::from_secs(15), now);
        assert_eq!(runner.line_offer(), Some(Some(LineOffer::KeepOff)));
        assert!(matches!(runner.chip_view(now).map(|view| view.mode), Some(RunChipMode::Ended { offer: Some(LineOffer::KeepOff), .. })));
        assert!(!runner.withdraw_undo(), "no Undo to take back");
        runner.withdraw_line(LineOffer::Undo);
        assert!(runner.chip_view(now).is_some(), "another button's line stays");
        runner.withdraw_line(LineOffer::KeepOff);
        assert_eq!(runner.line_offer(), None);
        runner.note_line(Phrase::verbatim("hive"), Some(LineOffer::Undo), Duration::from_secs(8), now);
        assert!(runner.withdraw_undo());
        assert_eq!(runner.line_offer(), Some(None), "the line stays without its Undo");
        runner.note_failed_line(Phrase::verbatim("Bluetooth"), Some(LineOffer::RetryBluetooth), Duration::from_secs(60), now);
        let failed = runner.chip_view(now).map(|view| view.mode);
        assert!(matches!(failed, Some(RunChipMode::Ended { failed: true, offer: Some(LineOffer::RetryBluetooth), .. })));
    }

    #[test]
    fn a_notice_shows_on_the_chip_with_no_run_and_goes_on_its_own() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let line = Phrase::verbatim("build failed: it is missing.");
        runner.notify(Phrase::verbatim("build"), line, now);
        match runner.chip_view(now).map(|view| (view.name, view.mode)) {
            Some((name, RunChipMode::Ended { line, failed, .. })) => {
                assert_eq!(english(&name), "build");
                assert_eq!(english(&line), "build failed: it is missing.");
                assert!(failed);
            }
            other => panic!("expected the notice, got {other:?}"),
        }
        let gone = now + Duration::from_secs(10);
        assert_eq!(runner.next_wake(now), Some(gone));
        runner.tick(gone - Duration::from_millis(1));
        assert!(runner.chip_view(now).is_some());
        runner.tick(gone);
        assert!(runner.chip_view(now).is_none());
        runner.notify(
            Phrase::verbatim("build"),
            Phrase::verbatim("build failed."),
            now,
        );
        runner.close();
        assert!(runner.chip_view(now).is_none());
    }

    #[test]
    fn a_colour_line_wears_its_swatch_and_its_note_and_a_plain_line_wears_neither() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        let note = Some(Phrase::verbatim("HDR screen"));
        let line = (Phrase::verbatim("Copied #F28C28"), (242, 140, 40), note);
        runner.note_colour_line(line, Some(LineOffer::ColourHistory), Duration::from_secs(5), now);
        match runner.chip_view(now).map(|view| view.mode) {
            Some(RunChipMode::Ended { line, failed: false, offer: Some(LineOffer::ColourHistory), swatch, note }) => {
                assert_eq!(english(&line), "Copied #F28C28");
                assert_eq!(swatch, Some((242, 140, 40)));
                assert_eq!(note.map(|note| english(&note)), Some("HDR screen".to_owned()));
            }
            other => panic!("expected the colour line, got {other:?}"),
        }
        runner.note_line(Phrase::verbatim("Copied 300 x 120"), None, Duration::from_secs(5), now);
        let plain = runner.chip_view(now).map(|view| view.mode);
        assert!(matches!(plain, Some(RunChipMode::Ended { swatch: None, note: None, .. })), "{plain:?}");
    }

    #[test]
    fn the_live_ticket_follows_the_attempt_and_ends_with_the_run() {
        let now = Instant::now();
        let mut runner = RoutineRunner::default();
        assert_eq!(runner.live_ticket(), None);
        let effects = runner
            .start(plan(vec![launch("a", OnFailure::Ask)]), now)
            .unwrap();
        let first = ticket(&effects);
        assert_eq!(runner.live_ticket(), Some(first));
        runner.on_launch(first, LaunchReport::Failed(Phrase::verbatim("gone")), now);
        let retried = ticket(&runner.on_answer(Answer::Retry, now));
        assert_eq!(runner.live_ticket(), Some(retried));
        runner.on_answer(Answer::Stop, now);
        assert_eq!(runner.live_ticket(), None);
    }
}
