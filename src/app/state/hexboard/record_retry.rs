//! The install's record read again while Hexway runs, when it could not be read
//! as Hexway started or Setup had not finished with it: a few tries over the
//! first minute, on the clock. Only Hexboard follows what it says then; every
//! other module stays as the start found it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::consent::SettledRecord;
use super::moment;
use super::watch_host::HexboardSide;
use crate::app::module_presence::{RecordHealth, installed_modules_again};
use crate::app::standalone::AppRole;
use crate::app::state::hexpick_files::SettingsFile;
use crate::config::Module;

/// When each try runs, from the first tick on.
const TRIES: [Duration; 5] =
    [Duration::from_secs(2), Duration::from_secs(5), Duration::from_secs(15), Duration::from_secs(30), Duration::from_secs(60)];

/// The tries still to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RecordRetry {
    /// The first tick; `None` before it.
    since: Option<Instant>,
    done: usize,
}

impl RecordRetry {
    /// The tries for a record found as `health` by `role`; `None` when it needs
    /// none.
    pub(super) fn after(role: AppRole, health: RecordHealth) -> Option<RecordRetry> {
        let unsettled = matches!(health, RecordHealth::Unreadable | RecordHealth::UnderWay);
        (unsettled && !role.is_module()).then_some(RecordRetry { since: None, done: 0 })
    }
}

impl HexboardSide {
    /// Whether a try runs at `now`.
    fn record_due(&mut self, now: Instant) -> bool {
        if self.quitting {
            return false;
        }
        let Some(retry) = &mut self.record else {
            return false;
        };
        let since = *retry.since.get_or_insert(now);
        let due = TRIES.get(retry.done).is_some_and(|after| now.duration_since(since) >= *after);
        retry.done += usize::from(due);
        due
    }

    /// Take the record as read again. Returns whether Hexboard's standing
    /// changed.
    fn settle_record(&mut self, read: &SettledRecord) -> bool {
        if read.is_final {
            self.record = None;
        }
        if self.record.is_some_and(|retry| retry.done == TRIES.len()) {
            self.record = None;
            eprintln!("hexway: install.ini did not settle: the clipboard is not recorded until Hexway starts again");
        }
        self.follow_record(read)
    }
}

impl AppState {
    /// Read the record again when a try is due, and have Hexboard follow it.
    pub(super) fn retry_install_record(&mut self) {
        if !self.hexboard.record_due(Instant::now()) {
            return;
        }
        let Some(read) = installed_modules_again() else {
            return;
        };
        // The others go by the start's guess until Hexway starts again.
        let others_right = read.set.with(Module::Hexboard) == self.modules.with(Module::Hexboard);
        if self.record_unread && read.health != RecordHealth::Unreadable && others_right {
            self.record_unread = false;
            self.refresh_settings_window();
        }
        let read = SettledRecord::after(read, || self.refresh_side_from_disk(SettingsFile::Hexboard));
        if !self.hexboard.settle_record(&read) {
            return;
        }
        if self.hexboard.is_added() {
            self.modules = self.modules.with(Module::Hexboard);
        } else {
            self.modules = self.modules.without(Module::Hexboard);
            self.close_board(true);
            self.hexboard.close_removed(moment());
        }
        self.sync_hexboard();
        self.refresh_board(false);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordRetry, SettledRecord, TRIES};
    use crate::app::module_presence::{InstalledModules, RecordHealth};
    use crate::app::standalone::AppRole;
    use crate::app::state::hexboard::HexboardSide;
    use crate::app::state::hexpick_files::HexpickSide;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{HEXBOARD_FILE, HexboardSettings, Module, ModuleSet, SettingsPaths};
    use crate::platform::HEXPICK;
    use std::time::{Duration, Instant};

    const HEXBOARD: ModuleSet = ModuleSet::NONE.with(Module::Hexboard);

    fn found(set: ModuleSet, health: RecordHealth) -> InstalledModules {
        InstalledModules { set, health }
    }

    fn side(installed: InstalledModules) -> HexboardSide {
        HexboardSide::starting(AppRole::Hexway, installed)
    }

    /// A record read as `health` after which the file reads too.
    fn settled(set: ModuleSet, health: RecordHealth) -> SettledRecord {
        SettledRecord::after(found(set, health), || true)
    }

    fn records(side: &HexboardSide) -> bool {
        side.records(&HexboardSettings { capture: true, answered: true, ..HexboardSettings::default() })
    }

    #[test]
    fn a_locked_record_is_read_again_over_the_first_minute_and_no_longer() {
        let mut side = side(found(ModuleSet::NONE, RecordHealth::Unreadable));
        let start = Instant::now();
        let mut tried = Vec::new();
        for second in 0..300 {
            if side.record_due(start + Duration::from_secs(second)) {
                tried.push(Duration::from_secs(second));
                assert!(!side.settle_record(&settled(ModuleSet::NONE, RecordHealth::Unreadable)));
            }
        }
        assert_eq!(tried, TRIES);
        assert!(!side.is_added() && !records(&side), "left off");
    }

