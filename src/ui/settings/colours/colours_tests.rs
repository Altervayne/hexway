//! The colours' view: a held slider draws a draft and writes once, a lost
//! press writes nothing, the accent's slider stops where it would be
//! refused, the fields write or refuse, and the person's presets show after
//! the preset row and answer Use, Delete and a new name.

use super::{Seed, SeedDraft, with_model_rows};
use crate::config::{BarStyle, Edit, HexColour, LookPreset, SurfaceSetting, UserPreset};
use crate::locale::Catalog;
use crate::render::theme::Rgb8;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use std::time::Instant;

const TRACK: LogicalRect = LogicalRect {
    left: 100.0,
    top: 0.0,
    right: 400.0,
    bottom: 28.0,
};

fn at(x: f32) -> LogicalPoint {
    LogicalPoint { x, y: 14.0 }
}

/// A view with `seed`'s track `channel` drawn at `TRACK`, showing `shown`.
fn holding(seed: Seed, channel: usize, shown: Rgb8) -> SettingsView {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    view.hits.push((TRACK, Target::SeedTrack(seed, channel)));
    view.colours.shown.push((seed, shown));
    view
}

#[test]
fn a_held_slider_draws_a_draft_and_writes_once_when_let_go() {
    let mut view = holding(Seed::Surfaces, 2, Rgb8::new(0x15, 0x12, 0x0E));
    let pressed = view
        .seed_press(Some(Target::SeedTrack(Seed::Surfaces, 2)), at(100.0))
        .expect("the track answers");
    assert!(matches!(
        pressed.action,
        SettingsAction::PreviewSeed(Some(SeedDraft::Surfaces(colour))) if colour == Rgb8::new(0, 0, 0)
    ));
    let moved = view.seed_follow(at(250.0)).expect("the slider is held");
    assert!(matches!(moved.action, SettingsAction::PreviewSeed(Some(_))));
    let released = view.seed_release().expect("the slider was held");
    let SettingsAction::Commit { edits, .. } = released.action else {
        panic!("one write: {:?}", released.action);
    };
    assert!(matches!(edits.as_slice(), [Edit::Surfaces(SurfaceSetting::Custom(_))]));
    assert_eq!(view.seed_release(), None);
}

#[test]
fn a_lost_press_puts_the_colours_back_and_writes_nothing() {
    let mut view = holding(Seed::Text, 0, Rgb8::new(0xE8, 0xE6, 0xE2));
    view.seed_press(Some(Target::SeedTrack(Seed::Text, 0)), at(300.0));
    let cancelled = view.seed_cancel().expect("the slider was held");
    assert_eq!(cancelled.action, SettingsAction::PreviewSeed(None));
    assert_eq!(view.seed_release(), None);
}

#[test]
fn the_accent_slider_stops_where_the_accent_would_be_refused() {
    let mut view = holding(Seed::Accent, 2, Rgb8::new(0x3C, 0xC4, 0xD8));
    let pressed = view
        .seed_press(Some(Target::SeedTrack(Seed::Accent, 2)), at(100.0))
        .expect("the track answers");
    assert_eq!(pressed.action, SettingsAction::None);
    let held = view.colours.drag.expect("still held");
    let back = crate::ui::controls::colour_of(held.values, &Seed::Accent.channels());
    assert!(Seed::Accent.takes(back, &crate::render::theme::Palette::CORRIDOR));
}

