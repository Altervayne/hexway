//! The rows whose choices are pictures: what each choice writes, what still
//! answers under `config.ini`, the keys, when a picture is painted, and the
//! names' room in every language.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::content::row_text;
use super::super::copy;
use super::super::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::super::outcome::SettingsAction;
use super::super::pages::Page;
use super::super::rows::{Control, RowId, page_rows, spec_of};
use super::super::target::Target;
use super::super::{SettingsView, picture_cells::PictureCells};
use super::harness::{frame, view};
use super::{cards_size, chosen_preset, keys_size};
use crate::config::{BarForm, DockStart, Edit, LookPreset, LookStyle};
use crate::locale::{Catalog, offered_languages};
use crate::platform::ImagePixels;
use crate::render::theme::Palette;
use crate::render::{Color, LogicalRect, LogicalSize, RenderDevice, TextStyle};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

const SAVED: &str = "[preset.0a1b2c3d]\nname = Night desk\nbase = mono\nform = dock\n[preset.1a1b2c3d]\nbase = bridge\n";
const CORRIDOR: Palette = Palette::CORRIDOR;
const SAVE: usize = 8;

fn preset(index: usize) -> Target {
    Target::Segment(RowId::Preset, index)
}

fn committed(action: SettingsAction) -> (Vec<Edit>, String) {
    match action {
        SettingsAction::Commit { edits, label, .. } => (edits, label.render(Catalog::english())),
        other => panic!("{other:?}"),
    }
}

/// `view` with the row `id` scrolled to, its layout settled.
fn at_row(device: &RenderDevice, view: &mut SettingsView, id: RowId, size: LogicalSize) {
    view.pending_row = Some(id);
    for _ in 0..2 {
        frame(device, view, (size, 100), &CORRIDOR);
    }
}

fn place(view: &SettingsView, target: Target) -> Option<LogicalRect> {
    view.hits.iter().find(|(_, hit)| *hit == target).map(|(cell, _)| *cell)
}

fn answering(view: &SettingsView, id: RowId) -> Vec<usize> {
    let of_row = |(_, target): &(LogicalRect, Target)| match target {
        Target::Segment(row, index) if *row == id => Some(*index),
        _ => None,
    };
    view.hits.iter().filter_map(of_row).collect()
}

fn press(view: &mut SettingsView, key: StartKey) -> SettingsAction {
    view.on_key(StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false }, Instant::now()).action
}

#[test]
fn a_preset_card_chooses_its_preset_and_the_last_place_saves_the_look() {
    let now = Instant::now();
    let mut window = view(&format!("[look]\npreset = bridge\n{SAVED}"), "");
    assert_eq!(chosen_preset(&window.model), Some(1));
    assert_eq!(window.activate(preset(1), now).action, SettingsAction::None, "chosen already");
    let change = committed(window.activate(preset(5), now).action);
    assert_eq!(change, (vec![Edit::Preset(LookPreset::Mono)], "Preset to Mono".to_owned()));
    let change = committed(window.activate(preset(6), now).action);
    assert_eq!(change, (vec![Edit::UserPreset("0a1b2c3d".to_owned())], "Preset to Night desk".to_owned()));
    assert_eq!(window.activate(preset(SAVE), now).action, SettingsAction::SavePreset);
    assert_eq!(window.activate(preset(SAVE + 1), now).action, SettingsAction::None);
    assert_eq!(committed(window.activate(preset(2), now).action).0, [Edit::Preset(LookPreset::Hangar)]);
    let mut older = view("[look]\npreset = dock\n", "");
    assert_eq!(chosen_preset(&older.model), Some(2), "the older Hangar is its card");
    let change = committed(older.activate(preset(2), now).action);
    assert_eq!(change, (vec![Edit::Preset(LookPreset::Hangar)], "Preset to Hangar".to_owned()), "pressed, it becomes the new one");
    let mine = view(&format!("[look]\npreset = preset.1a1b2c3d\n{SAVED}"), "");
    assert_eq!(chosen_preset(&mine.model), Some(7), "the person's own, not the one it starts from");
}

