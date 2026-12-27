//! A delete and its Undo over the store's worker and a scratch store: the
//! files stay while it can be undone, and are gone from the disk after,
//! however the wait ended.

use super::consent::SettledRecord;
use super::store_tests::Host;
use super::test_captures::{LIMITS, NOW, at, blobs, folder, keeper};
use crate::app::module_presence::{InstalledModules, RecordHealth};
use crate::config::ModuleSet;
use crate::config::scratch::ScratchDirectory;
use std::path::Path;
use std::time::{Duration, Instant};

/// A host that keeps the copies "one" and "two", their index written.
fn kept(folder: &Path) -> Host {
    let mut host = Host::new(folder);
    host.start_recording();
    host.copy("one");
    host.copy("two");
    host.side.hand_over(LIMITS, at(NOW));
    host.until(|asks| asks.free);
    host.side.save_history(at(NOW));
    host.until(|_| true);
    host
}

fn id_of(host: &Host, head: &str) -> u64 {
    let model = host.side.model.as_ref().expect("read");
    model.listed.items().iter().find(|item| item.head == head).expect("listed").id
}

fn heads(host: &Host) -> Vec<String> {
    host.side.model.as_ref().expect("read").listed.items().iter().map(|item| item.head.clone()).collect()
}

#[test]
fn an_undo_in_time_keeps_the_file_and_the_end_of_the_wait_takes_it_from_the_disk() {
    let scratch = ScratchDirectory::new("hold_undo");
    let mut host = kept(&folder(&scratch));
    let (start, one) = (Instant::now(), id_of(&host, "one"));
    host.side.hold_delete((one, 1), start, at(NOW));
    host.side.step_hold(start + Duration::from_secs(9), false, at(NOW));
    assert_eq!(blobs(&scratch), 2, "it can still be undone");
    assert_eq!(host.side.undo_delete(), Some(one));
    host.side.step_hold(start + Duration::from_secs(60), false, at(NOW));
    assert_eq!((host.side.undo_share(), host.side.undo_delete(), blobs(&scratch)), (None, None, 2));

    host.side.hold_delete((one, 1), start, at(NOW));
    host.side.step_hold(start + Duration::from_secs(60), true, at(NOW));
    assert!(host.side.undo_share().is_some(), "the pointer rests on its line");
    host.side.step_hold(start + Duration::from_secs(71), false, at(NOW));
    host.until(|_| true);
    assert_eq!((host.side.undo_share(), heads(&host), blobs(&scratch)), (None, vec!["two".to_owned()], 1));
    host.quit();
}

#[test]
fn the_next_delete_and_a_quit_each_erase_the_one_held() {
    let scratch = ScratchDirectory::new("hold_next");
    let mut host = kept(&folder(&scratch));
    let (one, two) = (id_of(&host, "one"), id_of(&host, "two"));
    host.side.hold_delete((one, 1), Instant::now(), at(NOW));
    host.side.hold_delete((two, 1), Instant::now(), at(NOW));
    host.until(|_| true);
    assert_eq!((heads(&host), blobs(&scratch)), (vec!["two".to_owned()], 1));
    host.quit();
    assert_eq!(blobs(&scratch), 0);
}

#[test]
fn hexboard_removed_while_hexway_runs_erases_the_one_held_and_closes_the_store() {
    let scratch = ScratchDirectory::new("hold_removed");
    let mut host = kept(&folder(&scratch));
    let one = id_of(&host, "one");
    host.side.hold_delete((one, 1), Instant::now(), at(NOW));
    let removed = InstalledModules { set: ModuleSet::WITH_HISTORY, health: RecordHealth::Read };
    assert!(host.side.follow_record(&SettledRecord::after(removed, || unreachable!("not added"))));
    host.side.close_removed(at(NOW));
    assert!(host.side.watch.is_none() && host.side.writer.is_none());
    let patience = Instant::now() + Duration::from_secs(30);
    while host.side.store.is_some() {
        assert!(Instant::now() < patience, "the worker ends");
        assert!(!host.side.store_retry_due(Instant::now()), "and none follows it");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.side.model.is_none() && !host.side.quitting);
    assert_eq!(blobs(&scratch), 1, "the delete was done");
    let kept = keeper(&folder(&scratch));
    let heads: Vec<_> = kept.model().listed.items().iter().map(|item| item.head.clone()).collect();
    assert_eq!(heads, ["two"], "the list was written");
}

#[test]
fn the_end_of_the_session_erases_the_one_held() {
    let scratch = ScratchDirectory::new("hold_session");
    let mut host = kept(&folder(&scratch));
    let save = host.side.store.as_ref().expect("runs").session_end_save(Duration::from_secs(30), || at(NOW));
    let one = id_of(&host, "one");
    host.side.hold_delete((one, 1), Instant::now(), at(NOW));
    save();
    assert_eq!(blobs(&scratch), 1);
    host.quit();
}

#[test]
fn a_delete_whose_store_ended_is_done_by_the_next_one() {
    let scratch = ScratchDirectory::new("hold_unsent");
    let folder = folder(&scratch);
    let mut host = kept(&folder);
    let one = id_of(&host, "one");
    host.quit();
    let mut next = Host::new(&folder);
    next.start_recording();
    let store = next.side.store.take();
    next.side.hold_delete((one, 1), Instant::now(), at(NOW));
    next.side.end_hold(at(NOW));
    assert_eq!(blobs(&scratch), 2);
    next.side.store = store;
    next.side.send_unsent(at(NOW));
    next.quit();
    assert_eq!(blobs(&scratch), 1);
}
