//! Every fixed width in the settings window and the bar's own menu measured
//! against the words it holds in every language, with the real fonts: English
//! with room for a longer translation still to come, every shipped catalog as
//! it is. Then every page laid out in every language, the pseudo-locale
//! included, at the window's default and least widths: each control stays in
//! its row, and a reset appearing never moves one. On the Screens page, a
//! long choice wraps whole, and a lock's line wraps short of its glyph and its
//! Open, never cut.

// Submodules.
mod editor_budget_tests;
mod navigation_budget_tests;
mod row_text_budget_tests;
mod scope_budget_tests;
mod sheet_budget_tests;

// -- Crate Imports --
use super::band_list::BAND_MENU_WIDTH;
use super::control_size::accent_cells;
use super::copy;
use super::geometry::{RAIL_WIDTH, Regions, SEARCH_FIELD, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::layout::{Block, ContentLayout, LayoutInput, RowLayout, lay_out};
use super::model::{ScreenLine, SettingsModel};
use super::pages::Page;
use super::radio_lines::{option_height, option_lines};
use super::row_extras::ACCENTS;
use super::row_layout::{LOCK_GLYPH_ROOM, LOCK_OPEN_ROOM};
use super::rows::{Control, RowId};
use super::screen_text::option_names;
use super::test_model;
use crate::config::{ScreenBox, SettingKey, reload_config_file};
use crate::locale::{Catalog, PSEUDO_TAG, TextKey};
use crate::render::{LogicalSize, RenderDevice, TextStyle};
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

/// Every shipped catalog, each with the room its words must leave: English
/// keeps room for a translation still to come.
fn shipped() -> Vec<(&'static Catalog, f32)> {
    crate::locale::offered_languages()
        .map(|tag| {
            let room = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
            (Catalog::bundled(tag).expect("bundled"), room)
        })
        .collect()
}

fn assert_fits(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    texts: &[TextKey],
    style: TextStyle,
    room: f32,
) {
    for (catalog, growth) in shipped() {
        for key in texts {
            let text = catalog.text(*key);
            let width = measure(text, style) * growth;
            assert!(
                width <= room,
                "{} {} {style:?} {text:?} needs {width}, has {room}",
                catalog.tag(),
                key.key()
            );
        }
    }
}

#[test]
fn fixed_widths_hold_their_words_with_room_to_translate() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;

    let pages: Vec<TextKey> = Page::ALL.iter().map(|page| page.name()).collect();
    assert_fits(&measure, &pages, TextStyle::Body, RAIL_LABEL_ROOM);
    assert_fits(&measure, &[copy::FIND_A_SETTING], TextStyle::Body, SEARCH_TEXT_ROOM);

    let swatches: Vec<TextKey> = ACCENTS
        .iter()
        .map(|(_, _, name)| *name)
        .chain([copy::CUSTOM_SWATCH])
        .collect();
    for catalog in every_catalog() {
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let cells = accent_cells(&caption, catalog);
        for (name, (cell, _)) in swatches.iter().zip(cells) {
            assert!(
                cell >= SWATCH_CELL_WIDTH,
                "{} swatch cell {cell}",
                catalog.tag()
            );
            let text = catalog.text(*name);
            assert!(
                caption(text) <= cell,
                "{} {} {text:?} needs {}, its cell has {cell}",
                catalog.tag(),
                name.key(),
                caption(text)
            );
        }
    }

    // The side panel list's "+ Add" rows, each from its glyph to the chevron.
    let add_rows = [copy::ADD_APP_OR_FILE, copy::ADD_FOLDER, copy::BAND_PLACES, copy::BAND_TOOLS];
    let more = [copy::BAND_QUICK_COMMAND, copy::BAND_ROUTINE, copy::BAND_ICON_ROW, copy::BAND_DIVIDER];
    let rows = add_rows.into_iter().chain(more).chain([copy::BAND_NEW_QUICK_COMMAND, copy::BAND_NEW_ROUTINE]);
    assert_fits(&measure, &rows.collect::<Vec<_>>(), TextStyle::Body, BAND_MENU_WIDTH - 60.0);
    assert_fits(
        &measure,
        &[TASK_MANAGER, HEXWAY_SETTINGS, CLOSE_WINDOW],
        TextStyle::Body,
        MENU_LABEL_ROOM,
    );
}

/// Every catalog the settings window can draw in, the pseudo-locale included.
fn every_catalog() -> Vec<&'static Catalog> {
    crate::locale::offered_languages()
        .chain([PSEUDO_TAG])
        .map(|tag| Catalog::bundled(tag).expect("bundled"))
        .collect()
}