#[test]
fn while_config_ini_chooses_the_preset_only_the_place_that_saves_answers() {
    let device = RenderDevice::new().expect("a render device");
    let mut locked = view(SAVED, "[look]\npreset = mono\n");
    at_row(&device, &mut locked, RowId::Preset, SETTINGS_SIZE);
    assert_eq!(answering(&locked, RowId::Preset), [SAVE]);
    assert!(locked.is_focus_stop(preset(SAVE)) && !locked.is_focus_stop(preset(5)));
    let now = Instant::now();
    assert_eq!(locked.activate(preset(0), now).action, SettingsAction::None);
    assert_eq!(locked.activate(preset(SAVE), now).action, SettingsAction::SavePreset);
    let mut form = view("", "[look]\nform = islands\n");
    at_row(&device, &mut form, RowId::Form, SETTINGS_SIZE);
    assert!(answering(&form, RowId::Form).is_empty());
}

#[test]
fn a_style_config_ini_leaves_no_way_to_shows_dimmed_and_answers_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let answers = |config: &str| {
        let mut window = view("", config);
        at_row(&device, &mut window, RowId::BarStyle, SETTINGS_SIZE);
        answering(&window, RowId::BarStyle)
    };
    assert_eq!(answers(""), [0, 1, 2]);
    assert_eq!(answers("[look]\nbar_style = console\n"), [1, 2]);
    assert_eq!(answers("[look]\nstyle = standard\n"), [0, 1]);
    let mut window = view("", "[look]\nbar_style = console\n");
    at_row(&device, &mut window, RowId::BarStyle, SETTINGS_SIZE);
    window.focus = Some(Target::Segment(RowId::BarStyle, 1));
    assert_eq!(press(&mut window, StartKey::Left), SettingsAction::None, "nothing to have on the left");
    assert_eq!(committed(press(&mut window, StartKey::Right)).0, [Edit::Style(LookStyle::Glass)]);
}

#[test]
fn the_arrows_walk_the_cards_line_by_line_and_pass_the_place_that_saves_without_saving() {
    let device = RenderDevice::new().expect("a render device");
    let mut window = view(SAVED, "");
    at_row(&device, &mut window, RowId::Preset, SETTINGS_SIZE);
    let tops: Vec<f32> = (0..=SAVE).map(|index| place(&window, preset(index)).expect("a card").top).collect();
    assert!(tops[3] == tops[0] && tops[4] > tops[3] && tops[7] == tops[4] && tops[8] > tops[7], "{tops:?}");
    window.focus = Some(preset(0));
    assert_eq!(committed(press(&mut window, StartKey::Right)).0, [Edit::Preset(LookPreset::Bridge)]);
    assert_eq!(committed(press(&mut window, StartKey::Down)).0, [Edit::Preset(LookPreset::Mono)]);
    assert_eq!(window.focus, Some(preset(5)));
    assert_eq!(press(&mut window, StartKey::Down), SettingsAction::None, "the last line has the one place");
    assert_eq!(window.focus, Some(preset(SAVE)));
    assert_eq!(press(&mut window, StartKey::Right), SettingsAction::None);
    assert_eq!(committed(press(&mut window, StartKey::Left)).0, [Edit::UserPreset("1a1b2c3d".to_owned())]);
    window.focus = Some(preset(SAVE));
    assert_eq!(committed(press(&mut window, StartKey::Up)).0, [Edit::Preset(LookPreset::DeepSpace)]);
    window.focus = Some(preset(SAVE));
    assert_eq!(press(&mut window, StartKey::Enter), SettingsAction::SavePreset);
}

#[test]
fn a_card_the_arrows_reach_below_the_window_scrolls_into_view() {
    let device = RenderDevice::new().expect("a render device");
    let many: String = (0..12).map(|index| format!("[preset.{index:08x}]\nbase = mono\n")).collect();
    let mut window = view(&many, "");
    window.pending_row = Some(RowId::Preset);
    let size = SETTINGS_MINIMUM_SIZE;
    at_row(&device, &mut window, RowId::Preset, size);
    window.focus = Some(preset(0));
    for _ in 0..5 {
        press(&mut window, StartKey::Down);
        frame(&device, &mut window, (size, 100), &CORRIDOR);
        let cell = place(&window, window.focus.expect("a card")).expect("drawn");
        let viewport = window.regions().viewport;
        assert!(cell.top >= viewport.top && cell.bottom <= viewport.bottom, "{cell:?} in {viewport:?}");
    }
    assert_eq!(window.focus, Some(preset(15)));
}

