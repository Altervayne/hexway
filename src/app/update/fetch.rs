//! The download of a Setup: what would stop it is looked for before a byte is
//! fetched, then the file goes into a folder made for it alone, and is held
//! from its check on. A download that fails or is given up leaves nothing.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::folder::{clear_waiting, keep_words, make_waiting_folder};
use super::pace::Pace;
use super::source::setup_address;
use super::{DownloadLink, Updater};
use crate::app::install_folder::PROBE_NAMES;
use crate::config::{UpdateNotice, UpdateVersion};
use crate::platform::{HeldSetup, HoldRefused, WebGetError, free_space};
use crate::ui::UpdateFailure;

/// Windows' error for a file another program holds.
const SHARING_VIOLATION: u32 = 32;
/// How often the card hears of the bytes received.
const PROGRESS_STEP: Duration = Duration::from_millis(100);
/// The waits for an antivirus that reads the new file, try by try.
const HOLD_PAUSES: [Duration; 10] = [Duration::from_millis(300); 10];

/// A Setup held for its version.
pub(super) struct HeldUpdate {
    pub(super) version: UpdateVersion,
    pub(super) sha256: [u8; 32],
    pub(super) setup: HeldSetup,
}

impl Updater {
    /// Download the Setup of `notice` and hold it; `None` when `link` or
    /// `stop` gave it up. One already held is there at once.
    pub(super) fn download(
        &mut self,
        notice: &UpdateNotice,
        link: &DownloadLink,
        stop: &AtomicBool,
        progress: &dyn Fn(),
    ) -> Option<Result<(), UpdateFailure>> {
        if self.held.as_ref().is_some_and(|held| (held.version, held.sha256) == (notice.version, notice.sha256)) {
            return Some(Ok(()));
        }
        self.held = None;
        let given_up = || link.cancelled.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed);
        let folder = match self.folder_for(notice) {
            Ok(folder) => folder,
            Err(why) => return Some(Err(why)),
        };
        let path = folder.join(notice.version.setup_file());
        let (pace, said) = (RefCell::new(Pace::starting(Instant::now())), Cell::new(Instant::now()));
        let halt = || {
            let now = Instant::now();
            if now.duration_since(said.get()) >= PROGRESS_STEP {
                said.set(now);
                progress();
            }
            given_up() || pace.borrow_mut().too_slow(link.received.load(Ordering::Relaxed), now)
        };
        let address = setup_address(&self.reach.source, notice.version);
        let held = (self.reach.file)(&address, &path, notice.size, &link.received, &halt)
            .map_err(|error| fetch_failure(&error))
            .and_then(|()| hold(&path, &folder, notice));
        match held {
            Ok(setup) if !given_up() => {
                self.held = Some(HeldUpdate { version: notice.version, sha256: notice.sha256, setup });
                self.keep_words_of(notice.version);
                Some(Ok(()))
            }
            // Let go first: a file held is not removed.
            other => {
                let why = other.map(drop);
                clear_waiting(&folder);
                why.err().filter(|_| !given_up()).map(Err)
            }
        }
    }

    /// The new folder for the Setup of `notice`, once nothing speaks against
    /// it: Setup refuses an administrator, and needs both folders and room.
    fn folder_for(&mut self, notice: &UpdateNotice) -> Result<PathBuf, UpdateFailure> {
        if (self.reach.elevated)() {
            return Err(UpdateFailure::Administrator);
        }
        let closed = UpdateFailure::FolderClosed;
        let install = self.places.install.clone().filter(|folder| takes_files(folder)).ok_or(closed)?;
        let update = self.places.update.clone().ok_or(closed)?;
        self.clear();
        let programs = size_of_files(&install);
        let one_drive = install.components().next() == update.components().next();
        let short = |folder: &Path, needed: u64| free_space(folder).is_some_and(|free| free < needed);
        let beside = if one_drive { programs } else { 0 };
        if short(&update, notice.size.saturating_add(beside)) || short(&install, programs) {
            return Err(UpdateFailure::NoRoom);
        }
        make_waiting_folder(&update).map_err(|reason| {
            eprintln!("hexway: no folder for the update: {reason}");
            closed
        })
    }

    /// Keep what `version` says of itself, for the next start.
    fn keep_words_of(&self, version: UpdateVersion) {
        let words = self.offers.iter().find(|offer| offer.notice.version == version).map(|offer| &offer.words);
        if let (Some(words), Some(root)) = (words, &self.places.update)
            && let Err(reason) = keep_words(root, words)
        {
            eprintln!("hexway: the update's words were not kept: {reason}");
        }
    }
}

