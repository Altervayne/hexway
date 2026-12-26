//! The app's name on a top bar: where its cell stands with Start in the
//! corner and without, the middle and the status side it never reaches at any
//! width, how it is drawn at any scale, and the pointer on it.

// -- Crate Imports --
use super::app_name::start_side_end;
use super::layout::{BarLayout, LayoutModule, PlacedElement, TrayFit, Zone, lay_out_zones};
use super::layout_tests::{STYLES, bar_size};
use super::spec::ModuleKind;
use super::top_bar_tests::{ON_BAR, everything, module, top_bar};
use super::window_list::WindowListInput;
use super::{Bar, PointerEvent};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::bar::BarSpec;
use crate::ui::widget::{AppMenuPart, WidgetAction};
use crate::ui::widgets::{AppName, BarChipKind, ChipSize};

const WIDTHS: [f32; 5] = [1024.0, 1280.0, 1366.0, 1920.0, 2560.0];

/// A top bar `length` long naming an app whose name takes `full`, with Start
/// in its corner or not and `end` toward its end.
fn lay_named(look: &BarSpec, length: f32, corner: bool, full: u16, end: &[ModuleKind]) -> BarLayout {
    let mut start: Vec<LayoutModule> = corner.then(|| module(ModuleKind::StartButton)).into_iter().collect();
    start.push(module(ModuleKind::AppName(full)));
    let end: Vec<LayoutModule> = end.iter().copied().map(module).collect();
    let media = [module(ModuleKind::Media)];
    let tray = TrayFit { icons: ON_BAR, hidden: true };
    lay_out_zones(look, bar_size(look, length, 1080.0), [&start, &media, &end], &WindowListInput::default(), tray)
}

fn cell(layout: &BarLayout) -> Option<PlacedElement> {
    layout.elements.iter().find(|element| matches!(element.kind, ModuleKind::AppName(_))).copied()
}

/// A top bar naming `text`, laid out over `length` in a real frame.
fn named_bar(device: &RenderDevice, style: BarStyle, text: &str, length: f32) -> Bar {
    let mut bar = Bar::new(top_bar(style, true), Catalog::english());
    let width = device.text_core().measure_context().measure_text(text, crate::ui::APP_NAME_TEXT).width;
    bar.set_app_name(Some(AppName::new(text.to_owned(), width)));
    paint(device, &mut bar, length);
    bar
}

fn paint(device: &RenderDevice, bar: &mut Bar, length: f32) {
    device.draw_pixels_at((length as u32, 32), 96, |context| bar.draw(context, &Palette::CORRIDOR)).expect("a drawn bar");
}

#[test]
fn the_name_stands_in_the_corner_or_right_after_start() {
    for (corner, premium, console) in [(false, 10.0, 12.0), (true, 44.0, 56.0)] {
        for (style, left) in STYLES.into_iter().zip([premium, console]) {
            let look = top_bar(style, true);
            let layout = lay_named(&look, 1920.0, corner, 100, &[ModuleKind::Clock]);
            let name = cell(&layout).expect("a name");
            assert_eq!((name.visual.left, name.visual.width()), (left, 100.0), "{style:?} corner {corner}");
            let hit = name.hit.expect("a hit area");
            assert!(hit.left > 0.0, "{style:?} {corner}: the screen's corner is not the name's");
        }
    }
}

