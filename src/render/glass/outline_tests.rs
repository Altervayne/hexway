//! Whether one window's blur can be cut to a single outline that is not a
//! rounded rectangle and changes on each frame: a bar with a drawer hanging
//! from it, its shoulders hollow. A trial, on a compositor of its own. It
//! opens windows and is run by hand as `window_tests` are.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionEffectSourceParameter, CompositionPath, CompositionPathGeometry, Compositor,
};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1Geometry};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Impl};
use windows::core::{Interface, Ref, Result, h, implement};
use windows_numerics::Vector2;

// -- Crate Imports --
use super::effect::blurred;
use super::plate::GlassBlur;
use super::test_stage::{TestWindow, area, contrast, greens, passes, pump, pump_waiting};
use crate::platform::{ComApartment, ScreenRectangle, ThreadQueue, WindowHandle, enable_per_monitor_dpi_awareness, flush_composition};
use crate::render::canvas_path::OwnedPath;
use crate::render::{LogicalPoint, RenderDevice, SurfaceOpacity};

const SIDE: (i32, i32) = (800, 400);
const BAR: i32 = 32;
const DRAWER: (i32, i32) = (250, 550);
const RADIUS: i32 = 24;
const FRAMES: i32 = 60;
const DEVIATION: f32 = 30.0;
const SETTLE: Duration = Duration::from_millis(600);

/// The drawer's bottom at `frame`.
fn bottom_at(frame: i32) -> i32 {
    100 + frame * 200 / FRAMES
}

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Outline(ID2D1Geometry);

impl IGeometrySource2D_Impl for Outline_Impl {}

