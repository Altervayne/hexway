//! Every clock line over a whole year of dates, every day of every month,
//! measured with the real fonts in every placement and every shipped
//! language. English holds the shipped budgets; every other language keeps a
//! DIP to spare for a font update, and fails naming the language, the styles,
//! the widths and the room.

// -- Crate Imports --
use super::clock_text::{ClockReading, clock_lines};
use super::text_budget_tests::widest;
use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
use crate::locale::Catalog;
use crate::render::{RenderDevice, TextStyle};
use crate::ui::bar::BarSpec;

/// Every shipped catalog, with the room it must leave in a fixed slot.
fn shipped() -> Vec<(&'static Catalog, f32)> {
    crate::locale::offered_languages()
        .map(|tag| {
            let spare = if tag == "en" { 0.0 } else { 1.0 };
            (Catalog::bundled(tag).expect("bundled"), spare)
        })
        .collect()
}

/// Every reading worth checking: each weekday with each day of each month,
/// at the widest times.
fn readings() -> Vec<ClockReading> {
    let mut readings = Vec::new();
    for day_of_week in 0..7 {
        for month in 1..=12 {
            for day in 1..=31 {
                for (hour, minute, second) in [(23, 59, 59), (8, 8, 8), (0, 0, 0)] {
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
        part: crate::config::BarPart::Whole,
        edge,
        form,
        aesthetic,
        thickness,
        vertical_width: width,
        details: Details::ALL,
        clock_seconds: false,
        lineup: crate::config::BarLineup::home(crate::config::BarModules::of(&crate::config::BarModule::ALL)),
        media_titles: true,
        status_icons: crate::config::StatusIcons::ALL,
        alignment: crate::config::BarAlignment::Left,
        media_place: crate::config::MediaPlace::BarEnd,
        centred_media_place: crate::config::CentredMediaPlace::Left,
        start_search: crate::config::StartButtonSearch::WhenRoom,
        show_desktop: true,
        reserved_middle: false,
        language_pair: false,
    }
}

#[test]
fn clock_lines_fit_their_element_in_every_placement() {
    let device = RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    for (catalog, spare) in shipped() {
        let measure = |text: &str, style| measure_context.measure_text(text, style).width + spare;
        clock_lines_fit(&measure, catalog);
    }
}

fn clock_lines_fit(measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) {
    let language = catalog.tag();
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
        lineup: crate::config::BarLineup::home(crate::config::BarModules::of(&crate::config::BarModule::ALL)),
        ..spec
    };
    let premium =
        |form, thickness| spec(DockEdge::Bottom, form, BarStyle::Premium, thickness, slim);
    let with_seconds = [
        (
            seconds(premium(BarForm::Docked, 48.0)),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            88.0,
            false,
        ),
        (
            seconds(premium(BarForm::Docked, 32.0)),
            TextStyle::BarValue,
            None,
            88.0,
            false,
        ),
        (
            seconds(premium(BarForm::Islands, 48.0)),
            TextStyle::BarValue,
            Some(TextStyle::Caption),
            148.0,
            true,
        ),
    ];
    // A top bar's clock, less the margin its time keeps from the end.
    let top = |aesthetic, shows_seconds| {
        let mut look = spec(DockEdge::Top, BarForm::Docked, aesthetic, 32.0, slim);
        look.part = crate::config::BarPart::TopBar;
        look.clock_seconds = shows_seconds;
        look
    };
    let top_bar = [
        (top(BarStyle::Premium, false), 136.0),
        (top(BarStyle::Premium, true), 160.0),
        (top(BarStyle::Console, false), 160.0),
    ]
    .map(|(look, width)| (look, TextStyle::BarValue, Some(TextStyle::Caption), width, true));
    for (spec, time_style, date_style, width, one_line) in
        placements.into_iter().chain(with_seconds).chain(top_bar)
    {
        let lines: Vec<_> = readings()
            .into_iter()
            .map(|reading| clock_lines(Some(reading), &spec, catalog))
            .collect();
        let times: Vec<String> = lines.iter().map(|line| line.time.clone()).collect();
        let dates: Vec<String> = lines
            .iter()
            .flat_map(|line| [line.date.clone(), line.extra.clone().unwrap_or_default()])
            .collect();
        let time = widest(measure, &times, time_style);
        let date = date_style.map_or(0.0, |style| widest(measure, &dates, style));
        if one_line {
            assert!(
                time + 8.0 + date <= width,
                "{language} {spec:?} {time_style:?} {date_style:?}: {time} + {date} in {width}"
            );
        } else {
            assert!(
                time <= width && date <= width,
                "{language} {spec:?} {time_style:?} {date_style:?}: {time} / {date} in {width}"
            );
        }
    }
}