#[test]
fn a_name_never_reaches_the_middle_nor_the_status_side_at_any_width() {
    for (style, reserved, corner) in STYLES.into_iter().flat_map(|style| [(style, true, false), (style, true, true), (style, false, false), (style, false, true)]) {
        for length in WIDTHS {
            for full in [60, 180, 400, 2_000] {
                let said = format!("{style:?} reserved {reserved} corner {corner} {length} {full}");
                let look = top_bar(style, reserved);
                let layout = lay_named(&look, length, corner, full, &everything());
                let Some(name) = cell(&layout) else {
                    panic!("{said}: no name in {}", layout.elements.iter().map(|other| other.visual.left).fold(f32::MAX, f32::min));
                };
                assert!(name.visual.right <= start_side_end(length), "{said}: {:?}", name.visual);
                assert!(name.visual.right <= length / 2.0 - 84.0, "{said}");
                assert!(name.visual.width() <= f32::from(full), "{said}");
                assert!(name.visual.width() >= f32::from(full.min(28)), "{said}: {:?} cannot be hit", name.visual);
                for other in layout.elements.iter().filter(|other| other.path != name.path) {
                    let apart = other.visual.right <= name.visual.left || other.visual.left >= name.visual.right + 8.0;
                    assert!(apart, "{said}: {:?} at {:?} against {:?}", other.kind, other.visual, name.visual);
                    let (Some(hit), Some(own)) = (other.hit, name.hit) else { continue };
                    assert!(hit.right <= own.left + 1e-3 || hit.left >= own.right - 1e-3, "{said}: two answer one place");
                }
            }
        }
    }
}

#[test]
fn a_name_takes_nothing_from_a_main_screens_status_side() {
    for style in STYLES {
        for length in WIDTHS {
            let look = top_bar(style, true);
            let bare = |layout: BarLayout| -> Vec<PlacedElement> {
                layout.elements.into_iter().filter(|element| element.path.zone != Zone::Start).collect()
            };
            let short = bare(lay_named(&look, length, true, 60, &everything()));
            let long = bare(lay_named(&look, length, true, 2_000, &everything()));
            assert_eq!(short, long, "{style:?} {length}");
        }
    }
}

#[test]
fn with_no_name_there_is_no_cell_and_no_gap() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = Bar::new(top_bar(BarStyle::Premium, true), Catalog::english());
    paint(&device, &mut bar, 1920.0);
    assert_eq!((bar.app_name(), bar.app_name_anchor()), (None, None));
    let kinds: Vec<ModuleKind> = bar.modules_for(Zone::Start).iter().map(|module| module.kind).collect();
    assert!(!kinds.iter().any(|kind| matches!(kind, ModuleKind::AppName(_))), "{kinds:?}");
}

#[test]
fn a_new_name_lays_the_bar_out_only_when_its_width_moved() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = named_bar(&device, BarStyle::Premium, "Notepad", 1920.0);
    let name = bar.status.app_name.borrow().clone();
    assert!(!bar.set_app_name(name), "the same name draws nothing");
    assert!(bar.app_name_anchor().is_some());
    assert!(bar.set_app_name(Some(AppName::new("Visual Studio Code".to_owned(), 120.0))));
    assert_eq!(bar.app_name().as_deref(), Some("Visual Studio Code"));
    assert_eq!(bar.app_name_anchor(), None, "its place comes with the next frame");
    paint(&device, &mut bar, 1920.0);
    let anchor = bar.app_name_anchor().expect("a name");
    assert_eq!((anchor.top, anchor.bottom), (0.0, 32.0), "the menu stands off the whole band");
}

#[test]
fn following_the_app_in_front_measures_and_draws_only_what_changed() {
    let mut bar = Bar::new(top_bar(BarStyle::Premium, true), Catalog::english());
    let never = |_: &str| -> f32 { panic!("measured for nothing") };
    let name = |text: &str| Some(text.to_owned());
    assert!(!bar.follow_app(None, None, never), "no window, as before");
    assert!(bar.follow_app(None, name("Notepad"), |_| 50.0));
    assert!(!bar.follow_app(None, name("Notepad"), never), "the same app");
    assert!(bar.follow_app(Some(AppMenuPart::Name), name("Notepad"), never), "its menu opened");
    assert!(!bar.follow_app(Some(AppMenuPart::Name), name("Notepad"), never));
    assert!(bar.follow_app(Some(AppMenuPart::Name), name("Paint"), |_| 50.0), "as wide, another word");
    assert_eq!(bar.app_name().as_deref(), Some("Paint"));
    assert!(bar.follow_app(None, None, never));
    assert_eq!(bar.app_name(), None);
}

