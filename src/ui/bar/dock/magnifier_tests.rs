//! The dock growing under the pointer: what the pointer is on stays under it
//! from end to end at every scale, a click lands on the icon that was drawn and
//! one beside the icons on nothing, the window's region follows and returns, and
//! nothing is asked for at rest.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnify::{Ease, GROWN, Row};
use super::metrics::tile_rect;
use crate::config::{BarStyle, WindowButtons};
use crate::locale::Catalog;
use crate::platform::ImagePixels;
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, RenderDevice};
use crate::ui::IconOf;
use crate::ui::bar::layout::{BarLayout, PlacedElement, WidgetPath};
use crate::ui::bar::layout_tests::STYLES;
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::window_list::WindowSlot;
use crate::ui::bar::window_list_pointer_tests::{slot, view};
use crate::ui::bar::{Bar, BarSpec};

/// The dock's window: its band and the room above it.
const HEIGHT: f32 = 128.0;
pub(super) const SCALES: [u32; 3] = [96, 144, 192];
/// One icon, a few, and more than the widest screen holds.
const COUNTS: [u64; 3] = [0, 9, 60];

/// A dock of Start and `apps` apps.
pub(super) fn dock_of(look: BarSpec, apps: u64) -> Bar {
    let mut bar = Bar::new(look, Catalog::english());
    let app = |key: u64| WindowSlot { icon: Some(IconOf::Path(format!("app{key}"))), ..slot(key, "App") };
    bar.set_window_list(view((1..=apps).map(app).collect(), WindowButtons::Icons));
    bar
}

/// A square icon: opaque all over, so it has a plate of its own, or a disc.
pub(super) fn icon_pixels(side: u32, plated: bool) -> ImagePixels {
    let middle = side as i32 / 2;
    let shown = move |x: i32, y: i32| plated || (x - middle).pow(2) + (y - middle).pow(2) < (middle * 3 / 4).pow(2);
    let bytes = (0..side as i32).flat_map(|y| (0..side as i32).flat_map(move |x| if shown(x, y) { [200, 90, 40, 255] } else { [0; 4] }));
    ImagePixels::new(side, side, bytes.collect()).expect("an icon")
}

/// The bar's next frame `length` long at `dpi`, as premultiplied BGRA.
pub(super) fn painted_at(device: &RenderDevice, bar: &mut Bar, (length, dpi): (f32, u32)) -> Vec<u8> {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let size = [length, HEIGHT].map(|length| scale.logical_to_physical(length) as u32);
    let drawn = device.draw_pixels_at((size[0], size[1]), dpi, |context| bar.draw(context, &Palette::CORRIDOR));
    drawn.expect("a drawn dock").bytes().to_vec()
}

impl Bar {
    /// Put the growth `progress` of the way in.
    pub(super) fn magnifier_stands_at(&mut self, progress: f32) {
        self.magnifier.ease = Ease::standing(progress);
    }

    /// A frame at `now`, without its drawing.
    pub(super) fn frame_at(&mut self, now: Instant) {
        let layout = self.layout.clone();
        let shown = self.grown_layout(&layout, self.bar_size.width, now);
        self.keep_shown(shown);
    }

    /// A dock of Start and `apps` apps on a bar `length` long, laid out, whose
    /// icons may grow; the third is pinned with no window. For the tests of what
    /// follows its icons.
    pub fn dock_for_test(apps: u64, length: f32) -> Bar {
        let device = RenderDevice::new().expect("a render device");
        let mut bar = growing(&device, apps, length);
        let mut slots = bar.window_list.shown().slots.clone();
        (slots[2].windows, slots[2].pinned) = (0, true);
        bar.set_window_list(view(slots, WindowButtons::Icons));
        painted_at(&device, &mut bar, (length, 96));
        bar
    }

