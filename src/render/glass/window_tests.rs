//! Glass on real windows, read back from the screen. The tests here open
//! windows, so they are run by hand, one at a time, on a main screen at 100%
//! with nothing over its middle. The test program runs alone, without cargo or
//! the sources beside it:
//!
//! `hexway-<hash>.exe render::glass::window_tests --ignored --nocapture --test-threads=1`

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::GlassStudio;
use super::test_stage::{STRIPE, TestWindow, area, contrast, passes, pump};
use crate::platform::{ComApartment, ScreenRectangle, enable_per_monitor_dpi_awareness};
use crate::render::{
    Easing, Error, GlassBlur, GlassCorners, GlassMotion, GlassPlate, LogicalPoint, LogicalRect, MotionScale, Presence,
    RenderDevice, SurfaceOpacity, Timing,
};

const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };
/// The stripes' window, and the glass's own over all of it.
const SIDE: (i32, i32) = (800, 400);
/// The left and right edge of each plate.
const REST: &[(i32, i32)] = &[(250, 550)];
const GROWN: &[(i32, i32)] = &[(200, 600)];
const ISLANDS: &[(i32, i32)] = &[(60, 220), (280, 440), (520, 740)];
const TOP: i32 = 150;
const BOTTOM: i32 = 250;
const RADIUS: f32 = 20.0;
/// What a corner of that radius leaves out of its first rows.
const CORNER: i32 = STRIPE + STRIPE / 2;
const SETTLE: Duration = Duration::from_millis(600);

fn plate((left, right): (i32, i32), corners: GlassCorners) -> GlassPlate {
    let bounds = LogicalRect { left: left as f32, top: TOP as f32, right: right as f32, bottom: BOTTOM as f32 };
    GlassPlate { bounds, corners, bite: None }
}

fn round(columns: &[(i32, i32)]) -> Vec<GlassPlate> {
    columns.iter().map(|columns| plate(*columns, GlassCorners::rounded(RADIUS))).collect()
}

/// Assert that the plate between `left` and `right` blurs what is behind it,
/// up to its rounded edge, and that nothing beside it is touched.
fn assert_plate(stage: ScreenRectangle, (left, right): (i32, i32), when: &str) {
    let middle = (TOP + BOTTOM) / 2;
    let centre = (left + right) / 2 - 16;
    for left in [left + 4, centre, right - 36] {
        let inside = contrast(stage, left, middle, 32);
        assert!(inside < 60, "{when}: {inside} at {left}, inside the plate");
    }
    for (left, top) in [(left - 36, middle), (right + 4, middle), (centre, TOP - 4), (centre, BOTTOM + 4)] {
        let outside = contrast(stage, left, top, 32);
        assert!(outside > 230, "{when}: {outside} at {left}, {top}, beside the plate");
    }
    for (left, top) in [(left, TOP + 1), (right - CORNER, TOP + 1), (left, BOTTOM - 2), (right - CORNER, BOTTOM - 2)] {
        let corner = contrast(stage, left, top, CORNER);
        assert!(corner > 230, "{when}: {corner} at {left}, {top}, where the rounding leaves the plate out");
    }
}

fn assert_glass(stage: ScreenRectangle, plates: &[(i32, i32)], when: &str) {
    pump(SETTLE);
    plates.iter().for_each(|columns| assert_plate(stage, *columns, when));
}

fn assert_clear(stage: ScreenRectangle, plates: &[(i32, i32)], when: &str) {
    pump(SETTLE);
    for (left, right) in plates {
        let inside = contrast(stage, (left + right) / 2 - 16, (TOP + BOTTOM) / 2, 32);
        assert!(inside > 230, "{when}: {inside} where no glass is");
    }
}

type Case = fn(&GlassStudio);

/// The stripes, and a window over them for the glass. Field order is drop
/// order.
struct Scene {
    window: TestWindow,
    _stripes: TestWindow,
    device: RenderDevice,
    stage: ScreenRectangle,
    studio: GlassStudio,
}

