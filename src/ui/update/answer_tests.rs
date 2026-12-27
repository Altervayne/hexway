//! What an answer to a check changes, the copy it is offered to, and the line
//! after an update.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::sample_tests::{AT, notice, version};
use super::shown::DetailsKind;
use super::state_tests::{FOUND, answer, found};
use super::{
    AboutUpdates, CardShown, CheckFailure, UpdateAct, UpdateCommand, UpdateEvent, UpdateState, Updated,
};

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_skipped_version_shows_only_in_about_and_the_next_one_comes() {
    let now = Instant::now();
    let mut state = found(now);
    state.act(UpdateAct::Details, now);
    assert_eq!(state.act(UpdateAct::Skip, now), Some(UpdateCommand::Skip(version("1.4.1"))));
    assert_eq!((state.card(now), state.details()), (None, None));
    assert_eq!(state.about(), AboutUpdates::Skipped { version: version("1.4.1") });
    state.hear(answer(Some("1.4.1")), now);
    assert_eq!(state.card(now), None);
    state.act(UpdateAct::Details, now);
    assert!(matches!(state.details().expect("the notes").kind, DetailsKind::Offered { skipped: true, .. }));
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download), "a changed mind");
    let mut later = UpdateState::new(version("1.4.0"), true);
    later.hear(UpdateEvent::Remembered { last: Some(AT), skipped: Some(version("1.4.1")) }, now);
    assert_eq!(later.about(), AboutUpdates::UpToDate { at: AT });
    later.hear(answer(Some("1.4.1")), now);
    assert_eq!(later.card(now), None, "skipped in an earlier run");
    later.hear(answer(Some("1.4.2")), now);
    assert_eq!(later.card(now), FOUND);
}

#[test]
fn a_check_by_hand_answers_in_about_and_a_failed_one_never_says_up_to_date() {
    let now = Instant::now();
    let mut state = UpdateState::new(version("1.4.0"), true);
    assert_eq!(state.act(UpdateAct::Check, now), Some(UpdateCommand::Check));
    assert_eq!((state.about(), state.act(UpdateAct::Check, now)), (AboutUpdates::Asking, None));
    state.hear(UpdateEvent::CheckFailed { at: AT, why: CheckFailure::NoConnection }, now);
    assert_eq!(state.about(), AboutUpdates::Failed { at: AT, why: CheckFailure::NoConnection });
    state.act(UpdateAct::Check, now);
    state.hear(answer(None), now);
    assert_eq!(state.about(), AboutUpdates::UpToDate { at: AT });
    state.act(UpdateAct::Check, now);
    state.hear(answer(Some("1.4.1")), now);
    assert_eq!(state.card(now), None, "said where it was asked");
    assert_eq!(state.about(), AboutUpdates::Found { version: version("1.4.1"), at: Some(AT), under_way: false });
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
    assert!(state.card(now).is_some(), "the card shows the download");
    assert!(matches!(state.about(), AboutUpdates::Found { under_way: true, .. }));
}

#[test]
fn an_answer_never_changes_the_version_under_way() {
    let now = Instant::now();
    let mut state = found(now);
    state.act(UpdateAct::Update, now);
    state.hear(answer(Some("1.4.2")), now);
    state.hear(answer(None), now);
    assert_eq!(state.offer().map(|offer| offer.version), Some(version("1.4.1")));
    let mut state = found(now);
    state.act(UpdateAct::Later, now);
    state.hear(answer(Some("1.4.2")), now);
    assert_eq!(state.card(now), FOUND, "a newer one is news");
    state.hear(answer(None), now);
    assert_eq!((state.card(now), state.offer()), (None, None), "withdrawn");
}

#[test]
fn a_copy_setup_did_not_install_only_says_a_version_is_there() {
    let now = Instant::now();
    let mut state = UpdateState::new(version("1.4.0"), false);
    state.hear(answer(Some("1.4.1")), now);
    assert_eq!(state.card(now), None);
    assert_eq!(state.about(), AboutUpdates::FoundElsewhere { version: version("1.4.1") });
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::OpenDownloadPage), "it never downloads");
}

#[test]
fn a_metered_connection_is_said_on_the_offer() {
    let now = Instant::now();
    let mut state = found(now);
    state.hear(UpdateEvent::Metered(true), now);
    assert_eq!(state.card(now), Some(CardShown::Found { metered: true }));
}

#[test]
fn the_line_after_an_update_leaves_by_itself_and_its_notes_stay_in_about() {
    let now = Instant::now();
    let updated = Updated { from: version("1.4.0"), at: AT, notice: notice("1.4.1") };
    let fresh = || {
        let mut state = UpdateState::new(version("1.4.1"), true);
        state.hear(UpdateEvent::Updated(updated.clone()), now);
        state
    };
    let mut state = fresh();
    assert!(state.line());
    state.tick(now + 600 * SECOND, false);
    assert!(state.line(), "its time runs on screen only");
    state.line_seen(true, now);
    state.tick(now + 8 * SECOND, true);
    assert!(state.line(), "the pointer keeps it");
    state.tick(now + 9 * SECOND, false);
    assert!(!state.line());
    assert_eq!(state.about(), AboutUpdates::Updated { from: version("1.4.0"), at: AT });
    state.act(UpdateAct::WhatIsNew, now);
    assert_eq!(state.details().map(|shown| shown.kind), Some(DetailsKind::Installed { at: AT }));
    let mut closed = fresh();
    closed.act(UpdateAct::CloseLine, now);
    assert_eq!((closed.line(), closed.details()), (false, None));
}

#[test]
fn a_second_click_never_lands_on_the_button_that_took_the_firsts_place() {
    let now = Instant::now();
    let double = Duration::from_millis(500);
    let mut state = found(now);
    let later = now + SECOND;
    assert_eq!(state.act_on_card(UpdateAct::Update, now, double), None, "it just appeared");
    assert_eq!(state.act_on_card(UpdateAct::Update, later, double), Some(UpdateCommand::Download));
    assert_eq!(state.act_on_card(UpdateAct::Cancel, later + double / 2, double), None);
    state.hear(UpdateEvent::Received(10), later + double);
    assert_eq!(state.act_on_card(UpdateAct::Cancel, later + double, double), Some(UpdateCommand::StopDownload), "progress moves no button");
}
