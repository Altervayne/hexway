//! A recording's run on the stand-in recording thread: samples land on the
//! constant timeline, a tick before the first frame writes nothing and a slow
//! write skips ticks; the file only ever has its partial name until it is
//! finished, a taken name gets a number and a partial already there is left
//! alone; each refusal at the start writes nothing and names its cause; the
//! stops of its own keep the file; a finish that fails keeps the partial and
//! says where. The worker thread stops at once on its stop and is joined.
//! Nothing here touches a screen, a GPU or Media Foundation.

// -- Std Imports --
use std::path::Path;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::record_run_harness::{FakeHost, GIGABYTE, STEM, Stage, Tick, names, request, run, stage};
use super::worker::RecordingWorker;
use super::{RecordedFile, RecordingCause, RecordingOutcome, RecordingRequest, StopReason};
use crate::config::scratch::ScratchDirectory;
use crate::platform::{EncoderProbe, RecordingFailure, RecordingStep, ScreenRectangle};
use crate::screen_tools::VirtualRect;

/// Long enough that only a hang reaches it.
const HANG: Duration = Duration::from_secs(60);

/// The file of a run that started and finished, and nothing else.
fn finished(outcomes: &[RecordingOutcome]) -> &RecordedFile {
    match outcomes {
        [RecordingOutcome::Started { .. }, RecordingOutcome::Finished(file)] => file,
        _ => panic!("not started then finished: {outcomes:?}"),
    }
}

/// Why a run that started stopped on its own, and its file.
fn stopped(outcomes: &[RecordingOutcome]) -> (StopReason, &RecordedFile) {
    match outcomes {
        [RecordingOutcome::Started { .. }, RecordingOutcome::Stopped { reason, file }] => (*reason, file),
        _ => panic!("not started then stopped: {outcomes:?}"),
    }
}

#[test]
fn a_recording_writes_on_the_constant_timeline_and_is_only_ever_partial_until_finished() {
    let scratch = ScratchDirectory::new("record_run_timeline");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New, Tick::Same, Tick::New, Tick::Same]));
    let outcomes = run(&mut host, &request(&scratch.path));
    assert_eq!(outcomes[0], RecordingOutcome::Started { software: false, sound: false });
    let file = finished(&outcomes);
    assert_eq!(file.path, scratch.path.join(format!("{STEM}.mp4")));
    assert_eq!(file.length, Duration::from_nanos(133_333_334));
    assert_eq!(file.bytes, Some(20));
    let samples = [(0, 333_333), (333_333, 333_333), (666_666, 333_334), (1_000_000, 333_333)];
    assert_eq!(*host.written.borrow(), samples, "each lasts to the next, the last its own tick");
    for seen in host.seen.borrow().iter() {
        assert_eq!(seen, &[format!("{STEM}.hexsnap-recording")], "no real name while it records");
    }
    assert_eq!(names(&scratch.path), [format!("{STEM}.mp4")]);
    let setup = &host.opened[0];
    assert_eq!(setup.area, ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 }, "the whole screen");
    assert_eq!((setup.encoded, setup.frame_rate, setup.hardware, setup.pointer), ((1920, 1080), 30, true, true));
    assert!(!host.lowered);
}

#[test]
fn ticks_before_the_first_frame_write_nothing_and_a_slow_write_skips_ticks() {
    let scratch = ScratchDirectory::new("record_run_skips");
    let ticks = [Tick::Same, Tick::Same, Tick::New, Tick::SlowNew(3), Tick::New];
    let mut host = FakeHost::new(stage(&scratch.path, &ticks));
    let outcomes = run(&mut host, &request(&scratch.path));
    finished(&outcomes);
    let samples = [(0, 333_333), (333_333, 1_000_000), (1_333_333, 333_333)];
    assert_eq!(*host.written.borrow(), samples, "the sample before the two skipped ticks covers them");
}

#[test]
fn a_stop_before_the_first_frame_saves_nothing_and_removes_the_empty_partial() {
    let scratch = ScratchDirectory::new("record_run_no_frames");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::Same, Tick::Same]));
    let outcomes = run(&mut host, &request(&scratch.path));
    let nothing = RecordingOutcome::Failed { cause: RecordingCause::NoFrames, kept: None };
    assert_eq!(outcomes, [nothing], "never said to have started");
    assert!(names(&scratch.path).is_empty());
}

