//! What an earlier run left: when a check last succeeded, the version
//! skipped, and an update handed to Setup whose end nobody saw. The version
//! asked for says once that it came, the one before that Setup did
//! not finish. While a Setup is open it is the one that tells the person, and it
//! may still try again or put the old version back: nothing is settled before it
//! ends. A version it put back is one it also skipped: that is not said again.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::Updater;
use super::ask::{Offer, read_words};
use super::folder::{clear, kept_words};
use crate::config::{UpdateNotice, UpdateVersion, load_update_record};

/// What earlier runs left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct Begun {
    pub(in crate::app) last_success: Option<SystemTime>,
    pub(in crate::app) skipped: Option<UpdateVersion>,
    pub(in crate::app) told: Option<Told>,
}

/// How the update under way ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Told {
    /// This is the version it brought, from this one.
    Updated { from: UpdateVersion, notice: UpdateNotice },
    /// This version still runs, and this is the one it asked for.
    NotFinished(UpdateNotice),
}

impl Updater {
    pub(super) fn begin(&mut self) -> Begun {
        let told = self.settle();
        let record = load_update_record(self.places.record.as_deref());
        Begun { last_success: record.last_success, skipped: record.skipped, told }
    }

    /// How the update under way ended, once, when no Setup is open.
    fn settle(&mut self) -> Option<Told> {
        if self.settled || (self.reach.setup_runs)() {
            return None;
        }
        self.settled = true;
        let record = load_update_record(self.places.record.as_deref());
        let told = record.under_way.and_then(|under_way| {
            let kept = self.kept_offer(under_way.to);
            if under_way.to == self.running {
                let notice = kept.map_or_else(|| without_words(under_way.to), |offer| offer.notice);
                return Some(Told::Updated { from: under_way.from, notice });
            }
            let silent = under_way.from != self.running || record.skipped == Some(under_way.to);
            let offer = kept.filter(|_| !silent && under_way.to > self.running)?;
            let notice = offer.notice.clone();
            self.offers.push(offer);
            Some(Told::NotFinished(notice))
        });
        if record.under_way.is_some() {
            self.forget_under_way();
        }
        told
    }

    pub(super) fn forget_under_way(&self) {
        self.note("end", |record| record.under_way = None);
    }

    /// Remove what an earlier update left, unless a Setup runs or this run's
    /// own waits, once what became of it is settled. Returns whether nothing is
    /// left to remove, and what to tell.
    pub(super) fn clear(&mut self) -> (bool, Option<Told>) {
        if self.held.is_some() {
            return (true, None);
        }
        // Its words go with the folder.
        let told = self.settle();
        (!(self.reach.setup_runs)() && self.places.update.as_deref().is_none_or(clear), told)
    }

    /// The release of `version` as its signed words, kept beside its Setup,
    /// name it.
    fn kept_offer(&self, version: UpdateVersion) -> Option<Offer> {
        let words = kept_words(self.places.update.as_deref()?)?;
        let notice = read_words(&words, &self.reach.signed)?;
        (notice.version == version).then_some(Offer { notice, words })
    }
}

/// A version whose words are gone.
fn without_words(version: UpdateVersion) -> UpdateNotice {
    UpdateNotice { serial: 0, version, date: String::new(), size: 0, sha256: [0; 32], notes: String::new() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::folder::{keep_words, make_waiting_folder};
    use super::super::update_harness::{Bench, notice, version, words};
    use super::Told;
    use crate::config::{UpdateUnderWay, change_update_record, load_update_record};

    /// An update from 1.4.0 to 1.4.1 whose words were kept.
    fn handed_over(name: &str, running: &str) -> Bench {
        let bench = Bench::new(name, running);
        std::fs::create_dir_all(bench.update()).unwrap();
        keep_words(bench.update(), &words(&notice(7, "1.4.1", b"setup"))).unwrap();
        let under_way = UpdateUnderWay { from: version("1.4.0"), to: version("1.4.1") };
        change_update_record(bench.record().unwrap(), |record| record.under_way = Some(under_way)).unwrap();
        bench
    }

    #[test]
    fn the_new_version_says_once_that_it_came() {
        let mut bench = handed_over("settle_came", "1.4.1");
        let expected = Told::Updated { from: version("1.4.0"), notice: notice(7, "1.4.1", b"setup") };
        assert_eq!(bench.updater.begin().told, Some(expected));
        assert_eq!(load_update_record(bench.record()).under_way, None);
        assert_eq!(bench.updater.clear(), (true, None));
    }

    #[test]
    fn the_new_version_says_so_with_no_words_when_they_are_gone_or_not_signed() {
        let mut bench = handed_over("settle_wordless", "1.4.1");
        keep_words(bench.update(), b"forged").unwrap();
        let Some(Told::Updated { notice, .. }) = bench.updater.begin().told else { panic!("said") };
        assert_eq!((notice.version, notice.notes.as_str()), (version("1.4.1"), ""));
    }

    #[test]
    fn the_old_version_says_that_it_stayed_and_can_try_again() {
        let mut bench = handed_over("settle_stayed", "1.4.0");
        assert_eq!(bench.updater.begin().told, Some(Told::NotFinished(notice(7, "1.4.1", b"setup"))));
        assert_eq!(bench.updater.offers.len(), 1, "it can be downloaded again");
        assert_eq!(bench.updater.clear(), (true, None));
    }

    #[test]
    fn what_setup_put_back_and_said_itself_is_not_said_again() {
        let mut bench = handed_over("settle_skipped", "1.4.0");
        change_update_record(bench.record().unwrap(), |record| record.skipped = Some(version("1.4.1"))).unwrap();
        let begun = bench.updater.begin();
        assert_eq!((begun.told, begun.skipped), (None, Some(version("1.4.1"))));
        assert_eq!(load_update_record(bench.record()).under_way, None);
        let mut other = handed_over("settle_other", "1.5.0");
        assert_eq!(other.updater.begin().told, None, "neither of the two");
        assert_eq!(load_update_record(other.record()).under_way, None);
    }

    #[test]
    fn nothing_is_said_while_setup_is_open_and_its_last_word_counts() {
        for (name, running, puts_back) in [("settle_wait_new", "1.4.1", false), ("settle_wait_old", "1.4.0", false), ("settle_wait_back", "1.4.0", true)] {
            let mut bench = handed_over(name, running);
            bench.setup_runs(true);
            assert_eq!(bench.updater.begin().told, None, "{name}");
            assert_eq!(bench.updater.clear(), (false, None), "{name}");
            assert!(load_update_record(bench.record()).under_way.is_some(), "the next version to run settles it");
            if puts_back {
                change_update_record(bench.record().unwrap(), |record| record.skipped = Some(version("1.4.1"))).unwrap();
            }
            bench.setup_runs(false);
            let (cleared, told) = bench.updater.clear();
            assert!(cleared && told.is_some() != puts_back, "{name}: {told:?}");
            assert_eq!(bench.updater.clear(), (true, None), "{name}");
        }
    }

    #[test]
    fn what_was_left_is_cleared_once_no_setup_runs() {
        let mut bench = Bench::new("settle_clear", "1.4.1");
        let folder = make_waiting_folder(bench.update()).unwrap();
        std::fs::write(folder.join("Hexway-Setup-1.4.1.exe"), b"setup").unwrap();
        bench.setup_runs(true);
        assert!(!bench.updater.clear().0 && folder.exists());
        bench.setup_runs(false);
        assert!(bench.updater.clear().0 && !bench.update().exists());
    }
}
