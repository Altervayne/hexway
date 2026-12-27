//! What each kind of install lets Hexboard do with a file that says to
//! record: nothing without Hexboard, and nothing before a yes in a copy that
//! is no install.

use super::store_worker::StoreWorker;
use super::test_captures::{NOW, at, folder, keeper, recording, take, text};
use super::watch_host::{HexboardSide, wanted_rules};
use crate::app::module_presence::{InstalledModules, RecordHealth};
use crate::app::standalone::AppRole;
use crate::config::scratch::ScratchDirectory;
use crate::config::{HexboardKey, HexboardSettings, HistoryOpens, Module, ModuleSet};
use crate::platform::{HEXPICK, HEXSNAP};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

const HEXBOARD: ModuleSet = ModuleSet::NONE.with(Module::Hexboard);
const OTHERS: ModuleSet = ModuleSet::WITH_HISTORY;

fn side(set: ModuleSet, health: RecordHealth) -> HexboardSide {
    HexboardSide::starting(AppRole::Hexway, InstalledModules { set, health })
}

fn recording_on() -> HexboardSettings {
    HexboardSettings { capture: true, answered: true, ..HexboardSettings::default() }
}

/// The person said no, or turned recording off.
fn turned_off() -> HexboardSettings {
    HexboardSettings { capture: false, ..recording_on() }
}

/// Take the steps a change of the settings takes, and say which of the store
/// and the watch began to start.
fn started(side: &mut HexboardSide, folder: &Path) -> (bool, bool) {
    let (store, watch) = (Cell::new(false), Cell::new(false));
    let settings = recording_on();
    if side.records(&settings) {
        side.open_store(Instant::now(), || {
            store.set(true);
            let folder = folder.to_owned();
            StoreWorker::spawn(move || keeper(&folder), || {})
        });
    }
    let rules = wanted_rules(AppRole::Hexway, side, &settings, &[], false);
    side.follow(rules, |_| {
        watch.set(true);
        Err(crate::platform::WatchRefused::ThreadFailed)
    });
    (store.get(), watch.get())
}

/// Every file under `folder`, with its bytes and when it was last written.
fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>, SystemTime)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("listed").map(|entry| entry.expect("read")) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let written = entry.metadata().expect("read").modified().expect("known");
            found.push((path.clone(), std::fs::read(&path).expect("read"), written));
        }
    }
    found.sort();
    found
}

/// A store holding one copy, closed.
fn kept_store(scratch: &ScratchDirectory) -> PathBuf {
    let folder = folder(scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("a copy kept before"), NOW);
    keeper.save(NOW);
    folder
}

#[test]
fn without_hexboard_nothing_starts_and_no_file_changes_though_the_file_says_to_record() {
    let scratch = ScratchDirectory::new("board_not_added");
    let folder = kept_store(&scratch);
    let before = files(&scratch.path);
    assert!(!before.is_empty(), "a history was kept");
    for (set, health) in [
        (ModuleSet::NONE, RecordHealth::Read),
        (OTHERS, RecordHealth::Read),
        (OTHERS, RecordHealth::Unreadable),
        (OTHERS, RecordHealth::UnderWay),
    ] {
        let mut side = side(set, health);
        assert_eq!(started(&mut side, &folder), (false, false), "{set:?}");
        // The way the panel would open the store is closed too.
        let opened = side.open_store(Instant::now(), || unreachable!("no worker starts"));
        assert!(!opened && side.store.is_none() && side.watch.is_none() && side.writer.is_none());
        assert!(!side.may_record(None, at(NOW)));
        assert!(side.answer(true).is_empty() && !side.records(&recording_on()), "no yes adds it");
    }
    assert_eq!(files(&scratch.path), before, "the store is as it was");
}

#[test]
fn an_install_with_hexboard_obeys_its_file() {
    let scratch = ScratchDirectory::new("board_added");
    let mut side = side(HEXBOARD, RecordHealth::Read);
    assert!(side.records(&recording_on()) && !side.asks_first());
    assert!(!side.records(&HexboardSettings::default()), "the file says no");
    let said = |yes: &str| [HexboardKey::Capture.operation(yes), HexboardKey::Answered.operation("true")];
    assert_eq!(side.answer(true), said("true"), "the install's yes is kept in its file");
    assert_eq!(side.answer(false), said("false"), "and so is its no");
    assert_eq!(started(&mut side, &folder(&scratch)), (true, true));
}

