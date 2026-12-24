//! The dock's growth at its limits: a row with no room to its sides, a dock
//! left without an icon, the pointer between two icons or gone half way, a
//! release, and frames slower than the pointer.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnify::GROWN;
use super::magnifier_tests::{dock_of, grown_at, growing, middle, painted_at, plate, tile_in, tile_of};
use crate::config::{BarLineup, BarModule, BarModules, BarStyle, WindowButtons};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::window_list_pointer_tests::view;
use crate::ui::bar::{Bar, BarSpec, PointerPlace, WindowButtonHit};

fn tiles(bar: &Bar) -> Vec<LogicalRect> {
    bar.shown().elements.iter().map(|element| tile_in(bar.shown(), element)).collect()
}

/// A bar grown over an icon, and a point above the plate between that icon and
/// the next.
fn beside_an_icon(device: &RenderDevice) -> (Bar, LogicalPoint) {
    let x = middle(tile_of(&growing(device, 9, 1920.0), 5));
    let bar = grown_at(device, 9, 1920.0, x);
    let (one, next) = (tile_of(&bar, 5), tile_of(&bar, 6));
    (bar, LogicalPoint { x: (one.right + next.left) / 2.0, y: 38.0 })
}

fn off_window(at: LogicalPoint) -> Option<PointerPlace> {
    Some(PointerPlace { at, on_bar: false, icon_shows: true })
}

#[test]
fn a_full_row_grows_what_its_room_allows_and_every_icon_stays_on_the_screen() {
    let device = RenderDevice::new().expect("a render device");
    for length in [1366.0, 1920.0, 2560.0] {
        let mut bar = growing(&device, 60, length);
        let (rest, step) = (plate(&bar), bar.layout.dock_plate().expect("a plate").1);
        let (mut least, mut most) = (f32::MAX, 0.0_f32);
        for x in (rest.left as i32 + 1..rest.right as i32).step_by(5) {
            bar.moved(x as f32, rest.top + 30.0);
            bar.magnifier_stands_at(1.0);
            bar.frame_at(Instant::now());
            let tiles = tiles(&bar);
            assert!(tiles[0].left >= 0.0 && tiles[tiles.len() - 1].right <= length, "{length} at {x}");
            let largest = tiles.iter().map(|tile| tile.width()).fold(0.0, f32::max);
            assert!(largest >= step.icon(), "{length} at {x}: never smaller than at rest");
            (least, most) = (least.min(largest), most.max(largest));
            // A hovered icon that barely grows keeps the plate behind it.
            let hovered = bar.layout.elements.iter().find(|element| Some(element.path) == bar.interaction.hovered);
            if let Some(element) = hovered {
                assert_eq!(bar.state_for(element).hovered, !bar.growth_shows(), "{length} at {x}");
                assert!(bar.growth_shows() || largest < step.icon() * 1.25 + 0.01, "{length} at {x}: {largest}");
            }
        }
        assert!(least > step.icon() * 1.15 && most < GROWN, "{length}: less than whole, and worth it all along: {least} to {most}");
    }
}

#[test]
fn a_dock_whose_last_icon_goes_from_under_the_pointer_asks_for_nothing_more() {
    let device = RenderDevice::new().expect("a render device");
    // Start in the corner: the dock holds the apps alone.
    let modules: Vec<BarModule> = BarModule::ALL.into_iter().filter(|module| *module != BarModule::StartButton).collect();
    let look = BarSpec { lineup: BarLineup::home(BarModules::of(&modules)), ..dock_spec(BarStyle::Premium) };
    let mut bar = dock_of(look, 1);
    bar.set_magnify(Magnify::On);
    painted_at(&device, &mut bar, (1920.0, 96));
    assert_eq!(bar.layout.elements.len(), 1, "the one app");
    let x = middle(plate(&bar));
    bar.moved(x, plate(&bar).top + 30.0);
    bar.magnifier_stands_at(1.0);
    painted_at(&device, &mut bar, (1920.0, 96));
    assert!(bar.magnifier.is_grown());
    bar.set_window_list(view(Vec::new(), WindowButtons::Icons));
    painted_at(&device, &mut bar, (1920.0, 96));
    painted_at(&device, &mut bar, (1920.0, 96));
    assert!(bar.layout.dock_plate().is_none());
    assert!(!bar.magnify_runs() && !bar.magnify_lags() && bar.magnify_wait().is_none(), "no frame and no timer");
    bar.moved(x, 90.0);
    assert_eq!(bar.magnify_wait(), None, "nor under a pointer that moves there");
}