#[test]
fn a_name_with_no_room_for_letters_keeps_its_chevron_and_its_press() {
    for style in STYLES {
        let look = top_bar(style, false);
        let mut widths = Vec::new();
        for chip in (400..1000).step_by(4) {
            let crowd = [ModuleKind::Chip(BarChipKind::Run, ChipSize { full: chip, short: chip }), ModuleKind::Clock];
            let layout = lay_named(&look, 1024.0, false, 400, &crowd);
            let Some(name) = cell(&layout) else {
                widths.push(0.0);
                continue;
            };
            assert!(name.hit.is_some_and(|hit| hit.right - hit.left >= 28.0), "{style:?} {chip}: {:?}", name.hit);
            widths.push(name.visual.width());
        }
        assert!(widths.is_sorted_by(|wide, narrow| wide >= narrow), "{style:?}: {widths:?}");
        assert!(widths.iter().all(|width| *width >= 56.0 || [28.0, 0.0].contains(width)), "{style:?}: {widths:?}");
        for reached in [28.0, 0.0] {
            assert!(widths.contains(&reached), "{style:?}: {widths:?}");
        }
    }
}

#[test]
fn a_press_on_the_name_asks_for_its_menu_and_the_release_does_not() {
    let device = RenderDevice::new().expect("a render device");
    for style in STYLES {
        let mut bar = named_bar(&device, style, "Notepad", 1920.0);
        let rect = bar.app_name_anchor().expect("a name");
        let on = LogicalPoint { x: (rect.left + rect.right) / 2.0, y: 1.0 };
        let pressed = bar.on_mouse(PointerEvent::Pressed { position: on });
        assert_eq!(pressed.pressed_opens, Some(WidgetAction::OpenAppMenu(AppMenuPart::Name)), "{style:?}");
        assert!(bar.set_app_menu_open(Some(AppMenuPart::Name)) && !bar.set_app_menu_open(Some(AppMenuPart::Name)));
        let name = cell(&bar.layout).expect("a name");
        assert!(bar.state_for(&name).open && bar.state_for(&name).pressed);
        let released = bar.on_mouse(PointerEvent::Released { position: on });
        assert_eq!((released.action, released.pressed_opens), (WidgetAction::OpenAppMenu(AppMenuPart::Name), None));
        assert!(bar.state_for(&name).open, "open once the button is up");

        // The menu took the pointer: its close ends a press with no release.
        bar.on_mouse(PointerEvent::Pressed { position: on });
        assert!(bar.set_app_menu_open(None));
        assert!(!bar.state_for(&name).pressed && !bar.state_for(&name).open);
        let beside = LogicalPoint { x: rect.right + 60.0, y: 16.0 };
        assert_eq!(bar.on_mouse(PointerEvent::Pressed { position: beside }).pressed_opens, None);
    }
}

#[test]
fn a_name_that_goes_under_the_pointer_leaves_no_hover_behind() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = named_bar(&device, BarStyle::Premium, "Notepad", 1920.0);
    let rect = bar.app_name_anchor().expect("a name");
    bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x: rect.left + 20.0, y: 16.0 } });
    assert!(bar.interaction.hovered.is_some() && bar.hovered_card().is_none());
    assert!(bar.set_app_name(None));
    assert!(bar.interaction.hovered.is_none() && !bar.set_app_name(None));
}

#[test]
fn only_a_top_bar_holds_a_name() {
    let mut dock = top_bar(BarStyle::Premium, false);
    dock.part = crate::config::BarPart::Dock;
    let mut bar = Bar::new(dock, Catalog::english());
    bar.set_app_name(Some(AppName::new("Notepad".to_owned(), 50.0)));
    assert!(!bar.modules_for(Zone::Start).iter().any(|module| matches!(module.kind, ModuleKind::AppName(_))));
}

#[test]
fn a_name_of_another_width_has_its_place_again_as_soon_as_the_bar_draws() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = named_bar(&device, BarStyle::Premium, "Notepad", 1920.0);
    let before = bar.app_name_anchor().expect("a name");
    assert!(bar.follow_app(None, Some("Hexway settings".to_owned()), |_| 200.0));
    assert!(bar.app_name_anchor().is_none(), "not laid out yet");
    paint(&device, &mut bar, 1920.0);
    let after = bar.app_name_anchor().expect("the menu's place, on the same press");
    assert!(after.left == before.left && after.width() > before.width());
}
