//! The Screens page measured in every language with the real fonts, at the
//! window's default and least widths: a long choice wraps whole, and a lock's
//! line wraps short of its glyph and its Open, never cut.

// -- Crate Imports --
use super::{every_catalog, lay_out_every_page, rows};
use crate::config::{ScreenBox, reload_config_file};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::settings::geometry::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use crate::ui::settings::model::{ScreenLine, SettingsModel};
use crate::ui::settings::pages::Page;
use crate::ui::settings::radio_lines::{option_height, option_lines};
use crate::ui::settings::row_layout::{LOCK_GLYPH_ROOM, LOCK_OPEN_ROOM};
use crate::ui::settings::rows::{Control, RowId};
use crate::ui::settings::screen_text::option_names;
use crate::ui::settings::test_model;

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
