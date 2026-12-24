//! A screen in dock form on the Screens page, and the general rows once every
//! screen is one: the Form choices, the rows that wait and write nothing, and
//! the saved values they keep.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{MagnifyRest, SettingsView};
use super::account_layout_row::main_bar_on_top;
use super::copy;
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::{reason, row_shown};
use super::rows::RowId;
use super::screen_text::screen_words;
use super::target::Target;
use super::test_model::{SCREEN, model_on_screens};
use super::values::{chosen_option, option_edits, toggle_edit};
use crate::config::{BarEdit, BarForm, BarStyle, Detail, DockEdge, DockStart, Edit, reload_config_file};
use crate::locale::Catalog;

/// The rows every bar shares that a dock does not take.
const GENERAL: [RowId; 7] = [
    RowId::Thickness,
    RowId::Width,
    RowId::Detail(Detail::HexagonIsland),
    RowId::Alignment,
    RowId::WindowButtons,
    RowId::WideExpand,
    RowId::ShowDesktopButton,
];
/// The selected screen's rows that a dock does not take.
const SCREEN_ROWS: [RowId; 5] = [
    RowId::ScreenEdge,
    RowId::ScreenThickness,
    RowId::ScreenAlignment,
    RowId::ScreenVisibility,
    RowId::EdgeEverywhere,
];

fn view_of(config: &str) -> SettingsView {
    let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    SettingsView::new(model_on_screens(&config, 2), BarStyle::Premium, Catalog::english())
}

fn view(edge: &str) -> SettingsView {
    view_of(&format!("[{SCREEN}]\nform = dock\nedge = {edge}\n"))
}

fn waits(view: &SettingsView, id: RowId) -> bool {
    reason(&view.model, Page::Screens, 0, id)
        .is_some_and(|reason| reason.text == copy::NOT_USED_IN_DOCK && reason.holds && reason.link.is_none())
}

#[test]
fn each_screen_row_waits_on_a_dock_and_writes_nothing() {
    for edge in ["left", "top", "bottom"] {
        let mut view = view(edge);
        for id in SCREEN_ROWS {
            assert!(row_shown(&view.model, Page::Screens, 0, id) && waits(&view, id), "{edge} {id:?}");
        }
        assert!(!row_shown(&view.model, Page::Screens, 0, RowId::ScreenWidth), "{edge}");
        assert!(!main_bar_on_top(&view.model), "{edge}: Start opens from the dock");
        for id in [RowId::ScreenThickness, RowId::ScreenAlignment, RowId::ScreenVisibility] {
            assert!(!matches!(view.screen_option(id, 1), Some(Ok(_))), "{edge} {id:?}");
            assert!(!screen_words(&view.model, 0, id, Catalog::english()).resettable, "{edge} {id:?}");
        }
        for side in [DockEdge::Top, DockEdge::Right] {
            assert!(!matches!(view.edge_action(0, side), Some(Ok(_))), "{edge}");
        }
        for target in [Target::Button(RowId::EdgeEverywhere), Target::Reset(RowId::ScreenThickness)] {
            let action = view.activate(target, Instant::now()).action;
            assert!(!matches!(action, SettingsAction::EdgeEverywhere(_) | SettingsAction::ScreenEdit { .. }), "{edge}");
        }
    }
}

#[test]
fn a_screen_beside_a_dock_keeps_its_rows() {
    let mut view = view("left");
    view.model.screens[1].bar = view_of("").model.screens[0].bar;
    for id in SCREEN_ROWS {
        assert!(reason(&view.model, Page::Screens, 1, id).is_none_or(|reason| reason.text != copy::NOT_USED_IN_DOCK), "{id:?}");
    }
    for id in GENERAL {
        assert!(reason(&view.model, Page::Appearance, 0, id).is_none(), "{id:?}: the other screen still uses it");
    }
}

#[test]
fn the_general_rows_wait_once_every_bar_is_a_dock_and_keep_their_values() {
    let docks = view_of("[look]\nform = dock\n");
    let strips = view_of("");
    for id in GENERAL {
        assert!(waits(&docks, id) && !waits(&strips, id), "{id:?}");
        assert_eq!(chosen_option(&docks.model, id), chosen_option(&strips.model, id), "{id:?}: the saved value");
        assert!(option_edits(&docks.model, id, 1).is_none() && toggle_edit(&docks.model, id).is_none(), "{id:?}");
    }
}

