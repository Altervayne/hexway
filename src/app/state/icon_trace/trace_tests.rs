use super::line::{
    JobLine, Kind, anonymous_id, header_line, job_line, milestone_line, pass_token, process_age_ms, result_token, slow_line,
    source_facts, source_id,
};
use super::log_file::{
    CAP_NOTICE, LOG_CAP, LOG_FILE, PREVIOUS_FILE, SWITCH_FILE, fit_to_cap, is_on, start_over, switch_file_present,
};
use super::{Recorder, Sink, locked, traced};
use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::platform::{IconPass, IconResult, IconSource, ImagePixels};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn sample() -> JobLine {
    JobLine {
        at_ms: 5230,
        lane: "imagery-2",
        wait_ms: Some(4012),
        call_ms: 187,
        kind: Kind::Bar,
        pass: "cached",
        result: "miss",
        drive: "packaged",
        source: "9f3a01c2".to_owned(),
        pixels: 24,
        depth: Some(31),
    }
}

#[test]
fn a_finished_job_is_one_line_in_a_fixed_order() {
    assert_eq!(
        job_line(&sample()),
        "5230ms lane=imagery-2 wait=4012ms call=187ms kind=bar pass=cached result=miss drive=packaged src=9f3a01c2 px=24 depth=31"
    );
    let unstamped = JobLine { lane: "reads", wait_ms: None, depth: None, kind: Kind::Account, ..sample() };
    assert_eq!(
        job_line(&unstamped),
        "5230ms lane=reads wait=- call=187ms kind=account pass=cached result=miss drive=packaged src=9f3a01c2 px=24 depth=-"
    );
    assert_eq!(milestone_line(900, "first-frame", 3), "900ms milestone first-frame queue=3");
    assert_eq!(slow_line(7100, "imagery", 1532, "9f3a01c2"), "7100ms slow lane=imagery out=1532ms src=9f3a01c2");
    assert_eq!(
        header_line("1.1.1", [2026, 11, 9, 8, 5, 3], true, 61_000, 1_250),
        "hexway 1.1.1 icon trace; started 2026-11-09 08:05:03 local; sign-in start yes; boot+61000ms at trace start; \
         process age 1250ms at trace start"
    );
}

#[test]
fn the_passes_and_results_have_one_token_each() {
    assert_eq!(pass_token(Some(IconPass::Cached), false), "cached");
    assert_eq!(pass_token(Some(IconPass::Full), false), "full");
    assert_eq!(pass_token(Some(IconPass::Cached), true), "rekey-cached");
    assert_eq!(pass_token(Some(IconPass::Full), true), "rekey-full");
    assert_eq!(pass_token(None, true), "-");
    let pixels = ImagePixels::new(1, 1, vec![0; 4]).expect("one pixel");
    assert_eq!(result_token(&ImageryResult::Pixels(IconResult::Pixels(pixels))), "ok");
    assert_eq!(result_token(&ImageryResult::Pixels(IconResult::NotCached)), "miss");
    assert_eq!(result_token(&ImageryResult::Pixels(IconResult::Unavailable)), "failed");
    assert_eq!(result_token(&ImageryResult::ProgramsRead), "ok");
}

#[test]
fn a_source_is_named_by_a_hash_and_never_by_its_path_or_name() {
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
    let path = format!(r"{system}\Users\Someone Private\Secret Project\tool.exe");
    let (id, drive) = source_facts(&IconSource::Path(path.clone()));
    assert_eq!(id.len(), 8);
    assert!(id.bytes().all(|byte| byte.is_ascii_hexdigit()), "{id}");
    for part in ["Users", "Someone", "Private", "Secret", "tool", "exe", "\\"] {
        assert!(!id.to_lowercase().contains(&part.to_lowercase()), "{id} holds {part}");
    }
    assert_eq!(drive, "local");
    assert_eq!(id, source_facts(&IconSource::Path(path.to_uppercase())).0, "case does not name another source");
    assert_ne!(id, source_facts(&IconSource::Path(format!("{path}2"))).0);
    assert_ne!(anonymous_id("app", "x"), anonymous_id("path", "x"), "the kind is part of the name");
    let (packaged, drive) = source_facts(&IconSource::App("Contoso.Notes_8wekyb3d8bbwe!App".to_owned()));
    assert_eq!(drive, "packaged");
    assert!(!packaged.to_lowercase().contains("contoso"));
    assert_eq!(source_facts(&IconSource::Path(r"\\server\share\tool.exe".to_owned())).1, "network");
    for source in [IconSource::Path(path), IconSource::App("Contoso.Notes_8wekyb3d8bbwe!App".to_owned())] {
        assert_eq!(source_id(&source), source_facts(&source).0, "a slow line names a source as its job line does");
    }
}

