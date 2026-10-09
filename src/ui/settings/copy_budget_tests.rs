//! Every fixed width in the settings window and the bar's own menu measured
//! against the words it holds, with the real fonts and room for a longer
//! translation. Words that fit with less to spare would clip once
//! translated. Then every page laid out at the window's least width: each
//! control stays in its row, and a reset appearing never moves one.

// -- Crate Imports --
use super::band_list::BAND_MENU_WIDTH;
use super::copy;
use super::geometry::{RAIL_WIDTH, Regions, SEARCH_FIELD, SETTINGS_MINIMUM_SIZE};
use super::layout::{Block, ContentLayout, LayoutInput, RowLayout, lay_out};
use super::model::SettingsModel;
use super::pages::Page;
use super::row_extras::ACCENTS;
use super::test_model;
use crate::config::SettingKey;
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::SWATCH_CELL_WIDTH;
use crate::ui::copy::{CLOSE_WINDOW, HEXWAY_SETTINGS, TASK_MANAGER};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;
/// A rail item's label, after its plate's inset and glyph.
const RAIL_LABEL_ROOM: f32 = RAIL_WIDTH - 12.0 * 2.0 - 48.0;
/// The search field's text, after the glass and the field's padding.
const SEARCH_TEXT_ROOM: f32 = SEARCH_FIELD.right - SEARCH_FIELD.left - 22.0 - 16.0;
/// A menu row's label, after its insets and glyph.
const MENU_LABEL_ROOM: f32 = 240.0 - 48.0;

fn assert_fits(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    texts: &[&str],
    style: TextStyle,
    room: f32,
) {
    for text in texts {
        let width = measure(text, style) * TRANSLATION_ROOM;
        assert!(
            width <= room,
            "{text:?} needs {width} with room to translate, has {room}"
        );
    }
}

#[test]
fn fixed_widths_hold_their_words_with_room_to_translate() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;

    let pages: Vec<&str> = Page::ALL.iter().map(|page| page.name()).collect();
    assert_fits(&measure, &pages, TextStyle::Body, RAIL_LABEL_ROOM);
    assert_fits(
        &measure,
        &[copy::FIND_A_SETTING],
        TextStyle::Body,
        SEARCH_TEXT_ROOM,
    );

    let mut swatches: Vec<&str> = ACCENTS.iter().map(|(_, _, name)| *name).collect();
    swatches.push(copy::CUSTOM_SWATCH);
    assert_fits(&measure, &swatches, TextStyle::Caption, SWATCH_CELL_WIDTH);

    assert_fits(
        &measure,
        &[copy::BAND_HAS_EVERY_CHIP],
        TextStyle::Caption,
        BAND_MENU_WIDTH - 24.0,
    );
    assert_fits(
        &measure,
        &[TASK_MANAGER, HEXWAY_SETTINGS, CLOSE_WINDOW],
        TextStyle::Body,
        MENU_LABEL_ROOM,
    );
}

/// Every page at the window's least width, with the real fonts.
fn lay_out_every_page(model: &SettingsModel) -> Vec<ContentLayout> {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let regions = Regions::of(SETTINGS_MINIMUM_SIZE);
    Page::ALL
        .into_iter()
        .map(|page| {
            lay_out(&LayoutInput {
                model,
                page,
                search: None,
                column_left: regions.column_left,
                column_width: regions.column_width,
                confirming: None,
                note: None,
                recording: None,
                band_menu: false,
                measure: &measure,
            })
        })
        .collect()
}

fn rows(layout: &ContentLayout) -> impl Iterator<Item = &RowLayout> {
    layout.blocks.iter().filter_map(|block| match block {
        Block::Row(row) => Some(row),
        _ => None,
    })
}

#[test]
fn at_the_least_width_every_control_stays_in_its_row() {
    for layout in lay_out_every_page(&test_model::model()) {
        for row in rows(&layout) {
            assert!(
                row.control.right <= row.bounds.right && row.control.left >= row.bounds.left,
                "{:?} control {:?} outside {:?}",
                row.spec.id,
                row.control,
                row.bounds
            );
        }
    }
}

#[test]
fn a_reset_appearing_never_moves_a_control() {
    let plain = test_model::model();
    let mut changed = test_model::model();
    changed.away_from_default = SettingKey::ALL.to_vec();
    let before = lay_out_every_page(&plain);
    let after = lay_out_every_page(&changed);
    for (before, after) in before.iter().zip(&after) {
        for (first, second) in rows(before).zip(rows(after)) {
            assert_eq!(first.control, second.control, "{:?}", first.spec.id);
        }
    }
}
