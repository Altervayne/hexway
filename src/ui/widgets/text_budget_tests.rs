//! Every fixed slot measured against the widest text it can show, with the
//! real fonts: telemetry values, labels and every network label the formatter
//! can produce, and every clock line over a whole year of dates. A slot that
//! would clip or overlap its neighbour fails here, not on the bar.

// -- Crate Imports --
use super::clock::{ClockReading, clock_lines};
use super::rate_format::every_rate_label;
use super::telemetry::{
    PREMIUM_SLOT_WIDTH, PREMIUM_VALUE_WIDTH, ROW_SLOT_WIDTHS, SLOT_GAP, STACKED_SLOT_WIDTHS,
};
use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::bar::BarSpec;

/// The least room kept between a one-row label and its value.
const LABEL_VALUE_GAP: f32 = 4.0;
/// Console telemetry's footprints, stacked and on one row.
const STACKED_FOOTPRINT: f32 = 168.0;
const ROW_FOOTPRINT: f32 = 204.0;

/// The widest of `texts` in `style`.
fn widest(measure: &dyn Fn(&str, TextStyle) -> f32, texts: &[String], style: TextStyle) -> f32 {
    texts
        .iter()
        .map(|text| measure(text, style))
        .fold(0.0, f32::max)
}

fn percents(padded: bool) -> Vec<String> {
    let mut values: Vec<String> = (0..=100)
        .map(|value| {
            if padded {
                format!("{value:02}%")
            } else {
                format!("{value}%")
            }
        })
        .collect();
    values.extend(["--".to_owned(), "--%".to_owned()]);
    values
}

#[test]
fn telemetry_slots_hold_their_widest_text() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let labels: Vec<String> = ["CPU", "RAM"].map(str::to_owned).to_vec();
    let label = widest(&measure, &labels, TextStyle::Label);
    let rates: Vec<String> = every_rate_label()
        .iter()
        .flat_map(|rate| [format!("dn {rate}"), format!("up {rate}")])
        .collect();
    let rate = widest(&measure, &rates, TextStyle::Readout);
    let padded = widest(&measure, &percents(true), TextStyle::BarValue);
    let plain = widest(&measure, &percents(false), TextStyle::BarValue);

    // Premium: the value in its own slot end, the label before it.
    assert!(plain <= PREMIUM_VALUE_WIDTH, "premium value {plain}");
    assert!(
        label <= PREMIUM_SLOT_WIDTH - PREMIUM_VALUE_WIDTH,
        "premium label {label}"
    );
    // Console stacked: each line on its own across the slot.
    let [stacked_load, _, stacked_network] = STACKED_SLOT_WIDTHS;
    assert!(
        padded <= stacked_load && label <= stacked_load,
        "stacked {padded} {label}"
    );
    assert!(rate <= stacked_network, "stacked network {rate}");
    // Console on one row: the label and the value side by side.
    let [row_load, _, row_network] = ROW_SLOT_WIDTHS;
    assert!(
        label + LABEL_VALUE_GAP + padded <= row_load,
        "row {label} + {padded}"
    );
    assert!(rate <= row_network, "row network {rate}");
    for (widths, footprint) in [
        (STACKED_SLOT_WIDTHS, STACKED_FOOTPRINT),
        (ROW_SLOT_WIDTHS, ROW_FOOTPRINT),
    ] {
        let total = widths.iter().sum::<f32>() + SLOT_GAP * 2.0;
        assert!(total <= footprint, "{total} in {footprint}");
    }
    // Vertical cells and rows.
    assert!(widest(&measure, &percents(true), TextStyle::CaptionStrong) <= 40.0);
    assert!(widest(&measure, &percents(false), TextStyle::CaptionStrong) <= 40.0);
    assert!(52.0 + 96.0 + 4.0 + plain <= 224.0 - 8.0, "wide row");
}

/// Every reading worth checking: each weekday, each month, the widest days,
/// and the widest times.
fn readings() -> Vec<ClockReading> {
    let mut readings = Vec::new();
    for day_of_week in 0..7 {
        for month in 1..=12 {
            for (day, hour, minute, second) in [(30, 23, 59, 59), (8, 8, 8, 8), (1, 0, 0, 0)] {
                readings.push(ClockReading {
                    hour,
                    minute,
                    second,
                    day,
                    month,
                    day_of_week,
                });
            }
        }
    }
    readings
}

