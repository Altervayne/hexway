//! What each answer of the update worker means to the update's state, and
//! what the worker is asked next because of it.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::UpdateWork;
use crate::app::update::{Begun, Told, UpdateOutcome, UpdateRequest};
use crate::calendar::{WallTime, ZoneProvider, wall_of_instant};
use crate::platform::WindowsZones;
use crate::ui::{UpdateEvent, UpdateMoment, Updated};

/// The events `outcome` brings, in order, and the next request.
pub(super) fn events_of(
    work: &mut UpdateWork,
    outcome: UpdateOutcome,
    now: Instant,
    wall: SystemTime,
) -> (Vec<UpdateEvent>, Option<UpdateRequest>) {
    let schedule = &mut work.schedule;
    let events = match outcome {
        UpdateOutcome::Begun(begun) => {
            schedule.remember(begun.last_success);
            begun_events(begun, wall)
        }
        UpdateOutcome::NoInternet => {
            return (Vec::new(), schedule.no_internet(now).then_some(UpdateRequest::Check { by_hand: true }));
        }
        UpdateOutcome::Checked { offer: Ok(offer), metered } => {
            let by_hand = schedule.answered(wall);
            if by_hand && offer.is_some() {
                // The state shows it where it was asked, and the card a day later.
                schedule.put_off(wall);
            }
            let answer = moment_of(wall).map(|at| UpdateEvent::Answered { at, offer });
            asked_first(by_hand, metered.map(UpdateEvent::Metered).into_iter().chain(answer))
        }
        UpdateOutcome::Checked { offer: Err(why), .. } => match schedule.failed(wall) {
            Some(by_hand) => asked_first(by_hand, moment_of(wall).map(|at| UpdateEvent::CheckFailed { at, why })),
            None => Vec::new(),
        },
        UpdateOutcome::Connection(connection) => {
            connection.map(|connection| UpdateEvent::Metered(connection.metered)).into_iter().collect()
        }
        UpdateOutcome::Downloaded { link, end } => {
            // The end of a download given up says nothing of the next one.
            if !work.download.as_ref().is_some_and(|current| Arc::ptr_eq(current, &link)) {
                return (Vec::new(), None);
            }
            work.download = None;
            end.map(|end| end.map_or_else(UpdateEvent::Failed, |()| UpdateEvent::Downloaded)).into_iter().collect()
        }
        UpdateOutcome::Started(Ok(process)) => return (Vec::new(), Some(UpdateRequest::Watch(process))),
        UpdateOutcome::Started(Err(why)) => {
            work.setup_runs = false;
            vec![UpdateEvent::Failed(why)]
        }
        UpdateOutcome::SetupEnded => {
            work.setup_runs = false;
            vec![UpdateEvent::SetupEnded]
        }
        UpdateOutcome::Cleared { nothing_left, told } => {
            schedule.cleared(nothing_left);
            told.and_then(|told| told_event(told, wall)).into_iter().collect()
        }
        UpdateOutcome::Done => Vec::new(),
    };
    (events, None)
}

fn begun_events(begun: Begun, wall: SystemTime) -> Vec<UpdateEvent> {
    let remembered = UpdateEvent::Remembered { last: begun.last_success.and_then(moment_of), skipped: begun.skipped };
    [Some(remembered), begun.told.and_then(|told| told_event(told, wall))].into_iter().flatten().collect()
}

fn told_event(told: Told, wall: SystemTime) -> Option<UpdateEvent> {
    match told {
        Told::Updated { from, notice } => Some(UpdateEvent::Updated(Updated { from, at: moment_of(wall)?, notice })),
        Told::NotFinished(offer) => Some(UpdateEvent::NotFinished { offer }),
    }
}

/// `events` of a check: one nobody asked for (`by_hand` off) says first that
/// it began, only now that it was no wait for the internet.
fn asked_first(by_hand: bool, events: impl IntoIterator<Item = UpdateEvent>) -> Vec<UpdateEvent> {
    (!by_hand).then_some(UpdateEvent::CheckStarted).into_iter().chain(events).collect()
}

