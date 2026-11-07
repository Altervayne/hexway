//! Every telemetry slot measured against the widest text it can show, with
//! the real fonts, in every shipped language: values, labels and every network
//! label the formatter can produce. A slot that would clip or overlap its
//! neighbour fails here, not on the bar, naming the language and the room.
//! The telemetry's words are the same few letters in every language, so they
//! keep English's budgets.

// -- Crate Imports --
use super::indicator::{GRID_LETTERS_ROOM, grid_letters};
use super::rate_format::every_rate_label;
use super::status_cluster::WIDE_WORDS;
use super::telemetry::{
    PREMIUM_SLOT_WIDTH, PREMIUM_VALUE_WIDTH, ROW_SLOT_WIDTHS, SLOT_GAP, STACKED_SLOT_WIDTHS, telemetry_main,
};
use super::telemetry_slot::{CPU_LABEL, MEMORY_LABEL, PERCENT, RECEIVED, SENT};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge};
use crate::locale::Catalog;
use crate::ui::bar::layout_tests::spec;
use crate::ui::copy::{
    NETWORK_ETHERNET, NETWORK_NOT_CONNECTED, NETWORK_WIFI, VOLUME_MUTED_WORD, VOLUME_NO_OUTPUT, battery_wide,
};
use crate::ui::status::BatteryShown;
use crate::render::{RenderDevice, TextStyle};

/// The least room kept between a one-row label and its value.
const LABEL_VALUE_GAP: f32 = 4.0;

/// The widest of `texts` in `style`, each measured once.
pub(super) fn widest(measure: &dyn Fn(&str, TextStyle) -> f32, texts: &[String], style: TextStyle) -> f32 {
    let mut unique: Vec<&String> = texts.iter().collect();
    unique.sort_unstable();
    unique.dedup();
    unique
        .into_iter()
        .map(|text| measure(text, style))
        .fold(0.0, f32::max)
}

fn percents(padded: bool, catalog: &Catalog) -> Vec<String> {
    let mut values: Vec<String> = (0..=100)
        .map(|value| {
            let value = if padded {
                format!("{value:02}")
            } else {
                value.to_string()
            };
            catalog.fill(PERCENT, [&value])
        })
        .collect();
    values.extend(["--".to_owned(), catalog.fill(PERCENT, ["--"])]);
    values
}

#[test]
fn telemetry_slots_hold_their_widest_text() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    for tag in crate::locale::offered_languages() {
        telemetry_slots_hold(&measure, Catalog::bundled(tag).expect("bundled"));
    }
}

fn telemetry_slots_hold(measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) {
    let language = catalog.tag();
    let labels: Vec<String> = [CPU_LABEL, MEMORY_LABEL]
        .map(|label| catalog.text(label).to_owned())
        .to_vec();
    let label = widest(measure, &labels, TextStyle::Label);
    let rates: Vec<String> = every_rate_label()
        .iter()
        .flat_map(|rate| {
            let rate = catalog.decimal_text(rate);
            [catalog.fill(RECEIVED, [&rate]), catalog.fill(SENT, [&rate])]
        })
        .collect();
    let rate = widest(measure, &rates, TextStyle::Readout);
    let padded = widest(measure, &percents(true, catalog), TextStyle::BarValue);
    let plain = widest(measure, &percents(false, catalog), TextStyle::BarValue);

    // Premium: the value in its own slot end, the label before it.
    assert!(plain <= PREMIUM_VALUE_WIDTH, "{language} premium value {plain}");
    assert!(
        label <= PREMIUM_SLOT_WIDTH - PREMIUM_VALUE_WIDTH,
        "{language} premium label {label}"
    );
    // Console stacked: each line on its own across the slot.
    let [stacked_load, _, stacked_network] = STACKED_SLOT_WIDTHS;
    assert!(
        padded <= stacked_load && label <= stacked_load,
        "{language} stacked {padded} {label}"
    );
    assert!(rate <= stacked_network, "{language} stacked network {rate}");
    // Console on one row: the label and the value side by side.
    let [row_load, _, row_network] = ROW_SLOT_WIDTHS;
    assert!(
        label + LABEL_VALUE_GAP + padded <= row_load,
        "{language} row {label} + {padded}"
    );
    assert!(rate <= row_network, "{language} row network {rate}");
    // Console telemetry's footprints, stacked (Comfortable) and on one row,
    // keep 8 at each end of the slots.
    let console = |thickness| spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Console, thickness, BarWidth::Slim);
    for (widths, footprint) in [
        (STACKED_SLOT_WIDTHS, telemetry_main(&console(48.0))),
        (ROW_SLOT_WIDTHS, telemetry_main(&console(40.0))),
    ] {
        let total = widths.iter().sum::<f32>() + SLOT_GAP * 2.0;
        assert!(total + 16.0 <= footprint, "{total} in {footprint}");
    }
    // Vertical cells and rows.
    assert!(widest(measure, &percents(true, catalog), TextStyle::CaptionStrong) <= 40.0);
    assert!(widest(measure, &percents(false, catalog), TextStyle::CaptionStrong) <= 40.0);
    assert!(52.0 + 96.0 + 4.0 + plain <= 224.0 - 8.0, "{language} wide row");
}