fn spec(
    edge: DockEdge,
    form: BarForm,
    aesthetic: BarStyle,
    thickness: f32,
    width: BarWidth,
) -> BarSpec {
    BarSpec {
        edge,
        form,
        aesthetic,
        thickness,
        vertical_width: width,
        details: Details::ALL,
        clock_seconds: false,
    }
}

#[test]
fn clock_lines_fit_their_element_in_every_placement() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let (slim, wide) = (BarWidth::Slim, BarWidth::Wide);
    // (spec, time style, date style when a date shows, element width, one line).
    let placements = [
        (
            spec(
                DockEdge::Bottom,
                BarForm::Docked,
                BarStyle::Premium,
                48.0,
                slim,
            ),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            80.0,
            false,
        ),
        (
            spec(
                DockEdge::Bottom,
                BarForm::Docked,
                BarStyle::Premium,
                32.0,
                slim,
            ),
            TextStyle::BarValue,
            None,
            64.0,
            false,
        ),
        (
            spec(
                DockEdge::Bottom,
                BarForm::Docked,
                BarStyle::Console,
                48.0,
                slim,
            ),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            88.0,
            false,
        ),
        (
            spec(
                DockEdge::Bottom,
                BarForm::Islands,
                BarStyle::Premium,
                48.0,
                slim,
            ),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            120.0,
            true,
        ),
        (
            spec(
                DockEdge::Bottom,
                BarForm::Islands,
                BarStyle::Console,
                48.0,
                slim,
            ),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            148.0,
            true,
        ),
        (
            spec(
                DockEdge::Left,
                BarForm::Docked,
                BarStyle::Premium,
                48.0,
                slim,
            ),
            TextStyle::SlimBarValue,
            Some(TextStyle::Label),
            40.0,
            false,
        ),
        (
            spec(
                DockEdge::Left,
                BarForm::Docked,
                BarStyle::Console,
                48.0,
                slim,
            ),
            TextStyle::SlimBarValue,
            Some(TextStyle::Label),
            40.0,
            false,
        ),
        (
            spec(
                DockEdge::Left,
                BarForm::Docked,
                BarStyle::Premium,
                48.0,
                wide,
            ),
            TextStyle::Heading,
            Some(TextStyle::Caption),
            208.0,
            false,
        ),
        (
            spec(
                DockEdge::Left,
                BarForm::Docked,
                BarStyle::Console,
                48.0,
                wide,
            ),
            TextStyle::Heading,
            Some(TextStyle::Label),
            208.0,
            false,
        ),
    ];
    let seconds = |spec: BarSpec| BarSpec {
        clock_seconds: true,
        ..spec
    };
    let premium = |form, thickness| spec(DockEdge::Bottom, form, BarStyle::Premium, thickness, slim);
    let with_seconds = [
        (seconds(premium(BarForm::Docked, 48.0)), TextStyle::BarValue, Some(TextStyle::Caption), 88.0, false),
        (seconds(premium(BarForm::Docked, 32.0)), TextStyle::BarValue, None, 88.0, false),
        (seconds(premium(BarForm::Islands, 48.0)), TextStyle::BarValue, Some(TextStyle::Caption), 148.0, true),
    ];
    for (spec, time_style, date_style, width, one_line) in placements.into_iter().chain(with_seconds) {
        let lines: Vec<_> = readings()
            .into_iter()
            .map(|reading| clock_lines(Some(reading), &spec))
            .collect();
        let times: Vec<String> = lines.iter().map(|line| line.time.clone()).collect();
        let dates: Vec<String> = lines
            .iter()
            .flat_map(|line| [line.date.clone(), line.extra.clone().unwrap_or_default()])
            .collect();
        let time = widest(&measure, &times, time_style);
        let date = date_style.map_or(0.0, |style| widest(&measure, &dates, style));
        if one_line {
            assert!(
                time + 8.0 + date <= width,
                "{spec:?}: {time} + {date} in {width}"
            );
        } else {
            assert!(
                time <= width && date <= width,
                "{spec:?}: {time} / {date} in {width}"
            );
        }
    }
}
