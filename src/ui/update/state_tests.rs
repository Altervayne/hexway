//! Every way through an update, by its events, acts and time.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::sample_tests::{AT, notice, version};
use super::shown::DetailsKind;
use super::state::UPDATE_COUNTDOWN;
use super::{
    AboutUpdates, CardShown, UpdateAct, UpdateCommand, UpdateEvent,
    UpdateFailure, UpdateState, UpdateWait,
};

const SECOND: Duration = Duration::from_secs(1);

pub(super) fn answer(offer: Option<&str>) -> UpdateEvent {
    UpdateEvent::Answered { at: AT, offer: offer.map(notice) }
}

/// A Hexway 1.4.0 an automatic check told of 1.4.1.
pub(super) fn found(now: Instant) -> UpdateState {
    let mut state = UpdateState::new(version("1.4.0"), true);
    state.hear(UpdateEvent::CheckStarted, now);
    state.hear(answer(Some("1.4.1")), now);
    state
}

/// The same with the file there and the card on screen.
fn ready(now: Instant) -> UpdateState {
    let mut state = found(now);
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
    state.hear(UpdateEvent::Downloaded, now);
    state.card_seen(true, now);
    state
}

pub(super) const FOUND: Option<CardShown> = Some(CardShown::Found { metered: false });

#[test]
fn a_new_state_shows_nothing_and_asks_nothing() {
    let now = Instant::now();
    let mut state = UpdateState::new(version("1.4.0"), true);
    assert_eq!((state.card(now), state.line(), state.details()), (None, false, None));
    assert_eq!((state.about(), state.next_wake(now)), (AboutUpdates::NeverChecked, None));
    assert_eq!(state.tick(now, false), None);
    for act in [UpdateAct::Update, UpdateAct::TryAgain, UpdateAct::Later, UpdateAct::Skip, UpdateAct::Cancel, UpdateAct::Details] {
        assert_eq!(state.act(act, now), None, "{act:?} with nothing offered");
        assert_eq!((state.card(now), state.details()), (None, None), "{act:?}");
    }
    state.hear(UpdateEvent::Downloaded, now);
    state.hear(UpdateEvent::Failed(UpdateFailure::NoRoom), now);
    assert_eq!(state.card(now), None, "a late word of the worker");
}

#[test]
fn one_click_downloads_counts_ten_seconds_and_starts_setup() {
    let now = Instant::now();
    let mut state = found(now);
    assert_eq!(state.card(now), FOUND);
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
    assert_eq!(state.act(UpdateAct::Update, now), None, "one download");
    state.hear(UpdateEvent::Received(6_100_000), now);
    state.hear(UpdateEvent::Received(6_000_000), now);
    assert_eq!(state.card(now), Some(CardShown::Downloading { received: 6_100_000 }), "never backwards");
    state.hear(UpdateEvent::Received(u64::MAX), now);
    assert_eq!(state.card(now), Some(CardShown::Downloading { received: 14 << 20 }));
    state.hear(UpdateEvent::Downloaded, now);
    assert_eq!(state.card(now), Some(CardShown::Ready { seconds: 10 }));
    state.card_seen(true, now);
    assert_eq!(state.tick(now + 9 * SECOND, true), None);
    assert_eq!(state.card(now + 9 * SECOND), Some(CardShown::Ready { seconds: 1 }));
    assert_eq!(state.tick(now + UPDATE_COUNTDOWN, true), Some(UpdateCommand::StartSetup), "the pointer does not hold it");
    assert_eq!(state.card(now), None);
    assert_eq!(state.tick(now + 20 * SECOND, false), None, "once");
    assert_eq!(state.act(UpdateAct::Later, now), None, "too late");
}