#[test]
fn the_log_takes_whole_lines_up_to_its_cap_and_then_says_it_stopped() {
    assert_eq!(LOG_CAP, 1024 * 1024);
    let notice = CAP_NOTICE.len() as u64;
    let lines = ["one".to_owned(), "two".to_owned()];
    assert_eq!(fit_to_cap(&lines, 0, LOG_CAP), ("one\r\ntwo\r\n".to_owned(), false));
    let (text, full) = fit_to_cap(&lines, LOG_CAP - notice - 4, LOG_CAP);
    assert!(full, "no room for one more line beside the notice");
    assert_eq!(text, CAP_NOTICE);
    let (text, full) = fit_to_cap(&lines, LOG_CAP - notice - 5 - 4, LOG_CAP);
    assert!(full, "one fits, the next does not");
    assert_eq!(text, format!("one\r\n{CAP_NOTICE}"));
    assert!(LOG_CAP - notice - 9 + text.len() as u64 <= LOG_CAP, "the notice is inside the cap too");
}

#[test]
fn a_recorder_that_fills_the_log_stops_at_the_cap_on_a_whole_line() {
    let scratch = ScratchFolder::new("icon_trace_cap");
    let path = scratch.path.join(LOG_FILE);
    let written = start_over(&scratch.path, "first").expect("started");
    let sink = Sink { path: path.clone(), written, full: false, failed: false };
    let recorder = Recorder { begun: Instant::now(), age_at_begin: 0, inner: Mutex::default(), sink: Mutex::new(sink) };
    let line = "x".repeat(9_998);
    for _ in 0..150 {
        locked(&recorder.inner).lines.push(line.clone());
        recorder.flush();
    }
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.len() as u64 <= LOG_CAP, "never past the cap: {}", text.len());
    assert!(text.ends_with(CAP_NOTICE), "it says it stopped");
    assert!(text.lines().all(|line| line.len() <= 9_998 || line == CAP_NOTICE.trim_end()), "whole lines only");
}

#[test]
fn each_run_starts_the_log_over_and_keeps_the_run_before() {
    let scratch = ScratchFolder::new("icon_trace_start_over");
    assert_eq!(start_over(&scratch.path, "first run").expect("started"), 11);
    assert_eq!(std::fs::read_to_string(scratch.path.join(LOG_FILE)).expect("read"), "first run\r\n");
    start_over(&scratch.path, "second run").expect("started again");
    assert_eq!(std::fs::read_to_string(scratch.path.join(LOG_FILE)).expect("read"), "second run\r\n");
    assert_eq!(std::fs::read_to_string(scratch.path.join(PREVIOUS_FILE)).expect("read"), "first run\r\n");
    start_over(&scratch.path, "third run").expect("started a third time");
    assert_eq!(std::fs::read_to_string(scratch.path.join(PREVIOUS_FILE)).expect("read"), "second run\r\n", "only one run back");
}

#[test]
fn the_trace_is_on_for_the_variable_set_to_one_or_for_the_switch_file() {
    assert!(!is_on(None, false));
    assert!(is_on(Some("1"), false));
    assert!(!is_on(Some("0"), false));
    assert!(!is_on(Some("yes"), false));
    assert!(is_on(None, true), "the sign-in task has no environment of the person's");
    let scratch = ScratchFolder::new("icon_trace_switch");
    assert!(!switch_file_present(&scratch.path));
    std::fs::write(scratch.path.join(SWITCH_FILE), "").expect("written");
    assert!(switch_file_present(&scratch.path));
}

#[test]
fn a_process_age_is_read_from_its_creation_time() {
    let unix_epoch = 116_444_736_000_000_000;
    assert_eq!(process_age_ms(unix_epoch + 10_000 * 1_000, 3_500), 2_500);
    assert_eq!(process_age_ms(0, 3_500), 0, "unknown");
    assert_eq!(process_age_ms(unix_epoch + 10_000 * 9_000, 3_500), 0, "never negative");
}

#[test]
fn a_trace_that_is_off_serves_exactly_as_the_worker_does() {
    let mut serve = traced("imagery", |job: ImageryJob, _: &AtomicBool| ImageryOutcome { job, result: ImageryResult::ProgramsRead });
    let job = ImageryJob { key: 7, work: ImageryWork::AccountPicture { size: (1, 1) } };
    let outcome = serve(job, &AtomicBool::new(false));
    assert_eq!(outcome.job.key, 7);
    assert!(matches!(outcome.result, ImageryResult::ProgramsRead));
}