#[test]
fn the_fields_write_a_seed_or_a_colour_and_refuse_what_would_not_read() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    let text = view
        .apply_colours_field(RowId::Seed(Seed::Text), "#e0e0e0")
        .flatten()
        .expect("a write");
    assert!(matches!(
        text.action,
        SettingsAction::Commit { ref edits, .. } if edits == &[Edit::Text(HexColour { red: 0xE0, green: 0xE0, blue: 0xE0 })]
    ));
    let added = view
        .apply_colours_field(RowId::AddObjectColour, "#3f6b66")
        .flatten()
        .expect("a write");
    assert!(matches!(added.action, SettingsAction::Commit { ref edits, .. } if matches!(edits.as_slice(), [Edit::ObjectColors(colours)] if colours.len() == 1)));
    let refused = view
        .apply_colours_field(RowId::AddObjectColour, "#777777")
        .flatten()
        .expect("a refusal");
    assert_eq!(refused.action, SettingsAction::None);
    assert!(view.note.is_some());
    assert_eq!(view.apply_colours_field(RowId::Seed(Seed::Text), "  "), Some(None));
    assert_eq!(view.apply_colours_field(RowId::Thickness, "40"), None);
}

#[test]
fn the_persons_presets_follow_the_preset_row_and_answer_use_delete_and_a_name() {
    let mut settings = model();
    settings.user_presets = vec![UserPreset {
        id: "0a1b2c3d".to_owned(),
        name: Some("Night desk".to_owned()),
        base: LookPreset::Dock,
        look: Default::default(),
    }];
    let specs = with_model_rows(Page::Appearance, &settings, page_rows(Page::Appearance).to_vec());
    let preset = specs.iter().position(|spec| spec.id == RowId::Preset).expect("a preset row");
    assert_eq!(specs[preset + 1].id, RowId::UserPreset(0));
    let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
    let used = view.activate(Target::Line(RowId::UserPreset(0), 0), Instant::now());
    assert!(matches!(
        used.action,
        SettingsAction::Commit { ref edits, .. } if edits == &[Edit::UserPreset("0a1b2c3d".to_owned())]
    ));
    let deleted = view.activate(Target::Line(RowId::UserPreset(0), 1), Instant::now());
    assert_eq!(deleted.action, SettingsAction::DeletePreset("0a1b2c3d".to_owned()));
    let renamed = view
        .apply_colours_field(RowId::UserPreset(0), "Day desk")
        .flatten()
        .expect("a rename");
    assert_eq!(
        renamed.action,
        SettingsAction::RenamePreset {
            id: "0a1b2c3d".to_owned(),
            name: "Day desk".to_owned()
        }
    );
    assert_eq!(view.apply_colours_field(RowId::UserPreset(0), "Night desk"), Some(None));
}

#[test]
fn the_colours_page_opens_from_appearance_and_back_returns_there() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    view.activate(Target::Segment(RowId::Surfaces, 3), Instant::now());
    assert_eq!(view.page, Page::Colours);
    assert_eq!(Page::Colours.parent(), Some(Page::Appearance), "listed under Appearance");
    view.go_back();
    assert_eq!(view.page, Page::Appearance);
    view.activate(Target::Button(RowId::CustomizeColours), Instant::now());
    assert_eq!(view.page, Page::Colours, "the door opens it too");
}

#[test]
fn a_refused_colour_keeps_what_was_typed_until_it_is_put_back() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    let row = RowId::Seed(Seed::Accent);
    view.begin_field(Some(row));
    view.edit_field(|edit| {
        *edit = crate::ui::controls::TextEdit::with_text("#101010");
        true
    });
    let refused = view.leave_field().expect("a refusal");
    assert_eq!(refused.action, SettingsAction::None);
    assert_eq!(view.typed_text(row), Some("#101010"));
    view.begin_field(Some(row));
    assert_eq!(view.field.as_ref().map(|field| field.edit.text()), Some("#101010"));
    view.cancel_field();
    assert_eq!(view.typed_text(row), None);
    assert!(view.note.is_none());
}

