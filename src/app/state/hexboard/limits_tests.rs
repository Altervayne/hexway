//! What the limits remove, and what they leave: while the list was rebuilt,
//! while items wait for the person to agree, and under a wrong clock.

use super::history_clock::Moment;
use super::history_keeper::HistoryKeeper;
use super::person_acts::PersonAct;
use super::store_tests::Host;
use super::test_captures::{LIMITS, NOW, at, blobs, folder, heads, ingest, items, recording, recording_at, store, text};
use crate::config::StoreCondition;
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::Limits;
use std::time::{Duration, Instant};

const DAY: u64 = 24 * 60 * 60 * 1000;

#[test]
fn the_limits_remove_the_longest_unused_with_their_files_and_those_a_lowered_one_adds_wait() {
    let scratch = ScratchDirectory::new("keeper_limits");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    let at_most = |max_items| Limits { max_items, ..LIMITS };
    let copy = |keeper: &mut HistoryKeeper, number: u64, limits| {
        ingest(keeper, vec![text(&format!("copy {number}"))], limits, at(NOW + number));
    };
    (0..25).for_each(|number| copy(&mut keeper, number, at_most(25)));
    keeper.save(NOW + 30);
    copy(&mut keeper, 25, at_most(25));
    assert_eq!((items(&keeper).len(), keeper.model().standing.held), (25, 0));
    assert!(!heads(&keeper).contains(&"copy 0".to_owned()));
    keeper.save(NOW + 30);
    assert_eq!(blobs(&scratch), 25);
    copy(&mut keeper, 26, at_most(4));
    assert_eq!((items(&keeper).len(), keeper.model().standing.held), (25, 21), "one goes as before, the others wait");
    keeper.rest(at(NOW + 30));
    let mut keeper = recording(&folder);
    copy(&mut keeper, 27, at_most(4));
    assert_eq!((items(&keeper).len(), keeper.model().standing.held), (25, 21), "and still do in the next run");
    copy(&mut keeper, 28, at_most(6));
    assert_eq!((items(&keeper).len(), keeper.model().standing.held), (25, 19), "fewer do for a higher one");
    keeper.act(PersonAct::Agree(at_most(6)), NOW + 40);
    assert_eq!((items(&keeper).len(), keeper.model().standing.held), (6, 0));
    keeper.save(NOW + 40);
    assert_eq!(blobs(&scratch), 6);
}

#[test]
fn thirty_items_past_their_age_after_weeks_away_go_once_the_clock_is_trusted() {
    let scratch = ScratchDirectory::new("keeper_age");
    let folder = folder(&scratch);
    let mut first = recording(&folder);
    ingest(&mut first, (0..30).map(|number| text(&format!("old {number}"))).collect(), LIMITS, at(NOW));
    first.rest(at(NOW));
    drop(first);
    let start = Instant::now();
    let after = |minutes: u64| Moment {
        utc: NOW + 40 * DAY + minutes * 60_000,
        run: start + Duration::from_secs(minutes * 60),
    };
    let mut again = HistoryKeeper::open(folder.clone(), store(&folder), |_| None, after(0));
    assert!(again.take_right(after(0)));
    ingest(&mut again, vec![text("new")], LIMITS, after(23 * 60));
    assert_eq!(items(&again).len(), 31, "longer away than the age limit");
    ingest(&mut again, vec![text("newer")], LIMITS, after(24 * 60 + 1));
    assert_eq!((heads(&again), again.model().standing.held), (vec!["newer".to_owned(), "new".to_owned()], 0));
}

#[test]
fn a_clock_that_jumps_ahead_and_comes_back_removes_nothing_and_leaves_no_time_to_come() {
    let scratch = ScratchDirectory::new("keeper_clock_jump");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    let start = Instant::now();
    let moment = |days: u64, minutes: u64| Moment {
        utc: NOW + days * DAY + minutes * 60_000,
        run: start + Duration::from_secs(minutes * 60),
    };
    ingest(&mut keeper, vec![text("one")], LIMITS, moment(0, 0));
    ingest(&mut keeper, vec![text("two")], LIMITS, moment(400, 10));
    assert_eq!(heads(&keeper), ["two", "one"]);
    keeper.save(NOW);
    ingest(&mut keeper, vec![text("three")], LIMITS, moment(0, 20));
    keeper.save(NOW);
    let kept = store(&folder).load(NOW);
    let times: Vec<(u64, u64)> = kept.entries.iter().map(|entry| (entry.item.used, entry.item.copied)).collect();
    let now = moment(0, 20).utc;
    assert_eq!(times, [(now, now), (now, now), (NOW, NOW)]);
    // Far behind, nothing is moved, and a new copy still counts as the newest.
    let behind = Moment { utc: NOW - 900 * DAY, run: start + Duration::from_secs(1300) };
    let three = Limits { max_items: 3, ..LIMITS };
    ingest(&mut keeper, vec![text("four")], three, behind);
    keeper.act(PersonAct::Agree(three), behind.utc);
    assert_eq!(heads(&keeper), ["four", "three", "two"]);
    assert_eq!(items(&keeper)[0].used, now);
}

