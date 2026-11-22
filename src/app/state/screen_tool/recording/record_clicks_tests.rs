//! A recording's click rings on the stand-in recording thread: the click
//! source starts just before the first tick and stops on every way out of
//! the loop, a run that fails before its first tick never starts it, nor
//! does one without rings; each frame held, new or repeated, carries the
//! rings alive at its own time; a click on the bar, outside the area or in
//! a pause makes none, and a pause ends the rings alive.

// -- Std Imports --
use std::path::Path;
use std::sync::Arc;

// -- Crate Imports --
use super::fake_engine::ClickEvent;
use super::record_clicks::{BarSpot, ClickMarks};
use super::record_run_harness::{FakeHost, Stage, Tick, request, run, run_with, stage};
use super::{RecordingControls, RecordingOutcome, RecordingRequest, StopReason};
use crate::platform::{RecordingFailure, RecordingStep, RingInk, RingMark};
use crate::screen_tools::{Click, ClickButton, VirtualPoint, VirtualRect, clock_units};
use crate::config::scratch::ScratchDirectory;

/// Whether a run's last outcome is the end a case expects.
type Ended = fn(&RecordingOutcome) -> bool;

const INK: RingInk = RingInk { ring: [1.0, 0.5, 0.0, 1.0], halo: [0.0, 0.0, 0.0, 0.55] };

/// A whole-screen recording into `folder` that marks clicks, its bar at `bar`.
fn clicked(folder: &Path, bar: &BarSpot) -> RecordingRequest {
    RecordingRequest { clicks: Some(ClickMarks { ink: INK, dpi: 96, bar: bar.clone() }), ..request(folder) }
}

fn press(stamp: i64, x: i32, y: i32, button: ClickButton) -> Click {
    Click { stamp, point: VirtualPoint { x, y }, button }
}

/// The rings each frame held carried, in order.
fn held(host: &FakeHost) -> Vec<Vec<RingMark>> {
    host.clicks.events().into_iter().filter_map(|event| if let ClickEvent::Held(marks) = event { Some(marks) } else { None }).collect()
}

/// The run on `set` with rings, and its click events past the holds.
fn starts_and_stops(set: Stage, folder: &Path, controls: &RecordingControls) -> (Vec<RecordingOutcome>, Vec<ClickEvent>) {
    let mut host = FakeHost::new(set);
    let outcomes = run_with(&mut host, &clicked(folder, &BarSpot::default()), controls).into_iter().map(|(outcome, _)| outcome).collect();
    let events = host.clicks.events().into_iter().filter(|event| !matches!(event, ClickEvent::Held(_))).collect();
    (outcomes, events)
}

#[test]
fn the_click_source_starts_before_the_first_frame_and_stops_on_every_way_out() {
    let scratch = ScratchDirectory::new("record_clicks_ends");
    let started_then_stopped = vec![ClickEvent::Started(0), ClickEvent::Stopped];
    let fault = RecordingFailure { step: RecordingStep::Frame, code: 0x887A_0005 };
    let write = RecordingFailure { step: RecordingStep::Write, code: 0x887A_0005 };
    let mut low = stage(&scratch.path, &[]);
    (low.endless, low.free_running) = (true, Some(100 << 20));
    let mut gone = stage(&scratch.path, &[]);
    (gone.endless, gone.screen_gone) = (true, true);
    let cases: [(&str, Stage, Ended); 6] = [
        ("asked", stage(&scratch.path, &[Tick::New; 3]), |end| matches!(end, RecordingOutcome::Finished(_))),
        ("low space", low, |end| matches!(end, RecordingOutcome::Stopped { reason: StopReason::LowSpace, .. })),
        ("screen changed", stage(&scratch.path, &[Tick::New, Tick::Changed]), |end| {
            matches!(end, RecordingOutcome::Stopped { reason: StopReason::ScreenChanged, .. })
        }),
        ("screen gone", gone, |end| matches!(end, RecordingOutcome::Stopped { reason: StopReason::ScreenGone, .. })),
        ("a fault", stage(&scratch.path, &[Tick::New, Tick::New, Tick::FrameFails(fault)]), |end| {
            matches!(end, RecordingOutcome::Stopped { reason: StopReason::Fault(_), .. })
        }),
        ("a failed write", stage(&scratch.path, &[Tick::New, Tick::New, Tick::WriteFails(write), Tick::New]), |end| {
            matches!(end, RecordingOutcome::Stopped { reason: StopReason::Fault(_), .. })
        }),
    ];
    for (name, set, ended) in cases {
        let (outcomes, events) = starts_and_stops(set, &scratch.path, &RecordingControls::default());
        assert!(outcomes.last().is_some_and(ended), "{name}: {outcomes:?}");
        assert_eq!(events, started_then_stopped, "{name}");
    }
    let controls = Arc::new(RecordingControls::default());
    let mut discarded = stage(&scratch.path, &[Tick::New; 5]);
    (discarded.controls, discarded.discard_at) = (Some(Arc::clone(&controls)), Some(3));
    let (outcomes, events) = starts_and_stops(discarded, &scratch.path, &controls);
    assert_eq!(outcomes.last(), Some(&RecordingOutcome::Discarded));
    assert_eq!(events, started_then_stopped, "a discard");
}

