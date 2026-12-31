//! The dock spreading out and back: the plate alone moves, to the screen's
//! sides and flat on its foot, the icons staying in their columns; it turns
//! back from where it is, is there at once where nothing travels, and asks for
//! nothing at rest. The window stays one size, takes no click of the window
//! that stands on the bar, and leaves no line of the desktop between the two.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnifier_tests::{dock_of, painted_at, tile_in};
use super::magnify::Ease;
use crate::config::BarStyle;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, MotionScale, RenderDevice};
use crate::ui::bar::layout::BarLayout;
use crate::ui::bar::layout_tests::STYLES;

use crate::ui::bar::{Bar, BarSpec};

const LENGTH: f32 = 1366.0;
/// The window a dock that spreads has: 57 over its band of 71.
const SPREAD: LogicalRect = LogicalRect { left: -1.0, top: 57.0, right: LENGTH + 1.0, bottom: 129.0 };

impl Bar {
    /// Stand between the two forms, `progress` of the way to the spread one.
    pub(in crate::ui::bar) fn spread_stands_at(&mut self, progress: f32) {
        self.spread.wide = progress > 0.0;
        self.spread.ease = Ease::standing(progress);
    }

    /// Stand grown under a pointer over the icon at `index`.
    pub(in crate::ui::bar) fn grown_over(&mut self, index: usize) {
        self.set_magnify(Magnify::On);
        let column = self.layout.elements[index].visual;
        self.moved((column.left + column.right) / 2.0, (column.top + column.bottom) / 2.0);
        self.magnifier_stands_at(1.0);
    }
}

pub(in crate::ui::bar) fn spreading_spec(style: BarStyle) -> BarSpec {
    BarSpec { thickness: 71.0, ..dock_spec(style) }
}

/// A dock of `apps` apps that spreads, drawn once floating.
fn floating(device: &RenderDevice, style: BarStyle, apps: u64) -> Bar {
    let mut bar = dock_of(spreading_spec(style), apps);
    painted_at(device, &mut bar, (LENGTH, 96));
    bar
}

fn plate(layout: &BarLayout) -> LogicalRect {
    layout.dock_plate().expect("a plate").0
}

fn columns(layout: &BarLayout) -> Vec<(f32, f32)> {
    layout.elements.iter().map(|element| (element.visual.left, element.visual.right)).collect()
}

fn tiles(layout: &BarLayout) -> Vec<LogicalRect> {
    layout.elements.iter().map(|element| tile_in(layout, element)).collect()
}

#[test]
fn the_floating_dock_is_the_one_every_other_way_shows_over_a_lower_strip() {
    let device = RenderDevice::new().expect("a render device");
    for style in STYLES {
        let (mut stays, mut spreads) = (dock_of(dock_spec(style), 9), dock_of(spreading_spec(style), 9));
        for dpi in [96, 192] {
            let on = (LENGTH, dpi);
            assert!(painted_at(&device, &mut stays, on) == painted_at(&device, &mut spreads, on), "{style:?} {dpi}");
        }
        assert_eq!(stays.layout, spreads.layout);
        assert_eq!((stays.spec.overhang(), spreads.spec.overhang()), (40.0, 57.0), "one window, two strips");
        assert_eq!((stays.ground_inset(), spreads.ground_inset()), (49.0, 49.0));
    }
}

#[test]
fn spread_it_is_a_bar_from_side_to_side_and_its_icons_keep_their_size_and_their_columns() {
    let device = RenderDevice::new().expect("a render device");
    for (apps, sink) in [(1, 8.0), (9, 8.0), (23, 6.0), (60, 4.0)] {
        let mut bar = floating(&device, BarStyle::Premium, apps);
        let before = bar.layout.clone();
        assert!(bar.set_spread(true, false) && !bar.set_spread(true, false), "said once");
        painted_at(&device, &mut bar, (LENGTH, 96));
        assert_eq!(plate(&bar.layout), SPREAD, "{apps}");
        assert_eq!(columns(&bar.layout), columns(&before), "{apps}");
        for (now, then) in tiles(&bar.layout).iter().zip(tiles(&before)) {
            assert_eq!(*now, LogicalRect { top: then.top + sink, bottom: then.bottom + sink, ..then }, "{apps}");
        }
        for (now, then) in bar.layout.separators.iter().zip(&before.separators) {
            assert_eq!((now.center.x, now.center.y), (then.center.x, then.center.y + sink));
        }
        for element in &bar.layout.elements {
            let hit = element.hit.expect("it answers");
            assert_eq!((hit.top, hit.bottom), (57.0, 128.0), "from the strip's top to the screen's edge");
        }
        let y = 100.0;
        let on = |x: f32| bar.hit_test(LogicalPoint { x, y });
        assert!(on(2.0).is_none() && on(LENGTH - 2.0).is_none(), "beside the row the bar is bare");
        assert!(bar.set_spread(false, false));
        painted_at(&device, &mut bar, (LENGTH, 96));
        assert_eq!(bar.layout, before, "and floating again");
    }
}

