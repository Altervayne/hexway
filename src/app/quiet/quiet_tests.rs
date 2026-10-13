//! Quiet mode and Focus against an injected clock and zone: the durations
//! and their bounds, what a kept record reads as, what calms the bar first,
//! presenting, tomorrow's hour across a daylight change, and what is held
//! and said when the calm ends.

use super::quiet_state::{FURTHEST_END, LONGEST_FOCUS};
use super::{Calm, HeldLines, LineKind, QuietChoice, QuietState, minutes_left, minutes_run, tomorrow_at};
use crate::calendar::{FixedOffset, ZoneRules};
use crate::config::{QuietRecord, QuietUntil};
use crate::locale::Catalog;
use crate::ui::copy::Phrase;

/// 2026-10-12 13:40:00 UTC, a Monday.
const NOW: i64 = 1_791_812_400;

/// Paris in 2026: summer time (+2) until 25 October 01:00 UTC, then +1.
struct Paris;

impl ZoneRules for Paris {
    fn offset_at(&self, instant: i64) -> i32 {
        if instant < 1_792_890_000 { 7200 } else { 3600 }
    }
}

#[test]
fn each_quiet_length_ends_where_it_says() {
    let mut state = QuietState::default();
    let zone = FixedOffset(7200);
    for (choice, end) in [(QuietChoice::HalfHour, NOW + 1800), (QuietChoice::Hour, NOW + 3600)] {
        state.quiet_for(choice, NOW, &zone);
        assert_eq!(state.calm(NOW, false), Calm::Quiet(QuietUntil::At(end)));
        assert_eq!(state.calm(end, false), Calm::Off, "an end reached is off");
        assert_eq!(state.calm(end - 1, false), Calm::Quiet(QuietUntil::At(end)));
    }
    state.quiet_for(QuietChoice::UntilOff, NOW, &zone);
    assert_eq!(state.calm(NOW + 10 * FURTHEST_END, false), Calm::Quiet(QuietUntil::ByHand));
    state.quiet_off();
    assert_eq!(state.calm(NOW, false), Calm::Off);
    assert_eq!(QuietChoice::ALL.len(), 4);
}

#[test]
fn tomorrow_at_eight_follows_the_local_zone_across_a_daylight_change() {
    // 15:40 local on Monday: tomorrow 08:00 is 06:00 UTC.
    assert_eq!(tomorrow_at(NOW, 8, &FixedOffset(7200)), NOW - 13 * 3600 - 2400 + 86_400 + 6 * 3600);
    // Saturday 24 October 22:00 local (+2): tomorrow 08:00 is after the
    // change, at +1, so 07:00 UTC on the 25th.
    let saturday_evening = 1_792_872_000;
    assert_eq!(tomorrow_at(saturday_evening, 8, &Paris), 1_792_911_600);
    let mut state = QuietState::default();
    state.quiet_for(QuietChoice::UntilTomorrow, saturday_evening, &Paris);
    assert_eq!(state.calm(saturday_evening, false), Calm::Quiet(QuietUntil::At(1_792_911_600)));
}

#[test]
fn focus_runs_its_length_and_comes_first() {
    let mut state = QuietState::default();
    assert_eq!(state.focus_minutes(), 25);
    state.quiet_for(QuietChoice::Hour, NOW, &FixedOffset(0));
    state.start_focus(50, NOW);
    assert_eq!(state.calm(NOW, true), Calm::Focus { started: NOW, until: NOW + 3000 });
    assert_eq!(state.focus_minutes(), 50);
    assert!(state.focus_on(NOW + 2999) && !state.focus_on(NOW + 3000));
    assert_eq!(state.calm(NOW + 3000, false), Calm::Quiet(QuietUntil::At(NOW + 3600)), "Quiet mode under it remains");
    state.start_focus(40, NOW);
    assert_eq!(state.focus_minutes(), 50, "a length Focus does not offer starts nothing");
    state.end_focus();
    assert!(!state.focus_on(NOW));
}

#[test]
fn presenting_calms_the_bar_only_when_nothing_else_does() {
    let mut state = QuietState::default();
    assert_eq!(state.calm(NOW, true), Calm::Presenting);
    assert_eq!(state.calm(NOW, false), Calm::Off);
    state.quiet_for(QuietChoice::HalfHour, NOW, &FixedOffset(0));
    assert_eq!(state.calm(NOW, true), Calm::Quiet(QuietUntil::At(NOW + 1800)));
    assert!(state.quiet_on(NOW) && !state.quiet_on(NOW + 1800));
}

