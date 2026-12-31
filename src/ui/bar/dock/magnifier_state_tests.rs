//! What a dock that may grow does besides: it stays at rest when told to and
//! goes back for a menu or a drag, its marks and what opens over an icon go
//! with the icon, large icons are asked for ahead, and every other bar draws
//! and answers as it did.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnifier_tests::{SCALES, dock_of, grown_at, growing, icon_pixels, middle, painted_at, plate, tile_of};
use crate::config::{BarForm, BarPart, BarStyle, BarWidth, DockEdge, WindowButtons};
use crate::platform::ImagePixels;
use crate::render::theme::Palette;
use crate::render::{DpiScale, LayerMotion, LayerSpec, LogicalPoint, RenderDevice};
use crate::ui::bar::layout_tests::{STYLES, bar_size, every_spec, spec};
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::window_list::{CallKind, CallShown, SlotBadge, WindowSlot};
use crate::ui::bar::window_list_pointer_tests::{centre, slot, view};
use crate::ui::bar::{Bar, BarSpec, PointerPlace, WindowButtonHit};

#[test]
fn it_stays_at_rest_when_told_to_and_goes_back_for_a_menu_or_a_drag() {
    let device = RenderDevice::new().expect("a render device");
    for mode in [Magnify::Off, Magnify::Held] {
        let mut bar = growing(&device, 9, 1920.0);
        bar.set_magnify(mode);
        let on_icon = middle(tile_of(&bar, 4));
        assert!(bar.moved(on_icon, 90.0).is_some(), "{mode:?}: still hovered");
        assert!(!bar.magnify_runs() && !bar.grows(), "{mode:?}");
        bar.frame_at(Instant::now());
        assert!(!bar.magnifier.is_grown());
    }
    // A menu opens over a grown dock: it eases out, and comes back once closed.
    let mut bar = grown_at(&device, 9, 1920.0, 960.0);
    bar.set_magnify(Magnify::Held);
    assert!(bar.magnify_runs());
    let start = Instant::now();
    bar.frame_at(start);
    bar.frame_at(start + Duration::from_millis(150));
    assert!(!bar.magnifier.is_grown() && !bar.magnify_runs());
    bar.set_magnify(Magnify::On);
    assert!(bar.magnify_runs(), "the pointer is still there");
    // The motion is turned off: at once.
    let mut bar = grown_at(&device, 9, 1920.0, 960.0);
    bar.set_magnify(Magnify::Off);
    bar.frame_at(Instant::now());
    assert!(!bar.magnifier.is_grown() && !bar.magnify_runs());
    // A button is lifted.
    let x = middle(tile_of(&growing(&device, 9, 1920.0), 5));
    let mut bar = grown_at(&device, 9, 1920.0, x);
    let from = LogicalPoint { x, y: plate(&bar).top + 30.0 };
    bar.on_mouse(PointerEvent::Pressed { position: from });
    assert!(!bar.magnify_runs(), "held by the press");
    bar.moved(from.x + 20.0, from.y);
    assert!(bar.is_dragging() && bar.magnify_runs() && !bar.grows());
    let reach = bar.drawn_reach(Instant::now()).expect("a reach");
    assert_eq!(reach[0].width(), 1920.0, "the whole band, for the lifted icon");
}