impl Scene {
    fn new(studio: &GlassStudio) -> Scene {
        let device = RenderDevice::new().expect("a render device");
        let stage = area(SIDE.0, SIDE.1);
        let mut stripes = TestWindow::over(&device, stage, SurfaceOpacity::Opaque);
        stripes.draw_stripes(&device, None);
        let mut window = TestWindow::over(&device, stage, SurfaceOpacity::Translucent);
        window.draw(&device, |_| {});
        Scene { window, _stripes: stripes, device, stage, studio: studio.clone() }
    }

    fn try_plates(&mut self, plates: &[GlassPlate]) -> Result<(), Error> {
        self.window.surface.set_glass(&self.studio, plates, BLUR)?;
        self.window.draw(&self.device, |_| {});
        Ok(())
    }

    fn show(&mut self, columns: &[(i32, i32)]) {
        self.try_plates(&round(columns)).expect("glass");
    }

    fn present(&mut self, presence: Presence) {
        self.window.surface.set_presence(presence, MotionScale::Full).expect("a presence");
        self.window.surface.commit().expect("a commit");
    }
}

fn growth_and_a_slide(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    assert_clear(scene.stage, REST, "a window without glass");
    scene.show(REST);
    assert_glass(scene.stage, REST, "first given");
    for step in 0..=50 {
        scene.show(&[(REST[0].0 - step, REST[0].1 + step)]);
        pump(Duration::from_millis(5));
    }
    assert_glass(scene.stage, GROWN, "grown");
    let timing = Timing::new(200, Easing::Accelerate);
    scene.present(Presence::LeaveTo { offset: LogicalPoint { x: 0.0, y: -32.0 }, timing });
    while scene.window.surface.step_presence(Instant::now()).expect("a step") == GlassMotion::Moving {
        pump(Duration::from_millis(5));
    }
    assert_clear(scene.stage, GROWN, "gone with its window's presence");
    scene.present(Presence::Rest(1.0));
    assert_glass(scene.stage, GROWN, "back again");
}

fn each_corner_alone(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    let (left, right) = REST[0];
    let places = [(left, TOP + 1), (right - CORNER, TOP + 1), (right - CORNER, BOTTOM - 2), (left, BOTTOM - 2)];
    let square = GlassCorners::SQUARE;
    let alone = [
        GlassCorners { top_left: RADIUS, ..square },
        GlassCorners { top_right: RADIUS, ..square },
        GlassCorners { bottom_right: RADIUS, ..square },
        GlassCorners { bottom_left: RADIUS, ..square },
    ];
    for (rounded, corners) in alone.into_iter().enumerate() {
        scene.try_plates(&[plate(REST[0], corners)]).expect("glass");
        pump(SETTLE);
        for (index, (left, top)) in places.into_iter().enumerate() {
            let seen = contrast(scene.stage, left, top, CORNER);
            assert_eq!(seen > 230, index == rounded, "{corners:?}: {seen} at corner {index}");
        }
    }
}

fn a_bite(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    let whole = plate(REST[0], GlassCorners::rounded(RADIUS));
    let middle = (REST[0].0 + REST[0].1) / 2;
    let circle = |radius: i32| {
        let [left, top, right, bottom] = [middle - radius, TOP - radius, middle + radius, TOP + radius].map(|edge| edge as f32);
        LogicalRect { left, top, right, bottom }
    };
    for bite in [Some(circle(32)), None, Some(circle(40)), None] {
        scene.try_plates(&[GlassPlate { bite, ..whole }]).expect("glass");
        pump(SETTLE);
        let inside = contrast(scene.stage, middle - 16, TOP + 8, 32);
        assert_eq!(inside > 230, bite.is_some(), "{inside} in {bite:?}");
        for (left, top) in [(middle - 80, TOP + 8), (middle + 48, TOP + 8), (middle - 16, TOP + 44)] {
            let beside = contrast(scene.stage, left, top, 32);
            assert!(beside < 60, "{beside} at {left}, {top}, beside {bite:?}");
        }
    }
}