#[test]
fn between_two_risen_icons_the_row_stays_and_the_click_goes_behind() {
    let device = RenderDevice::new().expect("a render device");
    let cut = |bar: &Bar, at: LogicalPoint| !bar.drawn_reach(Instant::now()).expect("a reach").iter().any(|part| part.contains(at));
    // Off the icon the row grew over, and right between two cells of the row,
    // where the pointer is between two icons however it stands.
    let boundary = growing(&device, 9, 1920.0).layout.elements[5].visual.right;
    let middle_of_two = LogicalPoint { x: boundary, y: 38.0 };
    let cases = [beside_an_icon(&device), (grown_at(&device, 9, 1920.0, boundary), middle_of_two)];
    for (mut bar, gap) in cases {
        assert!(cut(&bar, gap), "the window is cut away there");
        assert_eq!(bar.hit_test(gap), None);
        // So the bar is told the pointer left.
        bar.on_leave(off_window(gap), false);
        assert_eq!(bar.interaction.hovered, None);
        let start = Instant::now();
        for look in 0..30 {
            bar.frame_at(start + Duration::from_millis(40 * look));
            assert_eq!(bar.progress(), 1.0, "look {look}: no dip");
            // Looked up while it is between two, and no frame drawn; no longer
            // once an icon is drawn under it.
            let looks = (look == 0 || cut(&bar, gap)).then_some(Duration::from_millis(40));
            assert_eq!(bar.magnify_wait(), looks, "look {look}");
            bar.look_between(Some(PointerPlace { at: gap, on_bar: !cut(&bar, gap), icon_shows: true }));
        }
        assert_eq!(cut(&bar, gap), bar.hit_test(gap).is_none(), "a click reaches the icon drawn there, or what is behind");
        assert!(gap.x != boundary || cut(&bar, gap));
        // Onto the next icon: the bar hears of it, and stops looking.
        let next = tile_of(&bar, 6);
        bar.moved(middle(next), next.top + 4.0);
        bar.frame_at(start + Duration::from_millis(1300));
        assert_eq!((bar.progress(), bar.magnify_wait()), (1.0, None));
    }
}

#[test]
fn from_between_two_icons_the_row_goes_back_once_the_pointer_is_gone_or_a_menu_is_up() {
    let device = RenderDevice::new().expect("a render device");
    let gone = |bar: &mut Bar, why: &str| {
        assert!(bar.magnify_runs(), "{why}: it goes back");
        let start = Instant::now();
        bar.frame_at(start);
        bar.frame_at(start + Duration::from_millis(150));
        assert!(!bar.magnifier.is_grown() && bar.magnify_wait().is_none(), "{why}: at rest, with no timer");
    };
    let (_, gap) = beside_an_icon(&device);
    for (why, now) in [
        ("above every icon", off_window(LogicalPoint { y: 10.0, ..gap })),
        ("past the row", off_window(LogicalPoint { x: 100.0, ..gap })),
        ("on an icon another window covers", off_window(LogicalPoint { y: 60.0, ..gap })),
        ("on a screen below", off_window(LogicalPoint { y: 400.0, ..gap })),
        ("just under the window", off_window(LogicalPoint { y: 128.0, ..gap })),
        ("under a window that covers the row", Some(PointerPlace { at: gap, on_bar: false, icon_shows: false })),
        ("nowhere known", None),
    ] {
        let mut bar = beside_an_icon(&device).0;
        bar.on_leave(off_window(gap), false);
        bar.frame_at(Instant::now());
        bar.look_between(now);
        gone(&mut bar, why);
        let mut bar = beside_an_icon(&device).0;
        bar.on_leave(now, false);
        gone(&mut bar, why);
    }
    let bar = beside_an_icon(&device).0;
    let icon = bar.icon_beside(gap).expect("an icon");
    assert!(bar.hit_test(icon).is_some() && (icon.x - gap.x).abs() < 50.0, "what is asked of is the icon next to it");
    let mut bar = beside_an_icon(&device).0;
    bar.on_leave(off_window(gap), false);
    bar.set_magnify(Magnify::Held);
    bar.look_between(off_window(gap));
    gone(&mut bar, "a menu");
}