#[test]
fn a_run_that_fails_before_its_first_tick_or_marks_no_clicks_never_starts_the_source() {
    let scratch = ScratchDirectory::new("record_clicks_never");
    let mut refused = stage(&scratch.path, &[Tick::New]);
    refused.open_fails = Some(RecordingFailure { step: RecordingStep::Writer, code: 1 });
    let (outcomes, events) = starts_and_stops(refused, &scratch.path, &RecordingControls::default());
    assert!(matches!(outcomes.as_slice(), [RecordingOutcome::Failed { .. }]), "{outcomes:?}");
    assert!(events.is_empty(), "{events:?}");
    let mut off = FakeHost::new(stage(&scratch.path, &[Tick::New; 3]));
    run(&mut off, &request(&scratch.path));
    assert!(!off.clicks.events().iter().any(|event| matches!(event, ClickEvent::Started(_))), "no rings asked");
    assert!(held(&off).iter().all(Vec::is_empty));
}

#[test]
fn a_source_that_does_not_start_leaves_the_recording_going_without_rings() {
    let scratch = ScratchDirectory::new("record_clicks_refused");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 3]));
    host.clicks.0.borrow_mut().refused = Some(RecordingFailure { step: RecordingStep::Clicks, code: 5 });
    let outcomes = run(&mut host, &clicked(&scratch.path, &BarSpot::default()));
    assert!(matches!(outcomes.last(), Some(RecordingOutcome::Finished(_))), "{outcomes:?}");
    assert!(held(&host).iter().all(Vec::is_empty) && held(&host).len() == 3);
}

#[test]
fn every_frame_held_new_or_repeated_carries_the_ring_at_its_own_age_until_400_ms() {
    let scratch = ScratchDirectory::new("record_clicks_rings");
    let mut ticks = vec![Tick::New, Tick::Same, Tick::Same, Tick::New];
    ticks.extend([Tick::Same; 16]);
    let mut host = FakeHost::new(stage(&scratch.path, &ticks));
    host.clicks.0.borrow_mut().takes.push_back(vec![press(0, 960, 540, ClickButton::Right)]);
    run(&mut host, &clicked(&scratch.path, &BarSpot::default()));
    let holds = held(&host);
    assert_eq!(holds.len(), 20);
    let alive: Vec<&RingMark> = holds.iter().take_while(|marks| !marks.is_empty()).map(|marks| &marks[0]).collect();
    assert_eq!(alive.len(), 12, "ticks 0 to 11 fall inside 400 ms; tick 12 is at 400 ms");
    assert!(holds[12..].iter().all(Vec::is_empty), "gone for good");
    assert!(alive.windows(2).all(|pair| pair[1].radius > pair[0].radius && pair[1].opacity < pair[0].opacity), "the repeats grow it too");
    assert!(alive.iter().all(|mark| mark.dash.is_some() && mark.line == 2.0 && mark.halo == 4.0), "right is dashed");
    assert!((alive[0].radius - 5.0).abs() < 1e-4, "{:?}", alive[0]);
}

