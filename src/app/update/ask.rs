//! One look at the newest release: its signed words fetched within a limit,
//! verified, and judged against the version running and the highest serial
//! seen.
//!
//! A serial counts as seen only once its answer was judged sound, and never
//! from a version below the one running: such an answer is a mistake of the
//! release page, and remembering its serial would make the right one, put back
//! after it, read as stale.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime};

// -- Crate Imports --
use super::Updater;
use super::pace::CHECK_LIMIT;
use super::source::feed_address;
use crate::config::{SignedUpdate, Standing, UPDATE_SIGNATURE_BYTES, UpdateNotice, judge, load_update_record};
use crate::platform::WebGetError;
use crate::ui::CheckFailure;

/// A release offered, and the signed words that offer it.
pub(super) struct Offer {
    pub(super) notice: UpdateNotice,
    pub(super) words: Vec<u8>,
}

impl Updater {
    /// Ask for the newest release: the one offered when it is newer.
    pub(super) fn ask(&mut self, stop: &AtomicBool, now: SystemTime) -> Result<Option<UpdateNotice>, CheckFailure> {
        let begun = Instant::now();
        let over = || stop.load(Ordering::Relaxed) || begun.elapsed() >= CHECK_LIMIT;
        let words = (self.reach.small)(&feed_address(&self.reach.source), &over).map_err(|error| check_failure(&error))?;
        self.judge_words(words, now)
    }

    fn judge_words(&mut self, words: Vec<u8>, now: SystemTime) -> Result<Option<UpdateNotice>, CheckFailure> {
        let notice = read_words(&words, &self.reach.signed).ok_or(CheckFailure::NotHexway)?;
        let highest = load_update_record(self.places.record.as_deref()).highest_serial;
        let standing = judge(notice.serial, notice.version, self.running, highest).map_err(|_| CheckFailure::Stale)?;
        let serial = if standing == Standing::Older { 0 } else { notice.serial };
        self.note("check", |record| record.note_success(serial, now));
        if standing != Standing::Newer {
            return Ok(None);
        }
        self.offers.retain(|offer| offer.notice.version != notice.version);
        self.offers.push(Offer { notice: notice.clone(), words });
        Ok(Some(notice))
    }
}

/// The release `words` name, when Hexway signed them.
pub(super) fn read_words(words: &[u8], signed: &dyn Fn(&[u8], &[u8; UPDATE_SIGNATURE_BYTES]) -> bool) -> Option<UpdateNotice> {
    let verified = SignedUpdate::split(words).ok()?.verified(signed)?;
    UpdateNotice::parse(verified).ok()
}

fn check_failure(error: &WebGetError) -> CheckFailure {
    match error {
        WebGetError::ProxyPassword => CheckFailure::ProxyPassword,
        WebGetError::Status(404) => CheckFailure::NothingYet,
        WebGetError::TooLarge => CheckFailure::NotHexway,
        _ => CheckFailure::NoConnection,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::update_harness::{Bench, notice, words};
    use super::super::{UpdateOutcome, UpdateRequest};
    use crate::config::{UpdateNotice, load_update_record};
    use crate::platform::{ConnectionNow, WebGetError};
    use crate::ui::CheckFailure;
    use std::sync::atomic::AtomicBool;
    use std::time::SystemTime;

    fn version_of(answer: Result<Option<UpdateNotice>, CheckFailure>) -> Result<Option<String>, CheckFailure> {
        answer.map(|offer| offer.map(|offer| offer.version.to_string()))
    }

    #[test]
    fn a_newer_version_is_offered_and_its_serial_kept() {
        let mut bench = Bench::new("ask_newer", "1.4.0");
        bench.answer(Ok(words(&notice(7, "1.4.1", b"setup"))));
        assert_eq!(version_of(bench.ask()), Ok(Some("1.4.1".to_owned())));
        assert_eq!(bench.asked(), ["https://test/releases/latest/download/update.txt"]);
        let record = load_update_record(bench.record());
        assert_eq!((record.highest_serial, record.last_success.is_some()), (7, true));
    }

    #[test]
    fn a_mistaken_older_version_never_makes_the_right_one_stale() {
        let mut bench = Bench::new("ask_older", "1.4.0");
        bench.answer(Ok(words(&notice(20, "1.3.9", b"setup"))));
        assert_eq!(version_of(bench.ask()), Ok(None));
        let record = load_update_record(bench.record());
        assert_eq!((record.highest_serial, record.last_success.is_some()), (0, true), "a check all the same");
        bench.answer(Ok(words(&notice(15, "1.4.1", b"setup"))));
        assert_eq!(version_of(bench.ask()), Ok(Some("1.4.1".to_owned())));
        assert_eq!(load_update_record(bench.record()).highest_serial, 15);
    }

    #[test]
    fn an_answer_nobody_signed_or_older_than_the_last_leaves_no_trace() {
        let mut bench = Bench::new("ask_refused", "1.4.0");
        bench.answer(Ok(words(&notice(9, "1.4.0", b"setup"))));
        assert_eq!(version_of(bench.ask()), Ok(None), "the one running");
        let before = load_update_record(bench.record());
        let mut forged = words(&notice(99, "9.0.0", b"setup"));
        *forged.last_mut().unwrap() ^= 1;
        for (answer, failure) in [
            (Ok(forged), CheckFailure::NotHexway),
            (Ok(b"<html>".to_vec()), CheckFailure::NotHexway),
            (Err(WebGetError::TooLarge), CheckFailure::NotHexway),
            (Ok(words(&notice(8, "1.4.1", b"setup"))), CheckFailure::Stale),
            (Err(WebGetError::ProxyPassword), CheckFailure::ProxyPassword),
            (Err(WebGetError::Status(404)), CheckFailure::NothingYet),
            (Err(WebGetError::Status(500)), CheckFailure::NoConnection),
            (Err(WebGetError::Stopped), CheckFailure::NoConnection),
        ] {
            bench.answer(answer);
            assert_eq!(version_of(bench.ask()), Err(failure));
        }
        assert_eq!(load_update_record(bench.record()), before);
    }

    #[test]
    fn a_quit_ends_a_check_that_waits_for_its_answer() {
        let mut bench = Bench::new("ask_quit", "1.4.0");
        bench.answer(Ok(words(&notice(7, "1.4.1", b"setup"))));
        let quitting = AtomicBool::new(true);
        assert_eq!(bench.updater.ask(&quitting, SystemTime::now()), Err(CheckFailure::NoConnection));
        assert_eq!(load_update_record(bench.record()).highest_serial, 0);
    }

    #[test]
    fn with_no_internet_a_check_nobody_asked_for_waits_and_a_click_tries() {
        let mut bench = Bench::new("ask_offline", "1.4.0");
        bench.connection(Some(ConnectionNow { internet: false, metered: false }));
        bench.answer(Err(WebGetError::NoNetwork(12007)));
        assert!(matches!(bench.serve(UpdateRequest::Check { by_hand: false }), UpdateOutcome::NoInternet));
        assert!(bench.asked().is_empty(), "nothing went out");
        let clicked = bench.serve(UpdateRequest::Check { by_hand: true });
        assert!(matches!(clicked, UpdateOutcome::Checked { offer: Err(CheckFailure::NoConnection), metered: Some(false) }));
        bench.connection(None);
        assert!(matches!(bench.serve(UpdateRequest::Check { by_hand: false }), UpdateOutcome::Checked { .. }), "not known: tried");
    }
}