#[test]
fn only_the_plate_goes_from_one_form_to_the_other_and_it_turns_back_from_where_it_is() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = floating(&device, BarStyle::Premium, 9);
    let size = LogicalSize { width: LENGTH, height: 128.0 };
    let (rest, start) = (bar.layout.clone(), Instant::now());
    let frame = |bar: &mut Bar, after: u64| {
        let shown = bar.shown_layout(&rest, size, start + Duration::from_millis(after));
        bar.keep_shown(shown);
        plate(bar.shown())
    };
    let from = plate(&rest);
    assert!(bar.set_spread_at(true, true, start) && bar.spread_runs() && bar.magnify_wait().is_some());
    // What opens now opens where the dock will stand.
    (bar.layout, _) = bar.settled(rest.clone(), size);
    assert_eq!(frame(&mut bar, 0), from, "it sets off from where it floats");
    let half = frame(&mut bar, 100);
    let middle = |one: f32, other: f32| (one + other) / 2.0;
    assert!((half.left - middle(from.left, -1.0)).abs() < 0.01 && (half.top - middle(49.0, 57.0)).abs() < 0.01, "{half:?}");
    assert_eq!(columns(bar.shown()), columns(&rest), "the icons stay under the eyes");
    let (_, step) = rest.dock_plate().expect("a plate");
    assert!((bar.shown().dock_floats() - 0.5).abs() < 0.001 && step.plate_radius() > 0.0);
    assert!(bar.spread_runs());

    assert!(bar.set_spread_at(false, true, start + Duration::from_millis(100)));
    (bar.layout, _) = bar.settled(rest.clone(), size);
    assert_eq!(frame(&mut bar, 100), half, "back from where it is");
    assert!(frame(&mut bar, 150).left > half.left);
    assert_eq!(frame(&mut bar, 200), from, "in as long as it had come");
    assert!(!bar.spread_runs() && !bar.magnify_lags() && bar.magnify_wait().is_none() && !bar.magnifier.is_grown());

    assert!(bar.set_spread_at(true, true, start + Duration::from_millis(300)));
    (bar.layout, _) = bar.settled(rest.clone(), size);
    assert_eq!(frame(&mut bar, 500), SPREAD);
    assert!(!bar.spread_runs() && bar.magnify_wait().is_none() && !bar.magnifier.is_grown(), "nothing is asked for spread either");
}

#[test]
fn where_nothing_travels_one_frame_does_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = floating(&device, BarStyle::Console, 9);
    for (wide, floats) in [(true, 0.0), (false, 1.0)] {
        assert!(bar.set_spread(wide, false) && bar.spread_runs());
        painted_at(&device, &mut bar, (LENGTH, 96));
        assert_eq!(bar.shown().dock_floats(), floats);
        assert!(!bar.spread_runs() && bar.magnify_wait().is_none());
    }
    let mut whole = Bar::dock_for_test(3, LENGTH);
    whole.spec.part = crate::config::BarPart::Whole;
    assert!(!whole.set_spread(true, true) && !whole.is_spread(), "a dock alone spreads");
}

#[test]
fn spread_it_holds_no_pixel_of_the_window_above_it_and_leaves_none_between() {
    let device = RenderDevice::new().expect("a render device");
    for style in STYLES {
        for dpi in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let mut bar = floating(&device, style, 9);
            bar.spread_stands_at(0.5);
            painted_at(&device, &mut bar, (LENGTH, dpi));
            let all = LogicalRect { left: 0.0, top: 40.0, right: bar.bar_size.width, bottom: bar.bar_size.height };
            assert_eq!(bar.drawn_reach(Instant::now()), Some(vec![all]), "all it may cross, while it moves");
            bar.spread_stands_at(1.0);
            let pixels = painted_at(&device, &mut bar, (LENGTH, dpi));
            let reach = bar.drawn_reach(Instant::now()).expect("a dock");
            assert_eq!(reach, [LogicalRect { top: 57.0, ..all }], "{style:?} {dpi}");
            // What the app reserves, and what lies over it in the window.
            let over = scale.logical_to_physical(bar.spec.overhang()) as usize;
            let row = scale.logical_to_physical(LENGTH) as usize * 4;
            let solid = |line: usize| pixels[line * row..(line + 1) * row].chunks_exact(4).all(|pixel| pixel[3] == 255);
            assert!(pixels[..over * row].iter().all(|value| *value == 0), "{style:?} {dpi}: nothing over the window");
            assert!((over..pixels.len() / row).all(solid), "{style:?} {dpi}: the bar fills its strip");
        }
    }
}