    /// The pointer on its plate at `x`, and the row grown there.
    pub fn point_for_test(&mut self, x: f32) {
        self.moved(x, plate(self).top + 30.0);
        self.magnifier_stands_at(1.0);
        self.frame_at(Instant::now());
    }

    pub fn frame_for_test(&mut self, now: Instant) {
        self.frame_at(now);
    }

    pub(super) fn progress(&self) -> f32 {
        self.magnifier.drawn.map_or(0.0, |(_, progress)| progress)
    }

    pub(super) fn moved(&mut self, x: f32, y: f32) -> Option<WidgetPath> {
        self.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y } });
        self.interaction.hovered
    }
}

/// A dock that may grow, laid out `length` long.
pub(super) fn growing(device: &RenderDevice, apps: u64, length: f32) -> Bar {
    let mut bar = dock_of(dock_spec(BarStyle::Premium), apps);
    assert!(bar.set_magnify(Magnify::On) && !bar.set_magnify(Magnify::On));
    painted_at(device, &mut bar, (length, 96));
    bar
}

/// The same with the pointer at `x` over its plate, grown all the way.
pub(super) fn grown_at(device: &RenderDevice, apps: u64, length: f32, x: f32) -> Bar {
    let mut bar = growing(device, apps, length);
    let y = plate(&bar).top + 30.0;
    bar.moved(x, y);
    bar.magnifier_stands_at(1.0);
    bar.frame_at(Instant::now());
    assert_eq!(bar.progress(), 1.0);
    bar
}

pub(super) fn plate(bar: &Bar) -> LogicalRect {
    bar.layout.dock_plate().expect("a plate").0
}

pub(super) fn tile_in(layout: &BarLayout, element: &PlacedElement) -> LogicalRect {
    tile_rect(element.visual, layout.dock_plate().expect("a plate").1)
}

/// The shown tile of the app `key`.
pub(super) fn tile_of(bar: &Bar, key: u64) -> LogicalRect {
    tile_in(bar.shown(), Bar::button_of(bar.shown(), key).expect("an app"))
}

pub(super) fn middle(rect: LogicalRect) -> f32 {
    (rect.left + rect.right) / 2.0
}

#[test]
fn what_the_pointer_is_on_stays_under_it_from_end_to_end_while_the_row_grows() {
    let device = RenderDevice::new().expect("a render device");
    for (apps, length) in COUNTS.into_iter().flat_map(|apps| [1366.0, 2560.0].map(|length| (apps, length))) {
        let mut bar = growing(&device, apps, length);
        let (rest, edge) = (bar.layout.clone(), plate(&bar));
        for step in 0..((edge.right - edge.left) * 2.0) as usize {
            let at = LogicalPoint { x: edge.left + step as f32 / 2.0, y: edge.top + 30.0 };
            for progress in [0.2, 0.7, 1.0] {
                bar.moved(at.x, at.y);
                bar.magnifier_stands_at(progress);
                bar.frame_at(Instant::now());
                assert_eq!(bar.hit_in(bar.shown(), at), bar.hit_in(&rest, at), "{apps} apps at {at:?}, {progress}");
            }
        }
    }
}

