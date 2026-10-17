//! Every search result leads somewhere real: across the Windows taskbar's
//! states, on one screen and on two, each row search offers lands on a row
//! that shows, its own or the one that reveals it.

// -- Crate Imports --
use crate::ui::settings::SettingsView;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::page_words::row_label;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::{revealer, row_shown};
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::taskbar_page::{TaskbarFacts, TaskbarState};
use crate::ui::settings::test_model::model_on_screens;
use crate::config::BarStyle;
use crate::locale::Catalog;

#[test]
fn every_result_lands_on_a_row_that_shows() {
    let states = [TaskbarState::Beside, TaskbarState::Flow, TaskbarState::Trial { seconds: 9, updated: false }, TaskbarState::Kept];
    let english = Catalog::english();
    for screens in [1, 2] {
        for state in states {
            let model = SettingsModel {
                taskbar: TaskbarFacts { state, ..TaskbarFacts::default() },
                ..model_on_screens(&Default::default(), screens)
            };
            let view = SettingsView::new(model.clone(), BarStyle::Premium, english);
            for page in Page::ALL {
                for spec in page_rows(page) {
                    let query = row_label(spec, english).unwrap_or_default();
                    for hit in view.find(&query) {
                        let row = revealer(&model, 0, hit.spec.id).map_or(hit.spec.id, |by| by.row);
                        let lands = row_shown(&model, hit.page, 0, row);
                        assert!(lands, "{screens} screens, {state:?}: {query:?} found {:?}, landing on {row:?}", hit.spec.id);
                    }
                }
            }
            let found = |query: &str, row: RowId| view.find(query).iter().any(|hit| hit.spec.id == row);
            assert_eq!(found("this edge on all screens", RowId::EdgeEverywhere), screens > 1, "nothing to choose with one screen");
            assert!(!found("screens not connected", RowId::NotConnected), "nothing remembered");
            assert!(found("not now", RowId::NotNow), "the flow's rows are found in every state");
        }
    }
}