#[test]
fn the_countdown_runs_only_while_the_card_is_on_screen() {
    let now = Instant::now();
    let mut state = found(now);
    state.act(UpdateAct::Update, now);
    state.hear(UpdateEvent::Downloaded, now);
    assert_eq!(state.next_wake(now), None);
    assert_eq!(state.tick(now + 60 * SECOND, false), None, "a fullscreen app has it wait");
    state.card_seen(true, now);
    state.card_seen(true, now + 5 * SECOND);
    assert_eq!(state.card(now + 5 * SECOND), Some(CardShown::Ready { seconds: 5 }), "seen once");
    state.card_seen(false, now + 6 * SECOND);
    assert_eq!(state.tick(now + 60 * SECOND, false), None);
    state.card_seen(true, now + 60 * SECOND);
    assert_eq!(state.card(now + 60 * SECOND), Some(CardShown::Ready { seconds: 10 }), "from the start");
    state.act(UpdateAct::Details, now + 60 * SECOND);
    assert_eq!(state.tick(now + 80 * SECOND, false), None, "nor under its notes");
}

#[test]
fn the_seconds_left_change_on_whole_seconds() {
    let now = Instant::now();
    let state = ready(now);
    let at = now + Duration::from_millis(300);
    assert_eq!(state.next_wake(at), Some(Duration::from_millis(700)));
    assert_eq!(state.card(at + Duration::from_millis(700)), Some(CardShown::Ready { seconds: 9 }));
}

#[test]
fn later_stops_the_countdown_and_update_skips_it() {
    let now = Instant::now();
    let mut state = ready(now);
    assert_eq!(state.act(UpdateAct::Later, now), None);
    assert_eq!((state.card(now), state.tick(now + 60 * SECOND, false)), (None, None));
    state.hear(UpdateEvent::LaterOver, now);
    assert_eq!(state.card(now), FOUND);
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
    let mut state = ready(now);
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::StartSetup));
}

#[test]
fn cancel_stops_the_download_and_goes_back_to_the_offer() {
    let now = Instant::now();
    let mut state = found(now);
    assert_eq!(state.act(UpdateAct::Cancel, now), None, "no download");
    state.act(UpdateAct::Update, now);
    assert_eq!(state.act(UpdateAct::Cancel, now), Some(UpdateCommand::StopDownload));
    assert_eq!(state.card(now), FOUND);
    state.hear(UpdateEvent::Received(1), now);
    state.hear(UpdateEvent::Downloaded, now);
    assert_eq!(state.card(now), FOUND, "what was on its way is not counted");
}

#[test]
fn an_update_waits_for_what_runs_says_so_once_and_asks_again_after_it() {
    let now = Instant::now();
    for why in [
        UpdateWait::Recording,
        UpdateWait::UnsavedEdit,
        UpdateWait::Export,
        UpdateWait::Routine,
        UpdateWait::TaskbarTrial,
        UpdateWait::KeepOrRevert,
        UpdateWait::Bluetooth,
    ] {
        let mut state = found(now);
        state.hear(UpdateEvent::Busy(Some(why)), now);
        assert_eq!(state.card(now), FOUND, "being busy keeps no news");
        state.act(UpdateAct::Update, now);
        state.hear(UpdateEvent::Downloaded, now);
        assert_eq!(state.card(now), Some(CardShown::Waiting(why)));
        state.card_seen(true, now);
        assert_eq!(state.next_wake(now), Some(8 * SECOND));
        state.tick(now + 8 * SECOND, true);
        assert_eq!(state.card(now), Some(CardShown::Waiting(why)), "the pointer keeps it");
        state.tick(now + 9 * SECOND, false);
        assert_eq!((state.card(now), state.next_wake(now)), (None, None));
        state.hear(UpdateEvent::Busy(None), now);
        assert_eq!(state.card(now), Some(CardShown::Asking));
        assert_eq!(state.tick(now + 60 * SECOND, false), None, "no countdown after a wait");
        assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::StartSetup));
    }
}