#[test]
fn a_refusal_appearing_never_moves_a_colour_field() {
    use crate::ui::settings::layout::{Block, LayoutInput, lay_out};
    let settings = model();
    let measure = |text: &str, _| text.len() as f32 * 7.0;
    let words = crate::ui::copy::Phrase::new(crate::ui::settings::copy::ACCENT_TOO_DARK);
    let controls = |page, note| {
        let layout = lay_out(&LayoutInput {
            model: &settings,
            page,
            search: None,
            column_left: 0.0,
            column_width: 640.0,
            confirming: None,
            sheet: None,
            note,
            recording: None,
            band_menu: false,
            screen: 0,
            measure: &measure,
            catalog: Catalog::english(),
        });
        let rows = layout.blocks.into_iter().filter_map(|block| match block {
            Block::Row(row) => Some((row.spec.id, row.control)),
            _ => None,
        });
        rows.collect::<Vec<_>>()
    };
    for (page, row) in [(Page::Colours, RowId::Seed(Seed::Accent)), (Page::Appearance, RowId::CustomAccent)] {
        let plain = controls(page, None);
        assert!(plain.iter().any(|(id, _)| *id == row), "{row:?} is laid out");
        assert_eq!(plain, controls(page, Some((row, &words))), "{row:?}");
    }
}

#[test]
fn every_refusal_in_every_language_fits_the_room_its_field_keeps() {
    use super::refusals_of;
    use crate::render::{RenderDevice, TextStyle};
    use crate::ui::settings::copy;
    use crate::ui::settings::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
    use crate::ui::settings::layout::{Block, LayoutInput, lay_out};
    use crate::ui::settings::row_layout::NOTE_INSET;
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    let settings = model();
    for tag in crate::locale::offered_languages().chain([crate::locale::PSEUDO_TAG]) {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            let regions = Regions::of(size);
            let rows = |page, note: Option<(RowId, &crate::ui::copy::Phrase)>| {
                let layout = lay_out(&LayoutInput {
                    model: &settings,
                    page,
                    search: None,
                    column_left: regions.column_left,
                    column_width: regions.column_width,
                    confirming: None,
                    sheet: None,
                    note,
                    recording: None,
                    band_menu: false,
                    screen: 0,
                    measure: &measure,
                    catalog,
                });
                let rows = layout.blocks.into_iter().filter_map(|block| match block {
                    Block::Row(row) => Some(row),
                    _ => None,
                });
                rows.collect::<Vec<_>>()
            };
            for page in [Page::Colours, Page::Appearance] {
                let plain = rows(page, None);
                for field in plain.iter().filter(|row| !refusals_of(row.spec.id).0.is_empty()) {
                    let id = field.spec.id;
                    let room = field.label_box.right - field.label_box.left - NOTE_INSET;
                    let nearest = measure(catalog.text(copy::USE_NEAREST), TextStyle::Caption);
                    assert!(nearest <= room, "{tag} {id:?}: the remedy's action is cut");
                    for refusal in refusals_of(id).0 {
                        let words = crate::ui::copy::Phrase::new(*refusal);
                        let noted = rows(page, Some((id, &words)));
                        let bounds = |rows: &[crate::ui::settings::layout::RowLayout]| {
                            rows.iter().map(|row| (row.spec.id, row.bounds, row.control)).collect::<Vec<_>>()
                        };
                        assert_eq!(bounds(&plain), bounds(&noted), "{tag} {}x{} {id:?} {refusal:?}", size.width, size.height);
                        let row = noted.iter().find(|row| row.spec.id == id).expect("the field");
                        for line in &row.note_lines {
                            assert!(measure(line, TextStyle::Caption) <= room, "{tag} {id:?}: {line}");
                        }
                        let help = if row.help_lines.is_empty() { 0.0 } else { 2.0 + row.help_lines.len() as f32 * 16.0 };
                        let lines = row.note_lines.len() + usize::from(refusals_of(id).1);
                        let end = row.label_box.bottom + help + lines as f32 * 20.0;
                        let under = row.control.left < row.label_box.right;
                        let limit = if under { row.control.top } else { row.bounds.bottom };
                        assert!(end <= limit, "{tag} {id:?} {refusal:?}: the note runs to {end}, past {limit}");
                    }
                }
            }
        }
    }
}
