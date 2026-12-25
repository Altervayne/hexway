//! A dock on glass on a real window, measured on the screen while it moves:
//! its plate grows and shrinks, the window slides out and back, and it goes
//! from opaque to glass and back again. The tint is the content's and the
//! blur is the glass's, so each frame grabbed says whether the two were
//! composed together: how far the blur's edge is from the plate's own. Run
//! by hand as `window_tests` is:
//!
//! `hexway-<hash>.exe render::glass::bar_window_tests --ignored --nocapture --test-threads=1`

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::GlassStudio;
use super::test_stage::{STRIPE, TestWindow, area, contrast, greens, passes, pump, pump_waiting};
use crate::platform::{ComApartment, ScreenRectangle, enable_per_monitor_dpi_awareness, flush_composition};
use crate::render::{
    Color, Easing, Fill, GlassBlur, GlassCorners, GlassMotion, GlassPlate, LogicalPoint, LogicalRect, MotionScale, Presence,
    RenderContext, RenderDevice, Shape, SurfaceOpacity, Timing,
};

const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };
const SIDE: (i32, i32) = (1000, 300);
/// The plate's row, and its half length at rest and grown.
const TOP: i32 = 120;
const BOTTOM: i32 = 191;
const RADIUS: f32 = 21.0;
const SMALL: f32 = 160.0;
const LARGE: f32 = 300.0;
const GROWS: Duration = Duration::from_millis(150);
const SETTLE: Duration = Duration::from_millis(600);
const TINT: Color = Color { red: 0.5, green: 0.5, blue: 0.5, alpha: 0.5 };
/// The upright line at the plate's left edge: no stripe has its green.
const MARK: Color = Color { red: 0.0, green: 0.5, blue: 0.0, alpha: 1.0 };
const EDGE_WIDTH: f32 = 4.0;
/// The furthest the blur may be from its plate, in pixels, and how many of a
/// hundred frames may miss it: a busy machine drops one now and then.
const APART: i32 = 2;
const MISSED: usize = 5;

/// The stripes and the dock's window over them. Field order is drop order.
struct Dock {
    window: TestWindow,
    _stripes: TestWindow,
    device: RenderDevice,
    stage: ScreenRectangle,
    studio: GlassStudio,
    half: f32,
}

fn plate(half: f32) -> LogicalRect {
    let middle = SIDE.0 as f32 / 2.0;
    LogicalRect { left: (middle - half).round(), top: TOP as f32, right: (middle + half).round(), bottom: BOTTOM as f32 }
}

fn paint(context: &mut RenderContext<'_>, half: f32, tint: Color) {
    let bounds = plate(half);
    context.fill_shape(&Shape::RoundedRect { bounds, radius: RADIUS }, Fill::Solid(tint)).expect("the tint");
    let mark = LogicalRect { right: bounds.left + EDGE_WIDTH, top: bounds.top + 25.0, bottom: bounds.bottom - 25.0, ..bounds };
    context.fill_rect(mark, MARK).expect("the mark");
}

impl Dock {
    fn new(studio: &GlassStudio) -> Dock {
        let device = RenderDevice::new().expect("a render device");
        let stage = area(SIDE.0, SIDE.1);
        let mut stripes = TestWindow::over(&device, stage, SurfaceOpacity::Opaque);
        stripes.draw_stripes(&device, None);
        let window = TestWindow::over(&device, stage, SurfaceOpacity::Translucent);
        Dock { window, _stripes: stripes, device, stage, studio: studio.clone(), half: SMALL }
    }

    /// Draw one frame, then its glass, as a bar does.
    fn draw(&mut self, tint: Color) {
        let half = self.half;
        self.window.draw(&self.device, |context| paint(context, half, tint));
        self.place();
    }

    fn place(&mut self) {
        let plates = [GlassPlate { bounds: plate(self.half), corners: GlassCorners::rounded(RADIUS), bite: None }];
        self.window.surface.set_glass(&self.studio, &plates, BLUR).expect("glass");
    }

    fn present(&mut self, presence: Presence) {
        self.window.surface.set_presence(presence, MotionScale::Full).expect("a presence");
        self.window.surface.commit().expect("a commit");
    }

    /// How far the blur's left edge is from the plate's in what the screen
    /// shows now; `None` with no plate on it.
    fn apart(&self) -> Option<i32> {
        let row = greens(self.stage, (0, (TOP + BOTTOM) / 2), (SIDE.0, 1));
        let mark = row.windows(EDGE_WIDTH as usize).position(|run| run.iter().all(|green| (120..=136).contains(green)))?;
        let sharp = |at: usize| row[at].abs_diff(row[at + 1]) >= 90;
        // Sharp stripes inside the plate: the blur is late. The last sharp
        // edge before it further off than a stripe: the blur is early.
        let inside = (mark + EDGE_WIDTH as usize + 1..mark + 60).filter(|at| sharp(*at)).max().map_or(0, |at| at - mark);
        let before = (0..mark.saturating_sub(1)).rev().find(|at| sharp(*at)).map_or(0, |at| mark - at);
        let early = (before as i32 - STRIPE - 1).max(0);
        Some((inside as i32).max(early))
    }

