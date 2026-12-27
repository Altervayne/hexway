//! The modules page as drawn: a fresh install shows every module at once, in
//! every language, Tab walks the boxes in the order they read, and unticking
//! Hexboard brings the box that deletes its history into view, unticked, where
//! the second click of a double click never ticks it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::InstallerView;
use super::input::Via;
use super::model::{InstallerFacts, InstallerFlow};
use super::modules_page_tests::{BOARD, facts, never_offered, offered, view};
use super::target::{ButtonId, CheckId, InstallerAction, Target};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

#[test]
fn the_delete_box_starts_unticked_each_time_and_reaches_the_run() {
    let device = RenderDevice::new().expect("a render device");
    let facts = InstallerFacts { history_there: true, ..offered(true) };
    let mut view = view(InstallerFlow::Repair, facts, Catalog::english());
    let now = Instant::now();
    let via = Via { pointer: false, enter: false, began: now };
    let press = |view: &mut InstallerView, target| {
        device.draw_pixels(600, 96, |context| view.draw(context, &Palette::CORRIDOR)).expect("drawn");
        view.activate(target, via).action
    };
    press(&mut view, Target::Button(ButtonId::ChangeTools));
    let (board, delete) = (Target::Check(CheckId::Module(BOARD)), Target::Check(CheckId::DeleteHistory));
    press(&mut view, delete);
    assert!(!view.choices.delete_history, "no box while Hexboard is ticked");
    press(&mut view, board);
    press(&mut view, delete);
    assert!(view.choices.delete_history);
    press(&mut view, board);
    press(&mut view, board);
    assert!(!view.choices.delete_history, "asked for afresh");
    press(&mut view, delete);
    let begun = press(&mut view, Target::Button(ButtonId::Begin));
    let InstallerAction::Begin { modules, delete_history, .. } = begun else {
        panic!("it begins: {begun:?}");
    };
    assert_eq!((modules, delete_history), (0, true));
}

#[test]
fn unticking_hexboard_brings_the_delete_box_into_view_and_a_double_click_never_ticks_it() {
    let device = RenderDevice::new().expect("a render device");
    for catalog in ["en", "fr"].map(|tag| Catalog::bundled(tag).expect("bundled")) {
        let mut view = view(InstallerFlow::Repair, InstallerFacts { history_there: true, ..offered(true) }, catalog);
        view.choices.tools = true;
        let draw = |view: &mut InstallerView| {
            device.draw_pixels(600, 96, |context| view.draw(context, &Palette::CORRIDOR)).expect("drawn");
        };
        draw(&mut view);
        let board = view.box_of(Target::Check(CheckId::Module(BOARD))).expect("drawn");
        let position = LogicalPoint { x: (board.left + board.right) / 2.0, y: (board.top + board.bottom) / 2.0 };
        let now = Instant::now();
        for after in [0, 400] {
            let now = now + Duration::from_millis(after);
            let modifiers = StartModifiers::default();
            view.on_pointer(StartPointerEvent::Pressed { position, button: StartButton::Primary, modifiers, touch: false }, now);
            view.on_pointer(StartPointerEvent::Released { position, button: StartButton::Primary, modifiers }, now);
            draw(&mut view);
        }
        assert_eq!((view.choices.modules, view.choices.delete_history), (0, false), "{}", catalog.tag());
        let delete = view.box_of(Target::Check(CheckId::DeleteHistory)).expect("drawn");
        assert!(delete.top >= view.body.top && delete.bottom <= view.body.bottom, "{}: {delete:?}", catalog.tag());
    }
}

#[test]
fn a_fresh_install_shows_every_module_whole_and_tab_walks_the_boxes_in_order() {
    let device = RenderDevice::new().expect("a render device");
    for catalog in ["en", "fr"].map(|tag| Catalog::bundled(tag).expect("bundled")) {
        let mut fresh = view(InstallerFlow::Install, facts(never_offered()), catalog);
        fresh.choices.tools = true;
        device.draw_pixels(600, 96, |context| fresh.draw(context, &Palette::CORRIDOR)).expect("drawn");
        let last = fresh.box_of(Target::Check(CheckId::Module(BOARD))).expect("drawn");
        // The box sits in the middle of its row, 56 DIP tall.
        assert!((last.top + last.bottom) / 2.0 + 28.0 <= fresh.body.bottom, "{}: {last:?}", catalog.tag());
        let left = InstallerFacts { history_there: true, ..offered(true) };
        let mut change = view(InstallerFlow::Update, left, catalog);
        (change.choices.tools, change.choices.modules) = (true, 0);
        let tab = StartKeyEvent::Pressed { key: StartKey::Tab, modifiers: StartModifiers::default(), repeat: false };
        let mut walked = Vec::new();
        for _ in 0..9 {
            device.draw_pixels(600, 96, |context| change.draw(context, &Palette::CORRIDOR)).expect("drawn");
            change.on_key(tab, Instant::now());
            walked.push(change.focus.expect("a control"));
        }
        let boxes = [CheckId::Module(0), CheckId::Module(1), CheckId::Module(2), CheckId::Module(BOARD), CheckId::DeleteHistory];
        assert_eq!(walked[..5], boxes.map(Target::Check), "{}", catalog.tag());
        assert!(matches!(walked[5], Target::Language(_)));
        assert_eq!(walked[6..], [ButtonId::Back, ButtonId::Cancel, ButtonId::Begin].map(Target::Button));
    }
}