    #[test]
    fn hexboard_comes_on_once_the_record_reads_and_lists_it() {
        let mut side = side(found(ModuleSet::NONE, RecordHealth::Unreadable));
        let start = Instant::now();
        side.record_due(start);
        assert!(side.record_due(start + TRIES[0]));
        assert!(side.settle_record(&settled(HEXBOARD, RecordHealth::Read)));
        assert!(side.is_added() && records(&side) && !side.asks_first());
        assert!(!side.record_due(start + TRIES[4]), "settled");
    }

    #[test]
    fn a_record_that_reads_without_hexboard_leaves_it_off_and_ends_the_tries() {
        let mut side = side(found(ModuleSet::NONE, RecordHealth::Unreadable));
        assert!(!side.settle_record(&settled(ModuleSet::WITH_HISTORY, RecordHealth::Read)));
        assert!(!side.is_added() && side.record.is_none());
    }

    #[test]
    fn setup_finishing_while_hexway_runs_is_followed_either_way() {
        for (left, added) in [(HEXBOARD, true), (ModuleSet::NONE, false)] {
            let mut side = side(found(HEXBOARD, RecordHealth::UnderWay));
            assert!(side.is_added() && !records(&side));
            assert!(!side.settle_record(&settled(HEXBOARD, RecordHealth::UnderWay)), "still at work");
            assert!(side.settle_record(&settled(left, RecordHealth::Read)));
            assert_eq!((side.is_added(), records(&side)), (added, added));
        }
    }

    /// Setup turns an old yes off before it finishes the record.
    #[test]
    fn a_yes_read_before_the_record_settled_does_not_count_after() {
        let scratch = ScratchDirectory::new("record_old_yes");
        let path = scratch.path.join("settings.ini");
        let write = |said: &str| std::fs::write(&path, format!("[history]\r\ncapture = {said}\r\nanswered = {said}\r\n")).expect("written");
        for before in [found(ModuleSet::NONE, RecordHealth::Unreadable), found(HEXBOARD, RecordHealth::UnderWay)] {
            write("true");
            let mut file = HexpickSide::new(HEXBOARD_FILE);
            file.load_from(Some(SettingsPaths { settings_file: path.clone(), backup_directory: None }));
            let mut side = side(before);
            assert!(file.board_settings().capture && !side.records(&file.board_settings()));
            // The file cannot be read: this try changes nothing.
            assert!(!side.settle_record(&SettledRecord::after(found(HEXBOARD, RecordHealth::Read), || false)));
            assert!(!records(&side) && side.record.is_some(), "tried again");
            write("false");
            let read = SettledRecord::after(found(HEXBOARD, RecordHealth::Read), || file.read_again().is_some() && file.makes_sense());
            assert!(side.settle_record(&read) && side.is_added());
            assert!(!side.records(&file.board_settings()), "it asks again");
            write("true");
            assert!(file.read_again().is_some() && side.records(&file.board_settings()), "a yes of its own counts");
        }
    }

    #[test]
    fn a_file_that_makes_no_sense_twice_is_never_taken_for_read() {
        let scratch = ScratchDirectory::new("record_garbled");
        let path = scratch.path.join("settings.ini");
        std::fs::write(&path, "[history]\r\ncapture = true\r\n").expect("written");
        let mut file = HexpickSide::new(HEXBOARD_FILE);
        file.load_from(Some(SettingsPaths { settings_file: path.clone(), backup_directory: None }));
        std::fs::write(&path, [0xFF, 0xFE, 0x00, 0x00]).expect("written");
        for _ in 0..2 {
            assert!(!(file.read_again().is_some() && file.makes_sense()));
        }
    }

    #[test]
    fn the_file_is_read_only_after_a_finished_record_that_lists_hexboard() {
        for (set, health) in [(ModuleSet::NONE, RecordHealth::Read), (HEXBOARD, RecordHealth::UnderWay), (HEXBOARD, RecordHealth::Unreadable)] {
            SettledRecord::after(found(set, health), || unreachable!("{health:?}"));
        }
        // At the start the record is read before the file is.
        let startup = include_str!("../startup.rs");
        let read = startup.find("HexboardSide::starting(role, installed)").expect("from the record");
        assert!(read < startup.find("self.load_hexpick_session();").expect("then the file"));
    }

    #[test]
    fn a_locked_record_that_turns_out_under_way_records_nothing_yet() {
        let mut side = side(found(ModuleSet::NONE, RecordHealth::Unreadable));
        assert!(side.settle_record(&settled(HEXBOARD, RecordHealth::UnderWay)));
        assert!(side.waits_for_setup() && !records(&side) && side.record.is_some());
    }

    #[test]
    fn a_settled_record_a_copy_and_a_module_s_own_program_try_nothing() {
        for health in [RecordHealth::Read, RecordHealth::NoInstall] {
            assert_eq!(RecordRetry::after(AppRole::Hexway, health), None, "{health:?}");
        }
        assert_eq!(RecordRetry::after(AppRole::Module(HEXPICK), RecordHealth::Unreadable), None);
    }
}