#[test]
fn a_click_on_the_bar_or_outside_the_area_makes_no_ring() {
    let scratch = ScratchDirectory::new("record_clicks_bar");
    let bar = BarSpot::default();
    bar.set_at(0, Some(VirtualRect { left: 800, top: 900, right: 1100, bottom: 960 }));
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 3]));
    let takes = vec![press(0, 950, 930, ClickButton::Left), press(0, -20, 500, ClickButton::Left), press(0, 400, 400, ClickButton::Left)];
    host.clicks.0.borrow_mut().takes.push_back(takes);
    run(&mut host, &clicked(&scratch.path, &bar));
    let holds = held(&host);
    assert!(holds.iter().all(|marks| marks.len() == 1), "only the click inside the area and off the bar: {holds:?}");
}

#[test]
fn a_click_is_checked_against_the_bar_as_it_stood_at_the_press() {
    let scratch = ScratchDirectory::new("record_clicks_bar_moved");
    let (bar, spot) = (BarSpot::default(), VirtualRect { left: 800, top: 900, right: 1100, bottom: 960 });
    bar.set_at(0, Some(spot));
    bar.set_at(50, Some(VirtualRect { left: 0, top: 0, right: 300, bottom: 60 }));
    bar.set_at(100, None);
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 3]));
    let takes = vec![press(10, 950, 930, ClickButton::Left), press(60, 950, 930, ClickButton::Right), press(120, 100, 30, ClickButton::Left)];
    host.clicks.0.borrow_mut().takes.push_back(takes);
    run(&mut host, &clicked(&scratch.path, &bar));
    let holds = held(&host);
    // Pressed after the first frame's time: drawn from the second on.
    let kinds: Vec<bool> = holds[1].iter().map(|mark| mark.dash.is_some()).collect();
    assert_eq!(kinds, [true, false], "on the bar at 10; moved away by 60; hidden by 120: {holds:?}");
}

#[test]
fn rings_the_recorder_gives_up_drawing_stop_the_hook_and_rings_never_drawn_never_start_it() {
    let scratch = ScratchDirectory::new("record_clicks_undrawn");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 4]));
    host.clicks.0.borrow_mut().drawn_for = Some(2);
    let outcomes = run(&mut host, &clicked(&scratch.path, &BarSpot::default()));
    assert!(matches!(outcomes.last(), Some(RecordingOutcome::Finished(_))), "the recording goes on: {outcomes:?}");
    let events = host.clicks.events();
    let stopped = events.iter().position(|event| *event == ClickEvent::Stopped).expect("stopped");
    assert_eq!(events[..stopped].iter().filter(|event| matches!(event, ClickEvent::Held(_))).count(), 2, "stopped at the failing hold");
    let mut never = FakeHost::new(stage(&scratch.path, &[Tick::New; 2]));
    never.clicks.0.borrow_mut().drawn_for = Some(0);
    run(&mut never, &clicked(&scratch.path, &BarSpot::default()));
    assert!(!never.clicks.events().iter().any(|event| matches!(event, ClickEvent::Started(_))), "refused at the start");
}

#[test]
fn a_pause_ends_the_rings_alive_and_drops_the_clicks_pressed_in_it() {
    let scratch = ScratchDirectory::new("record_clicks_pause");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 10]);
    (set.controls, set.paused_waits) = (Some(Arc::clone(&controls)), Some((3, 6)));
    let mut host = FakeHost::new(set);
    {
        let mut log = host.clicks.0.borrow_mut();
        log.takes.push_back(vec![press(0, 400, 400, ClickButton::Left)]);
        log.takes.extend([Vec::new(), Vec::new()]);
        // Pressed at the fourth wait, 100 ms in, while paused.
        log.takes.push_back(vec![press(clock_units(std::time::Duration::from_millis(100)), 500, 500, ClickButton::Left)]);
    }
    run_with(&mut host, &clicked(&scratch.path, &BarSpot::default()), &controls);
    let holds = held(&host);
    assert_eq!(holds.len(), 7, "three of ten ticks paused");
    assert!(holds[..2].iter().all(|marks| marks.len() == 1), "the ring before the pause");
    assert!(holds[2..].iter().all(Vec::is_empty), "none after it: {holds:?}");
}