/// Hold the file just fetched, waiting a moment for a program that reads it
/// first.
fn hold(path: &Path, folder: &Path, notice: &UpdateNotice) -> Result<HeldSetup, UpdateFailure> {
    let mut pauses = HOLD_PAUSES.iter();
    loop {
        match (HeldSetup::check(path, folder, notice.size, &notice.sha256), pauses.next()) {
            (Ok(held), _) => return Ok(held),
            (Err(HoldRefused::Unreadable(SHARING_VIOLATION)), Some(pause)) => std::thread::sleep(*pause),
            // An antivirus took it, or will not let it be read.
            (Err(HoldRefused::Unreadable(_)), _) => return Err(UpdateFailure::SetupBlocked),
            (Err(HoldRefused::NotAFile | HoldRefused::Elsewhere | HoldRefused::WrongSize | HoldRefused::WrongHash), _) => {
                return Err(UpdateFailure::NotSigned);
            }
        }
    }
}

fn fetch_failure(error: &WebGetError) -> UpdateFailure {
    match error {
        WebGetError::ProxyPassword => UpdateFailure::ProxyPassword,
        WebGetError::TooLarge => UpdateFailure::NotSigned,
        WebGetError::DiskFull => UpdateFailure::NoRoom,
        WebGetError::File(_) => UpdateFailure::FolderClosed,
        // Too slow a minute among them.
        _ => UpdateFailure::ConnectionLost,
    }
}

/// Whether `folder` takes a new file, with the name Setup's own check writes,
/// which repair and uninstall know to remove.
fn takes_files(folder: &Path) -> bool {
    let probe = folder.join(PROBE_NAMES[0]);
    let _ = std::fs::remove_file(&probe);
    let made = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe);
    made.is_ok() && std::fs::remove_file(&probe).is_ok()
}

