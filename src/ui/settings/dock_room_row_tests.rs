//! The Making room row: where it sits, what choosing a way writes, the lock from
//! `config.ini`, the keys, the form it waits on, its pictures and the words'
//! room in every language.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::copy;
use super::dock_room_picture::{PLAY, dock_foot, dock_spread};
use super::dock_room_row::{WAYS, chosen, ways};
use super::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::outcome::SettingsAction;
use super::pages::Page;
use super::picture_cells::PictureCells;
use super::row_rule::{reason, revealer, row_shown};
use super::rows::{Control, RowId, page_rows};
use super::target::Target;
use super::test_model::{SCREEN, model_on_screens};
use super::{SettingsPainter, SettingsView};
use crate::config::{BarStyle, DockRoom, Edit, SettingKey, reload_config_file};
use crate::locale::{Catalog, offered_languages};
use crate::platform::{ComApartment, encode_image};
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
    assert_eq!(WAYS, [DockRoom::MovesAside, DockRoom::SpreadsOut, DockRoom::Stays, DockRoom::AlwaysHides]);
    let names = copy::DOCK_ROOM_CHOICES.map(|name| Catalog::english().text(name));
    assert_eq!(names, ["Moves aside", "Spreads out", "Stays", "Always hides"]);
    assert!(Page::Appearance.keys().contains(&SettingKey::DockRoom), "the page's reset takes it");
}

#[test]
fn choosing_a_way_writes_it_once_and_the_reset_takes_it_back() {
    let mut view = view("");
    let now = Instant::now();
    assert_eq!(chosen(&view.model), Some(0), "moves aside is the default");
    assert_eq!(view.activate(Target::Segment(RowId::DockRoom, 0), now).action, SettingsAction::None);
    for (index, name) in [(1, "Spreads out"), (2, "Stays"), (3, "Always hides")] {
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
    assert_eq!(edits, vec![Edit::DockRoom(DockRoom::SpreadsOut)]);
    assert_eq!(view.focus, Some(Target::Segment(RowId::DockRoom, 1)));
}

#[test]
fn config_ini_locks_the_row_and_another_form_leaves_it_waiting() {
    let mut locked = view("[dock]\nroom = stays\n");
    assert_eq!(chosen(&locked.model), Some(2));
    assert_eq!(locked.activate(Target::Segment(RowId::DockRoom, 0), Instant::now()).action, SettingsAction::None);

    let mut docked = SettingsView::new(model_on_screens(&Default::default(), 1), BarStyle::Premium, Catalog::english());
    let waits = reason(&docked.model, Page::Appearance, 0, RowId::DockRoom).expect("no dock");
    assert_eq!((waits.text, waits.holds), (copy::NEEDS_A_DOCK, true));
    assert_eq!(docked.activate(Target::Segment(RowId::DockRoom, 1), Instant::now()).action, SettingsAction::None);
}

#[test]
fn the_hiding_rows_show_for_a_dock_that_hides_and_follow_this_row() {
    let hiding = [RowId::RevealDelay, RowId::HideDelay, RowId::HiddenLook, RowId::AttentionReveal];
    for (config, shows) in [("", true), ("[dock]\nroom = always_hides\n", true), ("[dock]\nroom = stays\n", false), ("[dock]\nroom = spreads_out\n", false)] {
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
    assert_eq!((foot(0.0), foot(0.35), foot(0.7), foot(1.0)), (4.0, 4.0, -22.0, -11.0), "out, gone, a rim left");
    assert_eq!(dock_foot(DockRoom::Stays, 1.0), 4.0);
    let spreads = |played| (dock_foot(DockRoom::SpreadsOut, played), dock_spread(DockRoom::SpreadsOut, played));
    assert_eq!((spreads(0.0), spreads(0.35), spreads(1.0)), ((4.0, 0.0), (4.0, 0.0), (0.0, 1.0)), "floating, then from side to side");
    assert_eq!(dock_spread(DockRoom::MovesAside, 1.0), 0.0);
}

#[test]
fn every_name_and_every_word_shows_whole_at_every_width_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let width = |text: &str, style: TextStyle| measure.measure_text(text, style).width;
    // A row's room: its column inside the card, short of its reset button.
    let room = |size| Regions::of(size).column_width - 2.0 * 16.0 - 32.0;
    let (least, usual) = (room(SETTINGS_MINIMUM_SIZE), room(SETTINGS_SIZE));
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        let ways = |room: f32| ways(room, &width, catalog);
        assert_eq!((ways(least).columns, ways(usual).columns), (2, 4), "{language:?}");
        assert!(ways(least).words.iter().all(|lines| lines.len() <= 2), "{language:?}: {:?}", ways(least).words);
        for room in least as u32..=680 {
            let PictureCells { columns, cell_width, words } = ways(room as f32);
            assert!(columns as f32 * (cell_width + 12.0) - 12.0 <= room as f32, "{language:?} {room}");
            assert!(words.iter().all(|lines| lines.len() <= if columns == 4 { 3 } else { 2 }), "{language:?} {room}: {words:?}");
            let names = copy::DOCK_ROOM_CHOICES.map(|name| width(catalog.text(name), TextStyle::Body));
            let lines = words.iter().flatten().map(|line| width(line, TextStyle::Caption));
            for drawn in names.into_iter().chain(lines) {
                assert!(drawn <= cell_width, "{language:?} {room}: {drawn} in {cell_width}");
            }
        }
    }
}

