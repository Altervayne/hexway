//! What the menus, lists and previews draw on glass, measured on their
//! pixels: their text over anything behind, the shadow beside the panel
//! alone, the grounds that stay opaque, and the opaque frame left as it was.

// -- Crate Imports --
use super::cards::{CardLayout, PreviewSource};
use super::card_miniature::{CardMiniature, CardZone};
use super::flyout::{FlyoutKind, WindowFlyout};
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::config::{BarStyle, ScreenBox};
use crate::locale::Catalog;
use crate::render::theme::{Palette, Rgb8};
use crate::render::{DpiScale, LogicalSize, RenderDevice};
use crate::ui::bar::{CallKind, CallShown, LaneState, ProgressShown, SlotBadge};
use crate::ui::glass_frame_tests::{Frame, every_glass, faint_texts};

// ################
// # The surfaces #
// ################

fn calling(kind: CallKind) -> SlotBadge {
    SlotBadge { call: Some(CallShown { kind, breath: None }), ..SlotBadge::default() }
}

fn window(id: u64, title: &str, badge: SlotBadge) -> FlyoutRow {
    let title = title.to_owned();
    FlyoutRow::Window { id, own_icon: None, icon: None, initial: 'N', title, active: id == 1, hung: id == 2, closable: true, badge, card: Default::default() }
}

fn action(label: &str, note: Option<&str>, separated: bool) -> FlyoutRow {
    let action = if separated { MenuAction::CloseWindow } else if label.contains("all") { MenuAction::CloseAll } else { MenuAction::JumpItem(label.len() as u16) };
    FlyoutRow::Action { action, label: label.to_owned(), note: note.map(str::to_owned), separated, confirm: None, access: None }
}

fn app(slot: u64, name: &str, badge: SlotBadge) -> FlyoutRow {
    let attention = badge.call.is_some_and(|call| call.kind == CallKind::Attention);
    FlyoutRow::App { slot, icon: None, initial: 'M', name: name.to_owned(), windows: 3, attention, hung: false, badge }
}

fn zone(rect: [u16; 4], open: bool) -> CardZone {
    CardZone { screen: 0, rect, title: "Notes".to_owned(), open, lead: open, window: None }
}

/// One of each: a menu with an app's well, a list with every call, the
/// overflow with the mark on a calling app, a preview's cards, one of them
/// live, a hive's card, a form, and a name being given, selected.
pub(super) fn surfaces() -> Vec<(&'static str, WindowFlyout)> {
    let new = |kind, rows, start| WindowFlyout::new(kind, rows, BarStyle::Premium, start, Catalog::english());
    let menu = vec![
        FlyoutRow::JumpHeader { name: "Browser".to_owned(), icon: None },
        FlyoutRow::Category { text: "Recent".to_owned() },
        action("Release notes", None, false),
        action("Weather", None, false),
        action("Pin to the bar", None, false),
        action("Close window", Some("Runs as administrator"), true),
        action("Close all windows", None, false),
    ];
    let progress = SlotBadge { progress: Some(ProgressShown { state: LaneState::Normal, value: Some(40) }), ..SlotBadge::default() };
    let list = vec![
        window(1, "Notes", SlotBadge::default()),
        window(2, "Quarterly report", SlotBadge::default()),
        window(3, "Copying files", SlotBadge { call: calling(CallKind::Error).call, ..progress }),
        window(4, "Backup", SlotBadge { call: calling(CallKind::Paused).call, ..progress }),
        window(5, "Chat", calling(CallKind::Attention)),
        FlyoutRow::NewWindow { slot: 1 },
    ];
    let apps = vec![app(1, "Mail", SlotBadge::default()), app(2, "Chat", calling(CallKind::Attention)), app(3, "Music", progress)];
    let cards = vec![window(1, "Notes", SlotBadge::default()), window(3, "Copying files", progress)];
    let mut preview = WindowFlyout::preview(cards, BarStyle::Premium, Some(1), CardLayout::Row, Catalog::english());
    let size = LogicalSize { width: 1280.0, height: 720.0 };
    preview.set_sources(vec![(3, PreviewSource { size, minimized: false })], DpiScale::from_dots_per_inch(96));
    let screens = vec![ScreenBox { left: 0, top: 0, right: 2560, bottom: 1440 }];
    let member = |title: &str, open| FlyoutRow::Member { icon: None, initial: 'N', title: title.to_owned(), open, note: None };
    let hive = vec![
        FlyoutRow::Heading { text: "Work".to_owned(), detail: "2 of 3 open".to_owned() },
        FlyoutRow::Miniature(CardMiniature { screens, zones: vec![zone([0, 0, 5000, 10_000], true), zone([5000, 0, 5000, 10_000], false)] }),
        member("Notes", true),
        member("Mail", false),
    ];
    let check = |id, ticked| FlyoutRow::Check { id, icon: None, initial: 'N', title: "Notes".to_owned(), ticked, reason: None };
    let form = vec![
        FlyoutRow::Heading { text: "Capture a hive".to_owned(), detail: "3 windows".to_owned() },
        check(1, true),
        check(2, false),
        FlyoutRow::Mode { only_this: true },
        FlyoutRow::Note { text: "Windows on other desktops stay out".to_owned() },
    ];
    let name = vec![FlyoutRow::Heading { text: "Rename".to_owned(), detail: String::new() }, FlyoutRow::name("Evening work")];
    vec![
        ("menu", new(FlyoutKind::Menu, menu, Some(2)).with_jump_rows(true)),
        ("list", new(FlyoutKind::Picker, list, Some(1))),
        ("overflow", new(FlyoutKind::Overflow, apps, Some(1))),
        ("cards", preview),
        ("hive", WindowFlyout::hive_card(hive, BarStyle::Premium, "work", Catalog::english())),
        ("form", new(FlyoutKind::Capture, form, Some(1))),
        ("name", new(FlyoutKind::Naming, name, Some(1))),
        ("entries", super::app_menu_lines_tests::menu()),
    ]
}