    /// Step `frame` once per composed frame until it says it is over, and
    /// look at the screen after each.
    fn watch(&mut self, what: &str, mut frame: impl FnMut(&mut Dock) -> bool) {
        let mut seen: Vec<i32> = Vec::new();
        for _ in 0..600 {
            flush_composition();
            let more = frame(self);
            pump_waiting();
            flush_composition();
            seen.extend(self.apart());
            if !more {
                break;
            }
        }
        let missed = seen.iter().filter(|apart| **apart > APART).count();
        let most = seen.iter().max().copied().unwrap_or_default();
        println!("      {what}: {} frames seen, {missed} with the blur apart from its plate, {most} pixels at most", seen.len());
        assert!(seen.len() >= 4, "{what}: too few frames were seen to say");
        assert!(missed * 100 <= seen.len() * MISSED, "{what}: {missed} of {} frames apart, {most} pixels at most", seen.len());
    }
}

fn growth_and_shrinking(studio: &GlassStudio) {
    let mut dock = Dock::new(studio);
    dock.draw(TINT);
    pump(SETTLE);
    assert_eq!(dock.apart(), Some(0), "at rest the blur ends where the plate does");
    let runs = [(SMALL, LARGE), (LARGE, SMALL)].into_iter().cycle().take(12);
    let mut starts: Vec<(f32, f32)> = runs.collect();
    let mut run = starts.remove(0);
    let mut begun = Instant::now();
    dock.watch("growing and shrinking", |dock| {
        let gone = (begun.elapsed().as_secs_f32() / GROWS.as_secs_f32()).min(1.0);
        dock.half = run.0 + (run.1 - run.0) * Easing::Decelerate.progress(gone);
        dock.draw(TINT);
        if gone >= 1.0 && !starts.is_empty() {
            (run, begun) = (starts.remove(0), Instant::now());
            return true;
        }
        gone < 1.0
    });
    pump(SETTLE);
    assert_eq!(dock.apart(), Some(0), "and at rest again");
}

fn slides(studio: &GlassStudio) {
    let mut dock = Dock::new(studio);
    dock.half = LARGE;
    dock.draw(TINT);
    pump(SETTLE);
    let away = LogicalPoint { x: 0.0, y: 90.0 };
    for round in 0..4 {
        dock.present(Presence::LeaveTo { offset: away, timing: Timing::new(200, Easing::Accelerate) });
        while dock.step() {}
        pump(SETTLE);
        let gone = contrast(dock.stage, SIDE.0 / 2, (TOP + BOTTOM) / 2, 32);
        assert!(gone > 230, "round {round}: {gone}, something is left of a dock that slid away");
        dock.present(Presence::ShowFrom { offset: away, timing: Timing::new(150, Easing::Decelerate) });
        while dock.step() {}
        pump(SETTLE);
        assert_eq!(dock.apart(), Some(0), "round {round}: back where it was");
    }
}

impl Dock {
    /// One composed frame of a slide. Returns whether more is to come.
    fn step(&mut self) -> bool {
        flush_composition();
        let motion = self.window.surface.step_presence(Instant::now()).expect("a step");
        pump_waiting();
        motion == GlassMotion::Moving
    }
}

/// Opaque to glass and back, thirty times: what shows between is the opaque
/// plate or the glass, both mid grey, never the bare stripes, never black. The
/// surface changes its opacity each time, as a docked bar's does.
fn opaque_to_glass_and_back(studio: &GlassStudio) {
    let mut dock = Dock::new(studio);
    let opaque = Color { alpha: 1.0, ..TINT };
    let cover = |dock: &mut Dock| {
        dock.window.surface.set_opacity(SurfaceOpacity::Opaque).expect("an opaque surface");
        dock.window.draw(&dock.device, |context| paint(context, SMALL, opaque));
    };
    cover(&mut dock);
    pump(SETTLE);
    let (mut worst, mut frames, mut darkest, mut lightest) = (0, 0, u32::MAX, 0);
    for _ in 0..30 {
        let mut look = |dock: &Dock| {
            flush_composition();
            worst = worst.max(contrast(dock.stage, SIDE.0 / 2, (TOP + BOTTOM) / 2, 32));
            let row = greens(dock.stage, (SIDE.0 / 2 - 32, (TOP + BOTTOM) / 2), (64, 1));
            let level = row.iter().map(|green| u32::from(*green)).sum::<u32>() / row.len() as u32;
            (darkest, lightest) = (darkest.min(level), lightest.max(level));
            frames += 1;
        };
        dock.place();
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(34) {
            pump_waiting();
            look(&dock);
        }
        dock.window.surface.set_opacity(SurfaceOpacity::Translucent).expect("a translucent surface");
        dock.draw(TINT);
        for _ in 0..4 {
            pump_waiting();
            look(&dock);
        }
        cover(&mut dock);
        dock.window.surface.clear_glass().expect("taken away");
        dock.window.surface.commit().expect("a commit");
        for _ in 0..4 {
            pump_waiting();
            look(&dock);
        }
    }
    println!("      opaque to glass and back: {frames} frames seen, contrast behind the plate {worst} at most, level {darkest} to {lightest}");
    assert!(worst < 60, "the stripes showed through the plate, contrast {worst}");
    assert!(darkest > 80 && lightest < 180, "a frame was neither the plate nor the glass, level {darkest} to {lightest}");
}

type Case = fn(&GlassStudio);

#[test]
#[ignore = "opens windows and reads the screen; run by hand"]
fn every_case_of_a_dock_on_glass_on_a_real_window() {
    let _ = enable_per_monitor_dpi_awareness();
    let _apartment = ComApartment::enter_single_threaded();
    let studio = GlassStudio::default();
    let cases: [(&str, Case); 3] = [
        ("a dock's plate grows and shrinks, its glass with it", growth_and_shrinking),
        ("a dock slides away and back, nothing left behind", slides),
        ("a dock goes from opaque to glass and back without a flash", opaque_to_glass_and_back),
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