#[test]
fn a_picture_is_painted_once_until_what_it_shows_changes() {
    let device = RenderDevice::new().expect("a render device");
    let mut window = view("", "");
    let draw = |window: &mut SettingsView| {
        let before = window.pictures.painted;
        frame(&device, window, (SETTINGS_SIZE, 100), &CORRIDOR);
        window.pictures.painted - before
    };
    draw(&mut window);
    assert_eq!(window.pictures.painted, 6 + 3, "the presets and the forms; the rest is below");
    assert_eq!(draw(&mut window), 0, "nothing changed");
    window.hover = Some(preset(2));
    window.focus = Some(preset(3));
    assert_eq!(draw(&mut window), 0, "the pointer and the focus draw over it");
    window.scroll = 300.0;
    assert_eq!(draw(&mut window), 3 + 3, "both styles come into view");
    window.scroll = 0.0;
    assert_eq!(draw(&mut window), 0, "scrolled back");
    window.model.colours.dark.accent = CORRIDOR.status_critical;
    assert_eq!(draw(&mut window), 3, "the forms in the accent in use; a preset has its own, and the styles are out of view");
    window.model.preset_looks[1].look.form = BarForm::Dock;
    assert_eq!(draw(&mut window), 1, "one preset's values changed");
    device.drop_images(&window.picture_keys());
    assert!(draw(&mut window) >= 9, "the device lost them");
}

#[test]
fn the_other_rows_show_a_picture_for_each_choice_and_choose_it() {
    let device = RenderDevice::new().expect("a render device");
    let rows = [
        (Page::Colours, RowId::Mode, 3),
        (Page::Bar, RowId::Alignment, 2),
        (Page::Bar, RowId::Grouping, 2),
        (Page::Screens, RowId::HiddenLook, 2),
        (Page::QuickRing, RowId::RingShape, 2),
        (Page::Appearance, RowId::DockStart, 2),
        (Page::GetStarted, RowId::Alignment, 2),
    ];
    for (page, id, count) in rows {
        let look = if page == Page::Bar || page == Page::GetStarted { "" } else { "[look]\nform = dock\n" };
        let mut window = view(look, "");
        window.model.get_started = true;
        window.go_to(page);
        at_row(&device, &mut window, id, SETTINGS_SIZE);
        assert_eq!(answering(&window, id), (0..count).collect::<Vec<_>>(), "{page:?} {id:?}");
        assert!(window.pictures.painted >= count, "{id:?}");
        let other = usize::from(window.chosen(id) == Some(0));
        committed_or_screen(window.activate(Target::Segment(id, other), Instant::now()).action);
    }
    let mut corner = view("[look]\nform = dock\n", "");
    let (edits, _) = committed(corner.activate(Target::Segment(RowId::DockStart, 1), Instant::now()).action);
    assert_eq!(edits, [Edit::DockStart(DockStart::Corner)]);
}

fn committed_or_screen(action: SettingsAction) {
    assert_ne!(action, SettingsAction::None);
}

#[test]
fn the_line_under_presets_names_what_was_set_by_hand() {
    let line = |settings: &str, config: &str| {
        let window = view(settings, config);
        let text = row_text(&window.model, spec_of(RowId::Preset).expect("a row"), None, (false, Page::Appearance, 0), Catalog::english());
        assert!(!text.held);
        text.help
    };
    assert_eq!(line("", ""), Catalog::english().text(copy::PRESET.help.expect("words")));
    assert_eq!(line("[look]\nform = dock\n[colors]\naccent = ion\nlight_surfaces = fog\n", ""), "Your own choices stay: Form, Accent, Surfaces.");
    assert_eq!(line("[look]\nstyle = glass\nbar_style = console\ndetails = none\n", ""), "Your own choices stay: Bar style, Details.");
    assert_eq!(line("[colors]\naccent = ion\n", "[look]\nform = islands\n"), "Your own choices stay: Form, Accent.");
    assert!(line("[colors]\naccent = ion\n", "[look]\npreset = mono\n").contains("preset = mono"), "a lock says more");
}