#[test]
fn form_offers_the_dock_for_the_whole_look_and_for_one_screen() {
    let view = view_of("");
    let (edits, _) = option_edits(&view.model, RowId::Form, 2).expect("an edit");
    assert_eq!(edits, [Edit::Form(BarForm::Dock)]);
    let chosen = view.screen_option(RowId::ScreenForm, 3);
    let Some(Ok(SettingsAction::ScreenEdit { edit, .. })) = chosen else {
        panic!("the screen's own form");
    };
    assert_eq!(edit, BarEdit::Form(Some(BarForm::Dock)));
    let docks = view_of("[look]\nform = dock\n");
    assert_eq!(chosen_option(&docks.model, RowId::Form), Some(2));
    assert!(!waits(&docks, RowId::Form) && !waits(&docks, RowId::ScreenForm), "the way back stays open");
}

#[test]
fn where_start_sits_waits_while_no_screen_is_a_dock() {
    let needs = |view: &SettingsView| {
        assert!(row_shown(&view.model, Page::Appearance, 0, RowId::DockStart), "the row stays where it is");
        reason(&view.model, Page::Appearance, 0, RowId::DockStart)
    };
    for none in ["", "[look]\nform = islands\n"] {
        let view = view_of(none);
        let waiting = needs(&view).expect("waits");
        assert_eq!((waiting.text, waiting.link, waiting.holds), (copy::NEEDS_A_DOCK, None, true), "{none}");
        assert!(option_edits(&view.model, RowId::DockStart, 1).is_none(), "{none}: writes nothing");
    }
    for some in ["[look]\nform = dock\n".to_owned(), format!("[{SCREEN}]\nform = dock\n")] {
        let view = view_of(&some);
        assert_eq!(needs(&view), None, "{some}");
        assert_eq!(chosen_option(&view.model, RowId::DockStart), Some(0), "{some}");
        let (edits, _) = option_edits(&view.model, RowId::DockStart, 1).expect("an edit");
        assert_eq!(edits, [Edit::DockStart(DockStart::Corner)], "{some}");
    }
}

#[test]
fn start_in_the_corner_puts_the_main_bar_with_start_on_top() {
    let view = view_of("[look]\nform = dock\n[dock]\nstart = corner\n");
    assert_eq!(chosen_option(&view.model, RowId::DockStart), Some(1));
    assert!(main_bar_on_top(&view.model));
    assert!(!main_bar_on_top(&view_of("[dock]\nstart = corner\n").model), "a single bar stays where it is");
}

#[test]
fn magnification_is_on_until_turned_off_and_waits_without_a_dock_or_without_motion() {
    let waiting = |view: &SettingsView| {
        assert!(row_shown(&view.model, Page::Appearance, 0, RowId::Magnification), "the row stays where it is");
        reason(&view.model, Page::Appearance, 0, RowId::Magnification).map(|reason| (reason.text, reason.holds))
    };
    for none in ["", "[look]\nform = islands\n"] {
        let view = view_of(none);
        assert_eq!(waiting(&view), Some((copy::NEEDS_A_DOCK, true)), "{none}");
        assert!(toggle_edit(&view.model, RowId::Magnification).is_none(), "{none}: writes nothing");
    }
    for (set, writes) in [("", false), ("[dock]\nmagnification = off\n", true)] {
        let view = view_of(&format!("[look]\nform = dock\n{set}"));
        assert_eq!(waiting(&view), None, "{set}");
        assert_eq!(toggle_edit(&view.model, RowId::Magnification).map(|(edit, _)| edit), Some(Edit::Magnification(writes)), "{set}");
    }
    let mut docks = view_of("[look]\nform = dock\n");
    for (rest, text) in [
        (MagnifyRest::WindowsAnimations, copy::MAGNIFICATION_WINDOWS),
        (MagnifyRest::EnergySaver, copy::MAGNIFICATION_SAVER),
        (MagnifyRest::ContrastTheme, copy::MAGNIFICATION_CONTRAST),
        (MagnifyRest::SoftwareRenderer, copy::MAGNIFICATION_SOFTWARE),
    ] {
        docks.model.magnify_rest = Some(rest);
        assert_eq!(waiting(&docks), Some((text, true)), "{rest:?}");
        let mut none = view_of("");
        none.model.magnify_rest = Some(rest);
        assert_eq!(waiting(&none), Some((copy::NEEDS_A_DOCK, true)), "{rest:?}: no dock comes first");
    }
    for motion in ["reduced", "off"] {
        let still = view_of(&format!("[look]\nform = dock\nmotion = {motion}\n"));
        assert_eq!(waiting(&still), Some((copy::MAGNIFICATION_MOTION, true)), "{motion}");
    }
}
