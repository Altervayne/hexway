//! The keyboard on a dock and on a top bar: every element is reached once and
//! in order, a click where the focus says lands on it, the focus stays on what
//! it is on as the row changes, and drawing it moves nothing.

// -- Crate Imports --
use super::dock::lay_tests::dock_spec;
use super::spec::ModuleKind;

use super::top_bar_tests::top_bar;
use super::window_list::WindowSlot;
use super::window_list_pointer_tests::{slot, view};
use super::{Bar, BarSpec, KeyMove, PointerEvent, TrayCellShown, TrayShown, WindowButtonHit};
use crate::config::{BarLineup, BarModule, BarModules, BarStyle, WindowButtons};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::RenderDevice;
use crate::ui::copy::ShownText;
use crate::ui::status::{MediaShown, Playback, Transport};
use crate::ui::widget::WidgetAction;

/// A song playing, its player taking no transport.
fn playing() -> MediaShown {
    MediaShown {
        token: 1,
        title: ShownText::clean("Song"),
        artist: ShownText::default(),
        app_name: ShownText::default(),
        icon: None,
        art: None,
        playback: Playback::Playing,
        transport: Transport::default(),
        timeline: None,
    }
}

fn tray(ids: &[u64]) -> TrayShown {
    let cell = |id: &u64| TrayCellShown { id: *id, picture: Some(*id), ..TrayCellShown::default() };
    TrayShown { on_bar: ids.iter().map(cell).collect(), hidden: vec![cell(&99)], ink: 0, drop_at: None }
}

fn draw(device: &RenderDevice, bar: &mut Bar) -> Vec<u8> {
    let height = if bar.spec.is_dock() { 128 } else { 32 };
    let drawn = device.draw_pixels_at((1600, height), 96, |context| bar.draw(context, &Palette::CORRIDOR));
    drawn.expect("a drawn bar").bytes().to_vec()
}

fn dock(device: &RenderDevice, keys: &[u64]) -> Bar {
    let mut bar = Bar::new(dock_spec(BarStyle::Premium), Catalog::english());
    show_apps(&mut bar, keys);
    draw(device, &mut bar);
    bar
}

fn show_apps(bar: &mut Bar, keys: &[u64]) {
    let slots: Vec<WindowSlot> = keys.iter().map(|key| slot(*key, "App")).collect();
    bar.set_window_list(view(slots, WindowButtons::Icons));
}

fn strip(device: &RenderDevice, style: BarStyle) -> Bar {
    let shown = [BarModule::StartButton, BarModule::Media, BarModule::Tray, BarModule::QuickSettings, BarModule::History, BarModule::Bell, BarModule::Clock];
    let look = BarSpec { lineup: BarLineup::home(BarModules::of(&shown)), ..top_bar(style, true) };
    let mut bar = Bar::new(look, Catalog::english());
    bar.set_tray(tray(&[7, 8, 9]));
    bar.set_media(Some(playing()));
    draw(device, &mut bar);
    bar
}

/// The element a click where the focus says lands on.
fn hit(bar: &Bar) -> ModuleKind {
    let path = bar.hit_test(bar.key_focus_point().expect("a point")).expect("an element there");
    bar.layout.elements.iter().find(|element| element.path == path).expect("in the layout").kind
}

fn focused_app(bar: &Bar) -> Option<WindowButtonHit> {
    bar.window_button_at(bar.key_focus_point()?)
}

#[test]
fn the_arrows_reach_every_app_in_order_and_come_round() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = dock(&device, &[4, 2, 9]);
    assert!(bar.takes_key_focus() && bar.key_focus_point().is_none(), "nothing before a step");
    assert!(bar.move_key_focus(KeyMove::First));
    assert_eq!(hit(&bar), ModuleKind::StartButton);
    for key in [4, 2, 9] {
        bar.move_key_focus(KeyMove::Next);
        assert_eq!(focused_app(&bar), Some(WindowButtonHit::Slot(key)));
    }
    bar.move_key_focus(KeyMove::Next);
    assert_eq!(hit(&bar), ModuleKind::StartButton);
    bar.move_key_focus(KeyMove::Previous);
    assert_eq!(focused_app(&bar), Some(WindowButtonHit::Slot(9)));
    assert!(bar.clear_key_focus() && !bar.clear_key_focus() && bar.key_focus_point().is_none());
}

