//! The menus of the app in front after its name: where they stand, how they
//! fold under the double arrow before the bar's middle, what a press on one
//! asks for, and that a menu's bar never keeps a hover from another app's.

// -- Crate Imports --
use super::super::app_name::start_side_end;
use super::super::layout::{BarLayout, LayoutModule, TrayFit, lay_out_zones};
use super::super::layout_tests::{STYLES, bar_size};
use super::super::spec::ModuleKind;
use super::super::top_bar_tests::{ON_BAR, everything, module, top_bar};
use super::super::window_list::WindowListInput;
use super::super::{Bar, BarSpec, KeyMove, PointerEvent};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::widget::{AppMenuPart, WidgetAction};
use crate::ui::widgets::AppName;

const FULL: u16 = 100;
/// What the chevron and its gap take of a name's room.
const CHEVRON: f32 = 17.0;
const REST: u16 = 36;
const MENUS: [&str; 6] = ["File", "Edit", "Selection", "View", "Tools", "Help"];

/// A top bar `length` long naming an app with one entry of each of `rooms`.
fn lay(look: &BarSpec, length: f32, rooms: &[u16], end: &[ModuleKind]) -> BarLayout {
    let entries = (0..).zip(rooms).map(|(slot, room)| ModuleKind::AppEntry(slot, *room));
    let start: Vec<LayoutModule> = [ModuleKind::AppName(FULL)].into_iter().chain(entries).chain([ModuleKind::AppRest(REST)]).map(module).collect();
    let end: Vec<LayoutModule> = end.iter().copied().map(module).collect();
    let tray = TrayFit { icons: ON_BAR, hidden: true };
    lay_out_zones(look, bar_size(look, length, 1080.0), [&start, &[], &end], &WindowListInput::default(), tray)
}

/// How many entries show, and whether the double arrow does.
fn shown(layout: &BarLayout) -> (usize, bool) {
    let count = |wanted: fn(&ModuleKind) -> bool| layout.elements.iter().filter(|element| wanted(&element.kind)).count();
    (count(|kind| matches!(kind, ModuleKind::AppEntry(..))), count(|kind| matches!(kind, ModuleKind::AppRest(_))) == 1)
}

/// A top bar naming an app with `MENUS`, laid out over `length` in a frame.
fn bar_with(device: &RenderDevice, style: BarStyle, length: f32) -> Bar {
    let mut bar = Bar::new(top_bar(style, true), Catalog::english());
    bar.set_app_name(Some(AppName::new("Editor".to_owned(), 40.0)));
    follow(&mut bar, device, &MENUS);
    paint(device, &mut bar, length);
    bar
}

fn follow(bar: &mut Bar, device: &RenderDevice, words: &[&str]) -> bool {
    let core = device.text_core();
    bar.follow_app_entries(words.iter().map(|word| (*word).to_owned()).collect(), |words, style| core.measure_context().measure_text(words, style).width)
}

fn paint(device: &RenderDevice, bar: &mut Bar, length: f32) {
    device.draw_pixels_at((length as u32, 32), 96, |context| bar.draw(context, &Palette::CORRIDOR)).expect("a drawn bar");
}

fn middle_of(bar: &Bar, part: AppMenuPart) -> LogicalPoint {
    let cell = bar.app_part_anchor(part).expect("on the bar");
    LogicalPoint { x: (cell.left + cell.right) / 2.0, y: 16.0 }
}

#[test]
fn the_entries_follow_a_name_without_its_chevron_side_by_side() {
    for style in STYLES {
        let layout = lay(&top_bar(style, true), 1920.0, &[40, 50, 60], &[ModuleKind::Clock]);
        assert_eq!(shown(&layout), (3, false), "{style:?}");
        let cells: Vec<_> = layout.elements.iter().filter(|element| super::part_of(element.kind).is_some()).collect();
        assert_eq!(cells[0].visual.width(), f32::from(FULL) - CHEVRON);
        assert!(cells.windows(2).all(|pair| pair[0].visual.right == pair[1].visual.left), "{style:?}");
        assert!(cells.iter().all(|cell| cell.hit.is_some()));
    }
}