/// Every page in `catalog` at `size`, with the real fonts.
fn lay_out_every_page(
    model: &SettingsModel,
    catalog: &Catalog,
    size: LogicalSize,
) -> Vec<ContentLayout> {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let regions = Regions::of(size);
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
                sheet: None,
                note: None,
                recording: None,
                band_menu: false,
                screen: 0,
                measure: &measure,
                catalog,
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
fn in_every_language_and_width_every_control_stays_in_its_row() {
    for catalog in every_catalog() {
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            for layout in lay_out_every_page(&test_model::model(), catalog, size) {
                for row in rows(&layout) {
                    assert!(
                        row.control.right <= row.bounds.right
                            && row.control.left >= row.bounds.left,
                        "{} at {}: {:?} control {:?} outside {:?}",
                        catalog.tag(),
                        size.width,
                        row.spec.id,
                        row.control,
                        row.bounds
                    );
                }
            }
        }
    }
}

#[test]
fn a_reset_appearing_never_moves_a_control() {
    let plain = test_model::model();
    let mut changed = test_model::model();
    changed.away_from_default = SettingKey::ALL.to_vec();
    for catalog in every_catalog() {
        let before = lay_out_every_page(&plain, catalog, SETTINGS_MINIMUM_SIZE);
        let after = lay_out_every_page(&changed, catalog, SETTINGS_MINIMUM_SIZE);
        for (before, after) in before.iter().zip(&after) {
            for (first, second) in rows(before).zip(rows(after)) {
                assert_eq!(
                    first.control,
                    second.control,
                    "{} {:?}",
                    catalog.tag(),
                    first.spec.id
                );
            }
        }
    }
}

/// The test model on one screen whose edge `config.ini` sets.
fn locked_screen_model() -> SettingsModel {
    let config = reload_config_file(Some(b"[\\\\.\\DISPLAY1]\nedge = left\n")).expect("reads");
    let mut model = test_model::model_with(&config);
    let bar = model.settings.screen_bars[0];
    model.screens = vec![ScreenLine {
        number: 1,
        device_name: test_model::SCREEN.to_owned(),
        name: None,
        bounds: ScreenBox {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        scale_percent: 100,
        bar,
        written: Default::default(),
        identifiable: true,
        taskbar_edges: Vec::new(),
        pop_out_refused: false, pop_out_kept_by_taskbar: false,
        net_shown: false,
        cannot_centre: false,
    }];
    model
}

#[test]
fn on_the_screens_page_long_choices_wrap_and_lock_lines_are_never_cut() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let body = |text: &str| measure_context.measure_text(text, TextStyle::Body).width;
    let caption = |text: &str| measure_context.measure_text(text, TextStyle::Caption).width;
    let model = locked_screen_model();
    for catalog in every_catalog() {
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            let layouts = lay_out_every_page(&model, catalog, size);
            let screens = &layouts[Page::ALL.iter().position(|page| *page == Page::Screens).expect("a page")];
            let mut locked_rows = 0;
            for row in rows(screens) {
                if let Control::Radio(labels) = row.spec.control {
                    let width = row.control.width();
                    let mut height = 0.0;
                    for name in option_names(&model, row.spec.id, labels, catalog) {
                        let lines = option_lines(&body, &name, width);
                        for line in &lines {
                            assert!(
                                body(line) <= width - 44.0,
                                "{} at {}: {:?} line {line:?} cut",
                                catalog.tag(),
                                size.width,
                                row.spec.id
                            );
                        }
                        height += option_height(lines.len());
                    }
                    assert_eq!(row.control.height(), height, "{} {:?}", catalog.tag(), row.spec.id);
                }
                if row.text.locked() {
                    locked_rows += 1;
                    let room = row.label_box.width();
                    let last = row.help_lines.len().saturating_sub(1);
                    for (index, line) in row.help_lines.iter().enumerate() {
                        let glyph = if index == 0 { LOCK_GLYPH_ROOM } else { 0.0 };
                        let open = if index == last { LOCK_OPEN_ROOM } else { 0.0 };
                        assert!(
                            caption(line) + glyph + open <= room,
                            "{} at {}: {:?} lock line {line:?} cut",
                            catalog.tag(),
                            size.width,
                            row.spec.id
                        );
                    }
                }
            }
            assert!(locked_rows > 0, "{} the edge row is locked", catalog.tag());
            assert!(
                rows(screens).any(|row| row.spec.id == RowId::ScreenContent),
                "{} the content row shows",
                catalog.tag()
            );
        }
    }
}
