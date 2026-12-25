//! The Making room row: where it sits, what choosing a way writes, the lock from
//! `config.ini`, the keys, the form it waits on, its pictures and the words'
//! room in every language.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::copy;
use super::dock_room_picture::{PLAY, dock_foot};
use super::dock_room_row::{WAYS, chosen, control_size};
use super::outcome::SettingsAction;
use super::pages::Page;
use super::row_rule::{reason, revealer, row_shown};
use super::rows::{Control, RowId, page_rows};
use super::target::Target;
use super::test_model::{SCREEN, model_on_screens};
use super::{SettingsPainter, SettingsView};
use crate::config::{BarStyle, DockRoom, Edit, SettingKey, reload_config_file};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, LogicalRect, MotionScale, RenderDevice, TextStyle};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

/// The window on a screen in dock form, `config` after it.
fn view(config: &str) -> SettingsView {
    let config = format!("[{SCREEN}]\nform = dock\n{config}");
    let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    let mut view = SettingsView::new(model_on_screens(&config, 1), BarStyle::Premium, Catalog::english());
    view.hits = (0..WAYS.len())
        .map(|index| {
            let left = 300.0 + index as f32 * 100.0;
            (LogicalRect { left, top: 200.0, right: left + 90.0, bottom: 280.0 }, Target::Segment(RowId::DockRoom, index))
        })
        .collect();
    view
}