#[test]
fn a_rebuilt_list_loses_nothing_to_the_limits_until_it_is_acknowledged() {
    let scratch = ScratchDirectory::new("keeper_rebuilt");
    let folder = folder(&scratch);
    let mut first = recording(&folder);
    ingest(&mut first, vec![text("one"), text("two"), text("three")], LIMITS, at(NOW));
    first.rest(at(NOW));
    std::fs::remove_file(folder.join("index.hbx")).unwrap();
    let mut keeper = recording(&folder);
    assert_eq!(keeper.model().condition, StoreCondition::Rebuilt);
    let one = Limits { max_items: 1, ..LIMITS };
    ingest(&mut keeper, vec![text("four")], one, at(NOW));
    keeper.save(NOW);
    assert_eq!((items(&keeper).len(), blobs(&scratch)), (4, 4));
    keeper.rest(at(NOW));
    let mut told = store(&folder);
    assert_eq!(told.load(NOW).condition, StoreCondition::Rebuilt);
    told.acknowledge(NOW).expect("written");
    let mut keeper = recording(&folder);
    ingest(&mut keeper, vec![text("five")], one, at(NOW + 1));
    keeper.act(PersonAct::Agree(one), NOW + 1);
    keeper.save(NOW + 1);
    assert_eq!((heads(&keeper), blobs(&scratch)), (vec!["five".to_owned()], 1));
}

#[test]
fn a_clock_set_back_does_not_send_the_newest_copy_away_first() {
    let scratch = ScratchDirectory::new("keeper_clock");
    let mut keeper = recording(&folder(&scratch));
    let two = Limits { max_items: 2, ..LIMITS };
    ingest(&mut keeper, vec![text("one"), text("two")], two, at(NOW));
    ingest(&mut keeper, vec![text("three")], two, at(NOW - 1_000_000));
    assert_eq!(heads(&keeper), ["three", "two"]);
    assert_eq!(items(&keeper)[0].copied, NOW - 1_000_000);
}

#[test]
fn a_first_index_made_years_ahead_is_put_right_a_day_after_the_clock_is() {
    let scratch = ScratchDirectory::new("limits_first_ahead");
    let folder = folder(&scratch);
    let mut keeper = recording_at(&folder, at(NOW + 3000 * DAY));
    ingest(&mut keeper, vec![text("one")], LIMITS, at(NOW + 3000 * DAY));
    keeper.rest(at(NOW + 3000 * DAY));
    let start = Instant::now();
    let after = |hours: u64| Moment { utc: NOW + hours * DAY / 24, run: start + Duration::from_secs(hours * 3600) };
    let mut keeper = recording_at(&folder, after(0));
    ingest(&mut keeper, vec![text("two")], LIMITS, after(23));
    assert!(items(&keeper).iter().all(|item| item.used >= NOW + 3000 * DAY), "not trusted yet, and in order");
    ingest(&mut keeper, vec![text("three")], LIMITS, after(24));
    assert!(items(&keeper).iter().all(|item| item.used == after(24).utc && item.copied <= after(24).utc));
    ingest(&mut keeper, vec![text("four")], LIMITS, after(24 + 31 * 24));
    assert_eq!(heads(&keeper), ["four"], "the age limit works again");
}

#[test]
fn half_hour_runs_after_three_days_away_add_up_even_when_nothing_is_copied() {
    let scratch = ScratchDirectory::new("limits_short_runs");
    let folder = folder(&scratch);
    let week = Limits { max_age_days: 7, ..LIMITS };
    let mut first = recording(&folder);
    ingest(&mut first, vec![text("old")], week, at(NOW - 6 * DAY));
    for days in (0..6).rev() {
        ingest(&mut first, vec![text("recent")], week, at(NOW - days * DAY));
    }
    first.rest(at(NOW));
    drop(first);
    let start = Instant::now();
    let runs = |day: u64, minutes: u64| Moment {
        utc: NOW + day * DAY + minutes * 60_000,
        run: start + Duration::from_secs(minutes * 60),
    };
    let mut quiet = recording_at(&folder, runs(3, 0));
    quiet.rest(runs(3, 30));
    drop(quiet);
    let mut last = recording_at(&folder, runs(4, 0));
    ingest(&mut last, vec![text("new")], week, runs(4, 29));
    assert_eq!(items(&last).len(), 3);
    ingest(&mut last, vec![text("newer")], week, runs(4, 30));
    assert_eq!(heads(&last), ["newer", "new", "recent"]);
}

#[test]
fn the_question_follows_the_limits_with_no_copy_made_and_a_yes_after_they_were_raised_deletes_nothing() {
    let scratch = ScratchDirectory::new("store_limits");
    let folder = folder(&scratch);
    let mut host = Host::new(&folder);
    host.side.follow_limits(LIMITS, at(NOW));
    host.start_recording();
    for copied in ["one", "two", "three"] {
        host.copy(copied);
    }
    host.side.hand_over(LIMITS, at(NOW));
    host.until(|asks| asks.free);
    let held = |host: &Host| host.side.model.as_ref().map(|model| (model.standing.held, model.listed.items().len()));
    let one = Limits { max_items: 1, ..LIMITS };
    host.side.follow_limits(one, at(NOW));
    while held(&host) != Some((2, 3)) {
        host.until(|_| true);
    }
    // Turned off, or paused: the limits are still followed.
    assert!(!host.side.may_record(None, at(NOW)));
    host.side.follow_limits(LIMITS, at(NOW));
    host.side.act(PersonAct::Agree(LIMITS), at(NOW));
    while held(&host) != Some((0, 3)) {
        host.until(|_| true);
    }
    host.quit();
    assert_eq!(store(&folder).load(NOW).entries.len(), 3);
}