#[test]
fn a_taken_name_gets_a_number_and_a_partial_already_there_is_left_alone() {
    let scratch = ScratchDirectory::new("record_run_taken");
    scratch.write(&format!("{STEM}.mp4"), b"kept");
    scratch.write(&format!("{STEM}.hexsnap-recording"), b"a crash's");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New]));
    host.stage.races = 1;
    let outcomes = run(&mut host, &request(&scratch.path));
    let file = finished(&outcomes);
    assert_eq!(host.opened[1].partial, scratch.path.join(format!("{STEM} (3).hexsnap-recording")), "raced past 2");
    assert_eq!(file.path, scratch.path.join(format!("{STEM} (2).mp4")));
    assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}.mp4"))).unwrap(), b"kept");
    assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}.hexsnap-recording"))).unwrap(), b"a crash's");
    assert!(scratch.path.join(format!("{STEM} (2).hexsnap-recording")).exists(), "the raced partial is not ours");
}

#[test]
fn each_refusal_at_the_start_names_its_cause_and_writes_nothing() {
    let scratch = ScratchDirectory::new("record_run_refusals");
    let refused = |change: &dyn Fn(&mut Stage, &mut RecordingRequest)| {
        let mut chosen = request(&scratch.path);
        let mut set = stage(&scratch.path, &[Tick::New]);
        change(&mut set, &mut chosen);
        let outcomes = run(&mut FakeHost::new(set), &chosen);
        assert!(names(&scratch.path).is_empty(), "{outcomes:?}");
        match outcomes.as_slice() {
            [RecordingOutcome::Failed { cause, kept: None }] => *cause,
            _ => panic!("not refused: {outcomes:?}"),
        }
    };
    let missing = scratch.path.join("missing");
    assert_eq!(refused(&|set, _| set.folder = Some(missing.clone())), RecordingCause::NoFolder);
    assert!(!missing.exists(), "a chosen folder is never made");
    assert_eq!(refused(&|set, _| set.free_at_start = Some(GIGABYTE - 1)), RecordingCause::NoSpace);
    let small = VirtualRect { left: 100, top: 100, right: 163, bottom: 400 };
    assert_eq!(refused(&|_, chosen| chosen.area = small), RecordingCause::AreaTooSmall);
    let none = EncoderProbe { hardware: false, software: false };
    assert_eq!(refused(&|set, _| set.probe = Ok(none)), RecordingCause::NoEncoder);
    let probe_failure = RecordingFailure { step: RecordingStep::MediaStart, code: 0xC00D_36E3 };
    assert_eq!(refused(&|set, _| set.probe = Err(probe_failure)), RecordingCause::Engine(probe_failure));
    let device_failure = RecordingFailure { step: RecordingStep::Device, code: 0x887A_0004 };
    assert_eq!(refused(&|set, _| set.open_fails = Some(device_failure)), RecordingCause::Engine(device_failure));
}

#[test]
fn without_a_hardware_encoder_it_runs_capped_at_1080p_below_normal_priority() {
    let scratch = ScratchDirectory::new("record_run_software");
    let mut set = stage(&scratch.path, &[Tick::New]);
    set.probe = Ok(EncoderProbe { hardware: false, software: true });
    set.free_at_start = Some(GIGABYTE + GIGABYTE / 2);
    let mut host = FakeHost::new(set);
    let mut chosen = request(&scratch.path);
    chosen.screen = ScreenRectangle { left: 0, top: 0, right: 3840, bottom: 2160 };
    chosen.area = VirtualRect { left: 0, top: 0, right: 3840, bottom: 2160 };
    let outcomes = run(&mut host, &chosen);
    assert_eq!(outcomes[0], RecordingOutcome::Started { software: true, sound: false }, "1.5 GB free still starts");
    finished(&outcomes);
    assert!(host.lowered);
    assert_eq!((host.opened[0].encoded, host.opened[0].hardware), ((1920, 1080), false));
}

