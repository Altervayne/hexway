//! The History panel under the pointer and the keys: its size for seven
//! rows, a short screen and nothing to list; a click on a row, on an action
//! and on the link; a slip off what was pressed; the arrows, Home and End,
//! Enter, Ctrl+C and Esc; a file that cannot be reached; "Copied" running
//! down on the clock's ticks; and the wheel on a panel with rows hidden.

// -- Crate Imports --
use super::layout::{self, HEADER, ROW};
use super::{HistoryFeed, HistoryPanel, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well};
use crate::config::{BarStyle, ModuleSet};
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelOutcome, PanelPointer};

/// Where the panel starts in a window of the default frame: its shadow's
/// margin.
const ORIGIN: f32 = 8.0;

pub(super) fn action(act: RowAct, enabled: bool) -> RowAction {
    RowAction { act, enabled }
}

pub(super) fn row(key: u64, primary: Option<RowAction>, actions: &[RowAction]) -> HistoryRow {
    HistoryRow {
        key,
        well: Well::Picture,
        thumb: RowThumb::None,
        length: None,
        title: format!("Screenshot {key}.png"),
        dimmed: false,
        detail: RowDetail::plain("1920 x 1080 - 14:52".to_owned()),
        actions: actions.to_vec(),
        primary,
        open: None,
    }
}

/// A file that opens and copies, a file that is gone, a measure that copies,
/// and a text with nothing to do.
pub(super) fn rows() -> Vec<HistoryRow> {
    let file = [action(RowAct::Copy, true), action(RowAct::ShowInFolder, true)];
    let gone = [action(RowAct::Copy, false), action(RowAct::ShowInFolder, false)];
    vec![
        row(1, Some(action(RowAct::Open, true)), &file),
        row(2, Some(action(RowAct::Open, false)), &gone),
        row(3, Some(action(RowAct::Copy, true)), &[action(RowAct::Copy, true)]),
        row(4, None, &[]),
    ]
}

pub(super) fn panel_of(rows: Vec<HistoryRow>) -> HistoryPanel {
    let mut panel = HistoryPanel::new(HistoryFeed { rows, capture_key: None, not_added: ModuleSet::NONE }, Catalog::english(), BarStyle::Premium);
    panel.fit_text(&|text, _| text.len() as f32 * 6.0);
    panel
}

fn many(count: u64) -> Vec<HistoryRow> {
    (1..=count).map(|key| row(key, Some(action(RowAct::Open, true)), &[action(RowAct::Copy, true)])).collect()
}

/// The middle of the row in `slot`, in window DIPs.
pub(super) fn centre(slot: usize) -> LogicalPoint {
    LogicalPoint { x: ORIGIN + 150.0, y: ORIGIN + HEADER + ROW * slot as f32 + 28.0 }
}

/// The middle of the `index`th of `count` actions of the row in `slot`, in
/// window DIPs.
pub(super) fn action_at(slot: usize, index: usize, count: usize) -> LogicalPoint {
    let rect = layout::action(slot, index, count);
    LogicalPoint { x: ORIGIN + (rect.left + rect.right) / 2.0, y: ORIGIN + (rect.top + rect.bottom) / 2.0 }
}

pub(super) fn click(panel: &mut HistoryPanel, at: LogicalPoint) -> PanelOutcome {
    panel.on_pointer(PanelPointer::Moved(at));
    panel.on_pointer(PanelPointer::Pressed(at));
    panel.on_pointer(PanelPointer::Released(at))
}

#[test]
fn seven_rows_make_a_window_of_four_hundred_and_forty_eight_and_a_short_screen_shows_the_rows_that_fit() {
    let mut panel = panel_of(many(9));
    assert_eq!(panel.shown(), 7, "never more than seven are listed");
    assert_eq!((panel.size().width, panel.size().height), (360.0 + 16.0, 432.0 + 16.0));
    panel.fit_height(300.0);
    assert_eq!(panel.shown(), 4, "40 + 4 x 56 = 264 fits 300 less the margins; a fifth row does not");
    assert_eq!(panel.size().height, 40.0 + 4.0 * 56.0 + 16.0);
    panel.fit_height(10.0);
    assert_eq!(panel.shown(), 1, "one row at the least");
    let empty = panel_of(Vec::new());
    assert_eq!(empty.size().height, 240.0 + 16.0, "the empty body is 200 under the header");
}