#[test]
fn grown_on_the_spread_bar_the_icons_rise_over_the_window_and_the_bar_does_not_stir() {
    let device = RenderDevice::new().expect("a render device");
    for index in [0, 4, 9] {
        let mut bar = floating(&device, BarStyle::Premium, 9);
        bar.set_spread(true, false);
        painted_at(&device, &mut bar, (LENGTH, 96));
        bar.grown_over(index);
        painted_at(&device, &mut bar, (LENGTH, 96));
        let shown = plate(bar.shown());
        assert_eq!((shown.top, shown.bottom), (57.0, 129.0));
        assert!(shown.left <= -1.0 && shown.right >= LENGTH + 1.0, "{shown:?}");
        let tile = tiles(bar.shown())[index];
        assert!((tile.top - 42.0).abs() < 1.5 && (tile.height() - 72.0).abs() < 1.5, "15 over the bar: {tile:?}");
        let reach = bar.drawn_reach(Instant::now()).expect("a dock");
        assert!(reach.iter().any(|part| part.top <= tile.top && part.left <= tile.left && part.right >= tile.right));
        assert!(!reach.iter().any(|part| part.contains(LogicalPoint { x: 20.0, y: 50.0 })), "the window keeps the rest");
    }
    let mut bar = floating(&device, BarStyle::Premium, 9);
    bar.set_spread(true, false);
    painted_at(&device, &mut bar, (LENGTH, 96));
    bar.set_magnify(Magnify::On);
    bar.moved(20.0, 100.0);
    assert!(!bar.grows(), "a pointer on the bare bar grows nothing");
}

#[test]
fn what_opens_from_it_stands_off_the_form_it_goes_to_and_begins_at_its_row() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = floating(&device, BarStyle::Premium, 9);
    let row = plate(&bar.layout);
    let slice = bar.start_slice().expect("a Start button");
    for (wide, top) in [(false, 49.0), (true, 57.0), (false, 49.0)] {
        bar.set_spread(wide, true);
        painted_at(&device, &mut bar, (LENGTH, 96));
        assert_eq!(bar.ground_inset(), top);
        let start = bar.start_button_anchor().expect("Start").rect;
        let centred = (row.left + row.right - crate::ui::start::START_SIZE.width) / 2.0;
        assert_eq!((start.left, start.top), (centred, top - 8.0), "8 over it, centred on the row");
        let menu = bar.start_menu_anchor().expect("Start's menu");
        assert_eq!((menu.left, menu.top, menu.right), (row.left, top, row.right));
        assert_eq!(bar.start_slice(), Some(slice), "the settings picture shows it floating");
    }
}

#[test]
fn an_app_opening_moves_the_row_on_the_bar_and_a_spread_never_sets_the_row_off() {
    use crate::config::WindowButtons;
    use crate::ui::bar::window_list_pointer_tests::{slot, view};
    let device = RenderDevice::new().expect("a render device");
    for style in STYLES {
        let mut bar = floating(&device, style, 5);
        bar.follow_glide_motion(MotionScale::Full);
        painted_at(&device, &mut bar, (LENGTH, 96));
        for wide in [true, false, true] {
            bar.set_spread(wide, false);
            painted_at(&device, &mut bar, (LENGTH, 96));
            assert!(!bar.glides(), "{style:?} {wide}");
        }
        bar.set_window_list(view((1..=6).map(|key| slot(key, "App")).collect(), WindowButtons::Icons));
        painted_at(&device, &mut bar, (LENGTH, 96));
        assert!(bar.glides(), "{style:?}: the row makes room");
        let layers = bar.glide_layers(Instant::now());
        let still = layers.iter().find(|layer| layer.bounds.width() >= LENGTH).expect("the bar's own layer");
        let moves = format!("{:?}", still.motion);
        assert!(moves.contains("x: 0.0"), "{style:?}: the bar stays: {moves}");
    }
}
