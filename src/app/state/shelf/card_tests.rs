//! What a paste and a look make of the shelf, the keys the card hears, and,
//! read in the source, how it opens, everything that closes it, and what waits
//! while its file dialog is up.

// -- Std Imports --
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::bring::pasted_paths;
use super::card::card_key;
use super::content::{Notice, shown_name, slot_of};
use super::stand::fills;
use super::saving::{Heard, Kept};
use crate::app::settings_writer::shelf_save::ShelfSaved;
use crate::config::{MOST_SHELF_FILES, ShelfChange, ShelfFile, ShelfRecord, Taken};
use crate::hexboard::drop_files;
use crate::locale::Catalog;
use crate::platform::{Key, KeyEvent, KeyModifiers, PastedFiles, PathPresence, ScreenRectangle, SeenFile};
use crate::ui::{CardKey, IconOf};

const CARD: &str = include_str!("card.rs");
const BRING: &str = include_str!("bring.rs");

/// The function that begins with `name` in `source`.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
    &from[..from.find("\n    }\n").expect("its end")]
}

fn in_order(body: &str, calls: &[&str]) {
    let mut from = 0;
    for call in calls {
        let at = body[from..].find(call).unwrap_or_else(|| panic!("{call} after {from} in {body}"));
        from += at + call.len();
    }
}

#[test]
fn a_paste_takes_files_and_folders_as_they_are_named_and_says_no_to_anything_else() {
    let paths = ["C:\\Users\\a\\%TEMP% caf\u{E9}.pdf", "D:\\Photos"];
    let wide: Vec<Vec<u16>> = paths.iter().map(|path| Path::new(path).as_os_str().encode_wide().collect()).collect();
    let list = drop_files::build(&wide).expect("a list");
    assert_eq!(pasted_paths(PastedFiles::List(list)), Ok(paths.map(PathBuf::from).to_vec()));
    assert_eq!(pasted_paths(PastedFiles::NoFiles), Err(Notice::FilesOnly), "text or a picture");
    assert_eq!(pasted_paths(PastedFiles::Unread), Err(Notice::NotRead));
    assert_eq!(pasted_paths(PastedFiles::List(vec![1, 2, 3])), Err(Notice::NotRead));
}

#[test]
fn a_paste_of_what_is_there_moves_it_first_and_one_too_many_is_said() {
    let mut record = ShelfRecord::default();
    let put = |record: &mut ShelfRecord, names: &[String]| {
        Notice::of(ShelfChange::Put { paths: names.iter().map(PathBuf::from).collect(), now: 7 }.apply(record))
    };
    let named = |index: usize| format!("C:\\{index}.txt");
    assert_eq!(put(&mut record, &[named(0), named(1)]), None);
    assert_eq!(put(&mut record, &[named(1).to_uppercase()]), None);
    assert_eq!(record.files().count(), 2, "moved, not doubled");
    assert_eq!(shown_name(&record.files().next().expect("a file").path), "1.TXT");
    let many: Vec<String> = (2..=MOST_SHELF_FILES).map(named).collect();
    assert_eq!(put(&mut record, &many), Some(Notice::Full));
    assert_eq!(record.files().count(), MOST_SHELF_FILES);
    assert_eq!(Notice::of(Taken { kept: 1, over: 0, refused: 1 }), Some(Notice::NotKept));
}

#[test]
fn what_the_file_held_shows_once_no_change_is_on_its_way_and_a_failed_save_is_said() {
    let put = |name: &str| ShelfChange::Put { paths: vec![PathBuf::from(format!("C:\\{name}"))], now: 7 };
    let mut file = ShelfRecord::default();
    put("theirs").apply(&mut file);
    let mut kept = Kept::open(None);
    let mut answers = Vec::new();
    for name in ["a", "b", "c"] {
        kept.send(Some(&put(name)));
        let taken = put(name).apply(&mut file);
        answers.push(ShelfSaved { record: file.clone(), taken, waits: false, unread: false });
    }
    let (last, first) = (answers.pop().expect("three"), answers);
    assert_eq!(kept.hear(first), Some(Heard { found: false, notice: None, turned: false, saved: true }));
    assert_eq!(kept.record.files().count(), 3, "the third is still on its way, so nothing flickers off");
    assert_eq!(kept.hear(vec![last]), Some(Heard { found: true, notice: None, turned: false, saved: true }));
    assert_eq!(kept.record, file);
    kept.send(Some(&put("d")));
    let shown = kept.record.clone();
    let failed = ShelfSaved { record: shown.clone(), taken: Taken::default(), waits: true, unread: false };
    assert_eq!(kept.hear(vec![failed]), Some(Heard { found: false, notice: Some(Notice::NotSaved), turned: false, saved: false }));
    assert_eq!((kept.record.clone(), kept.hear(Vec::new())), (shown, None), "the change stays on the shelf");
}