// ##########
// # Frames #
// ##########

pub(super) fn frame(device: &RenderDevice, flyout: &mut WindowFlyout, palette: &Palette, dpi: u32) -> Frame {
    fit(device, flyout);
    let size = flyout.size();
    Frame::of(device, &mut flyout.painter(palette), size, dpi)
}

fn fit(device: &RenderDevice, flyout: &mut WindowFlyout) {
    let context = device.text_core().measure_context();
    flyout.fit_text(&|text, style| context.measure_text(text, style).width);
    flyout.fit_name(&|text, style| context.caret_stops(text, style));
}

// #########
// # Tests #
// #########

#[test]
fn every_text_of_every_surface_reads_over_white_and_over_black_whichever_row_is_marked() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for (what, mut flyout) in surfaces() {
            flyout.set_glass(Some(glass.clone()));
            fit(&device, &mut flyout);
            let size = flyout.size();
            for marked in std::iter::once(flyout.selected).chain((0..flyout.rows.len()).map(Some)) {
                flyout.selected = marked;
                let faint = faint_texts(&device, &mut flyout.painter(&glass.opaque), size, 144, glass.palette.text_disabled);
                assert!(faint.is_empty(), "{name}, {what}, {marked:?} marked: {faint:#?}");
            }
        }
    }
}

#[test]
fn no_shadow_shows_through_the_panel_and_it_is_let_through_where_nothing_stands() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for (what, mut flyout) in surfaces() {
            flyout.set_glass(Some(glass.clone()));
            for dpi in [96, 144] {
                let frame = super::glass_tests::frame(&device, &mut flyout, &glass.opaque, dpi);
                let plate = flyout.glass_plate().bounds;
                let tint = glass.palette.surface_raised;
                let bare = frame.pixel(plate.left + 3.0, (plate.top + plate.bottom) / 2.0);
                let wanted = [tint.blue, tint.green, tint.red, 1.0].map(|level| level * tint.alpha * 255.0);
                assert!(bare.iter().zip(wanted).all(|(own, wanted)| (own - wanted).abs() <= 2.0), "{name}, {what}, {dpi}: {bare:?}, {wanted:?}");
                assert!(frame.pixel(plate.left - 2.0, plate.bottom - 30.0)[3] > 0.0, "{name}, {what}: the shadow beside it");
            }
        }
    }
}

#[test]
fn a_card_s_well_and_a_hive_s_screens_stay_opaque_on_glass() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(0);
    let base = Rgb8::from_color(glass.opaque.surface_base);
    let mut all = surfaces().into_iter();
    let (_, mut cards) = all.find(|(what, _)| *what == "cards").expect("cards");
    cards.set_glass(Some(glass.clone()));
    let frame = super::glass_tests::frame(&device, &mut cards, &glass.opaque, 96);
    let well = super::cards::well_of(cards.boxes()[0].1);
    assert_eq!(frame.shown(well.left + 5.0, well.top + 5.0, 255.0), base);
    let (_, mut hive) = all.find(|(what, _)| *what == "hive").expect("a hive");
    hive.set_glass(Some(glass.clone()));
    let frame = super::glass_tests::frame(&device, &mut hive, &glass.opaque, 96);
    let (_, bounds) = hive.miniature().expect("a miniature");
    let middle = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
    assert_eq!(frame.pixel(middle.0 + 20.0, middle.1 + 20.0)[3], 255.0, "a zone on its screen");
}

#[test]
fn a_surface_taken_off_glass_draws_what_it_drew_before_it_had_any() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    for palette in [Palette::CORRIDOR, glass.opaque] {
        for ((what, mut plain), (_, mut back)) in surfaces().into_iter().zip(surfaces()) {
            let before = frame(&device, &mut plain, &palette, 96);
            back.set_glass(Some(glass.clone()));
            let on = frame(&device, &mut back, &palette, 96);
            back.set_glass(None);
            let after = frame(&device, &mut back, &palette, 96);
            assert_eq!(before.size, on.size, "{what}: glass moves nothing");
            assert!(before.rows == after.rows && before.rows != on.rows, "{what}");
        }
    }
}

#[test]
fn glass_lies_under_the_whole_panel_and_a_chamfered_surface_takes_none() {
    for (what, flyout) in surfaces() {
        let (plate, size) = (flyout.glass_plate(), flyout.size());
        assert_eq!((plate.bounds.left, plate.bounds.top, plate.corners.top_left), (8.0, 8.0, 12.0), "{what}");
        assert_eq!((plate.bounds.right, plate.bounds.bottom), (size.width - 8.0, size.height - 8.0), "{what}");
        assert!(flyout.takes_glass(), "{what}");
    }
    let console = WindowFlyout::new(FlyoutKind::Menu, vec![action("Close", None, false)], BarStyle::Console, None, Catalog::english());
    assert!(!console.takes_glass());
}