fn committed(action: SettingsAction) -> (Vec<Edit>, String) {
    match action {
        SettingsAction::Commit { edits, label, .. } => (edits, label.render(Catalog::english())),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_row_closes_the_docks_card_and_offers_only_ways_that_do_something() {
    let rows = page_rows(Page::Appearance);
    let place = |id| rows.iter().position(|spec| spec.id == id).expect("on the page");
    assert_eq!(place(RowId::DockRoom), place(RowId::Magnification) + 1);
    let spec = rows[place(RowId::DockRoom)];
    assert_eq!((spec.key, spec.control), (Some(SettingKey::DockRoom), Control::DockRooms));
    assert_eq!(WAYS, [DockRoom::MovesAside, DockRoom::Stays, DockRoom::AlwaysHides]);
    let names = copy::DOCK_ROOM_CHOICES.map(|name| Catalog::english().text(name));
    assert_eq!(names, ["Moves aside", "Stays", "Always hides"]);
    assert!(Page::Appearance.keys().contains(&SettingKey::DockRoom), "the page's reset takes it");
}

#[test]
fn choosing_a_way_writes_it_once_and_the_reset_takes_it_back() {
    let mut view = view("");
    let now = Instant::now();
    assert_eq!(chosen(&view.model), Some(0), "moves aside is the default");
    assert_eq!(view.activate(Target::Segment(RowId::DockRoom, 0), now).action, SettingsAction::None);
    for (index, name) in [(1, "Stays"), (2, "Always hides")] {
        let (edits, label) = committed(view.activate(Target::Segment(RowId::DockRoom, index), now).action);
        assert_eq!((edits, label), (vec![Edit::DockRoom(WAYS[index])], format!("Making room to {name}")));
    }
    let reset = view.activate(Target::Reset(RowId::DockRoom), now).action;
    assert!(matches!(reset, SettingsAction::Reset { key: SettingKey::DockRoom, .. }), "{reset:?}");
}

#[test]
fn the_arrows_choose_beside_the_chosen_way() {
    let mut view = view("");
    view.focus = Some(Target::Segment(RowId::DockRoom, 0));
    let right = StartKeyEvent::Pressed { key: StartKey::Right, modifiers: StartModifiers::default(), repeat: false };
    let (edits, _) = committed(view.on_key(right, Instant::now()).action);
    assert_eq!(edits, vec![Edit::DockRoom(DockRoom::Stays)]);
    assert_eq!(view.focus, Some(Target::Segment(RowId::DockRoom, 1)));
}

#[test]
fn config_ini_locks_the_row_and_another_form_leaves_it_waiting() {
    let mut locked = view("[dock]\nroom = stays\n");
    assert_eq!(chosen(&locked.model), Some(1));
    assert_eq!(locked.activate(Target::Segment(RowId::DockRoom, 0), Instant::now()).action, SettingsAction::None);

    let mut docked = SettingsView::new(model_on_screens(&Default::default(), 1), BarStyle::Premium, Catalog::english());
    let waits = reason(&docked.model, Page::Appearance, 0, RowId::DockRoom).expect("no dock");
    assert_eq!((waits.text, waits.holds), (copy::NEEDS_A_DOCK, true));
    assert_eq!(docked.activate(Target::Segment(RowId::DockRoom, 1), Instant::now()).action, SettingsAction::None);
}

#[test]
fn the_hiding_rows_show_for_a_dock_that_hides_and_follow_this_row() {
    let hiding = [RowId::RevealDelay, RowId::HideDelay, RowId::HiddenLook, RowId::AttentionReveal];
    for (config, shows) in [("", true), ("[dock]\nroom = always_hides\n", true), ("[dock]\nroom = stays\n", false)] {
        let view = view(config);
        for id in hiding {
            assert_eq!(row_shown(&view.model, Page::Screens, 0, id), shows, "{config} {id:?}");
            let by = revealer(&view.model, 0, id).map(|by| by.row);
            assert_eq!(by, (!shows).then_some(RowId::DockRoom), "{config} {id:?}");
        }
        let visibility = reason(&view.model, Page::Screens, 0, RowId::ScreenVisibility);
        assert_eq!(visibility.map(|reason| reason.text), Some(copy::NOT_USED_IN_DOCK), "{config}");
    }
    let mut refused = view("");
    assert_eq!(reason(&refused.model, Page::Appearance, 0, RowId::DockRoom), None);
    refused.model.screens[0].pop_out_refused = true;
    let said = reason(&refused.model, Page::Appearance, 0, RowId::DockRoom).expect("it cannot hide");
    assert_eq!((said.text, said.holds), (copy::POP_OUT_TASKBAR_SLOT, false));
}

#[test]
fn a_picture_plays_once_under_the_pointer_and_only_at_full_motion() {
    let now = Instant::now();
    let over = |x: f32| StartPointerEvent::Moved { position: LogicalPoint { x: 300.0 + x, y: 240.0 } };
    let mut view = view("");
    view.set_motion(MotionScale::Full, None, Duration::ZERO);
    assert_eq!(view.picture_frame(now), None);
    view.on_pointer(over(20.0), now);
    assert!(view.picture_frame(now).is_some());
    view.on_pointer(over(30.0), now + Duration::from_secs(1));
    assert_eq!(view.picture_frame(now + PLAY), None, "moving on the same one starts nothing");
    view.on_pointer(over(120.0), now + PLAY);
    assert!(view.picture_frame(now + PLAY).is_some(), "the next one plays");
    view.on_pointer(StartPointerEvent::Exited, now + PLAY);
    assert_eq!(view.picture_frame(now + PLAY), None);
    view.set_motion(MotionScale::Reduced, None, Duration::ZERO);
    view.on_pointer(over(20.0), now);
    assert_eq!(view.picture_frame(now), None);

    let foot = |played| dock_foot(DockRoom::MovesAside, played);
    assert_eq!((foot(0.0), foot(0.35), foot(0.7), foot(1.0)), (4.0, 4.0, -20.0, -9.0), "out, gone, a rim left");
    assert_eq!(dock_foot(DockRoom::Stays, 1.0), 4.0);
}

#[test]
fn the_words_keep_to_two_lines_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let width = |text: &str, style: TextStyle| measure.measure_text(text, style).width;
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        let size = control_size(560.0, &width, catalog);
        assert!(size.forced_wide && size.height <= 4.0 + 92.0 + 10.0 + 20.0 + 32.0, "{language:?}: {}", size.height);
        for name in copy::DOCK_ROOM_CHOICES {
            assert!(width(catalog.text(name), TextStyle::Body) <= 170.0, "{language:?}");
        }
    }
}

#[test]
fn the_row_draws_in_both_themes_at_both_scales() {
    let device = RenderDevice::new().expect("a render device");
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        for percent in [100, 150] {
            let mut view = view("");
            view.pending_row = Some(RowId::DockRoom);
            let size = (980 * percent / 100, 720 * percent / 100);
            for _ in 0..2 {
                device
                    .draw_pixels_at(size, 96 * percent / 100, |context| {
                        SettingsPainter { view: &mut view, palette: &palette }.paint_base(context)
                    })
                    .expect("drawn");
            }
            let ways = view.hits.iter().filter(|(_, target)| matches!(target, Target::Segment(RowId::DockRoom, _)));
            assert_eq!(ways.count(), 3, "{percent}");
        }
    }
}