#[test]
fn a_list_that_could_not_be_read_is_read_again_as_the_card_opens_and_shows_once_it_was() {
    let mut kept = Kept::open(None);
    kept.unread = true;
    let mut file = ShelfRecord::default();
    ShelfChange::Put { paths: vec![PathBuf::from("C:\\a")], now: 7 }.apply(&mut file);
    let answer = |record: &ShelfRecord, unread| vec![ShelfSaved { record: record.clone(), taken: Taken::default(), waits: false, unread }];
    kept.send(None);
    assert_eq!(kept.hear(answer(&ShelfRecord::default(), true)), Some(Heard { saved: true, ..Heard::default() }), "still not, and no save failed");
    kept.send(None);
    assert_eq!(kept.hear(answer(&file, false)), Some(Heard { found: true, turned: true, saved: true, notice: None }));
    assert!(!kept.unread && kept.record == file);
    in_order(body(CARD, "fn open_shelf_card("), &["if !self.bring_card_to_front(return_to) {", "return;", "self.look_at_shelf();", "self.read_shelf_again();"]);
    assert!(body(include_str!("content.rs"), "fn content(").contains("self.notice.or(self.copying.notice()).or(unread)"));
}

#[test]
fn a_look_dims_only_what_is_certainly_gone_and_asks_for_no_icon_where_nothing_answers() {
    let file = ShelfFile { path: PathBuf::from("C:\\a\\Plan.pdf"), added: Some(0), own_copy: false };
    let slot = |presence, bytes| slot_of(&file, Some(SeenFile { presence, bytes, written: Some(5) }), (120, 0), Catalog::english());
    let there = slot(PathPresence::Present, Some(2048));
    assert_eq!((there.gone, there.detail[0].as_str()), (false, "2 KB, 2 min ago"));
    assert_eq!(there.icon, Some(IconOf::File("C:\\a\\Plan.pdf".to_owned())));
    let gone = slot(PathPresence::Missing, None);
    assert_eq!((gone.gone, gone.icon.is_none(), gone.detail), (true, true, vec!["Moved or deleted".to_owned()]));
    assert!(slot(PathPresence::DriveUnavailable, None).gone);
    assert!(slot(PathPresence::Folder, None).folder);
    for silent in [slot(PathPresence::Unknown, None), slot_of(&file, None, (120, 0), Catalog::english())] {
        assert!(!silent.gone && silent.icon.is_none(), "not known to be gone");
        assert_eq!(silent.detail, ["2 min ago"]);
    }
}

#[test]
fn a_name_that_turns_text_around_shows_its_real_ending() {
    assert_eq!(shown_name(Path::new("C:\\invoice\u{202E}fdp.exe")), "invoicefdp.exe");
    assert_eq!(shown_name(Path::new("C:\\photo.png\u{2067}\t.scr")), "photo.png .scr");
    assert_eq!(shown_name(Path::new("D:\\")), "D:\\", "a whole drive");
}

#[test]
fn the_card_hears_its_keys_and_a_held_one_acts_once() {
    let press = |key, repeat, control, shift| card_key(KeyEvent::Pressed { key, repeat, modifiers: KeyModifiers { control, shift, ..KeyModifiers::default() } }, false);
    assert_eq!(press(Key::Tab, false, false, false), Some(CardKey::Next));
    assert_eq!(press(Key::Tab, true, false, true), Some(CardKey::Back));
    assert_eq!(press(Key::ArrowRight, true, false, false), Some(CardKey::Right));
    assert_eq!(press(Key::Escape, false, false, false), Some(CardKey::Close));
    assert_eq!([false, true].map(|held| card_key(KeyEvent::Character(' '), held)), [Some(CardKey::Press), None], "Space is held on Clear");
    assert_eq!(card_key(KeyEvent::Character('v'), false), None);
    for (key, control, act) in [(Key::Enter, false, CardKey::Press), (Key::Delete, false, CardKey::Remove), (Key::Letter('V'), true, CardKey::Paste), (Key::Letter('Z'), true, CardKey::Undo)] {
        assert_eq!((press(key, false, control, false), press(key, true, control, false)), (Some(act), None), "{key:?}");
    }
}

#[test]
fn a_window_is_over_the_notch_by_the_screen_its_middle_is_on() {
    let screen = |left| ScreenRectangle { left, top: 0, right: left + 1920, bottom: 1080 };
    let maximized = ScreenRectangle { left: -8, top: 24, right: 1928, bottom: 1088 };
    assert!(fills(maximized, screen(0)) && !fills(maximized, screen(1920)) && !fills(maximized, screen(-1920)));
}

