//! Every info sheet measured with the real fonts at the window's default and
//! least widths: its title holds one line, what keycaps do one line at the
//! default width, a statement two, a line more at the least width; it holds
//! at most ten lines and fits the least window. The pseudo-locale keeps to a
//! line more. A page with a sheet open keeps it inside its card.

// -- Crate Imports --
use super::super::copy::{Sheet, SheetLine, group_sheet};
use super::super::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::super::layout::{Block, LayoutInput, lay_out};
use super::super::model::SettingsModel;
use super::super::pages::Page;
use super::super::rows::page_rows;
use super::super::sheet::{SHEET_GAP, SHEET_INSET, SHEET_PADDING, SheetOwner, lay_out_sheet};
use super::super::taskbar_page::{TaskbarFacts, TaskbarState};
use super::super::test_model;
use super::every_catalog;
use super::row_text_budget_tests::measuring;
use crate::locale::{Catalog, PSEUDO_TAG};
use crate::render::TextStyle;

/// The tallest a sheet may be: the least window's viewport (384) holds it.
const SHEET_TALLEST: f32 = 372.0;
/// The most lines a sheet holds.
const SHEET_LINES: usize = 10;

/// Every button that opens a sheet, with the sheet it opens.
fn owners() -> Vec<(SheetOwner, &'static Sheet)> {
    let mut found: Vec<(SheetOwner, &'static Sheet)> = Vec::new();
    for spec in Page::ALL.into_iter().flat_map(page_rows) {
        let owners = [
            spec.detail.map(|sheet| (SheetOwner::Row(spec.id), sheet)),
            group_sheet(spec.group).map(|sheet| (SheetOwner::Group(spec.group), sheet)),
        ];
        for (owner, sheet) in owners.into_iter().flatten() {
            if !found.iter().any(|(kept, _)| *kept == owner) {
                found.push((owner, sheet));
            }
        }
    }
    found
}

/// Every sheet once, with one of its owners.
fn sheets() -> Vec<(SheetOwner, &'static Sheet)> {
    let mut found: Vec<(SheetOwner, &'static Sheet)> = Vec::new();
    for (owner, sheet) in owners() {
        if !found.iter().any(|(_, kept)| std::ptr::eq(*kept, sheet)) {
            found.push((owner, sheet));
        }
    }
    found
}

#[test]
fn every_sheet_keeps_its_lines_short_and_fits_the_least_window() {
    let measure = measuring();
    let mut long = Vec::new();
    for catalog in every_catalog() {
        let pseudo = catalog.tag() == PSEUDO_TAG;
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            let least = size == SETTINGS_MINIMUM_SIZE;
            let regions = Regions::of(size);
            let right = regions.column_left + regions.column_width;
            for (owner, sheet) in sheets() {
                let laid = lay_out_sheet((owner, sheet), (regions.column_left, right, 0.0), &measure, catalog);
                let inner = laid.bounds.width() - SHEET_PADDING * 2.0;
                let tag = catalog.tag();
                if !pseudo && laid.bounds.height() > SHEET_TALLEST {
                    long.push(format!("{tag} {} {:?} is {} tall", size.width, owner, laid.bounds.height()));
                }
                if sheet.lines.len() > SHEET_LINES {
                    long.push(format!("{tag} {owner:?} holds {} lines", sheet.lines.len()));
                }
                if !pseudo && measure(&laid.title, TextStyle::BodyStrong) > inner {
                    long.push(format!("{tag} {} title {:?}", size.width, laid.title));
                }
                for (row, line) in laid.rows.iter().zip(sheet.lines) {
                    let most = match (line, least, pseudo) {
                        (SheetLine::Keys(..), false, false) => 1,
                        (SheetLine::Keys(..), true, false) => 2,
                        (SheetLine::Keys(..), _, true) => 3,
                        (SheetLine::Text(_), false, false) => 2,
                        (SheetLine::Text(_), true, false) => 3,
                        (SheetLine::Text(_), _, true) => 4,
                    };
                    if (!pseudo || least) && row.lines.len() > most {
                        long.push(format!("{tag} {} {:?}: {} lines: {:?}", size.width, owner, row.lines.len(), row.lines));
                    }
                }
            }
        }
    }
    assert!(long.is_empty(), "sheets too long:\n{}", long.join("\n"));
}

#[test]
fn a_page_with_its_sheet_open_keeps_the_sheet_inside_its_card() {
    let measure = measuring();
    let catalog = Catalog::english();
    // The flow shows the row that opens a sheet only there.
    let model = test_model::model_on_screens(&Default::default(), 1);
    let flow = SettingsModel {
        taskbar: TaskbarFacts { state: TaskbarState::Flow, ..TaskbarFacts::default() },
        ..model.clone()
    };
    let regions = Regions::of(SETTINGS_MINIMUM_SIZE);
    let mut opened = Vec::new();
    for ((owner, _), model) in owners().into_iter().flat_map(|owner| [(owner, model.clone()), (owner, flow.clone())]) {
        for page in Page::ALL {
            let input = LayoutInput {
                model: &model,
                page,
                search: None,
                column_left: regions.column_left,
                column_width: regions.column_width,
                confirming: None,
                sheet: Some(owner),
                note: None,
                recording: None,
                band_menu: false,
                screen: 0,
                measure: &measure,
                catalog,
            };
            let layout = lay_out(&input);
            let cards: Vec<_> = layout.blocks.iter().filter_map(|block| match block {
                Block::Card { bounds, .. } => Some(*bounds),
                _ => None,
            }).collect();
            for block in &layout.blocks {
                if let Block::Sheet(sheet) = block {
                    let inside = cards.iter().any(|card| {
                        card.top <= sheet.bounds.top && sheet.bounds.bottom + SHEET_GAP <= card.bottom
                    });
                    assert!(inside, "{page:?} {owner:?}: {:?} outside its card", sheet.bounds);
                    assert_eq!(sheet.bounds.left, regions.column_left + SHEET_INSET);
                    opened.push(owner);
                }
            }
        }
    }
    for (owner, _) in owners() {
        assert!(opened.contains(&owner), "{owner:?} never opened");
    }
}
