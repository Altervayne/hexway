//! Every row's own words measured with the real fonts, in every shipped
//! catalog as it is, at the window's default and least widths: a label never
//! ends in an ellipsis, short of its info button when it has one; a help is
//! one line at the default width and at most two at the least, never wider
//! than 400; English keeps room for a longer translation at the least width,
//! and the pseudo-locale stays within three lines there. A row draws one line
//! source at a time. Every state line a row can draw keeps its budget too,
//! and a row's help lives under its row's own keys.

// -- Crate Imports --
use super::super::colours::with_model_rows;
use super::super::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::super::layout::{LayoutInput, RowLayout};
use super::super::model::SettingsModel;
use super::super::page_words::row_help;
use super::super::pages::Page;
use super::super::row_layout::{HELP_WIDEST, lay_out_row};
use super::super::sheet::{INFO_GAP, info_cell};
use super::super::rows::{Control, RowSpec, page_rows};
use super::super::taskbar_page::{TaskbarFacts, TaskbarState};
use super::super::test_model;
use super::{TRANSLATION_ROOM, every_catalog, lay_out_every_page, rows, shipped};
use crate::hexboard::AskedLimits;
use crate::locale::{Catalog, PSEUDO_TAG};
use crate::render::{LogicalSize, RenderDevice, TextStyle};
use crate::ui::controls::wrap;

/// A switch row's text room at the least width, where a state line may take
/// two lines.
const SWITCH_ROOM_AT_LEAST: f32 = 288.0;

/// The text core's measure, on a device of its own.
pub(super) fn measuring() -> impl Fn(&str, TextStyle) -> f32 {
    let device = RenderDevice::new().expect("a render device");
    move |text, style| device.text_core().measure_context().measure_text(text, style).width
}

/// Every row of every page, whatever its state, laid out alone in `catalog`
/// at `size` over `model`.
fn every_row(
    model: &SettingsModel,
    catalog: &Catalog,
    size: LogicalSize,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> Vec<(Page, RowLayout)> {
    let regions = Regions::of(size);
    let mut laid = Vec::new();
    for page in Page::ALL {
        let input = LayoutInput {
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
            measure,
            catalog,
        };
        // The modules' cards are no row, and their line has the column's width.
        let rows = with_model_rows(page, model, page_rows(page).to_vec());
        for spec in rows.into_iter().filter(|spec| spec.control != Control::ModuleCards) {
            laid.push((page, lay_out_row(&input, spec, 0.0, false)));
        }
    }
    laid
}

/// The test model; the same while Hexway replaces the Windows taskbar with
/// its Main bar ready and lowered clipboard limits wait for an answer, so the
/// rows whose words follow the state show both;
/// and the same with a picture filling the Start button, so the rows only a
/// picture reveals show too.
fn models() -> [SettingsModel; 3] {
    let mut replacing = SettingsModel {
        taskbar: TaskbarFacts { state: TaskbarState::Kept, checklist_met: true, ..TaskbarFacts::default() },
        ..test_model::model()
    };
    let about = AskedLimits { items: true, age: true, total: true };
    replacing.screen_tools.board.past_limits = Some((280, about));
    let mut pictured = test_model::model();
    let button = &mut pictured.settings.look.start_button;
    button.icon = Some(crate::config::TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()));
    button.mode = crate::config::StartButtonMode::Fill;
    [test_model::model(), replacing, pictured]
}

/// The room a row's label has: its text room, or up to its info button.
fn label_room(spec: &RowSpec, row: &RowLayout, width: f32) -> f32 {
    match spec.detail {
        Some(_) => info_cell(row.label_box, width).left - INFO_GAP - row.label_box.left,
        None => row.label_box.width(),
    }
}

#[test]
fn every_label_fits_its_row_and_its_info_button_at_both_widths() {
    let measure = measuring();
    let mut cut = Vec::new();
    for (catalog, _) in shipped() {
        for model in models() {
            for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
                for (page, row) in every_row(&model, catalog, size, &measure) {
                    let width = measure(&row.text.label, TextStyle::Body).ceil();
                    if width > label_room(&row.spec, &row, width) {
                        cut.push(format!("{} {} {page:?} {:?} {:?} {width}", catalog.tag(), size.width, row.spec.id, row.text.label));
                    }
                }
            }
        }
    }
    assert!(cut.is_empty(), "labels cut:\n{}", cut.join("\n"));
}