#[test]
fn every_name_shows_whole_at_every_width_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let width = |text: &str, style: TextStyle| measure.measure_text(text, style).width;
    let room = |size| Regions::of(size).column_width - 2.0 * 16.0 - 32.0;
    let model = view("", "").model;
    let pages = [Page::Appearance, Page::Bar, Page::Colours, Page::Screens, Page::QuickRing];
    let rows: Vec<_> = pages.into_iter().flat_map(page_rows).filter(|spec| spec.control.is_pictures()).collect();
    assert_eq!(rows.len(), 10);
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        for room in room(SETTINGS_MINIMUM_SIZE) as u32..=680 {
            for spec in &rows {
                let labels = spec.control.labels().expect("words");
                if let Control::PictureKeys(_) = spec.control {
                    let size = keys_size((spec.id, labels), &width, catalog);
                    assert!(size.width <= room as f32, "{language:?} {room} {:?}", spec.id);
                    continue;
                }
                let names = super::cards::names_of(&model, spec.id, labels, catalog);
                let PictureCells { columns, cell_width, .. } = super::cards::cards_of(spec.id, &names, room as f32, &width);
                assert!(columns as f32 * (cell_width + 12.0) - 12.0 <= room as f32);
                for name in &names {
                    let drawn = width(name, TextStyle::Body);
                    assert!(drawn <= cell_width, "{language:?} {room} {name}: {drawn} in {cell_width}");
                }
                assert!(cards_size(&model, (spec.id, labels), room as f32, &width, catalog).height > 92.0);
            }
        }
    }
}

/// How much of the box `area`, in parts of the picture at `cell`, is `color`.
fn share_of(pixels: &ImagePixels, cell: LogicalRect, (left, top, right, bottom): (f32, f32, f32, f32), color: Color) -> f32 {
    let (wide, high) = (cell.width(), 60.0);
    let wanted = [color.blue, color.green, color.red].map(|part| (part * 255.0).round() as i32);
    let columns = (cell.left + wide * left) as usize..(cell.left + wide * right) as usize;
    let rows = (cell.top + 4.0 + high * top) as usize..(cell.top + 4.0 + high * bottom) as usize;
    let count = columns.len() * rows.len();
    let is = |(x, y): (usize, usize)| {
        let at = (y * pixels.width() as usize + x) * 4;
        pixels.bytes()[at..at + 3].iter().zip(wanted).all(|(byte, wanted)| (i32::from(*byte) - wanted).abs() < 24)
    };
    let hits = rows.flat_map(|y| columns.clone().map(move |x| (x, y))).filter(|at| is(*at)).count();
    hits as f32 / count as f32
}

#[test]
fn start_is_drawn_where_the_choice_puts_it_on_the_dock_or_at_the_top_bar_s_left_end() {
    let device = RenderDevice::new().expect("a render device");
    let mut window = view("[look]\nform = dock\n", "");
    window.pending_row = Some(RowId::DockStart);
    frame(&device, &mut window, (SETTINGS_SIZE, 100), &CORRIDOR);
    window.hover = None;
    let pixels = frame(&device, &mut window, (SETTINGS_SIZE, 100), &CORRIDOR);
    let start = |index: usize, area| {
        let cell = place(&window, Target::Segment(RowId::DockStart, index)).expect("a key");
        share_of(&pixels, LogicalRect { right: cell.left + 96.0, ..cell }, area, CORRIDOR.accent)
    };
    let (corner, dock) = ((0.0, 0.0, 0.10, 0.09), (0.24, 0.80, 0.33, 0.91));
    assert!(start(0, corner) < 0.02 && start(0, dock) > 0.10, "{} {}", start(0, corner), start(0, dock));
    assert!(start(1, corner) > 0.10 && start(1, dock) < 0.02, "{} {}", start(1, corner), start(1, dock));
}