#[test]
fn a_kept_record_reads_back_within_its_bounds_and_past_them_as_off() {
    let mut state = QuietState::default();
    state.quiet_for(QuietChoice::Hour, NOW, &FixedOffset(0));
    state.start_focus(90, NOW);
    let record = state.record();
    assert_eq!(record.focus_minutes, Some(90));
    assert_eq!(QuietState::from_record(&record, NOW + 60), state, "a restart keeps both");
    let far = QuietRecord { until: Some(QuietUntil::At(NOW + FURTHEST_END + 1)), ..QuietRecord::default() };
    assert_eq!(QuietState::from_record(&far, NOW).calm(NOW, false), Calm::Off, "more than 48 hours ahead");
    let edge = QuietRecord { until: Some(QuietUntil::At(NOW + FURTHEST_END)), ..QuietRecord::default() };
    assert!(QuietState::from_record(&edge, NOW).quiet_on(NOW));
    let long = QuietRecord { focus: Some((NOW, NOW + LONGEST_FOCUS + 1)), ..QuietRecord::default() };
    assert!(!QuietState::from_record(&long, NOW).focus_on(NOW), "longer than 90 minutes");
    let backwards = QuietRecord { focus: Some((NOW, NOW - 60)), ..QuietRecord::default() };
    assert!(!QuietState::from_record(&backwards, NOW - 600).focus_on(NOW - 600));
    let past = QuietRecord { until: Some(QuietUntil::At(NOW - 1)), focus: Some((NOW - 600, NOW - 1)), focus_minutes: Some(7) };
    let read = QuietState::from_record(&past, NOW);
    assert_eq!(read.calm(NOW, false), Calm::Off, "an end in the past reads as off");
    assert_eq!(read.focus_minutes(), 25, "a length not offered reads as the first");
    let by_hand = QuietRecord { until: Some(QuietUntil::ByHand), ..QuietRecord::default() };
    assert!(QuietState::from_record(&by_hand, NOW).quiet_on(NOW + 100 * FURTHEST_END));
    assert_eq!(QuietState::from_record(&QuietRecord::default(), NOW), QuietState::default());
}

#[test]
fn minutes_left_never_drop_under_one_and_minutes_run_stop_at_the_end() {
    assert_eq!(minutes_left(NOW + 18 * 60, NOW), 18);
    assert_eq!(minutes_left(NOW + 18 * 60 - 1, NOW), 18);
    assert_eq!(minutes_left(NOW + 1, NOW), 1);
    assert_eq!(minutes_left(NOW, NOW), 1);
    assert_eq!(minutes_run(NOW, NOW + 1500, NOW + 1500), 25);
    assert_eq!(minutes_run(NOW, NOW + 1500, NOW + 9000), 25, "never past its end");
    assert_eq!(minutes_run(NOW, NOW + 1500, NOW + 600), 10);
}

fn said(lines: &[Phrase]) -> Vec<String> {
    lines.iter().map(|line| line.render(Catalog::english())).collect()
}

#[test]
fn a_safety_line_is_never_held_and_a_watch_line_waits_for_the_end() {
    let mut held = HeldLines::default();
    let quiet = Calm::Quiet(QuietUntil::ByHand);
    for calm in [quiet, Calm::Presenting, Calm::Focus { started: NOW, until: NOW + 1500 }, Calm::Off] {
        assert!(held.offer(LineKind::Safety, Phrase::verbatim("guard"), calm).is_some(), "{calm:?}");
    }
    assert!(held.offer(LineKind::Watch, Phrase::verbatim("free"), Calm::Off).is_some());
    assert!(held.offer(LineKind::Watch, Phrase::verbatim("build done"), quiet).is_none());
    assert!(held.offer(LineKind::Watch, Phrase::verbatim("tests done"), quiet).is_none());
    held.wanted("Chat".to_owned(), quiet);
    held.wanted("Chat".to_owned(), quiet);
    held.wanted("Mail".to_owned(), Calm::Off);
    assert_eq!(said(&held.ended(quiet, NOW, Calm::Off)), ["Quiet mode ended. Chat wanted you.", "build done", "tests done"]);
    assert!(held.ended(quiet, NOW, Calm::Off).is_empty(), "nothing is said twice");
}

