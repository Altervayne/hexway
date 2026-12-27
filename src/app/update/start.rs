//! Setup's start: what was asked for is written down first, for the next
//! start to say how it ended, and Setup is started where Windows says the held
//! file is, with nothing beside it that it could load.

// -- Crate Imports --
use super::Updater;
use super::folder::{clear_waiting, holds_only};
use crate::config::{UpdateUnderWay, UpdateVersion};
use crate::ui::UpdateFailure;

impl Updater {
    /// Start the Setup held for `version`; the process it runs as.
    pub(super) fn start(&mut self, version: UpdateVersion) -> Result<u32, UpdateFailure> {
        // One that is gone is downloaded again on the next click.
        let held = self.held.as_ref().filter(|held| held.version == version).ok_or(UpdateFailure::NotSigned)?;
        let setup = held.setup.path().to_path_buf();
        let folder = setup.parent().ok_or(UpdateFailure::NotSigned)?.to_path_buf();
        if (self.reach.elevated)() {
            return Err(UpdateFailure::Administrator);
        }
        if (self.reach.setup_runs)() {
            return Err(UpdateFailure::SetupBlocked);
        }
        let under_way = UpdateUnderWay { from: self.running, to: version };
        let noted = self.note("start", |record| {
            record.under_way = Some(under_way);
            // It was asked for after all.
            record.skipped = record.skipped.filter(|skipped| *skipped != version);
        });
        if !noted {
            return Err(UpdateFailure::FolderClosed);
        }
        self.settled = true;
        let started = if holds_only(&folder, &version.setup_file()) {
            (self.reach.start)(&setup, &folder).map_err(|refused| {
                eprintln!("hexway: Windows did not start the update's Setup: {refused:?}");
                UpdateFailure::SetupBlocked
            })
        } else {
            eprintln!("hexway: another file lay beside the update's Setup, so it was not started");
            self.held = None;
            clear_waiting(&folder);
            Err(UpdateFailure::NotSigned)
        };
        if started.is_err() {
            self.forget_under_way();
        }
        started
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::update_harness::{Bench, notice, version};
    use super::super::{UpdateOutcome, UpdateRequest};
    use crate::config::{UpdateUnderWay, change_update_record, load_update_record};
    use crate::platform::StartRefused;
    use crate::ui::UpdateFailure;

    /// A bench that holds the Setup of 1.4.1.
    fn holding(name: &str) -> Bench {
        let mut bench = Bench::new(name, "1.4.0");
        bench.file(Ok(b"setup".to_vec()));
        assert_eq!(bench.download(&notice(7, "1.4.1", b"setup")), Some(Ok(())));
        bench
    }

    #[test]
    fn setup_starts_where_it_is_held_with_the_update_written_down_first() {
        let mut bench = holding("start_held");
        change_update_record(bench.record().unwrap(), |record| record.skipped = Some(version("1.4.1"))).unwrap();
        bench.start(Ok(42));
        assert_eq!(bench.updater.start(version("1.4.1")), Ok(42));
        let held = bench.updater.held.as_ref().unwrap().setup.path().to_path_buf();
        let under_way = Some(UpdateUnderWay { from: version("1.4.0"), to: version("1.4.1") });
        assert_eq!(bench.started(), [(held, under_way)], "written before it started");
        assert_eq!(load_update_record(bench.record()).skipped, None);
    }

    #[test]
    fn a_file_planted_beside_setup_stops_it_and_everything_there_goes() {
        let mut bench = holding("start_planted");
        let folder = bench.updater.held.as_ref().unwrap().setup.path().parent().unwrap().to_path_buf();
        std::fs::write(folder.join("version.dll"), b"planted").unwrap();
        bench.start(Ok(42));
        assert_eq!(bench.updater.start(version("1.4.1")), Err(UpdateFailure::NotSigned));
        assert!(bench.started().is_empty() && !folder.exists());
        assert_eq!(load_update_record(bench.record()).under_way, None);
    }

    #[test]
    fn a_start_windows_refuses_is_not_under_way_and_can_be_tried_again() {
        let mut bench = holding("start_refused");
        bench.start(Err(StartRefused::Blocked));
        assert_eq!(bench.updater.start(version("1.4.1")), Err(UpdateFailure::SetupBlocked));
        assert_eq!(load_update_record(bench.record()).under_way, None);
        bench.start(Ok(42));
        assert_eq!(bench.updater.start(version("1.4.1")), Ok(42));
    }

    #[test]
    fn nothing_starts_as_administrator_beside_another_setup_unheld_or_unwritten() {
        let mut bench = holding("start_kept_back");
        bench.start(Ok(42));
        assert_eq!(bench.updater.start(version("1.4.2")), Err(UpdateFailure::NotSigned));
        bench.elevated(true);
        assert_eq!(bench.updater.start(version("1.4.1")), Err(UpdateFailure::Administrator));
        bench.elevated(false);
        bench.setup_runs(true);
        assert_eq!(bench.updater.start(version("1.4.1")), Err(UpdateFailure::SetupBlocked));
        bench.setup_runs(false);
        bench.updater.places.record = None;
        assert_eq!(bench.updater.start(version("1.4.1")), Err(UpdateFailure::FolderClosed));
        assert!(bench.started().is_empty());
    }

    #[test]
    fn a_setup_that_ends_while_hexway_runs_is_no_longer_under_way() {
        let mut bench = holding("start_ended");
        // No process has this id.
        bench.start(Ok(u32::MAX - 3));
        let process = bench.updater.start(version("1.4.1")).unwrap();
        assert!(load_update_record(bench.record()).under_way.is_some());
        assert!(matches!(bench.serve(UpdateRequest::Watch(process)), UpdateOutcome::SetupEnded));
        assert_eq!(load_update_record(bench.record()).under_way, None);
    }
}
