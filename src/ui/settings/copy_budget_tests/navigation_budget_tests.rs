//! The words the window's ways around add, measured with the real fonts in
//! every shipped catalog: a reason, a condition and a revealed row's line
//! stay within 400 DIP and wrap to at most two lines in a switch row's room
//! at the least width; a subpage's header keeps its parent at the least
//! width; the new card headings fit the column.

// -- Crate Imports --
use super::super::copy;
use super::super::geometry::{Regions, SETTINGS_MINIMUM_SIZE};
use super::super::pages::Page;
use super::super::results_layout::crumbs;
use super::shipped;
use crate::locale::TextKey;
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{HISTORY_NEEDS_A_MODULE, Phrase};

/// The widest a line under a row may run, and a switch row's text room at
/// the least width.
const LINE_WIDEST: f32 = 400.0;
const SWITCH_ROOM_AT_LEAST: f32 = 288.0;

#[test]
fn reasons_and_conditions_hold_one_line_at_the_default_width_and_two_at_the_least() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let caption = |text: &str| measure_context.measure_text(text, TextStyle::Caption).width;
    let keys: [TextKey; 10] = [
        copy::SHOWS_BEFORE_REPLACING,
        copy::SHOWS_DURING_TRIAL,
        copy::WORKS_WHILE_REPLACING,
        copy::WORKS_WITH_WIN_SHORTCUTS,
        copy::KEYS_NOT_KEPT,
        copy::NOTHING_TO_MOVE,
        copy::TRAY_BESIDE,
        copy::HIVE_HOTKEYS_EMPTY,
        copy::SHOWS_WHILE_REPLACING,
        HISTORY_NEEDS_A_MODULE,
    ];
    for (catalog, _) in shipped() {
        let mut lines: Vec<String> = keys.iter().map(|key| catalog.text(*key).to_owned()).collect();
        let shows_when = Phrase::new(copy::SHOWS_WHEN)
            .with_copy("setting", copy::SCREEN_VISIBILITY.label.expect("a label"))
            .with_copy("value", copy::VISIBILITY_CHOICES[1]);
        lines.push(shows_when.render(catalog));
        for line in lines {
            let width = caption(&line);
            assert!(width <= LINE_WIDEST, "{} {line:?} needs {width}", catalog.tag());
            let wrapped = wrap(&caption, &line, SWITCH_ROOM_AT_LEAST);
            assert!(wrapped.len() <= 2, "{} {line:?} wraps to {}", catalog.tag(), wrapped.len());
        }
    }
}

#[test]
fn a_subpage_s_header_keeps_its_parent_at_the_least_width() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let heading = |text: &str| measure_context.measure_text(text, TextStyle::Heading).width.ceil();
    let label = |text: &str| measure_context.measure_text(text, TextStyle::Label).width.ceil();
    let column = Regions::of(SETTINGS_MINIMUM_SIZE).column_width;
    for (catalog, _) in shipped() {
        for page in Page::ALL {
            if let Some(parent) = page.parent() {
                let logo = page.module().map_or(0.0, |_| 32.0);
                let needed = heading(catalog.text(parent.name())) + 28.0 + logo + heading(catalog.text(page.name()));
                assert!(needed <= column, "{} {page:?} needs {needed}, has {column}", catalog.tag());
                assert!(crumbs(page, catalog).contains(catalog.text(parent.name())));
            }
        }
        for key in [copy::GROUP_READY, copy::GROUP_BAR_END] {
            assert!(label(catalog.text(key)) < column, "{} {}", catalog.tag(), key.key());
        }
    }
}
