//! What the tests that open windows stand on: a pattern of sharp stripes,
//! the windows over it, and the thread's messages dispatched while it waits.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage};

// -- Crate Imports --
use crate::platform::{PhysicalSize, ScreenRectangle, Window, create_card_window, enumerate_monitors, grab_screen};
use crate::render::{Color, LogicalRect, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface};

/// One stripe, in pixels, and the width of the column that crosses them.
pub(super) const STRIPE: i32 = 8;
const COLUMN: i32 = 40;

/// Everything is laid out in pixels: the windows draw at one DIP a pixel.
const DPI: u32 = 96;

/// Dispatch this thread's messages for `length`: the compositor sends what
/// was set on it from there.
pub(super) fn pump(length: Duration) {
    let end = Instant::now() + length;
    while Instant::now() < end {
        pump_waiting();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Dispatch the messages already waiting.
pub(super) fn pump_waiting() {
    let mut message = MSG::default();
    // SAFETY: the standard loop over this thread's own queue.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// The middle of the main screen, `width` by `height` pixels.
pub(super) fn area(width: i32, height: i32) -> ScreenRectangle {
    let monitors = enumerate_monitors().expect("the screens");
    let work = monitors.iter().find(|monitor| monitor.is_primary).expect("a main screen").work_area;
    let left = work.left + (work.width() - width) / 2;
    let top = work.top + (work.height() - height) / 2;
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

/// The green of every pixel of `width` by `height`, its corner at `left`,
/// `top` from the stage's.
pub(super) fn greens(stage: ScreenRectangle, (left, top): (i32, i32), (width, height): (i32, i32)) -> Vec<u8> {
    let (left, top) = (stage.left + left, stage.top + top);
    let area = ScreenRectangle { left, top, right: left + width, bottom: top + height };
    let picture = grab_screen(area).expect("the screen");
    picture.bytes().chunks_exact(4).map(|pixel| pixel[1]).collect()
}

/// How far apart the darkest and the lightest pixel are along `length`
/// pixels of one row.
pub(super) fn contrast(stage: ScreenRectangle, left: i32, top: i32, length: i32) -> u8 {
    let row = greens(stage, (left, top), (length, 1));
    row.iter().max().expect("pixels") - row.iter().min().expect("pixels")
}

/// Run `case`, say on one line how it went, and return whether it passed.
pub(super) fn passes(name: &str, case: impl FnOnce()) -> bool {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
        Ok(()) => {
            println!("PASS  {name}");
            true
        }
        Err(reason) => {
            let said = reason.downcast_ref::<String>().cloned();
            let said = said.or_else(|| reason.downcast_ref::<&str>().map(|said| (*said).to_owned()));
            println!("FAIL  {name}: {}", said.unwrap_or_default().replace('\n', " "));
            false
        }
    }
}

/// A window over the ones made before it. Field order is drop order.
pub(super) struct TestWindow {
    pub(super) surface: WindowSurface,
    _window: Window,
}

impl TestWindow {
    pub(super) fn over(device: &RenderDevice, place: ScreenRectangle, opacity: SurfaceOpacity) -> TestWindow {
        let window = create_card_window(place).expect("a window");
        let size = PhysicalSize { width: place.width() as u32, height: place.height() as u32 };
        let surface = device.create_window_surface(window.handle(), size, DPI, opacity).expect("its surface");
        assert_eq!(window.handle().dpi(), DPI, "the main screen has to be at 100%");
        window.show();
        TestWindow { surface, _window: window }
    }

    /// Draw one frame with nothing of its own but `paint`.
    pub(super) fn draw(&mut self, device: &RenderDevice, paint: impl FnOnce(&mut RenderContext<'_>)) {
        let paint = |context: &mut RenderContext<'_>| {
            paint(context);
            Ok(())
        };
        self.surface.draw(device, Color::from_rgb8(255, 255, 255), paint).expect("a frame");
    }

    /// Draw the left half black and the right half white.
    pub(super) fn draw_halves(&mut self, device: &RenderDevice) {
        let (_, size) = self.surface.scale_and_size();
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: size.width as f32 / 2.0, bottom: size.height as f32 };
        self.draw(device, |context| context.fill_rect(bounds, Color::from_rgb8(0, 0, 0)).expect("the dark half"));
    }

    /// Draw the stripes, a red column crossing them at `step` when given.
    pub(super) fn draw_stripes(&mut self, device: &RenderDevice, step: Option<i32>) {
        let (_, size) = self.surface.scale_and_size();
        let (width, height) = (size.width as i32, size.height as f32);
        self.draw(device, |context| {
            let mut column = |left: i32, right: i32, color| {
                let bounds = LogicalRect { left: left as f32, top: 0.0, right: right as f32, bottom: height };
                context.fill_rect(bounds, color).expect("a column");
            };
            for left in (0..width).step_by(2 * STRIPE as usize) {
                column(left, left + STRIPE, Color::from_rgb8(0, 0, 0));
            }
            if let Some(step) = step {
                let left = step % width;
                column(left, left + COLUMN, Color::from_rgb8(255, 0, 0));
            }
        });
    }
}