#[test]
fn the_front_is_read_before_the_press_closes_anything_and_given_back_only_by_a_card_that_has_it() {
    let pointer = include_str!("pointer.rs");
    in_order(body(pointer, "fn on_notch_mouse("), &["self.shelf.press = Some(self.front_at_press());", "self.on_bar_mouse_input(bar, event);", "self.open_shelf_card(return_to);"]);
    in_order(body(CARD, "fn bring_card_to_front("), &["set_activatable(true)", "show_activated()", "take_keyboard_focus()", "is_foreground()", "self.keep_notch_under_its_bar();"]);
    in_order(body(CARD, "fn open_shelf_card("), &["if !self.bring_card_to_front(return_to) {", "self.close_shelf_card(false);", "if !matches!(foreground(), Foreground::Window(_)) {", "self.give_front_back(return_to);", "return;"]);
    in_order(body(CARD, "fn close_shelf_card("), &["self.shelf_dialog_up()", ".fold(", "if give_back && handle.is_foreground() {", "self.give_front_back(return_to);", "set_activatable(false)"]);
    assert!(!pointer.contains("set_activatable") && !include_str!("stand.rs").contains("set_activatable"), "closed, it never may");
}

#[test]
fn everything_that_should_close_the_card_does() {
    assert!(body(include_str!("stand.rs"), "fn fold_notch(").contains("self.close_shelf_card(false);"), "Start opens");
    in_order(body(include_str!("../bar_press.rs"), "fn close_for_press("), &["if outcome.pressed {", "self.close_shelf_card(true);", "self.status_press("]);
    in_order(body(include_str!("../pop_out/follow.rs"), "fn follow_fullscreen_with("), &["self.keep_notch_under_its_bar();", "self.close_covered_shelf(&covered);"]);
    assert!(body(include_str!("../topology.rs"), "fn begin_topology_settle(").contains("self.close_shelf_card(true);"));
    assert!(body(include_str!("../screen_tool/before_grab.rs"), "fn hide_transients_now(").contains("self.close_shelf_card(true);"));
    in_order(include_str!("../tick_work.rs"), &["SystemEvent::FlyoutDeactivated => {", "self.on_shelf_activation();"]);
    assert!(body(include_str!("../flyout_input.rs"), "fn on_surface_activation(").contains("Surface::Shelf => self.on_shelf_activation()"));
    assert!(include_str!("../event_handler.rs").contains("CloseAction::CloseShelf => self.close_shelf_card(true)"));
    in_order(body(include_str!("opening.rs"), "fn open_waiting_file("), &["self.close_shelf_card(true);", "self.allow_program_forward(target);", "self.run_or_ask_in_start(run);"]);
}

#[test]
fn while_its_dialog_is_up_the_window_stays_and_what_was_owed_is_done_after() {
    in_order(body(BRING, "fn pick_shelf_files("), &["if self.runs.dialog_open.get() {", "open.set(true);", "self.shelf.asking = true;", "run_outside_handler(", "open.set(false);", "*slot.borrow_mut()", "WorkResultsReady"]);
    in_order(body(BRING, "fn drain_shelf_files("), &["self.shelf.asking = false;", "self.on_shelf_activation();", "self.follow_notch();"]);
    in_order(body(include_str!("stand.rs"), "fn drop_notch("), &["self.shelf_dialog_up()", "return;", "self.close_shelf_card(true);", "self.lend_ground(None);", "self.shelf.notch = None;"]);
    // A quit asked meanwhile is done before anything picked is used.
    in_order(body(include_str!("../work_drain.rs"), "fn drain_work_results("), &["if self.runs.quit_asked", "return self.exit_after_recordings();", "self.drain_shelf_files();"]);
}

#[test]
fn the_clipboard_is_read_on_a_paste_alone_and_no_file_is_looked_at_on_this_thread() {
    let sources = [CARD, BRING, include_str!("content.rs"), include_str!("pointer.rs"), include_str!("frame.rs"), include_str!("stand.rs"), include_str!("saving.rs"), include_str!("opening.rs"), include_str!("mod.rs")];
    let count = |text: &str| sources.iter().map(|source| source.matches(text).count()).sum::<usize>();
    assert_eq!(count("paste_files(owner)"), 1);
    assert_eq!(count("self.paste_on_shelf()"), 1, "asked for by the card's own act");
    for touch in [".exists()", "metadata(", "std::fs", "probe_path", "look_at_files", "canonicalize"] {
        assert_eq!(count(touch), 0, "{touch}");
    }
    in_order(body(include_str!("content.rs"), "fn look_at_shelf("), &["self.ask_endings(&paths);", "ImageryWork::LookAtFiles"]);
}

/// The card moves along the shelf on a wheel or a key, and nothing else asks
/// for the images of the files that come near.
#[test]
fn a_card_that_moved_on_asks_for_the_images_of_what_came_near() {
    in_order(body(CARD, "fn act_on_card_outcome("), &["if outcome.redraw {", "self.draw_notch_now();", "self.follow_shelf_run();"]);
}