#[test]
fn the_marks_and_what_opens_over_an_icon_go_with_it() {
    let device = RenderDevice::new().expect("a render device");
    let (palette, scale) = (Palette::CORRIDOR, DpiScale::from_dots_per_inch(96));
    let mut bar = growing(&device, 9, 1920.0);
    let app = |key: u64| WindowSlot {
        active: key == 4,
        badge: SlotBadge { call: (key == 7).then_some(CallShown { kind: CallKind::Error, breath: Some(3) }), ..SlotBadge::default() },
        ..slot(key, "App")
    };
    bar.set_window_list(view((1..=9).map(app).collect(), WindowButtons::Icons));
    painted_at(&device, &mut bar, (1920.0, 96));
    let rest = bar.list_scene(&palette, scale);
    let at_rest_anchor = bar.start_button_anchor();
    assert!(at_rest_anchor.is_some());
    let x = middle(tile_of(&bar, 6));
    bar.moved(x, plate(&bar).top + 30.0);
    bar.magnifier_stands_at(1.0);
    painted_at(&device, &mut bar, (1920.0, 96));
    let grown = bar.list_scene(&palette, scale);
    let over = |layer: &LayerSpec, key: u64| (middle(layer.bounds) - middle(tile_of(&bar, key))).abs() <= 1.0;
    let breath = |layers: &[LayerSpec]| layers.iter().copied().find(|layer| matches!(layer.motion, LayerMotion::Pulse { .. })).expect("the breath");
    // The active line comes first in the list's scene.
    assert!(over(&grown[0], 4) && !over(&rest[0], 4), "the line stays under its icon");
    assert_eq!(grown[0].motion, LayerMotion::None, "set down there, with no glide of its own");
    assert!(over(&breath(&grown), 7) && !over(&breath(&rest), 7));
    assert_eq!(breath(&grown).motion, breath(&rest).motion, "the breath goes on where it was");
    assert!(breath(&grown).bounds.width() > breath(&rest).bounds.width() + 5.0);

    let (at, tile) = (bar.shown_button_rect(WindowButtonHit::Slot(6)).expect("its button"), tile_of(&bar, 6));
    assert!((middle(at) - middle(tile)).abs() < 0.01 && at.top == tile.top - 2.0, "a preview stands off the icon's own top");
    let held = bar.window_button_rect(WindowButtonHit::Slot(6)).expect("its button");
    assert_eq!(held.top, plate(&bar).top, "a menu off the button at rest");
    assert_eq!(bar.start_button_anchor(), at_rest_anchor, "and Start does not move as the dock grows");
}

#[test]
fn icons_are_asked_for_once_more_as_large_as_they_get_and_drawn_from_that_once_it_is_here() {
    for dpi in SCALES {
        let device = RenderDevice::new().expect("a render device");
        let scale = DpiScale::from_dots_per_inch(dpi);
        let sides = |bar: &Bar| {
            let mut sides: Vec<u32> = bar.wanted_window_icons(scale).iter().map(|request| request.pixels).collect();
            sides.sort_unstable();
            sides.dedup();
            sides
        };
        let mut bar = growing(&device, 3, 1920.0);
        let pixels = [36.0, 48.0, 72.0].map(|side| scale.logical_to_physical(side) as u32);
        assert_eq!(sides(&bar), pixels, "{dpi}");
        bar.set_magnify(Magnify::Held);
        assert_eq!(sides(&bar), pixels, "a menu opening changes nothing");
        bar.set_magnify(Magnify::Off);
        assert_eq!(sides(&bar), pixels[..2]);
        bar.set_magnify(Magnify::On);

        // The largest comes last, in a colour of its own.
        let wanted = bar.wanted_window_icons(scale);
        for request in wanted.iter().filter(|request| request.pixels < pixels[2]) {
            device.upload_image(request.key, &icon_pixels(request.pixels, true)).expect("an uploaded icon");
        }
        let x = middle(tile_of(&bar, 2));
        let blue_at = |bar: &mut Bar, y: f32| {
            let drawn = painted_at(&device, bar, (1920.0, dpi));
            drawn[(scale.logical_to_physical(y) * scale.logical_to_physical(1920.0) + scale.logical_to_physical(x)) as usize * 4]
        };
        bar.moved(x, 90.0);
        bar.magnifier_stands_at(1.0);
        assert!(blue_at(&mut bar, 60.0).abs_diff(200) <= 1, "{dpi}: the small one, scaled");
        for request in wanted.iter().filter(|request| request.pixels == pixels[2]) {
            let green = ImagePixels::new(request.pixels, request.pixels, [0, 200, 0, 255].repeat((request.pixels * request.pixels) as usize));
            device.upload_image(request.key, &green.expect("an icon")).expect("an uploaded icon");
        }
        assert!(blue_at(&mut bar, 60.0) <= 1, "{dpi}: the large one");
        bar.on_mouse(PointerEvent::Exited);
        bar.magnifier_stands_at(0.0);
        assert_eq!(blue_at(&mut bar, 80.0), 200, "{dpi}: its own size again at rest");
    }
}