#[test]
fn the_focus_stays_on_its_app_as_others_come_and_go_and_moves_on_when_it_goes() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = dock(&device, &[1, 2, 3]);
    for _ in 0..3 {
        bar.move_key_focus(KeyMove::Next);
    }
    for (keys, on) in [([5, 1, 2, 3].as_slice(), 2), (&[2, 3], 2), (&[3, 6, 7], 3), (&[6, 7], 6), (&[8, 7, 6], 6)] {
        show_apps(&mut bar, keys);
        draw(&device, &mut bar);
        assert_eq!(focused_app(&bar), Some(WindowButtonHit::Slot(on)), "{keys:?}");
    }
    bar.move_key_focus(KeyMove::First);
    let spec = bar.spec;
    bar.apply(spec);
    assert!(bar.key_focus_point().is_none(), "nothing is laid out");
    draw(&device, &mut bar);
    assert_eq!(hit(&bar), ModuleKind::StartButton, "new settings leave it where it was");
}

#[test]
fn a_top_bar_s_elements_are_each_reached_and_clicked_and_a_tray_icon_is_known_by_its_own_id() {
    let device = RenderDevice::new().expect("a render device");
    for style in [BarStyle::Premium, BarStyle::Console] {
        let mut bar = strip(&device, style);
        let answers = bar.layout.elements.iter().filter(|element| element.hit.is_some()).count();
        let (mut reached, mut icons, mut last) = (Vec::new(), Vec::new(), 0.0);
        for _ in 0..answers {
            bar.move_key_focus(KeyMove::Next);
            let point = bar.key_focus_point().expect("a point");
            assert!(point.x > last, "from the start to the end");
            last = point.x;
            icons.extend(bar.key_focused_tray_icon());
            reached.push(hit(&bar));
        }
        assert_eq!(icons, [7, 8, 9], "{style:?}");
        assert_eq!(reached[0], ModuleKind::StartButton);
        for kind in [ModuleKind::Media, ModuleKind::TrayChevron, ModuleKind::QuickSettings, ModuleKind::History, ModuleKind::Bell, ModuleKind::Clock] {
            assert_eq!(reached.iter().filter(|one| **one == kind).count(), 1, "{kind:?} in {reached:?}");
        }
        bar.move_key_focus(KeyMove::Next);
        assert_eq!(hit(&bar), ModuleKind::StartButton);
        // The icon keeps the focus where another takes its place.
        while bar.key_focused_tray_icon() != Some(8) {
            bar.move_key_focus(KeyMove::Next);
        }
        bar.set_tray(tray(&[3, 7, 8, 9]));
        draw(&device, &mut bar);
        assert_eq!(bar.key_focused_tray_icon(), Some(8), "{style:?}");
    }
}

#[test]
fn a_click_on_the_media_controls_opens_their_panel() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = strip(&device, BarStyle::Premium);
    while bar.move_key_focus(KeyMove::Next) && hit(&bar) != ModuleKind::Media {}
    let position = bar.key_focus_point().expect("a point");
    bar.on_mouse(PointerEvent::Pressed { position });
    assert_eq!(bar.on_mouse(PointerEvent::Released { position }).action, WidgetAction::OpenMedia);
}

#[test]
fn the_ring_is_drawn_round_the_focus_only_and_stays_inside_the_window() {
    let device = RenderDevice::new().expect("a render device");
    for mut bar in [dock(&device, &[1, 2, 3]), strip(&device, BarStyle::Premium), strip(&device, BarStyle::Console)] {
        let (rest, layout) = (draw(&device, &mut bar), bar.layout.clone());
        bar.move_key_focus(KeyMove::First);
        bar.move_key_focus(KeyMove::Next);
        let on = draw(&device, &mut bar);
        assert_eq!(bar.layout, layout, "the focus moves nothing");
        let row = 1600 * 4;
        let changed: Vec<usize> = (0..on.len()).step_by(4).filter(|at| on[*at..at + 4] != rest[*at..at + 4]).collect();
        assert!(!changed.is_empty());
        let path = bar.hit_test(bar.key_focus_point().expect("a point")).expect("an element there");
        let round = bar.layout.elements.iter().find(|element| element.path == path).expect("in the layout").visual;
        let mut columns = changed.iter().map(|at| (at % row / 4) as f32);
        assert!(columns.all(|x| x >= round.left - 5.0 && x <= round.right + 5.0), "round the focus only");
        let (first, last) = (changed[0] / row, changed[changed.len() - 1] / row);
        assert!(first > 0 && last + 1 < on.len() / row, "whole: {first} to {last}");
        bar.clear_key_focus();
        assert!(draw(&device, &mut bar) == rest, "gone without a trace");
    }
}
