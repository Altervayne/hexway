//! Files dragged onto the shelf and off it: what a drop brings, how far a drag
//! off has come, and, read in the source, what ends one and who keeps the
//! front.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::content::Notice;
use super::dragging::{DragStage, DraggedFile};
use super::receiving::{any_lies_in, dropped_paths};
use super::stand_tests::{body, in_order};
use crate::config::{MOST_SHELF_FILES, ShelfChange, ShelfRecord};
use crate::hexboard::drop_files;
use crate::platform::PastedFiles;

const RECEIVING: &str = include_str!("receiving.rs");
const DRAGGING: &str = include_str!("dragging.rs");
const CARD: &str = include_str!("card.rs");

fn dropped(paths: &[String]) -> Result<Vec<PathBuf>, Notice> {
    let wide: Vec<Vec<u16>> = paths.iter().map(|path| path.encode_utf16().collect()).collect();
    dropped_paths(PastedFiles::List(drop_files::build(&wide).expect("a list")))
}

#[test]
fn a_drop_brings_what_a_paste_does_and_says_no_in_its_own_words() {
    let paths = ["C:\\a.txt".to_owned(), "\\\\server\\share\\Photos".to_owned()];
    assert_eq!(dropped(&paths), Ok(paths.iter().map(PathBuf::from).collect()));
    assert_eq!(dropped(&[]), Err(Notice::FilesOnly));
    for unread in [PastedFiles::Unread, PastedFiles::List(vec![1, 2, 3])] {
        assert_eq!(dropped_paths(unread), Err(Notice::NotDropped), "nothing about a clipboard");
    }
}

#[test]
fn a_drop_past_the_most_is_said_and_one_of_what_is_there_moves_it_first() {
    let mut record = ShelfRecord::default();
    let mut put = |paths: &[String]| Notice::of(ShelfChange::Put { paths: dropped(paths).expect("files"), now: 7 }.apply(&mut record));
    let named = |index: usize| format!("C:\\{index}.txt");
    let many: Vec<String> = (0..MOST_SHELF_FILES).map(named).collect();
    assert_eq!(put(&many), None);
    assert_eq!(put(&[named(9)]), None, "it is there already");
    assert_eq!(put(&[named(500)]), Some(Notice::Full));
    assert_eq!(record.files().count(), MOST_SHELF_FILES);
    assert!(record.has(Path::new("C:\\9.txt")) && !record.has(Path::new("C:\\500.txt")));
}

#[test]
fn a_drag_begins_with_its_own_answer_alone_and_one_at_a_time() {
    let mut dragged = DraggedFile::default();
    let path = PathBuf::from("C:\\a.txt");
    let ask = |dragged: &mut DraggedFile| dragged.ask(path.clone(), false).map(|(number, _)| number);
    let first = ask(&mut dragged).expect("a drag");
    assert!(dragged.is(&path) && ask(&mut dragged).is_none());
    assert_eq!(dragged.next(Vec::new()), None);
    assert!(dragged.forget() && !dragged.forget() && !dragged.is(&path), "the button came up first");
    assert_eq!(dragged.next(vec![(first, Ok(vec![0, 0]))]), None, "a late answer drags nothing");
    let second = ask(&mut dragged).expect("another");
    assert_eq!(dragged.next(vec![(first, Ok(vec![0, 0]))]), None);
    assert_eq!(dragged.next(vec![(second, Ok(vec![0, 0]))]), Some(Ok(vec![0, 0])));
    assert!(matches!(dragged.stage, DragStage::Runs(..)) && dragged.is(&path));
    assert!(!dragged.forget(), "one that runs is ended by its stop");
    assert!(!dragged.end(&[first]) && dragged.is(&path) && dragged.end(&[second]) && !dragged.is(&path));
    let third = ask(&mut dragged).expect("a third");
    assert_eq!(dragged.next(vec![(third, Err(0x8007_0002))]), Some(Err(0x8007_0002)));
    assert!(matches!(dragged.stage, DragStage::None), "a file that is gone is not dragged");
}