/// The bytes of the files directly in `folder`: Setup puts as much beside the
/// programs before it swaps them.
fn size_of_files(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries.flatten().filter_map(|entry| entry.metadata().ok()).filter(std::fs::Metadata::is_file).map(|file| file.len()).sum()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::DownloadLink;
    use super::super::folder::kept_words;
    use super::super::update_harness::{Bench, notice, words};
    use crate::platform::WebGetError;
    use crate::ui::UpdateFailure;
    use std::sync::atomic::Ordering;

    const SETUP: &[u8] = b"the whole setup";

    /// The waiting folders under the bench's update folder.
    fn waiting(bench: &Bench) -> usize {
        std::fs::read_dir(bench.update()).map_or(0, |entries| entries.flatten().filter(|entry| entry.path().is_dir()).count())
    }

    #[test]
    fn a_setup_is_fetched_from_its_own_release_and_held_and_its_words_are_kept() {
        let mut bench = Bench::new("fetch_whole", "1.4.0");
        let offered = notice(7, "1.4.1", SETUP);
        bench.answer(Ok(words(&offered)));
        bench.ask().unwrap();
        bench.file(Ok(SETUP.to_vec()));
        assert_eq!(bench.download(&offered), Some(Ok(())));
        assert_eq!(bench.asked()[1], "https://test/releases/download/v1.4.1/Hexway-Setup-1.4.1.exe");
        let held = bench.updater.held.as_ref().unwrap().setup.path().to_path_buf();
        assert!(held.ends_with("Hexway-Setup-1.4.1.exe") && std::fs::remove_file(&held).is_err());
        assert_eq!(kept_words(bench.update()), Some(words(&offered)));
        assert_eq!(bench.download(&offered), Some(Ok(())), "there already");
        assert_eq!(bench.asked().len(), 2, "nothing is fetched again");
        assert!(bench.updater.clear().0 && held.exists(), "this run's own is not cleared");
    }

    #[test]
    fn a_file_that_is_not_the_one_signed_is_refused_and_nothing_stays() {
        let mut bench = Bench::new("fetch_forged", "1.4.0");
        let offered = notice(7, "1.4.1", SETUP);
        for forged in [&b"the whole SETUP"[..], b"short"] {
            bench.file(Ok(forged.to_vec()));
            assert_eq!(bench.download(&offered), Some(Err(UpdateFailure::NotSigned)));
            assert!(bench.updater.held.is_none() && waiting(&bench) == 0);
        }
    }

    #[test]
    fn each_failed_fetch_says_why_and_leaves_nothing() {
        let mut bench = Bench::new("fetch_failed", "1.4.0");
        for (error, why) in [
            (WebGetError::NoNetwork(12007), UpdateFailure::ConnectionLost),
            (WebGetError::NotSecure(12175), UpdateFailure::ConnectionLost),
            (WebGetError::Status(404), UpdateFailure::ConnectionLost),
            (WebGetError::Cut, UpdateFailure::ConnectionLost),
            (WebGetError::Stopped, UpdateFailure::ConnectionLost),
            (WebGetError::ProxyPassword, UpdateFailure::ProxyPassword),
            (WebGetError::TooLarge, UpdateFailure::NotSigned),
            (WebGetError::DiskFull, UpdateFailure::NoRoom),
            (WebGetError::File(5), UpdateFailure::FolderClosed),
        ] {
            bench.file(Err(error));
            assert_eq!(bench.download(&notice(7, "1.4.1", SETUP)), Some(Err(why)), "{error:?}");
            assert_eq!(waiting(&bench), 0, "{error:?}");
        }
    }

    #[test]
    fn a_download_given_up_says_nothing_and_leaves_nothing() {
        let mut bench = Bench::new("fetch_given_up", "1.4.0");
        bench.file(Ok(SETUP.to_vec()));
        let link = DownloadLink::default();
        link.cancel();
        assert_eq!(bench.download_with(&notice(7, "1.4.1", SETUP), &link), None, "the fetch is told to stop");
        assert!(bench.updater.held.is_none() && waiting(&bench) == 0);
    }

    #[test]
    fn nothing_is_fetched_where_setup_could_not_install() {
        let mut bench = Bench::new("fetch_refused", "1.4.0");
        let offered = notice(7, "1.4.1", SETUP);
        bench.file(Ok(SETUP.to_vec()));
        bench.elevated(true);
        assert_eq!(bench.download(&offered), Some(Err(UpdateFailure::Administrator)));
        bench.elevated(false);
        let huge = crate::config::UpdateNotice { size: 1 << 50, ..offered.clone() };
        assert_eq!(bench.download(&huge), Some(Err(UpdateFailure::NoRoom)));
        let install = bench.updater.places.install.replace(bench.update().join("gone"));
        assert_eq!(bench.download(&offered), Some(Err(UpdateFailure::FolderClosed)));
        bench.updater.places.install = install;
        let outside = bench.link_the_update_folder();
        assert_eq!(bench.download(&offered), Some(Err(UpdateFailure::FolderClosed)), "a link");
        assert_eq!(std::fs::read_dir(outside).unwrap().count(), 0);
        assert!(bench.asked().is_empty());
    }

    #[test]
    fn the_bytes_received_are_followed() {
        let mut bench = Bench::new("fetch_followed", "1.4.0");
        bench.file(Ok(SETUP.to_vec()));
        let link = DownloadLink::default();
        bench.download_with(&notice(7, "1.4.1", SETUP), &link);
        assert_eq!(link.received.load(Ordering::Relaxed), SETUP.len() as u64);
    }
}