fn a_new_render_device(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    scene.show(REST);
    assert_glass(scene.stage, REST, "before the loss");
    for round in 0..50 {
        let next = RenderDevice::new().expect("another render device");
        scene.window.surface.rebind(&next).expect("moved to it");
        if round == 0 {
            assert_clear(scene.stage, REST, "moved and not drawn yet: no glass alone");
        }
        scene.window.draw(&next, |_| {});
        scene.device = next;
    }
    assert!(scene.window.surface.has_glass() && !scene.studio.has_failed());
    assert_glass(scene.stage, REST, "after 50 lost devices in one handler");
    scene.show(GROWN);
    assert_glass(scene.stage, GROWN, "and still placed");
}

fn two_windows(studio: &GlassStudio) {
    let mut first = Scene::new(studio);
    let mut second = TestWindow::over(&first.device, first.stage, SurfaceOpacity::Translucent);
    let (left, right) = (&ISLANDS[..1], &ISLANDS[2..]);
    first.show(left);
    second.surface.set_glass(studio, &round(right), BLUR).expect("glass");
    second.draw(&first.device, |_| {});
    assert_glass(first.stage, left, "the first of two");
    assert_glass(first.stage, right, "the second of two");
    first.window.surface.clear_glass().expect("taken away");
    first.window.surface.commit().expect("a commit");
    assert_clear(first.stage, left, "the first, taken away");
    assert_glass(first.stage, right, "the second, alone");
}

fn given_back_in_one_handler(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    scene.show(REST);
    assert_glass(scene.stage, REST, "first given");
    for _ in 0..20 {
        scene.window.surface.clear_glass().expect("taken away");
        scene.show(GROWN);
    }
    assert_glass(scene.stage, GROWN, "given back 20 times in one handler");
    scene.window.surface.clear_glass().expect("taken away");
    scene.window.surface.commit().expect("a commit");
    assert_clear(scene.stage, GROWN, "taken away for good");
}

fn several_plates(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    scene.show(ISLANDS);
    assert_glass(scene.stage, ISLANDS, "three plates");
    scene.show(&ISLANDS[..1]);
    assert_glass(scene.stage, &ISLANDS[..1], "one left");
    assert_clear(scene.stage, &ISLANDS[1..], "two gone");
    scene.show(ISLANDS);
    assert_glass(scene.stage, ISLANDS, "all back");
}

fn a_compositor_lost(studio: &GlassStudio) {
    let mut scene = Scene::new(studio);
    scene.show(REST);
    assert_glass(scene.stage, REST, "before the loss");
    studio.lose(&Error::GlassFailed(0));
    assert!(!scene.window.surface.has_glass() && scene.try_plates(&round(REST)).is_err());
    assert_clear(scene.stage, REST, "lost");
    assert!(studio.try_again(), "another compositor starts");
    scene.show(REST);
    assert_glass(scene.stage, REST, "from another compositor");
    studio.clear();
    pump(SETTLE);
    studio.let_go();
    scene.show(GROWN);
    assert_glass(scene.stage, GROWN, "after the compositor was let go");
}

#[test]
#[ignore = "opens windows and reads the screen; run by hand"]
fn every_case_of_glass_on_real_windows() {
    let _ = enable_per_monitor_dpi_awareness();
    let _apartment = ComApartment::enter_single_threaded();
    let studio = GlassStudio::default();
    let cases: [(&str, Case); 8] = [
        ("one plate grows, slides away and comes back", growth_and_a_slide),
        ("each corner is rounded alone", each_corner_alone),
        ("a circle is taken out of the top edge", a_bite),
        ("the render device is replaced 50 times", a_new_render_device),
        ("two windows, one losing its glass", two_windows),
        ("the last glass is cleared and given back in one handler", given_back_in_one_handler),
        ("several plates on one window", several_plates),
        ("the compositor is lost, and let go", a_compositor_lost),
    ];
    let mut failed = 0;
    for (name, case) in cases {
        failed += u32::from(!passes(name, || case(&studio)));
        studio.clear();
        pump(SETTLE);
        studio.let_go();
        pump(SETTLE);
    }
    println!("{}  {failed} of {} cases failed", if failed == 0 { "PASS" } else { "FAIL" }, cases.len());
    assert_eq!(failed, 0);
}