#[test]
fn a_grown_icon_is_as_large_as_it_gets_under_the_pointer_and_never_meets_the_next() {
    let device = RenderDevice::new().expect("a render device");
    for (apps, length) in [(0, 1920.0), (9, 1920.0), (60, 1366.0), (60, 2560.0)] {
        let first = growing(&device, apps, length);
        let across: Vec<f32> = first.layout.elements.iter().map(|element| middle(element.visual)).collect();
        for x in across {
            let bar = grown_at(&device, apps, length, x);
            let tiles: Vec<LogicalRect> = bar.shown().elements.iter().map(|element| tile_in(bar.shown(), element)).collect();
            let under = tiles.iter().find(|tile| tile.contains(LogicalPoint { x, y: tile.bottom - 1.0 })).expect("the icon under the pointer");
            let (row, most) = (Row::of(&bar.layout, length).expect("a row"), bar.layout.dock_plate().expect("a plate").1.icon());
            let most = most * (1.0 + row.most_growth(x));
            assert!(under.width() > most - 1.5 && under.width() <= most + 0.01, "{apps} apps at {x}: {}", under.width());
            assert_eq!(most > GROWN - 0.01, apps < 60, "{apps} apps at {x}: as large as they get but on a full row");
            assert!((under.bottom - (HEIGHT - 8.0 - 14.0)).abs() < 0.01 && under.top > 0.0, "on the same foot, inside the window");
            assert!(tiles.windows(2).all(|pair| pair[0].right < pair[1].left), "{apps} apps at {x}: apart");
            let (rest, shown) = (plate(&bar), bar.shown().dock_plate().expect("a plate").0);
            assert!(shown.left <= rest.left && shown.right >= rest.right && shown.top == rest.top, "the plate widens alone");
            assert!(shown.left > -0.01 && shown.right < length + 0.01, "{apps} apps at {x}: {shown:?} past the screen");
        }
    }
}

#[test]
fn the_pointer_comes_in_from_every_side_and_the_row_grows_from_there() {
    let device = RenderDevice::new().expect("a render device");
    for apps in COUNTS {
        let edge = plate(&growing(&device, apps, 1920.0));
        let inside = (edge.top + edge.bottom) / 2.0;
        let sides = [
            ("left", (edge.left - 1.0, inside), (edge.left + 1.0, inside)),
            ("right", (edge.right + 1.0, inside), (edge.right - 1.0, inside)),
            ("above", (middle(edge), edge.top - 1.0), (middle(edge), edge.top + 1.0)),
            ("the screen's edge", (middle(edge), HEIGHT), (middle(edge), HEIGHT - 1.0)),
        ];
        for (side, before, after) in sides {
            let mut bar = growing(&device, apps, 1920.0);
            bar.moved(before.0, before.1);
            if side != "the screen's edge" {
                assert!(!bar.magnify_runs(), "{side}: beside the plate nothing grows");
            }
            bar.moved(after.0, after.1);
            assert!(bar.magnify_runs(), "{apps} apps from {side}");
            let start = Instant::now();
            bar.frame_at(start);
            bar.frame_at(start + Duration::from_millis(70));
            assert!((bar.progress() - 0.5).abs() < 0.02, "{side}: half way in at {}", bar.progress());
            bar.frame_at(start + Duration::from_millis(141));
            assert!(bar.progress() == 1.0 && !bar.magnify_runs(), "{side}: grown, and still");
            bar.on_mouse(PointerEvent::Exited);
            assert!(bar.magnify_runs(), "{side}: and back");
        }
    }
}

#[test]
fn a_click_lands_on_the_icon_that_was_drawn_there_whatever_moved_since() {
    let device = RenderDevice::new().expect("a render device");
    let mut moved_since = 0;
    for apps in [1, 9, 60] {
        let edge = plate(&growing(&device, apps, 1920.0));
        for from in (edge.left as i32 + 6..edge.right as i32 - 6).step_by(23) {
            for by in [-40.0, 25.0, 90.0] {
                let mut bar = grown_at(&device, apps, 1920.0, from as f32);
                let at = LogicalPoint { x: (from as f32 + by).clamp(edge.left + 6.0, edge.right - 6.0), y: edge.top + 25.0 };
                let shown = bar.shown().elements.iter().find(|element| tile_in(bar.shown(), element).contains(at)).map(|element| element.path);
                // The pointer got there before a frame followed it.
                bar.moved(at.x, at.y);
                let press = bar.on_mouse(PointerEvent::Pressed { position: at });
                bar.frame_at(Instant::now());
                let release = bar.on_mouse(PointerEvent::Released { position: at });
                let Some(path) = shown else { continue };
                moved_since += u32::from(bar.hit_in(&bar.layout, at) != Some(path));
                let hit = bar.window_hit(path);
                assert_eq!(press.window_press, hit, "{apps} apps: from {from} by {by}");
                assert_eq!(release.window_click, hit, "{apps} apps: from {from} by {by}");
                assert_eq!(press.pressed_start_toggle, hit.is_none());
                assert_eq!(release.anchor.is_some(), hit.is_none(), "Start opens from its own button");
            }
        }
    }
    assert!(moved_since > 0, "some of them would have missed at rest");
}