#[test]
fn a_dead_drive_holds_a_few_threads_at_most() {
    let mut dragged = DraggedFile::default();
    let mut asking = Vec::new();
    let share = || PathBuf::from("\\\\gone\\share\\a.txt");
    while let Some((_, held)) = dragged.ask(share(), true) {
        asking.push(held);
        dragged.forget();
        assert!(asking.len() < 10);
    }
    assert_eq!(asking.len(), 4);
    assert!(dragged.ask(PathBuf::from("C:\\a.txt"), false).is_some(), "a file on a disk is dragged all the same");
    dragged.forget();
    asking.pop();
    assert!(dragged.ask(share(), true).is_some(), "again once one has answered");
}

#[test]
fn what_a_drop_opens_never_takes_the_front_from_the_program_it_came_from() {
    for name in ["fn follow_drag_on_notch(", "fn show_drag(", "fn take_drop(", "fn open_unfocused_card("] {
        let body = body(RECEIVING, name);
        for front in ["set_activatable", "show_activated", "take_keyboard_focus", "bring_card_to_front", "open_shelf_card"] {
            assert!(!body.contains(front), "{name} {front}");
        }
    }
    in_order(body(RECEIVING, "fn take_drop("), &["end_drag(", "self.bring_to_shelf(dropped_paths(dropped));", "self.shelf.notice.is_none() && any_lies_in(&self.shelf.first_paths(kept), &temporary_folders())", "self.open_unfocused_card();"]);
    in_order(body(CARD, "fn on_shelf_activation("), &["if in_front {", "} else if !self.shelf.unfocused {", "self.close_shelf_card(false);"]);
    in_order(body(CARD, "fn close_shelf_card("), &["self.shelf.unfocused = false;"]);
    in_order(body(RECEIVING, "fn follow_unfocused_card("), &["MouseEvent::Exited =>", "LEFT_TIMER", "MouseEvent::Pressed", "self.bring_card_to_front(return_to)"]);
    in_order(body(RECEIVING, "fn follow_unfocused_card("), &["if !self.bring_card_to_front(return_to) {", "(self.shelf.unfocused, self.shelf.return_to) = (true, None);", "handle.set_activatable(false);"]);
    in_order(body(RECEIVING, "fn close_left_card("), &["self.shelf_drag_runs()", "return;", "handle.is_under(point)", "self.close_shelf_card(false);"]);
}

#[test]
fn the_notch_hears_its_drags_first_and_the_bars_keep_their_own_target() {
    in_order(body(include_str!("../drag_hover.rs"), "fn on_drag_hovered("), &["self.follow_drag_on_notch();", "take_drag_hover()"]);
    assert!(include_str!("mod.rs").contains("_drop_target: register_file_drop_target(handle)"));
    assert!(include_str!("../bar_instance.rs").contains("DropTargetRegistration::register("));
    in_order(body(RECEIVING, "fn follow_drag_on_notch("), &["take_dropped_files()", "take_file_drag()", "self.show_drag(drag == FileDrag::Over);"]);
}

#[test]
fn a_drag_off_runs_outside_every_handler_and_holds_nothing_of_the_card() {
    let run = body(DRAGGING, "fn run_shelf_drag(");
    in_order(run, &["run_outside_handler(move ||", "drag_file_out(&list, &stop);", ".push(number);", "WorkResultsReady"]);
    let closure = &run[run.find("move ||").expect("it")..run.find("});").expect("its end")];
    assert!(!closure.contains("handle") && !closure.contains("self"), "the notch's window may go meanwhile");
    assert_eq!(DRAGGING.matches("drag_file_out(").count(), 1);
    in_order(body(DRAGGING, "fn ask_to_drag("), &["thread::Builder", "file_id_list(&path)"]);
    in_order(body(DRAGGING, "fn drain_shelf_drag("), &["self.shelf.dragged.end(&ended)", "self.look_at_shelf();", "LOOK_TIMER, LOOK_WAIT"]);
    in_order(body(CARD, "fn on_card_mouse("), &["CardPointer::Released(_) | CardPointer::Left", "self.forget_shelf_drag();", "self.act_on_card_outcome(outcome);"]);
}