#[test]
fn every_other_bar_lays_out_draws_and_answers_as_it_did() {
    let device = RenderDevice::new().expect("a render device");
    let top_bar = BarSpec { part: BarPart::TopBar, ..spec(DockEdge::Top, BarForm::Docked, BarStyle::Premium, 32.0, BarWidth::Slim) };
    for look in every_spec().into_iter().chain([top_bar]) {
        let size = bar_size(&look, 1366.0, 768.0);
        let frame = |bar: &mut Bar| {
            let drawn = device.draw_pixels_at((size.width as u32, size.height as u32), 96, |context| bar.draw(context, &Palette::CORRIDOR));
            drawn.expect("a drawn bar").bytes().to_vec()
        };
        let (mut told, mut plain) = (dock_of(look, 6), dock_of(look, 6));
        assert!(!told.set_magnify(Magnify::On), "it changes nothing there");
        assert_eq!(frame(&mut told), frame(&mut plain), "{look:?}");
        if plain.window_elements().next().is_none() {
            continue;
        }
        let at = centre(&plain, 1);
        for bar in [&mut told, &mut plain] {
            let outcome = bar.on_mouse(PointerEvent::Moved { position: at });
            assert!(!outcome.magnified && !bar.magnify_runs() && !bar.magnifier.is_grown(), "{look:?}");
        }
        assert_eq!(frame(&mut told), frame(&mut plain), "{look:?}: hovered");
        assert_eq!(told.interaction.hovered, plain.interaction.hovered);
        let places = |bar: &Bar| bar.shown().elements.iter().map(|element| (element.path, element.visual, element.hit)).collect::<Vec<_>>();
        assert_eq!(places(&told), places(&plain));
        assert_eq!((told.drawn_reach(Instant::now()), told.window_button_at(at)), (None, plain.window_button_at(at)));
        let scale = DpiScale::from_dots_per_inch(96);
        assert_eq!(told.wanted_window_icons(scale).len(), plain.wanted_window_icons(scale).len());
        // A release takes the hover off, wherever the pointer is.
        let released = told.on_leave(Some(PointerPlace { at, on_bar: true, icon_shows: true }), true);
        let left = plain.on_mouse(PointerEvent::Exited);
        assert_eq!((released.needs_redraw, released.magnified), (left.needs_redraw, false), "{look:?}");
        assert!(told.interaction.hovered.is_none() && told.magnify_wait().is_none(), "{look:?}");
        assert_eq!(frame(&mut told), frame(&mut plain), "{look:?}: left");
    }
}

#[test]
fn at_rest_a_dock_that_may_grow_draws_reaches_and_asks_for_what_one_that_may_not_does() {
    let device = RenderDevice::new().expect("a render device");
    for (style, dpi) in STYLES.into_iter().flat_map(|style| SCALES.map(|dpi| (style, dpi))) {
        let (mut on, mut off) = (dock_of(dock_spec(style), 9), dock_of(dock_spec(style), 9));
        on.set_magnify(Magnify::On);
        assert_eq!(painted_at(&device, &mut on, (1366.0, dpi)), painted_at(&device, &mut off, (1366.0, dpi)), "{style:?} {dpi}");
        assert_eq!(on.drawn_reach(Instant::now()), off.drawn_reach(Instant::now()));
        assert!(!on.magnify_runs() && !on.magnify_lags(), "no frame is due");
        assert!(on.rest_left(Instant::now()).is_none() && on.breath_left(Instant::now()).is_none());
        // Grown under a pointer that keeps still, none is either.
        let x = middle(plate(&on));
        on.moved(x, 70.0);
        on.magnifier_stands_at(1.0);
        painted_at(&device, &mut on, (1366.0, dpi));
        assert!(!on.magnify_runs() && !on.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y: 70.0 } }).magnified);
        assert!(on.on_mouse(PointerEvent::Moved { position: LogicalPoint { x: x + 1.0, y: 70.0 } }).magnified, "a move asks for one");
    }
}

#[test]
fn a_middle_or_right_click_finds_the_drawn_icon_from_its_press_to_its_release() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = grown_at(&device, 9, 1920.0, middle(tile_of(&growing(&device, 9, 1920.0), 5)));
    let tile = tile_of(&bar, 6);
    let above = LogicalPoint { x: middle(tile), y: tile.top + 2.0 };
    assert!(above.y < plate(&bar).top, "past the plate's own top");
    assert_eq!(bar.window_button_at(above), Some(WindowButtonHit::Slot(6)));
    bar.moved(above.x, above.y);
    assert_eq!(bar.on_other_button(above, true), Some(WindowButtonHit::Slot(6)));
    bar.frame_at(Instant::now());
    assert_eq!(tile_of(&bar, 6), tile, "held as it was drawn");
    assert_eq!(bar.on_other_button(above, false), Some(WindowButtonHit::Slot(6)));
    assert!(bar.magnify_lags(), "then it follows the pointer again");
}