#[test]
fn something_begun_during_the_countdown_stops_it() {
    let now = Instant::now();
    let mut state = ready(now);
    state.hear(UpdateEvent::Busy(Some(UpdateWait::Recording)), now);
    assert_eq!(state.card(now), Some(CardShown::Waiting(UpdateWait::Recording)));
    assert_eq!(state.tick(now + 60 * SECOND, false), None);
    state.hear(UpdateEvent::Busy(Some(UpdateWait::Routine)), now);
    assert_eq!(state.card(now), Some(CardShown::Waiting(UpdateWait::Routine)));
    state.hear(UpdateEvent::Busy(None), now);
    state.hear(UpdateEvent::Busy(Some(UpdateWait::Export)), now);
    assert_eq!(state.card(now), Some(CardShown::Asking));
    assert_eq!(state.act(UpdateAct::Update, now), None, "asked while something runs again");
    assert_eq!(state.card(now), Some(CardShown::Waiting(UpdateWait::Export)));
}

#[test]
fn the_wait_shows_the_editor_and_leaves() {
    let now = Instant::now();
    let mut state = ready(now);
    state.hear(UpdateEvent::Busy(Some(UpdateWait::UnsavedEdit)), now);
    assert_eq!(state.act(UpdateAct::ShowEditor, now), Some(UpdateCommand::ShowEditor));
    assert_eq!(state.card(now), None);
    assert!(matches!(state.about(), AboutUpdates::Found { under_way: false, .. }), "About can still say it");
    assert_eq!(state.act(UpdateAct::Update, now), None);
    assert_eq!(state.card(now), Some(CardShown::Waiting(UpdateWait::UnsavedEdit)), "said again when asked again");
}

#[test]
fn each_failure_stays_until_answered() {
    let now = Instant::now();
    for why in [
        UpdateFailure::ConnectionLost,
        UpdateFailure::ProxyPassword,
        UpdateFailure::NotSigned,
        UpdateFailure::NoRoom,
        UpdateFailure::FolderClosed,
        UpdateFailure::SetupBlocked,
        UpdateFailure::SetupHeldBack,
        UpdateFailure::SetupGone,
        UpdateFailure::Administrator,
    ] {
        let mut state = found(now);
        state.act(UpdateAct::Update, now);
        state.hear(UpdateEvent::Failed(why), now);
        assert_eq!(state.card(now), Some(CardShown::Failed(why)));
        state.tick(now + 600 * SECOND, false);
        state.hear(answer(Some("1.4.1")), now);
        assert_eq!(state.card(now), Some(CardShown::Failed(why)), "a check with the same answer keeps it");
        assert_eq!(state.act(UpdateAct::TryAgain, now), Some(UpdateCommand::Download));
        state.hear(UpdateEvent::Failed(why), now);
        assert_eq!(state.act(UpdateAct::DownloadPage, now), Some(UpdateCommand::OpenDownloadPage));
        assert_eq!(state.card(now), None);
    }
    let mut state = ready(now);
    state.act(UpdateAct::Update, now);
    state.hear(UpdateEvent::Failed(UpdateFailure::SetupBlocked), now);
    assert_eq!(state.card(now), Some(CardShown::Failed(UpdateFailure::SetupBlocked)), "Setup did not start");
}

#[test]
fn an_update_not_finished_is_said_at_the_next_start() {
    let now = Instant::now();
    let mut state = UpdateState::new(version("1.4.0"), true);
    state.hear(UpdateEvent::NotFinished { offer: notice("1.4.1") }, now);
    assert_eq!(state.card(now), Some(CardShown::Failed(UpdateFailure::NotFinished)));
    assert_eq!(state.act(UpdateAct::Later, now), None);
    assert_eq!(state.card(now), None);
}

#[test]
fn the_details_take_the_cards_place_and_closing_them_decides_nothing() {
    let now = Instant::now();
    let mut state = found(now);
    state.act(UpdateAct::Details, now);
    assert_eq!(state.card(now), None);
    let shown = state.details().expect("the notes");
    assert_eq!(shown.notice.version, version("1.4.1"));
    assert_eq!(shown.kind, DetailsKind::Offered { running: version("1.4.0"), skipped: false, updates_itself: true, under_way: false });
    state.act(UpdateAct::CloseDetails, now);
    assert_eq!((state.card(now), state.details()), (FOUND, None));
    state.act(UpdateAct::Details, now);
    assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
    assert_eq!(state.details(), None, "the card goes on");
    assert_eq!(state.card(now), Some(CardShown::Downloading { received: 0 }));
}