#[test]
fn a_click_on_a_file_row_opens_it_and_closes_the_panel_while_a_copy_keeps_it_and_says_copied() {
    let mut panel = panel_of(rows());
    let opened = click(&mut panel, centre(0));
    assert!(opened.dismiss && opened.action == Some(PanelAction::OpenHistoryEntry(1)));
    let folder = click(&mut panel, action_at(0, 1, 2));
    assert!(folder.dismiss && folder.action == Some(PanelAction::ShowHistoryEntry(1)));
    let copied = click(&mut panel, action_at(0, 0, 2));
    assert!(!copied.dismiss && copied.action == Some(PanelAction::CopyHistoryEntry(1)));
    assert!(!panel.says_copied(0), "nothing is said before the clipboard answers");
    assert!(panel.set_copied(1, false));
    assert!(panel.says_copied(0), "the row says Copied once told");
    assert_eq!(click(&mut panel, action_at(0, 0, 2)).action, None, "the copied row shows no actions: a click where they were does nothing");
}

#[test]
fn a_measure_copies_on_a_click_and_the_copied_word_runs_down_on_the_clock() {
    let mut panel = panel_of(rows());
    let outcome = click(&mut panel, centre(2));
    assert!(!outcome.dismiss && outcome.action == Some(PanelAction::CopyHistoryEntry(3)));
    assert!(!panel.says_copied(2), "a copy that failed would never say Copied");
    assert!(panel.set_copied(3, false));
    assert!(panel.says_copied(2));
    assert!(!panel.tick(), "still there after the first tick");
    assert!(panel.says_copied(2));
    assert!(panel.tick(), "gone after the second, and the panel repaints");
    assert!(!panel.says_copied(2) && !panel.tick());
}

#[test]
fn a_file_that_is_gone_a_text_row_and_a_slip_off_the_press_do_nothing() {
    let mut panel = panel_of(rows());
    assert_eq!(click(&mut panel, centre(1)).action, None, "Open is greyed for a missing file");
    assert_eq!(click(&mut panel, action_at(1, 0, 2)).action, None, "so is its Copy");
    assert_eq!(click(&mut panel, centre(3)).action, None, "text has no main act");
    let at = centre(0);
    panel.on_pointer(PanelPointer::Moved(at));
    panel.on_pointer(PanelPointer::Pressed(at));
    let slipped = panel.on_pointer(PanelPointer::Released(centre(2)));
    assert_eq!(slipped.action, None, "a release on another row");
    assert_eq!(panel.on_pointer(PanelPointer::Released(at)).action, None, "a release with no press");
}

#[test]
fn the_link_opens_the_history_window_and_closes_the_panel() {
    let mut panel = panel_of(rows());
    let link = layout::link(panel.link_words);
    let at = LogicalPoint { x: ORIGIN + (link.left + link.right) / 2.0, y: ORIGIN + 20.0 };
    let outcome = click(&mut panel, at);
    assert!(outcome.dismiss && outcome.action == Some(PanelAction::OpenHistoryWindow));
    let heading = LogicalPoint { x: ORIGIN + 100.0, y: ORIGIN + 20.0 };
    assert_eq!(click(&mut panel, heading).action, None, "the heading is no control");
}

#[test]
fn the_arrows_move_a_ring_enter_does_the_main_act_and_escape_closes() {
    let mut panel = panel_of(rows());
    assert_eq!(panel.on_key(PanelKey::Enter).action, None, "nothing is focused before a key");
    assert!(panel.on_key(PanelKey::Down).redraw);
    assert!(panel.ring && panel.focus == Some(0), "the first Down lands on the first row");
    panel.on_key(PanelKey::Down);
    assert_eq!(panel.focus, Some(1));
    assert_eq!(panel.on_key(PanelKey::Enter).action, None, "a missing file cannot open");
    panel.on_key(PanelKey::End);
    assert_eq!(panel.focus, Some(3));
    assert_eq!(panel.on_key(PanelKey::Enter).action, None, "text has no main act");
    panel.on_key(PanelKey::Down);
    assert_eq!(panel.focus, Some(3), "the last row holds");
    panel.on_key(PanelKey::Home);
    let opened = panel.on_key(PanelKey::Enter);
    assert!(opened.dismiss && opened.action == Some(PanelAction::OpenHistoryEntry(1)));
    panel.on_key(PanelKey::Up);
    assert_eq!(panel.focus, Some(0), "the first row holds");
    let closed = panel.on_key(PanelKey::Escape);
    assert!(closed.dismiss && closed.action.is_none());
}