#[test]
fn focus_always_says_it_is_done_and_quiet_mode_only_when_something_came_in() {
    let mut held = HeldLines::default();
    let focus = Calm::Focus { started: NOW, until: NOW + 1500 };
    assert_eq!(said(&held.ended(focus, NOW + 1500, Calm::Off)), ["Focus session done after 25 min."]);
    assert!(held.ended(Calm::Quiet(QuietUntil::ByHand), NOW, Calm::Off).is_empty());
    assert!(held.ended(Calm::Presenting, NOW, Calm::Off).is_empty());
    for name in ["Chat", "Mail", "Build", "Phone", "Notes"] {
        held.wanted(name.to_owned(), focus);
    }
    assert_eq!(
        said(&held.ended(focus, NOW + 600, Calm::Off)),
        ["Focus session done after 10 min. Chat, Mail, Build, Phone wanted you."]
    );
    assert!(held.ended(Calm::Off, NOW, Calm::Off).is_empty());
}

#[test]
fn focus_says_it_is_done_while_quiet_mode_stays_on_and_its_held_lines_wait() {
    let mut held = HeldLines::default();
    let focus = Calm::Focus { started: NOW, until: NOW + 1500 };
    let quiet = Calm::Quiet(QuietUntil::ByHand);
    assert!(held.offer(LineKind::Watch, Phrase::verbatim("build done"), focus).is_none());
    held.wanted("Chat".to_owned(), focus);
    assert_eq!(said(&held.ended(focus, NOW + 1500, quiet)), ["Focus session done after 25 min. Chat wanted you."]);
    assert!(held.ended(Calm::Presenting, NOW, quiet).is_empty(), "only Focus speaks while a calm remains");
    assert_eq!(said(&held.ended(quiet, NOW + 1600, Calm::Off)), ["Quiet mode ended.", "build done"]);
}

#[test]
fn a_safety_line_passing_never_takes_the_held_lines_with_it() {
    let mut held = HeldLines::default();
    let quiet = Calm::Quiet(QuietUntil::ByHand);
    assert!(held.offer(LineKind::Watch, Phrase::verbatim("build done"), quiet).is_none());
    assert!(held.offer(LineKind::Safety, Phrase::verbatim("guard"), quiet).is_some());
    assert_eq!(said(&held.ended(quiet, NOW, Calm::Off)), ["Quiet mode ended.", "build done"]);
}

#[test]
fn a_session_under_a_minute_says_one_minute() {
    assert_eq!(minutes_run(NOW, NOW + 1500, NOW + 10), 1);
    assert_eq!(minutes_run(NOW, NOW + 1500, NOW), 1);
    let mut held = HeldLines::default();
    let focus = Calm::Focus { started: NOW, until: NOW + 1500 };
    assert_eq!(said(&held.ended(focus, NOW + 5, Calm::Off)), ["Focus session done after 1 min."]);
}

#[test]
fn a_record_from_the_future_reads_as_off() {
    let in_2030 = 1_893_456_000;
    let later = QuietRecord { focus: Some((in_2030, in_2030 + 1500)), ..QuietRecord::default() };
    assert!(!QuietState::from_record(&later, NOW).focus_on(NOW), "a session that has not started");
    let soon = QuietRecord { focus: Some((NOW + 60, NOW + 1560)), ..QuietRecord::default() };
    assert!(!QuietState::from_record(&soon, NOW).focus_on(NOW));
    let far = QuietRecord { until: Some(QuietUntil::At(in_2030)), ..QuietRecord::default() };
    assert!(!QuietState::from_record(&far, NOW).quiet_on(NOW), "an end years ahead");
    let started = QuietRecord { focus: Some((NOW - 60, NOW + LONGEST_FOCUS - 60)), ..QuietRecord::default() };
    assert!(QuietState::from_record(&started, NOW).focus_on(NOW), "a session under way within its bounds");
}

#[test]
fn each_switch_shows_its_own_calm_apart_from_the_other() {
    let mut state = QuietState::from_record(&QuietRecord::default(), NOW);
    assert_eq!(state.apart(NOW, false), (Calm::Off, Calm::Off));
    assert_eq!(state.apart(NOW, true), (Calm::Presenting, Calm::Off), "presenting shows on Quiet mode's switch");
    state.start_focus(25, NOW);
    let focus = Calm::Focus { started: NOW, until: NOW + 1500 };
    assert_eq!(state.apart(NOW, false), (Calm::Off, focus), "Focus never lights Quiet mode's switch");
    state.quiet_for(QuietChoice::UntilOff, NOW, &FixedOffset(0));
    assert_eq!(state.apart(NOW, true), (Calm::Quiet(QuietUntil::ByHand), focus), "both, each its own");
    assert_eq!(state.calm(NOW, true), focus, "while the bar shows Focus over Quiet mode");
    assert_eq!(state.apart(NOW + 1500, false), (Calm::Quiet(QuietUntil::ByHand), Calm::Off), "the session ended");
}