#[test]
fn entries_fold_from_the_last_and_all_ends_before_the_middle_and_the_status_side() {
    for style in STYLES {
        let look = top_bar(style, true);
        let mut most = usize::MAX;
        for length in [2560.0, 1920.0, 1600.0, 1366.0, 1280.0, 1024.0, 800.0] {
            let layout = lay(&look, length, &[70; 9], &everything());
            let (entries, rest) = shown(&layout);
            assert!(entries <= most, "{style:?} {length}: a narrower bar shows no more");
            most = entries;
            assert_eq!(rest, entries < 9 && (entries > 0 || rest), "{style:?} {length}");
            let end = layout.elements.iter().filter(|element| super::part_of(element.kind).is_some()).map(|element| element.visual.right).fold(0.0, f32::max);
            assert!(end <= start_side_end(length), "{style:?} {length}: {end}");
            let next = layout.elements.iter().filter(|element| element.visual.left >= end).map(|element| element.visual.left).fold(length, f32::min);
            assert!(next >= end);
        }
        assert!(most < 9, "{style:?}: something folded");
    }
}

#[test]
fn with_no_room_for_the_double_arrow_the_name_stands_alone_with_its_chevron() {
    let look = top_bar(BarStyle::Premium, true);
    let room = |length: f32| start_side_end(length) - 10.0;
    let length = (400..900).map(|length| length as f32).find(|length| room(*length) >= f32::from(FULL) && room(*length) < f32::from(FULL) - CHEVRON + f32::from(REST)).expect("a length");
    let layout = lay(&look, length, &[70, 70], &[]);
    assert_eq!(shown(&layout), (0, false));
    let name = layout.elements.iter().find(|element| matches!(element.kind, ModuleKind::AppName(_))).expect("a name");
    assert_eq!((name.visual.width(), name.compact), (f32::from(FULL), false));
}

#[test]
fn a_press_on_an_entry_asks_for_its_menu_and_the_open_one_is_marked_alone() {
    let device = RenderDevice::new().expect("a device");
    for style in STYLES {
        let mut bar = bar_with(&device, style, 1920.0);
        let parts = bar.app_entries_shown();
        assert_eq!(parts, (0..MENUS.len() as u8).map(AppMenuPart::Entry).collect::<Vec<_>>());
        for part in [AppMenuPart::Name, AppMenuPart::Entry(2)] {
            let position = middle_of(&bar, part);
            bar.on_mouse(PointerEvent::Moved { position });
            assert_eq!(bar.hovered_app_part(), Some(part));
            let pressed = bar.on_mouse(PointerEvent::Pressed { position });
            assert_eq!(pressed.pressed_opens, Some(WidgetAction::OpenAppMenu(part)), "{style:?}");
            bar.set_app_menu_open(Some(part));
            let open = |bar: &Bar| bar.shown().elements.iter().filter(|element| bar.state_for(element).open).count();
            assert_eq!(open(&bar), 1);
            assert!(bar.set_app_menu_open(None) && !bar.is_pressed(), "the menu took the press");
        }
    }
}

#[test]
fn another_app_s_entries_take_the_place_of_these_and_leave_no_hover() {
    let device = RenderDevice::new().expect("a device");
    let mut bar = bar_with(&device, BarStyle::Premium, 1920.0);
    let position = middle_of(&bar, AppMenuPart::Entry(1));
    bar.on_mouse(PointerEvent::Moved { position });
    assert!(!follow(&mut bar, &device, &MENUS), "the same words change nothing");
    assert_eq!(bar.hovered_app_part(), Some(AppMenuPart::Entry(1)));
    assert!(follow(&mut bar, &device, &["Datei"]));
    assert_eq!(bar.hovered_app_part(), None);
    paint(&device, &mut bar, 1920.0);
    assert_eq!(bar.app_entries_shown(), [AppMenuPart::Entry(0)]);
    assert!(follow(&mut bar, &device, &[]));
    paint(&device, &mut bar, 1920.0);
    assert!(bar.app_entries_shown().is_empty() && bar.app_name_anchor().is_some());
}

#[test]
fn the_keyboard_steps_through_the_name_and_every_entry() {
    let device = RenderDevice::new().expect("a device");
    let mut bar = bar_with(&device, BarStyle::Premium, 1920.0);
    assert!(bar.move_key_focus(KeyMove::First));
    let mut seen = Vec::new();
    for _ in 0..12 {
        let position = bar.key_focus_point().expect("a stop");
        bar.on_mouse(PointerEvent::Moved { position });
        seen.extend(bar.hovered_app_part());
        bar.move_key_focus(KeyMove::Next);
    }
    let wanted = [AppMenuPart::Name].into_iter().chain((0..6).map(AppMenuPart::Entry)).collect::<Vec<_>>();
    assert!(seen.windows(wanted.len()).any(|run| run == wanted), "{seen:?}");
}