#[test]
fn the_panel_asks_until_it_was_answered_and_again_only_when_asked_to() {
    let scratch = ScratchDirectory::new("board_asks");
    let kept = kept_store(&scratch);
    for store_open in [false, true] {
        let mut side = side(HEXBOARD, RecordHealth::Read);
        if store_open {
            let folder = kept.clone();
            assert!(side.open_store(Instant::now(), || StoreWorker::spawn(move || keeper(&folder), || {})));
        }
        // Added, or added again: what is kept makes no difference.
        assert!(side.shows_ask(&HexboardSettings::default()));
        // An older file, or one edited by hand, was never asked for its yes.
        let unasked = HexboardSettings { capture: true, ..HexboardSettings::default() };
        assert!(side.shows_ask(&unasked) && !side.records(&unasked));
        assert!(!side.shows_ask(&turned_off()) && !side.records(&turned_off()), "the list, by the person's own choice");
        side.board.asking = true;
        assert!(side.shows_ask(&turned_off()), "asked for from the list");
        assert!(!side.shows_ask(&recording_on()), "it records already");
        side.answer(false);
        assert!(!side.shows_ask(&turned_off()));
    }
}

#[test]
fn an_ask_opened_from_the_list_ends_with_the_panel() {
    let closed = include_str!("panel_feed.rs").split_once("fn board_closed(").expect("defined").1.split_once("\n    }\n").expect("closed").0;
    assert!(closed.contains("(self.hexboard.board.escape_down, self.hexboard.board.asking) = (false, false);"));
    let mut side = side(HEXBOARD, RecordHealth::Read);
    side.board.asking = true;
    assert!(side.shows_ask(&turned_off()), "what Start's note goes by");
    side.board.asking = false;
    assert!(!side.shows_ask(&turned_off()));
}

#[test]
fn a_copy_that_is_no_install_records_only_after_a_yes_of_its_own() {
    let scratch = ScratchDirectory::new("board_copy");
    let mut side = side(ModuleSet::ALL, RecordHealth::NoInstall);
    assert!(side.is_added() && side.asks_first(), "the panel opens, and asks");
    assert_eq!(started(&mut side, &folder(&scratch)), (false, false), "an old yes in the file");
    // The panel, open, asks for the store at each refresh.
    assert!(!side.open_store(Instant::now(), || unreachable!("nothing kept is read before the yes")));
    assert!(side.shows_ask(&recording_on()));
    assert!(side.answer(false).is_empty() && !side.asks_first() && !side.shows_ask(&recording_on()), "a no is its own too");
    assert!(!side.records(&recording_on()), "the file's yes does not count for it");
    side.board.asking = true;
    assert!(side.shows_ask(&recording_on()));
    assert!(side.answer(true).is_empty(), "written nowhere: the file is the account's, the install's too");
    assert!(!side.asks_first());
    assert!(side.records(&HexboardSettings::default()), "its yes is its own");
    assert!(!side.shows_ask(&HexboardSettings::default()));
    assert_eq!(started(&mut side, &folder(&scratch)), (true, true));
    assert!(side.answer(false).is_empty() && !side.records(&recording_on()), "turned off again");
}

#[test]
fn while_setup_has_not_finished_the_panel_opens_on_its_list_and_nothing_is_recorded() {
    let scratch = ScratchDirectory::new("board_under_way");
    let folder = kept_store(&scratch);
    let mut side = side(ModuleSet::ALL, RecordHealth::UnderWay);
    assert!(side.answers_history(HistoryOpens::Hexboard, true) && side.waits_for_setup());
    assert_eq!(started(&mut side, &folder), (false, false));
    assert!(!side.shows_ask(&recording_on()) && !side.shows_ask(&HexboardSettings::default()), "a yes would start nothing");
    assert!(side.answer(true).is_empty() && !side.records(&recording_on()));
    assert!(side.open_store(Instant::now(), || StoreWorker::spawn(move || keeper(&folder), || {})), "what is kept can be read");
}

#[test]
fn the_clipboard_history_is_windows_own_without_hexboard() {

    for (set, health) in [(OTHERS, RecordHealth::Read), (OTHERS, RecordHealth::Unreadable)] {
        assert!(!side(set, health).answers_history(HistoryOpens::Hexboard, true), "{health:?}");
    }
    let added = side(HEXBOARD, RecordHealth::Read);
    assert!(added.answers_history(HistoryOpens::Hexboard, true));
    assert!(!added.answers_history(HistoryOpens::Windows, true), "as set");
    assert!(!added.answers_history(HistoryOpens::Hexboard, false), "no folder to keep one in");
}

#[test]
fn a_module_s_own_program_never_has_hexboard() {
    for program in [HEXPICK, HEXSNAP] {
        let every = InstalledModules { set: ModuleSet::ALL, health: RecordHealth::Read };
        assert!(!HexboardSide::starting(AppRole::Module(program), every).is_added());
    }
}