#[test]
fn the_stops_of_its_own_finish_and_keep_the_file() {
    let scratch = ScratchDirectory::new("record_run_own_stops");
    let mut set = stage(&scratch.path, &[]);
    set.endless = true;
    set.free_running = Some(100 << 20);
    let mut host = FakeHost::new(set);
    let outcomes = run(&mut host, &request(&scratch.path));
    let [_, RecordingOutcome::Stopped { reason: StopReason::LowSpace, file }] = outcomes.as_slice() else {
        panic!("not stopped for space: {outcomes:?}")
    };
    assert_eq!(file.length, Duration::from_secs(5), "the room is read every 5 seconds");
    assert!(file.path.exists());

    let changed = ScratchDirectory::new("record_run_screen_changed");
    let mut host = FakeHost::new(stage(&changed.path, &[Tick::New, Tick::New, Tick::Changed]));
    let outcomes = run(&mut host, &request(&changed.path));
    let [_, RecordingOutcome::Stopped { reason: StopReason::ScreenChanged, file }] = outcomes.as_slice() else {
        panic!("not stopped for the screen: {outcomes:?}")
    };
    assert_eq!(names(&changed.path), [format!("{STEM}.mp4")]);
    assert_eq!(file.bytes, Some(10));

    let lost = ScratchDirectory::new("record_run_fault");
    let failure = RecordingFailure { step: RecordingStep::Frame, code: 0x887A_0005 };
    let mut host = FakeHost::new(stage(&lost.path, &[Tick::New, Tick::New, Tick::FrameFails(failure)]));
    let outcomes = run(&mut host, &request(&lost.path));
    let [_, RecordingOutcome::Stopped { reason: StopReason::Fault(cause), file }] = outcomes.as_slice() else {
        panic!("not stopped for the fault: {outcomes:?}")
    };
    assert_eq!(*cause, failure, "the cause keeps its step and code");
    assert!(file.path.exists());
}

#[test]
fn a_screen_gone_stops_and_keeps_the_file_whether_the_capture_or_the_check_finds_it() {
    let closed = ScratchDirectory::new("record_run_closed");
    let outcomes = run(&mut FakeHost::new(stage(&closed.path, &[Tick::New, Tick::New, Tick::Gone])), &request(&closed.path));
    let (reason, file) = stopped(&outcomes);
    assert_eq!((reason, file.bytes), (StopReason::ScreenGone, Some(10)));

    let checked = ScratchDirectory::new("record_run_screen_check");
    let mut set = stage(&checked.path, &[]);
    set.endless = true;
    set.screen_gone = true;
    let outcomes = run(&mut FakeHost::new(set), &request(&checked.path));
    let (reason, file) = stopped(&outcomes);
    assert_eq!((reason, file.length), (StopReason::ScreenGone, Duration::from_secs(5)), "looked for every 5 seconds");
    assert!(file.path.exists());
}

#[test]
fn a_first_write_that_fails_removes_the_empty_partial_and_a_later_one_keeps_the_file() {
    let failure = RecordingFailure { step: RecordingStep::Write, code: 0x887A_0005 };
    let first = ScratchDirectory::new("record_run_first_write");
    let outcomes = run(&mut FakeHost::new(stage(&first.path, &[Tick::WriteFails(failure)])), &request(&first.path));
    assert_eq!(outcomes[1], RecordingOutcome::Failed { cause: RecordingCause::Engine(failure), kept: None });
    assert!(names(&first.path).is_empty(), "no empty partial is kept");

    let later = ScratchDirectory::new("record_run_later_write");
    let ticks = [Tick::New, Tick::New, Tick::WriteFails(failure), Tick::New];
    let outcomes = run(&mut FakeHost::new(stage(&later.path, &ticks)), &request(&later.path));
    let (reason, file) = stopped(&outcomes);
    assert_eq!((reason, file.bytes), (StopReason::Fault(failure), Some(5)));
}