impl IGeometrySource2DInterop_Impl for Outline_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }

    fn TryGetGeometryUsingFactory(&self, _factory: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// The bar across the stage and the drawer down to `bottom`, one figure.
fn outline(device: &RenderDevice, bottom: i32) -> CompositionPath {
    let point = |x: i32, y: i32| LogicalPoint { x: x as f32, y: y as f32 };
    let (left, right) = DRAWER;
    let mut path = OwnedPath::new();
    path.move_to(point(0, 0)).line_to(point(SIDE.0, 0)).line_to(point(SIDE.0, BAR));
    path.line_to(point(right + RADIUS, BAR)).quad_to(point(right, BAR), point(right, BAR + RADIUS));
    path.line_to(point(right, bottom - RADIUS)).quad_to(point(right, bottom), point(right - RADIUS, bottom));
    path.line_to(point(left + RADIUS, bottom)).quad_to(point(left, bottom), point(left, bottom - RADIUS));
    path.line_to(point(left, BAR + RADIUS)).quad_to(point(left, BAR), point(left - RADIUS, BAR));
    path.line_to(point(0, BAR)).close();
    let geometry = path.geometry(device.factory()).expect("a geometry");
    let source: IGeometrySource2D = Outline(geometry.cast().expect("a geometry")).into();
    CompositionPath::Create(&source).expect("the compositor's path")
}

/// The blur over the whole window, cut to an outline.
struct CutBlur {
    target: DesktopWindowTarget,
    cut: CompositionPathGeometry,
    _compositor: Compositor,
}

impl CutBlur {
    fn new(window: WindowHandle, path: &CompositionPath) -> Result<CutBlur> {
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: a live window of this thread, whose content has the
        // topmost target.
        let target = unsafe { interop.CreateDesktopWindowTarget(window.hwnd(), false) }?;
        let blur = GlassBlur { deviation: DEVIATION, saturation: 1.0 }.at(96);
        let source = CompositionEffectSourceParameter::Create(h!("backdrop"))?.cast()?;
        let brush = compositor.CreateEffectFactory(&blurred(source, blur)?)?.CreateBrush()?;
        brush.SetSourceParameter(h!("backdrop"), &compositor.CreateBackdropBrush()?)?;
        let sprite = compositor.CreateSpriteVisual()?;
        sprite.SetSize(Vector2 { X: SIDE.0 as f32, Y: SIDE.1 as f32 })?;
        sprite.SetBrush(&brush)?;
        let cut = compositor.CreatePathGeometryWithPath(path)?;
        sprite.SetClip(&compositor.CreateGeometricClipWithGeometry(&cut)?)?;
        target.SetRoot(&sprite)?;
        Ok(CutBlur { target, cut, _compositor: compositor })
    }
}

impl Drop for CutBlur {
    fn drop(&mut self) {
        let _ = self.target.Close();
    }
}

/// Assert that the blur fills the outline down to `bottom` and nothing past
/// it, its hollow shoulders included.
fn assert_cut(stage: ScreenRectangle, bottom: i32) {
    pump(SETTLE);
    let (left, right) = DRAWER;
    let middle = (left + right) / 2 - 16;
    for (at, top) in [(40, BAR / 2), (720, BAR / 2), (middle, BAR), (middle, bottom - 4), (left + 4, bottom / 2 + 10)] {
        let inside = contrast(stage, at, top, 32);
        assert!(inside < 60, "{inside} at {at}, {top}, inside an outline down to {bottom}");
    }
    let shoulder = BAR + RADIUS - 4;
    for (at, top) in [(middle, bottom + 4), (left - 36, bottom - 30), (right + 4, bottom - 30), (left - 36, shoulder), (right + 4, shoulder)] {
        let outside = contrast(stage, at, top, 32);
        assert!(outside > 230, "{outside} at {at}, {top}, outside an outline down to {bottom}");
    }
}

/// How many pixels along the four curves are part blur, part what is behind.
fn partly_covered(stage: ScreenRectangle, bottom: i32) -> usize {
    let (left, right) = DRAWER;
    let curves = [(left - RADIUS, BAR), (right, BAR), (left, bottom - RADIUS), (right - RADIUS, bottom - RADIUS)];
    // The blur of the stripes is near the middle grey, and they are black and
    // white themselves: whatever lies between is an edge drawn in part.
    let partly = |green: &u8| (25..=95).contains(green) || (160..=230).contains(green);
    curves.iter().map(|corner| greens(stage, *corner, (RADIUS, RADIUS)).iter().filter(|green| partly(green)).count()).sum()
}

/// Assert that a sharp edge behind the outline is blurred once: twice over,
/// it spreads 1.4 times as far.
fn assert_blurred_once(stage: ScreenRectangle, bottom: i32) {
    pump(SETTLE);
    let edge = SIDE.0 / 2;
    // One deviation past the edge, a Gaussian has covered 84% of the way.
    for (at, expected) in [(edge - DEVIATION as i32, 40), (edge + DEVIATION as i32, 215)] {
        for top in [BAR / 2, BAR - 1, BAR, BAR + 1, bottom / 2, bottom - 4] {
            let seen = i32::from(greens(stage, (at, top), (1, 1))[0]);
            assert!((seen - expected).abs() <= 12, "{seen} at {at}, {top} where one blur gives {expected}");
        }
    }
}

#[test]
#[ignore = "opens windows and reads the screen; run by hand"]
fn a_blur_cut_to_one_outline_that_changes_on_each_frame() {
    let _ = enable_per_monitor_dpi_awareness();
    let _apartment = ComApartment::enter_single_threaded();
    let _queue = ThreadQueue::join().expect("the thread's queue");
    let device = RenderDevice::new().expect("a render device");
    let stage = area(SIDE.0, SIDE.1);
    let mut behind = TestWindow::over(&device, stage, SurfaceOpacity::Opaque);
    behind.draw_stripes(&device, None);
    let mut window = TestWindow::over(&device, stage, SurfaceOpacity::Translucent);
    window.draw(&device, |_| {});
    let glass = CutBlur::new(window.surface.window(), &outline(&device, bottom_at(0))).expect("a blur under a path");

    let mut passed = passes("the first outline cuts the blur", || assert_cut(stage, bottom_at(0)));
    let (mut slowest, mut total) = (Duration::ZERO, Duration::ZERO);
    for frame in 1..=FRAMES {
        let begun = Instant::now();
        glass.cut.SetPath(&outline(&device, bottom_at(frame))).expect("the next outline");
        let took = begun.elapsed();
        (slowest, total) = (slowest.max(took), total + took);
        pump_waiting();
        flush_composition();
        if frame == FRAMES / 2 {
            passed &= passes("half way down, the outline is the one just set", || assert_cut(stage, bottom_at(frame)));
        }
    }
    println!("a new outline: {:?} on average, {slowest:?} at most", total / FRAMES as u32);
    let bottom = bottom_at(FRAMES);
    passed &= passes("after 60 frames the outline is the last one set", || assert_cut(stage, bottom));
    let partly = partly_covered(stage, bottom);
    println!("pixels partly covered along the curves: {partly}");
    passed &= passes("the curved edge is antialiased", || assert!(partly >= 40, "stepped: {partly} such pixels"));
    behind.draw_halves(&device);
    passed &= passes("nothing is blurred twice", || assert_blurred_once(stage, bottom));
    println!("{}  the outline as a whole", if passed { "PASS" } else { "FAIL" });
    assert!(passed);
}