#[test]
fn at_the_least_width_they_stand_in_two_rows_and_up_and_down_go_between_them() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view("");
    view.set_size(SETTINGS_MINIMUM_SIZE);
    view.pending_row = Some(RowId::DockRoom);
    let size = (SETTINGS_MINIMUM_SIZE.width as u32, SETTINGS_MINIMUM_SIZE.height as u32);
    for _ in 0..2 {
        let painted = device.draw_pixels_at(size, 96, |context| SettingsPainter { view: &mut view, palette: &Palette::CORRIDOR }.paint_base(context));
        painted.expect("drawn");
    }
    let cells: Vec<LogicalRect> = (0..WAYS.len())
        .map(|index| view.hits.iter().find(|(_, target)| *target == Target::Segment(RowId::DockRoom, index)).expect("a way").0)
        .collect();
    assert!(cells[0].top == cells[1].top && cells[2].top == cells[3].top && cells[2].top > cells[0].bottom, "{cells:?}");
    assert!(cells[0].left == cells[2].left && cells[1].left == cells[3].left && cells[1].left > cells[0].right);

    let now = Instant::now();
    let press = |view: &mut SettingsView, key| view.on_key(StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false }, now);
    view.focus = Some(Target::Segment(RowId::DockRoom, 1));
    let (edits, _) = committed(press(&mut view, StartKey::Down).action);
    assert_eq!((edits, view.focus), (vec![Edit::DockRoom(DockRoom::AlwaysHides)], Some(Target::Segment(RowId::DockRoom, 3))));
    assert_eq!(press(&mut view, StartKey::Down).action, SettingsAction::None, "nothing below: the page scrolls");
    assert_eq!(view.focus, Some(Target::Segment(RowId::DockRoom, 3)));
    view.focus = Some(Target::Segment(RowId::DockRoom, 2));
    press(&mut view, StartKey::Up);
    assert_eq!(view.focus, Some(Target::Segment(RowId::DockRoom, 0)));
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
            assert_eq!(ways.count(), 4, "{percent}");
        }
    }
}

/// Writes the page at the row in English and French, on both grounds, at rest
/// and with the second picture part of the way through its play, then in the
/// least window, whose second picture is scrolled to the row's foot, into the
/// folder `HEXWAY_PICTURES` names.
/// Run by hand: `cargo test --lib -- --ignored the_row_is_written`.
#[test]
#[ignore = "writes pictures"]
fn the_row_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    for name in ["en", "fr"] {
        for (ground, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
            let (usual, least) = (SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE);
            let shots = [(usual, 100, None, 0.0), (usual, 150, None, 0.0), (usual, 150, Some(800), 0.0), (least, 100, None, 0.0), (least, 100, None, 170.0), (least, 150, None, 170.0)];
            for (size, percent, played, down) in shots {
                let config = format!("[{SCREEN}]\nform = dock\n[dock]\nroom = spreads_out\n");
                let config = reload_config_file(Some(config.as_bytes())).expect("the file reads");
                let catalog = Catalog::bundled(name).expect("bundled");
                let mut view = SettingsView::new(model_on_screens(&config, 1), BarStyle::Premium, catalog);
                view.set_size(size);
                view.pending_row = Some(RowId::DockRoom);
                let at = match (size == least, down > 0.0) {
                    (true, true) => "-least-foot",
                    (true, false) => "-least",
                    _ => "",
                };
                let size = (size.width as u32 * percent / 100, size.height as u32 * percent / 100);
                let frame = |view: &mut SettingsView| {
                    let painted = device.draw_pixels_at(size, 96 * percent / 100, |context| {
                        SettingsPainter { view, palette: &palette }.paint_base(context)
                    });
                    painted.expect("drawn")
                };
                frame(&mut view);
                view.scroll += down;
                view.room_play = played.map(|ms| (1, Instant::now() - Duration::from_millis(ms)));
                let png = encode_image(&frame(&mut view)).expect("encoded");
                let part = if played.is_some() { "-playing" } else { "" };
                std::fs::write(folder.join(format!("making-room-{name}-{ground}{at}-{percent}{part}.png")), png).expect("written");
            }
        }
    }
}