#[test]
fn a_wide_volume_row_keeps_room_for_the_device_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str| measure_context.measure_text(text, TextStyle::Caption).width;
    let room = WIDE_WORDS.1 - WIDE_WORDS.0;
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let no_output = catalog.text(VOLUME_NO_OUTPUT);
        assert!(measure(no_output) <= room, "{tag} {no_output:?}");
        // The muted word stands where the level does; the name keeps at
        // least half the row.
        let muted = catalog.text(VOLUME_MUTED_WORD);
        assert!(measure(muted) + 6.0 <= room / 2.0, "{tag} {muted:?}");
        assert!(measure("100") + 6.0 <= room / 2.0);
    }
}

#[test]
fn a_wide_network_and_battery_row_fits_its_words_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str| measure_context.measure_text(text, TextStyle::Caption).width;
    let room = WIDE_WORDS.1 - WIDE_WORDS.0;
    let battery = |charging, minutes_left| BatteryShown { percent: Some(100), charging, full: false, minutes_left };
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for key in [NETWORK_WIFI, NETWORK_ETHERNET, NETWORK_NOT_CONNECTED] {
            assert!(measure(catalog.text(key)) <= room, "{tag} {:?}", catalog.text(key));
        }
        for shown in [battery(false, Some(23 * 60 + 59)), battery(true, None)] {
            let words = battery_wide(&shown, catalog);
            assert!(measure(&words) <= room, "{tag} {words:?}");
        }
    }
}

#[test]
fn the_real_three_letter_languages_fit_a_28_dip_grid_cell_at_every_scale() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let width = |letters: &str| measure_context.measure_text(letters, TextStyle::Label).width;
    // ISO 639-2 codes as the input language reads them, upper-cased.
    let common = ["ENG", "FRA", "DEU", "SPA", "ITA", "NLD", "POR", "RUS", "JPN", "KOR", "ZHO", "SWE"];
    let others = [
        "NOR", "DAN", "FIN", "POL", "CES", "HUN", "TUR", "ELL", "HEB", "ARA", "HIN", "THA", "VIE", "IND", "UKR", "RON",
        "BUL", "HRV", "SLK", "SLV", "CAT", "EUS", "GLG", "MLT", "MON", "WEL", "HMN",
    ];
    for letters in common.into_iter().chain(others) {
        let shows = grid_letters(letters, &width);
        assert_eq!(shows == letters, width(letters) <= GRID_LETTERS_ROOM, "{letters}: three when they fit");
        for dpi in [96.0_f32, 120.0, 144.0, 168.0, 192.0, 216.0, 240.0] {
            let factor = dpi / 96.0;
            // Rasterised, what shows spans whole device pixels and stays inside the 28 DIP plate.
            assert!((width(&shows) * factor).ceil() <= 28.0 * factor, "{shows} at {dpi}: {}", width(&shows));
        }
    }
    for letters in common {
        assert_eq!(grid_letters(letters, &width), letters, "{letters} shows all three");
    }
    // Three of the widest capitals overrun the plate, so a grid cell shows two.
    assert!(width("MWM") > GRID_LETTERS_ROOM, "{}", width("MWM"));
    assert_eq!(grid_letters("MWM", &width), "MW");
}