#[test]
fn control_c_copies_the_focused_row_and_does_nothing_for_a_row_that_cannot() {
    let mut panel = panel_of(rows());
    panel.on_key(PanelKey::Down);
    let copied = panel.on_key(PanelKey::Copy);
    assert!(!copied.dismiss && copied.action == Some(PanelAction::CopyHistoryEntry(1)));
    assert!(!panel.says_copied(0), "Ctrl+C waits for the clipboard too");
    panel.on_key(PanelKey::Down);
    assert_eq!(panel.on_key(PanelKey::Copy).action, None, "a missing file");
    panel.on_key(PanelKey::End);
    assert_eq!(panel.on_key(PanelKey::Copy).action, None, "text has nothing to copy");
}

#[test]
fn a_recording_copies_its_file_and_a_colour_stars_and_the_pointer_moves_the_focus_without_a_ring() {
    let recording = row(7, Some(action(RowAct::Open, true)), &[action(RowAct::CopyFile, true), action(RowAct::ShowInFolder, true)]);
    let colour = row(8, Some(action(RowAct::Copy, true)), &[action(RowAct::Copy, true), action(RowAct::Star { on: false }, true)]);
    let mut panel = panel_of(vec![recording, colour]);
    let folder = click(&mut panel, action_at(0, 1, 2));
    assert!(folder.dismiss && folder.action == Some(PanelAction::ShowHistoryEntry(7)));
    let starred = click(&mut panel, action_at(1, 1, 2));
    assert!(!starred.dismiss && starred.action == Some(PanelAction::StarHistoryEntry(8)));
    assert!(!panel.says_copied(1), "a star is no copy");
    panel.on_key(PanelKey::Home);
    assert_eq!(panel.on_key(PanelKey::Copy).action, Some(PanelAction::CopyHistoryFile(7)));
    panel.on_pointer(PanelPointer::Moved(centre(1)));
    assert!(!panel.ring && panel.focus == Some(1), "the pointer on a row focuses it, ringless");
}

#[test]
fn the_wheel_scrolls_only_rows_the_screen_has_no_room_for_and_a_key_scrolls_its_row_into_view() {
    let mut panel = panel_of(many(7));
    let at = centre(0);
    panel.on_pointer(PanelPointer::Moved(at));
    assert!(!panel.on_pointer(PanelPointer::Wheel { position: at, delta: -120 }).redraw, "all rows show: nothing to scroll");
    panel.fit_height(300.0);
    assert_eq!((panel.shown(), panel.first_row), (4, 0));
    assert!(panel.on_pointer(PanelPointer::Wheel { position: at, delta: -120 }).redraw);
    assert_eq!(panel.first_row, 1, "a notch toward the person scrolls one row down");
    panel.on_pointer(PanelPointer::Wheel { position: at, delta: -120 * 9 });
    assert_eq!(panel.first_row, 3, "the last rows hold: 7 - 4");
    panel.on_pointer(PanelPointer::Wheel { position: at, delta: 120 * 9 });
    assert_eq!(panel.first_row, 0);
    panel.on_key(PanelKey::End);
    assert_eq!((panel.focus, panel.first_row), (Some(6), 3), "the focused row is in view");
    panel.on_key(PanelKey::Home);
    assert_eq!((panel.focus, panel.first_row), (Some(0), 0));
}

#[test]
fn a_new_list_keeps_the_focus_on_its_row_and_drops_a_copied_row_that_left() {
    let mut panel = panel_of(many(3));
    panel.on_key(PanelKey::Down);
    panel.on_key(PanelKey::Down);
    panel.on_key(PanelKey::Copy);
    assert!(panel.set_copied(2, false));
    assert_eq!((panel.focus, panel.says_copied(1)), (Some(1), true));
    let mut newer = many(3);
    newer.insert(0, row(9, None, &[]));
    assert!(panel.set_feed(HistoryFeed { rows: newer, capture_key: None, not_added: ModuleSet::NONE }));
    assert_eq!(panel.focus, Some(2), "a new entry above does not move the selection to another entry");
    assert!(panel.says_copied(2));
    let same = HistoryFeed { rows: panel.feed.rows.clone(), capture_key: None, not_added: ModuleSet::NONE };
    assert!(!panel.set_feed(same), "the same list changes nothing");
    assert!(panel.set_feed(HistoryFeed { rows: many(1), capture_key: None, not_added: ModuleSet::NONE }));
    assert_eq!((panel.focus, panel.copied), (None, None));
}
