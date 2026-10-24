//! The editor window by keyboard: Find, the search and the rail never take
//! it off its record, the first Tab lands on the name for every kind of
//! record, and the step list is one Tab stop, drawn on a real device off
//! screen.

use super::record_open::RecordOpen;
use super::record_tests::{act, record, window};
use super::rows::EditorRow;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, RenderDevice};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsPainter, SettingsView};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use std::time::Instant;

fn key(key: StartKey, shift: bool) -> StartKeyEvent {
    let modifiers = StartModifiers {
        shift,
        ..StartModifiers::default()
    };
    StartKeyEvent::Pressed {
        key,
        modifiers,
        repeat: false,
    }
}

#[test]
fn find_the_search_and_the_rail_never_take_the_editor_window_anywhere() {
    let mut view = record("routine.r1");
    let now = Instant::now();
    view.on_key(key(StartKey::Find, false), now);
    assert!(view.field.is_none(), "no search to type in");
    for character in "tray".chars() {
        view.on_key(StartKeyEvent::Character(character), now);
    }
    view.on_key(key(StartKey::Down, false), now);
    view.on_key(key(StartKey::Enter, false), now);
    act(&mut view, Target::Search);
    act(&mut view, Target::Nav(Page::Screens));
    view.go_back();
    assert_eq!(view.page, Page::Record);
    assert_eq!(view.record_open(), Some(&RecordOpen::Record("routine.r1".to_owned())));
}

#[test]
fn the_step_list_is_one_tab_stop_and_the_first_tab_lands_on_the_name() {
    let device = RenderDevice::new().expect("a render device");
    let draw = |view: &mut SettingsView| {
        let palette = Palette::CORRIDOR;
        device
            .draw_pixels(720, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
            .expect("drawn");
    };
    let tab = |view: &mut SettingsView, back: bool| {
        view.on_key(key(StartKey::Tab, back), Instant::now());
        draw(view);
        view.focus
    };
    let kinds = [
        (RecordOpen::Record("routine.r1".to_owned()), RowId::Editor(EditorRow::Name)),
        (RecordOpen::Record("command.c1".to_owned()), RowId::Editor(EditorRow::Name)),
        (RecordOpen::Hive("writing".to_owned()), RowId::HiveName),
    ];
    for (open, name) in kinds {
        let mut view = window(open);
        view.focus = None;
        draw(&mut view);
        assert_eq!(tab(&mut view, false), Some(Target::Field(name)));
    }
    let mut view = record("routine.r1");
    draw(&mut view);
    assert_eq!(view.focus, Some(Target::StepRow(0)));
    let after = tab(&mut view, false);
    assert!(!matches!(after, Some(Target::StepRow(_))), "past the list in one Tab: {after:?}");
    assert_eq!(tab(&mut view, true), Some(Target::StepRow(0)), "and back onto it in one");
}

#[test]
fn the_text_cursor_shows_over_the_fields_a_press_lands_in_and_nowhere_else() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::CORRIDOR;
    let mut view = record("command.c1");
    device
        .draw_pixels(720, 96, |context| SettingsPainter { view: &mut view, palette: &palette }.paint_base(context))
        .expect("drawn");
    let middle = |bounds: crate::render::LogicalRect| crate::render::LogicalPoint {
        x: (bounds.left + bounds.right) / 2.0,
        y: (bounds.top + bounds.bottom) / 2.0,
    };
    let name = view.hits.iter().find(|(_, hit)| *hit == Target::Field(RowId::Editor(EditorRow::Name)));
    let name = middle(name.expect("the name field is drawn").0);
    assert!(view.takes_text_at(name), "the name field");
    let others: Vec<_> = view.hits.iter().filter(|(_, hit)| !matches!(hit, Target::Field(_) | Target::Search)).collect();
    assert!(!others.is_empty());
    for (bounds, hit) in others {
        let at = middle(*bounds);
        if !matches!(view.hit_at(at), Some(Target::Field(_) | Target::Search)) {
            assert!(!view.takes_text_at(at), "{hit:?} keeps the arrow");
        }
    }
}