#[test]
fn every_help_is_one_line_wide_and_two_at_the_least_width() {
    let measure = measuring();
    let mut long = Vec::new();
    for catalog in every_catalog() {
        let growth = if catalog.tag() == "en" { TRANSLATION_ROOM } else { 1.0 };
        let pseudo = catalog.tag() == PSEUDO_TAG;
        for (size, model) in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE].into_iter().flat_map(|size| models().map(|model| (size, model))) {
            let least = size == SETTINGS_MINIMUM_SIZE;
            for (page, row) in every_row(&model, catalog, size, &measure) {
                let Some(help) = row_help(&row.spec, catalog).filter(|help| !help.is_empty()) else {
                    continue;
                };
                let room = row.label_box.width().min(HELP_WIDEST);
                let caption = |text: &str| measure(text, TextStyle::Caption);
                let grown = |text: &str| caption(text) * growth;
                let lines = wrap(&caption, &help, room).len();
                let mut fails = (!pseudo && lines > if least { 2 } else { 1 }) || (pseudo && least && lines > 3);
                fails |= least && growth > 1.0 && wrap(&grown, &help, room).len() > 2;
                if fails {
                    long.push(format!("{} {} {page:?} {:?} {lines} lines in {room}: {help}", catalog.tag(), size.width, row.spec.id));
                }
            }
        }
    }
    assert!(long.is_empty(), "helps too long:\n{}", long.join("\n"));
}

#[test]
fn a_row_draws_one_line_at_a_time_at_the_default_width() {
    for (catalog, _) in shipped() {
        for model in models() {
            for layout in lay_out_every_page(&model, catalog, SETTINGS_SIZE) {
                for row in rows(&layout).filter(|row| !row.text.locked()) {
                    let own = row.help_lines.len() - row.lead_lines;
                    assert!(own <= 1, "{} {:?} draws {own} lines: {:?}", catalog.tag(), row.spec.id, row.help_lines);
                }
            }
        }
    }
}

/// Every state line a row can draw in `catalog`: every text under a row's
/// own keys past its label, help, keywords and step, and every help, note,
/// reason and refusal line, sample values in its placeholders. A lock's line
/// wraps short of its glyph and Open instead, and a refusal's reason goes
/// mid-sentence on the status line, in lower case.
fn state_lines(catalog: &Catalog) -> Vec<(String, String)> {
    let row_own = |key: &str| ["settings.row.", "editor.row."].iter().any(|prefix| key.starts_with(prefix));
    let shared = ["settings.help.", "settings.note.", "settings.reason.", "settings.refusal."];
    let sample = |text: &str| {
        let mut filled = String::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            filled.push_str(&rest[..open]);
            let close = rest[open..].find('}').map_or(rest.len(), |close| open + close + 1);
            filled.push_str(match &rest[open..close] {
                "{page}" => "Appearance",
                "{screens}" => "Display 2, Display 3",
                "{base}" => "Deep space",
                "{record}" => "routine.r12",
                _ => "12",
            });
            rest = &rest[close..];
        }
        filled + rest
    };
    catalog
        .every_text()
        .into_iter()
        .filter(|(key, text)| {
            let last = key.rsplit('.').next().unwrap_or_default();
            let own = row_own(key) && !["label", "help", "keywords", "step", "locked"].contains(&last);
            let mid_sentence = text.starts_with(|first: char| first.is_lowercase());
            (own || shared.iter().any(|prefix| key.starts_with(prefix))) && !mid_sentence
        })
        .map(|(key, text)| (key.to_owned(), sample(&text)))
        .collect()
}

#[test]
fn every_state_line_holds_one_line_wide_and_two_in_a_switch_row_at_the_least_width() {
    let measure = measuring();
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let mut long = Vec::new();
    for (catalog, _) in shipped() {
        for (key, line) in state_lines(catalog) {
            let lines = wrap(&caption, &line, SWITCH_ROOM_AT_LEAST).len();
            if caption(&line) > HELP_WIDEST || lines > 2 {
                long.push(format!("{} {key} {:.0} / {lines}: {line}", catalog.tag(), caption(&line)));
            }
        }
    }
    assert!(long.is_empty(), "state lines too long:\n{}", long.join("\n"));
}

#[test]
fn every_row_s_help_lives_under_its_own_keys() {
    let shapes = ["settings.row.", "editor.row.", "settings.help.", "settings.note.", "settings.reason.", "settings.refusal."];
    for spec in Page::ALL.into_iter().flat_map(page_rows) {
        if let Some(help) = spec.help {
            assert!(shapes.iter().any(|shape| help.key().starts_with(shape)), "{:?}: {}", spec.id, help.key());
        }
    }
}