#[test]
fn a_clock_that_fails_stops_with_its_cause_and_keeps_the_file() {
    let scratch = ScratchDirectory::new("record_run_clock");
    let failure = RecordingFailure { step: RecordingStep::Clock, code: 0x8007_0006 };
    let mut set = stage(&scratch.path, &[Tick::New, Tick::New, Tick::New]);
    set.clock_fails_at = Some((3, failure));
    let outcomes = run(&mut FakeHost::new(set), &request(&scratch.path));
    let (reason, file) = stopped(&outcomes);
    assert_eq!(reason, StopReason::Fault(failure));
    assert!(file.path.exists());
}

#[test]
fn a_finished_file_another_program_holds_keeps_its_partial_and_says_why() {
    let scratch = ScratchDirectory::new("record_run_held");
    let mut set = stage(&scratch.path, &[Tick::New]);
    set.hold_partial = true;
    let mut host = FakeHost::new(set);
    let outcomes = run(&mut host, &request(&scratch.path));
    let partial = scratch.path.join(format!("{STEM}.hexsnap-recording"));
    let kept = RecordingOutcome::Failed { cause: RecordingCause::Rename(0x8007_0020), kept: Some(partial.clone()) };
    assert_eq!(outcomes[1], kept, "a sharing violation, after the retries");
    drop(host);
    assert_eq!(names(&scratch.path), [format!("{STEM}.hexsnap-recording")], "never removed");
}

#[test]
fn a_finish_that_fails_keeps_the_partial_and_names_it_with_its_cause() {
    let scratch = ScratchDirectory::new("record_run_finish_fails");
    let failure = RecordingFailure { step: RecordingStep::Finalize, code: 0xC00D_4A44 };
    let mut set = stage(&scratch.path, &[Tick::New, Tick::New]);
    set.finish_fails = Some(failure);
    let outcomes = run(&mut FakeHost::new(set), &request(&scratch.path));
    let partial = scratch.path.join(format!("{STEM}.hexsnap-recording"));
    let kept = RecordingOutcome::Failed { cause: RecordingCause::Engine(failure), kept: Some(partial.clone()) };
    assert_eq!(outcomes[1], kept);
    assert_eq!(std::fs::read(&partial).unwrap(), b"frameframe");
    assert_eq!(names(&scratch.path), [format!("{STEM}.hexsnap-recording")], "never under a real name");
}

#[test]
fn the_worker_stops_at_once_on_its_stop_finishes_and_is_joined() {
    let scratch = ScratchDirectory::new("record_run_worker");
    let folder = scratch.path.clone();
    let (signal, signals) = channel::<()>();
    let mut worker = RecordingWorker::spawn_with(
        request(&scratch.path),
        move || {
            let _ = signal.send(());
        },
        move |stop| {
            let mut set = stage(&folder, &[]);
            set.endless = true;
            set.stop = Some(stop);
            Ok(FakeHost::new(set))
        },
    )
    .expect("the worker starts");
    signals.recv_timeout(HANG).expect("started");
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(worker.answered(), [RecordingOutcome::Started { software: false, sound: false }]);
    worker.signal_stop();
    // The stand-in records without end, so only the stop finishes it.
    signals.recv_timeout(HANG).expect("finished");
    let outcomes = worker.answered();
    worker.finish_by(Instant::now() + HANG);
    // Joined: the thread and the sender it held are gone.
    assert_eq!(signals.try_recv(), Err(TryRecvError::Disconnected));
    let [RecordingOutcome::Finished(file)] = outcomes.as_slice() else { panic!("not finished: {outcomes:?}") };
    assert_eq!(file.path, scratch.path.join(format!("{STEM}.mp4")));
}

#[test]
fn a_thread_that_cannot_make_its_host_fails_with_the_cause() {
    let failure = RecordingFailure { step: RecordingStep::Clock, code: 0x8007_0008 };
    let worker = RecordingWorker::spawn_with(request(Path::new("unused")), || {}, move |_| Err::<FakeHost, _>(failure));
    let mut worker = worker.expect("the worker starts");
    worker.finish_by(Instant::now() + HANG);
    let expected = RecordingOutcome::Failed { cause: RecordingCause::Engine(failure), kept: None };
    assert_eq!(worker.answered(), [expected]);
}
