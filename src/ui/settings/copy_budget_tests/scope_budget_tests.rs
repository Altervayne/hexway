//! What says which bar a setting is for, measured in every language with the
//! real fonts, at the window's default width, at 736 and at its least: the
//! scope band's words wrap short of its action and are never cut, every
//! first option naming the general value stays whole in its row, the cards
//! of the selected screen's rows alone carry the band's rule, and a general
//! row's note wraps short of the action that ends it.

// -- Crate Imports --
use super::{every_catalog, rows};
use crate::config::{BarAlignment, BarForm, BarWidth, ConfigFile, DockEdge, WindowScope};
use crate::locale::Catalog;
use crate::render::{LogicalSize, RenderDevice, TextStyle};
use crate::ui::settings::copy;
use crate::ui::settings::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use crate::ui::settings::layout::{Block, ContentLayout, LayoutInput, lay_out};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::pages::Page;
use crate::ui::settings::radio_lines::option_lines;
use crate::ui::settings::rows::Control;
use crate::ui::settings::scope_layout::{SCOPE_ACTION_GAP, SCOPE_INSET, SCOPE_TEXT_LEFT};
use crate::ui::settings::screen_rows::{inherits, is_screen_row};
use crate::ui::settings::screen_text::option_names;
use crate::ui::settings::test_model::model_on_screens;

/// The widths measured: the default, 736, and the least.
const WIDTHS: [f32; 3] = [SETTINGS_SIZE.width, 736.0, SETTINGS_MINIMUM_SIZE.width];

/// Two screens, the first named by Windows on the bottom edge, the second on
/// the left, each keeping its own value for every inheriting key, over the
/// general values with the longest names.
fn scoped_model() -> SettingsModel {
    let mut model = model_on_screens(&ConfigFile::default(), 2);
    model.settings.look.width = BarWidth::Wide;
    model.settings.look.form = BarForm::Islands;
    model.settings.window_list.scope = WindowScope::MainAndThis;
    model.settings.window_list.alignment = BarAlignment::Centred;
    model.screens[0].name = Some("DELL U2720QM".to_owned());
    model.screens[1].bar.edge = DockEdge::Left;
    for line in &mut model.screens {
        line.written.thickness_logical_pixels = Some(32.0);
        line.written.width = Some(BarWidth::Slim);
        line.written.form = Some(BarForm::Docked);
        line.written.window_scope = Some(WindowScope::ThisScreen);
        line.written.alignment = Some(BarAlignment::Left);
    }
    model
}

/// `page` laid out in `catalog`, `width` wide, with screen `screen` selected.
fn lay_out_page(
    model: &SettingsModel,
    catalog: &Catalog,
    (page, screen, width): (Page, usize, f32),
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> ContentLayout {
    let regions = Regions::of(LogicalSize {
        width,
        height: SETTINGS_SIZE.height,
    });
    lay_out(&LayoutInput {
        model,
        page,
        search: None,
        column_left: regions.column_left,
        column_width: regions.column_width,
        confirming: None,
        sheet: None,
        note: None,
        recording: None,
        band_menu: false,
        screen,
        measure,
        catalog,
    })
}

#[test]
fn the_scope_band_and_the_general_values_hold_their_words_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let model = scoped_model();
    for catalog in every_catalog() {
        for width in WIDTHS {
            for screen in 0..model.screens.len() {
                let page = (Page::Screens, screen, width);
                let layout = lay_out_page(&model, catalog, page, &measure);
                assert_band_holds(&layout, catalog, width, &measure);
                assert_general_values_hold(&layout, &model, catalog, width, &measure);
            }
        }
    }
}

/// The band shows over every row about the selected screen, its words
/// wrapped short of its action, and only those rows' cards carry its rule.
fn assert_band_holds(
    layout: &ContentLayout,
    catalog: &Catalog,
    width: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) {
    let tag = catalog.tag();
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let action = caption(catalog.text(copy::SCOPE_CHANGE)).ceil();
    let band = layout
        .blocks
        .iter()
        .position(|block| matches!(block, Block::Scope { .. }))
        .expect("the band shows");
    let Block::Scope { bounds, lines } = &layout.blocks[band] else {
        unreachable!("the band's block");
    };
    let room = bounds.width() - SCOPE_TEXT_LEFT - SCOPE_ACTION_GAP - action - SCOPE_INSET;
    assert!(!lines.is_empty(), "{tag} at {width}: the band says nothing");
    for line in lines {
        assert!(
            caption(line) <= room,
            "{tag} at {width}: band line {line:?} cut"
        );
    }
    for (index, block) in layout.blocks.iter().enumerate() {
        match block {
            Block::Row(row) if is_screen_row(row.spec.id) => {
                assert!(index > band, "{tag}: {:?} above the band", row.spec.id);
            }
            Block::Card { scope, .. } => {
                let first = layout.blocks[index + 1..]
                    .iter()
                    .find_map(|block| match block {
                        Block::Row(row) => Some(row.spec.id),
                        _ => None,
                    });
                assert_eq!(*scope, first.is_some_and(is_screen_row), "{tag}: {first:?}");
            }
            _ => {}
        }
    }
}

/// Every inheriting row keeps its control in the row, offers its reset, and
/// wraps a long first option whole.
fn assert_general_values_hold(
    layout: &ContentLayout,
    model: &SettingsModel,
    catalog: &Catalog,
    width: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) {
    let tag = catalog.tag();
    let body = |text: &str| measure(text, TextStyle::Body);
    for row in rows(layout).filter(|row| inherits(row.spec.id)) {
        let (control, bounds) = (row.control, row.bounds);
        assert!(
            control.left >= bounds.left && control.right <= bounds.right,
            "{tag} at {width}: {:?} control {control:?} outside {bounds:?}",
            row.spec.id
        );
        assert!(
            row.reset.is_some(),
            "{tag}: {:?} offers its reset",
            row.spec.id
        );
        let Control::Radio(labels) = row.spec.control else {
            continue;
        };
        for name in option_names(model, row.spec.id, labels, catalog) {
            for line in option_lines(&body, &name, control.width()) {
                assert!(
                    body(&line) <= control.width() - 44.0,
                    "{tag} at {width}: {:?} line {line:?} cut",
                    row.spec.id
                );
            }
        }
    }
}

#[test]
fn a_general_rows_note_wraps_short_of_its_action_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let model = scoped_model();
    for catalog in every_catalog() {
        let tag = catalog.tag();
        let action = 8.0 + caption(catalog.text(copy::PAGE_SCREENS)).ceil() + 12.0;
        for width in WIDTHS {
            let layout = lay_out_page(&model, catalog, (Page::Appearance, 0, width), &measure);
            let mut notes = 0;
            for row in rows(&layout).filter(|row| row.lead_lines > 0) {
                notes += 1;
                let last = &row.help_lines[row.lead_lines - 1];
                assert!(
                    caption(last) + action <= row.label_box.width(),
                    "{tag} at {width}: {:?} note line {last:?} meets its action",
                    row.spec.id
                );
            }
            assert_eq!(notes, 3, "{tag}: the size and form rows carry the note");
        }
    }
}
