//! The Screens page for a screen in dock form whose keys keep the left edge:
//! what shows is a bar at the bottom, and what an edit sends is the edge the
//! keys give.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::account_layout_row::main_bar_on_top;
use super::target::Target;
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::{reason, row_shown};
use super::rows::RowId;
use super::test_model::{SCREEN, model_on_screens};
use crate::config::{BarStyle, DockEdge, reload_config_file};
use crate::locale::Catalog;

fn view(edge: &str) -> SettingsView {
    let config = format!("[{SCREEN}]\nform = dock\nedge = {edge}\n");
    let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    SettingsView::new(model_on_screens(&config, 2), BarStyle::Premium, Catalog::english())
}

#[test]
fn this_edge_on_all_screens_sends_the_edge_the_keys_give() {
    let mut view = view("left");
    let outcome = view.activate(Target::Button(RowId::EdgeEverywhere), Instant::now());
    assert!(matches!(outcome.action, SettingsAction::EdgeEverywhere(DockEdge::Left)));
}

#[test]
fn a_dock_s_rows_answer_as_a_bar_at_the_bottom_whatever_its_keys_say() {
    for edge in ["left", "top", "bottom"] {
        let mut view = view(edge);
        let shown = |view: &SettingsView, id| row_shown(&view.model, Page::Screens, 0, id);
        assert!(shown(&view, RowId::ScreenThickness) && !shown(&view, RowId::ScreenWidth), "{edge}");
        assert!(reason(&view.model, Page::Screens, 0, RowId::ScreenAlignment).is_none(), "{edge}: no side bar");
        assert!(!main_bar_on_top(&view.model), "{edge}: Start opens from the dock");
        view.model.screens[0].taskbar_edges = vec![DockEdge::Bottom];
        assert_eq!(view.screen_chosen(RowId::ScreenVisibility), Some(0), "{edge}");
        assert!(super::screen_text::screen_hold(&view.model, 0, RowId::ScreenVisibility).is_some(), "{edge}: the taskbar is there");
    }
}