#[test]
fn the_region_holds_every_drawn_icon_and_a_click_beside_the_icons_falls_through() {
    let device = RenderDevice::new().expect("a render device");
    let cases = STYLES.into_iter().flat_map(|style| SCALES.into_iter().flat_map(move |dpi| COUNTS.map(|apps| (style, dpi, apps))));
    for (style, dpi, apps) in cases {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let mut bar = dock_of(dock_spec(style), apps);
        let mut slots = bar.window_list.shown().slots.clone();
        for slot in &mut slots {
            slot.watched = slot.key.is_multiple_of(2);
            slot.hive_tab = slot.key.is_multiple_of(3).then(|| "sky".to_owned());
        }
        bar.set_window_list(view(slots, WindowButtons::Icons));
        bar.set_magnify(Magnify::On);
        painted_at(&device, &mut bar, (1920.0, dpi));
        for request in bar.wanted_window_icons(scale) {
            device.upload_image(request.key, &icon_pixels(request.pixels, request.key.is_multiple_of(2))).expect("an uploaded icon");
        }
        let edge = plate(&bar);
        for along in [0.02, 0.5, 0.81] {
            bar.moved(edge.left + edge.width() * along, edge.top + 30.0);
            bar.magnifier_stands_at(1.0);
            let pixels = painted_at(&device, &mut bar, (1920.0, dpi));
            let reach = bar.drawn_reach(Instant::now()).expect("a dock's reach");
            assert!(reach.len() > 1 || apps == 60, "an icon stands past the band, but on a full row");
            let drawn = reach.iter().map(|part| scale.snap_rect(*part));
            let parts: Vec<[i32; 4]> =
                drawn.map(|part| [part.left, part.top, part.right, part.bottom].map(|length| scale.logical_to_physical(length))).collect();
            let (width, band) = (scale.logical_to_physical(1920.0), scale.logical_to_physical(40.0));
            // Above the band everything as good as opaque is an icon; a shadow is not.
            for (index, _) in pixels.chunks_exact(4).enumerate().take((width * band) as usize).filter(|(_, pixel)| pixel[3] > 200) {
                let (x, y) = (index as i32 % width, index as i32 / width);
                let held = parts.iter().any(|[left, top, right, bottom]| x >= *left && x < *right && y >= *top && y < *bottom);
                assert!(held, "{style:?} {dpi} {apps} at {along}: {x} {y} shows outside the region");
            }
            let tiles: Vec<LogicalRect> = bar.shown().elements.iter().map(|element| tile_in(bar.shown(), element)).collect();
            for pair in tiles.windows(2) {
                let gap = LogicalPoint { x: (pair[0].right + pair[1].left) / 2.0, y: 39.0 };
                assert!(!reach.iter().any(|part| part.contains(gap)), "{style:?} {dpi} {apps}: {gap:?} is between two icons");
                assert_eq!(bar.hit_test(gap), None);
            }
            for tile in tiles.iter().filter(|tile| tile.top < 39.0 && tile.left >= 0.0 && tile.right <= 1920.0) {
                let (over, on) = (LogicalPoint { x: middle(*tile), y: tile.top - 8.0 }, LogicalPoint { x: middle(*tile), y: tile.top + 1.0 });
                assert!(!reach.iter().any(|part| part.contains(over)) && bar.hit_test(over).is_none());
                assert!(reach.iter().any(|part| part.contains(on)) && bar.hit_test(on).is_some(), "an icon answers up to its top");
            }
        }
    }
}