#[test]
fn after_a_release_over_the_row_it_stays_grown_and_off_it_goes_back() {
    let device = RenderDevice::new().expect("a render device");
    let x = middle(tile_of(&growing(&device, 9, 1920.0), 5));
    let at = LogicalPoint { x, y: 90.0 };
    let on_bar = |at| Some(PointerPlace { at, on_bar: true, icon_shows: true });
    for other in [false, true] {
        let mut bar = grown_at(&device, 9, 1920.0, x);
        if other {
            assert_eq!(bar.on_other_button(at, true), Some(WindowButtonHit::Slot(5)));
            assert_eq!(bar.on_other_button(at, false), Some(WindowButtonHit::Slot(5)));
        } else {
            bar.on_mouse(PointerEvent::Pressed { position: at });
            assert_eq!(bar.on_mouse(PointerEvent::Released { position: at }).window_click, Some(WindowButtonHit::Slot(5)));
        }
        bar.on_leave(on_bar(at), true);
        bar.frame_at(Instant::now());
        bar.frame_at(Instant::now() + Duration::from_millis(500));
        assert_eq!((bar.progress(), bar.magnify_wait()), (1.0, None), "grown, and still");
        // The leave itself comes later, and is one.
        bar.on_leave(off_window(LogicalPoint { x: 20.0, y: 20.0 }), false);
        assert!(bar.magnify_runs());
    }
    // The capture taken in the middle of a press is no release.
    let mut bar = grown_at(&device, 9, 1920.0, x);
    bar.on_mouse(PointerEvent::Pressed { position: at });
    bar.on_leave(on_bar(at), true);
    assert!(bar.magnify_runs(), "it goes back");
}

#[test]
fn frames_leave_room_behind_them_however_long_they_take_and_the_easing_ends_its_own_timer() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = growing(&device, 9, 1920.0);
    let start = Instant::now();
    let after = |milliseconds: u64| start + Duration::from_millis(milliseconds);
    assert!(bar.magnify_due(start) && bar.magnify_wait().is_none(), "at rest");
    for (took, next) in [(1, 6), (30, 30)] {
        bar.magnify_framed(start, after(took));
        assert!(!bar.magnify_due(after(took)), "a frame of {took} ms is not followed by the next at once");
        assert!(!bar.magnify_due(after(took + next - 1)) && bar.magnify_due(after(took + next)), "{took} ms");
    }
    bar.moved(middle(plate(&bar)), 90.0);
    let mut frames = 0;
    while let Some(wait) = bar.magnify_wait() {
        assert_eq!(wait, Duration::from_millis(10));
        bar.frame_at(after(frames * 10));
        frames += 1;
        assert!(frames <= 16, "over with the easing");
    }
    assert_eq!((bar.progress(), frames), (1.0, 15));
}

#[test]
fn leaving_half_way_goes_back_from_there_and_ends_as_it_began() {
    let device = RenderDevice::new().expect("a render device");
    let mut bar = growing(&device, 9, 1920.0);
    let (rest, reach) = (painted_at(&device, &mut bar, (1920.0, 96)), bar.drawn_reach(Instant::now()));
    let edge = plate(&bar);
    bar.moved(middle(edge), edge.top + 20.0);
    // All over by now, so what is painted last is what the easing ends on.
    let start = Instant::now().checked_sub(Duration::from_secs(1)).expect("an hour up");
    bar.frame_at(start);
    bar.frame_at(start + Duration::from_millis(60));
    let (reached, wide) = (bar.progress(), bar.drawn_reach(start));
    assert!(reached > 0.3 && reached < 0.6, "{reached}");
    assert!(wide != reach && bar.magnifier.is_grown(), "the region follows the row");
    bar.on_mouse(PointerEvent::Exited);
    let mut last = reached;
    for after in (60..=100).step_by(10) {
        bar.frame_at(start + Duration::from_millis(after));
        assert!(bar.progress() <= last && bar.progress() > 0.0, "no jump: {} after {last}", bar.progress());
        last = bar.progress();
    }
    // Back in before it was over: it turns round where it is.
    bar.moved(middle(edge), edge.top + 20.0);
    bar.frame_at(start + Duration::from_millis(101));
    assert!((bar.progress() - last).abs() < 0.05, "{} after {last}", bar.progress());
    bar.on_mouse(PointerEvent::Exited);
    bar.frame_at(start + Duration::from_millis(102));
    bar.frame_at(start + Duration::from_millis(300));
    assert!(!bar.magnify_runs() && !bar.magnify_lags() && !bar.magnifier.is_grown(), "nothing is left to draw");
    assert_eq!(bar.drawn_reach(Instant::now()), reach, "the region is the plate's again");
    assert_eq!(painted_at(&device, &mut bar, (1920.0, 96)), rest, "and the dock what it was");
}