#[test]
fn what_takes_the_notch_the_screens_or_the_session_away_ends_a_drag_off() {
    let stops = "self.stop_shelf_drag();";
    in_order(body(include_str!("stand.rs"), "fn drop_notch("), &["self.close_shelf_card(true);", stops, "self.shelf.notch = None;"]);
    in_order(body(include_str!("../topology.rs"), "fn begin_topology_settle("), &["self.close_shelf_card(true);", stops]);
    in_order(body(include_str!("../quit.rs"), "fn end_the_loop(&mut self) {"), &[stops, "self.runs.quit_asked = true;", "self.exit_after_recordings();"]);
    in_order(include_str!("../tick_work.rs"), &["SystemEvent::SessionLocked | SystemEvent::SessionUnlocked | SystemEvent::Suspending => {", stops]);
    in_order(body(DRAGGING, "fn stop_shelf_drag("), &["stop.ask();", "self.forget_shelf_drag();"]);
    assert!(!body(CARD, "fn close_shelf_card(").contains("shelf_drag"), "a drag goes on once its target came to the front");
    assert!(!body(include_str!("../shell_restart.rs"), "fn renew_after_shell_restart(").contains("shelf_drag"), "nor does a restarted Explorer end it");
    // The end of a drag is heard after a quit asked meanwhile.
    in_order(body(include_str!("../work_drain.rs"), "fn drain_work_results("), &["if self.runs.quit_asked", "return self.exit_after_recordings();", "self.drain_shelf_files();"]);
}

#[test]
fn a_file_in_the_temp_folder_is_told_apart_by_its_name_in_either_case() {
    let folders = ["C:\\Users\\LONGNA~1\\AppData\\Local\\Temp\\", "C:\\Users\\long name\\AppData\\Local\\Temp"].map(PathBuf::from);
    let lies = |path: &str| any_lies_in(&[PathBuf::from(path)], &folders);
    assert!(lies("C:\\Users\\LONGNA~1\\AppData\\Local\\Temp\\7zO1\\plan.pdf") && lies("c:\\users\\Long Name\\appdata\\local\\temp\\a"));
    for elsewhere in ["C:\\Users\\long name\\AppData\\Local\\Temp", "C:\\Users\\long name\\AppData\\Local\\Temporary\\a", "D:\\Temp\\a.txt"] {
        assert!(!lies(elsewhere), "{elsewhere}");
    }
}

#[test]
fn a_very_long_drop_is_looked_at_for_temporary_files_no_further_than_the_shelf_keeps() {
    let temp = [PathBuf::from("C:\\Temp")];
    let mut record = ShelfRecord::default();
    let mut put = |paths: Vec<PathBuf>| {
        let taken = ShelfChange::Put { paths, now: 7 }.apply(&mut record);
        let first: Vec<PathBuf> = record.files().take(taken.kept).map(|file| file.path.clone()).collect();
        (Notice::of(taken), first)
    };
    // The same two files again and again: no notice stands, and two are looked at.
    let twins = (0..100_000).map(|index| PathBuf::from(["C:\\Temp\\a.txt", "C:\\b.txt"][index % 2])).collect();
    let (notice, first) = put(twins);
    assert_eq!((notice, first.len(), any_lies_in(&first, &temp)), (None, 2, true));
    let (_, first) = put(vec![PathBuf::from("C:\\b.txt")]);
    assert!(!any_lies_in(&first, &temp), "one that was there before is not said again");
    let (notice, first) = put((0..100_000).map(|index| PathBuf::from(format!("C:\\Temp\\{index}"))).collect());
    assert_eq!((notice, first.len()), (Some(Notice::Full), MOST_SHELF_FILES - 2), "said instead, with no look");
}