/// `at` by the clock on the wall.
fn moment_of(at: SystemTime) -> Option<UpdateMoment> {
    let instant = i64::try_from(at.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
    let wall = WallTime::from_wall_seconds(wall_of_instant(WindowsZones.local().as_ref(), instant))?;
    Some(UpdateMoment { day: wall.date, hour: wall.hour() as u8, minute: wall.minute() as u8 })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::UpdateWork;
    use super::events_of;
    use crate::app::update::{Begun, DownloadLink, Told, UpdateOutcome, UpdateRequest};
    use crate::config::{UpdateNotice, UpdateVersion};
    use crate::ui::{CheckFailure, UpdateAct, UpdateCommand, UpdateEvent, UpdateFailure, UpdateState};
    use std::sync::Arc;
    use std::time::{Instant, SystemTime};

    fn version(text: &str) -> UpdateVersion {
        UpdateVersion::parse(text).unwrap()
    }

    fn notice() -> UpdateNotice {
        let date = "2026-12-20".to_owned();
        UpdateNotice { serial: 7, version: version("1.4.1"), date, size: 100, sha256: [1; 32], notes: String::new() }
    }

    fn hear(work: &mut UpdateWork, outcome: UpdateOutcome) -> (Vec<UpdateEvent>, Option<UpdateRequest>) {
        events_of(work, outcome, Instant::now(), SystemTime::now())
    }

    fn found() -> UpdateOutcome {
        UpdateOutcome::Checked { offer: Ok(Some(notice())), metered: Some(true) }
    }

    #[test]
    fn a_check_by_itself_says_that_it_began_and_a_clicked_one_already_did() {
        let mut work = UpdateWork::default();
        let (events, _) = hear(&mut work, found());
        assert!(matches!(events[..], [UpdateEvent::CheckStarted, UpdateEvent::Metered(true), UpdateEvent::Answered { .. }]));
        assert!(work.schedule.check_by_hand(Instant::now()));
        let (events, _) = hear(&mut work, found());
        assert!(matches!(events[..], [UpdateEvent::Metered(true), UpdateEvent::Answered { .. }]));
    }

    #[test]
    fn no_internet_says_nothing_unless_the_person_waits() {
        let mut work = UpdateWork::default();
        let (events, next) = hear(&mut work, UpdateOutcome::NoInternet);
        assert!(events.is_empty() && next.is_none());
        assert!(work.schedule.check_by_hand(Instant::now()));
        let (events, next) = hear(&mut work, UpdateOutcome::NoInternet);
        assert!(events.is_empty() && matches!(next, Some(UpdateRequest::Check { by_hand: true })));
        let failed = || UpdateOutcome::Checked { offer: Err(CheckFailure::NoConnection), metered: None };
        assert!(matches!(hear(&mut work, failed()).0[..], [UpdateEvent::CheckFailed { .. }]));
        assert!(hear(&mut work, failed()).0.is_empty(), "a late second failure");
    }

    #[test]
    fn the_end_of_a_download_given_up_does_not_end_the_next_one() {
        let mut work = UpdateWork::default();
        let [old, new] = [(); 2].map(|()| Arc::new(DownloadLink::default()));
        work.download = Some(Arc::clone(&new));
        assert!(hear(&mut work, UpdateOutcome::Downloaded { link: old, end: None }).0.is_empty());
        assert!(work.download.is_some());
        let end = Some(Err(UpdateFailure::NoRoom));
        let (events, _) = hear(&mut work, UpdateOutcome::Downloaded { link: new, end });
        assert_eq!(events, [UpdateEvent::Failed(UpdateFailure::NoRoom)]);
        assert!(work.download.is_none());
    }

    #[test]
    fn setup_is_watched_and_the_gate_opens_when_it_ends_or_never_started() {
        for end in [UpdateOutcome::SetupEnded, UpdateOutcome::Started(Err(UpdateFailure::SetupBlocked))] {
            let mut work = UpdateWork { setup_runs: true, ..UpdateWork::default() };
            assert!(matches!(hear(&mut work, UpdateOutcome::Started(Ok(9))).1, Some(UpdateRequest::Watch(9))));
            assert!(work.setup_runs);
            assert_eq!(hear(&mut work, end).0.len(), 1);
            assert!(!work.setup_runs);
        }
    }

    #[test]
    fn a_start_after_an_update_says_what_came_of_it() {
        let begun = |told| UpdateOutcome::Begun(Begun { last_success: None, skipped: None, told });
        let mut work = UpdateWork::default();
        assert!(matches!(hear(&mut work, begun(None)).0[..], [UpdateEvent::Remembered { .. }]));
        let came = Told::Updated { from: version("1.4.0"), notice: notice() };
        assert!(matches!(hear(&mut work, begun(Some(came))).0[..], [_, UpdateEvent::Updated(_)]));
        let stayed = Told::NotFinished(notice());
        assert!(matches!(hear(&mut work, begun(Some(stayed))).0[..], [_, UpdateEvent::NotFinished { .. }]));
        let late = UpdateOutcome::Cleared { nothing_left: true, told: Some(Told::NotFinished(notice())) };
        assert!(matches!(hear(&mut work, late).0[..], [UpdateEvent::NotFinished { .. }]), "Setup was still open then");
    }

    #[test]
    fn after_a_setup_that_changed_nothing_the_update_can_be_asked_for_again() {
        let now = Instant::now();
        let mut state = UpdateState::new(version("1.4.0"), true);
        let mut work = UpdateWork::default();
        hear(&mut work, found()).0.into_iter().for_each(|event| state.hear(event, now));
        assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::Download));
        state.hear(UpdateEvent::Downloaded, now);
        assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::StartSetup));
        assert_eq!(state.card(now), None);
        hear(&mut work, UpdateOutcome::SetupEnded).0.into_iter().for_each(|event| state.hear(event, now));
        assert!(state.card(now).is_some());
        assert_eq!(state.act(UpdateAct::Update, now), Some(UpdateCommand::StartSetup));
    }
}
