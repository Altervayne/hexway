//! Where the still sits in the canvas and how large it draws. The zoom is
//! device pixels per still pixel, so 100 percent is one still pixel on one
//! device pixel whatever the screen's scale. Fit shows the whole still with
//! 24 DIPs round it and never passes 100 percent; an explicit zoom stays
//! between 25 and 800 and keeps the still point at the canvas's middle, which
//! a wheel turn moves to keep the point under the pointer. A window that moves
//! to a screen of another scale keeps its zoom and its middle, and Fit refits.
//! Everything is pure: the canvas is handed in each frame, as the window
//! lays it out.

// -- Crate Imports --
use crate::render::{DocumentView, DpiScale, LogicalPoint, LogicalRect};

/// The explicit zoom's limits.
pub const MIN_ZOOM: f32 = 0.25;
pub const MAX_ZOOM: f32 = 8.0;
/// The room kept round a still at Fit, in DIPs.
const FIT_ROOM: f32 = 24.0;
/// What one wheel notch multiplies the zoom by.
const NOTCH: f32 = 1.25;
/// How far one wheel notch scrolls, in DIPs.
pub const SCROLL_STEP: f32 = 48.0;
/// The zooms a step in or out moves between.
const STEPS: [f32; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
/// How near two zooms are the same one.
const SAME: f32 = 1e-3;
/// The scroll thumbs: their width, their room from the canvas's edge and the
/// least they get along it.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 4.0;
const THUMB_LEAST: f32 = 24.0;

/// A zoom the menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomStop {
    Fit,
    Percent(u16),
}

/// The menu's zooms, in order.
pub const ZOOM_STOPS: [ZoomStop; 7] = [
    ZoomStop::Fit,
    ZoomStop::Percent(25),
    ZoomStop::Percent(50),
    ZoomStop::Percent(100),
    ZoomStop::Percent(200),
    ZoomStop::Percent(400),
    ZoomStop::Percent(800),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Fit,
    Fixed(f32),
}

/// The scroll thumbs of a still that overflows the canvas, along its right
/// edge and its bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thumbs {
    pub vertical: Option<LogicalRect>,
    pub horizontal: Option<LogicalRect>,
}

/// The zoom and the pan of one still.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoomView {
    still: (u32, u32),
    dpi: u32,
    canvas: LogicalRect,
    mode: Mode,
    /// The still point at the canvas's middle, in still pixels; held to the
    /// still on every read.
    centre: (f32, f32),
    /// Where a pan is held, in the canvas's DIPs.
    grab: Option<LogicalPoint>,
}

/// `centre` kept on one axis of a still `size` pixels long of which `shown`
/// pixels show: the middle when all of it shows, else inside the still.
fn held(centre: f32, size: f32, shown: f32) -> f32 {
    if size <= shown { size / 2.0 } else { centre.clamp(shown / 2.0, size - shown / 2.0) }
}

impl ZoomView {
    /// A view of a still of `still` pixels on a screen of `dpi`, at Fit.
    pub fn new(still: (u32, u32), dpi: u32) -> ZoomView {
        let centre = (still.0 as f32 / 2.0, still.1 as f32 / 2.0);
        ZoomView { still, dpi, canvas: LogicalRect::default(), mode: Mode::Fit, centre, grab: None }
    }

    /// The window moved to a screen of `dpi`: an explicit zoom stays what it
    /// was in device pixels, with the same still point in the middle.
    pub fn set_dpi(&mut self, dpi: u32) {
        self.dpi = dpi;
    }

    /// The canvas as the last layout put it.
    pub fn set_canvas(&mut self, canvas: LogicalRect) {
        self.canvas = canvas;
    }

    pub fn canvas(&self) -> LogicalRect {
        self.canvas
    }

    pub fn is_fit(&self) -> bool {
        self.mode == Mode::Fit
    }

    /// One device pixel in DIPs.
    fn pixel(&self) -> f32 {
        DpiScale::from_dots_per_inch(self.dpi).device_pixel()
    }

    fn middle(&self) -> LogicalPoint {
        LogicalPoint { x: (self.canvas.left + self.canvas.right) / 2.0, y: (self.canvas.top + self.canvas.bottom) / 2.0 }
    }

    /// The zoom that shows the whole still with room round it, never past 100
    /// percent.
    pub fn fit_zoom(&self) -> f32 {
        let across = |room: f32, pixels: u32| (room - FIT_ROOM * 2.0) / (pixels as f32 * self.pixel());
        let fit = across(self.canvas.width(), self.still.0).min(across(self.canvas.height(), self.still.1));
        fit.clamp(0.01, 1.0)
    }

    /// The zoom now, in device pixels per still pixel.
    pub fn zoom(&self) -> f32 {
        match self.mode {
            Mode::Fit => self.fit_zoom(),
            Mode::Fixed(zoom) => zoom,
        }
    }

    /// The zoom in whole percent.
    pub fn percent(&self) -> u32 {
        (self.zoom() * 100.0).round().max(1.0) as u32
    }

    /// DIPs per still pixel.
    pub fn per_pixel(&self) -> f32 {
        self.zoom() * self.pixel()
    }

    /// The still point at the canvas's middle.
    pub fn centre(&self) -> (f32, f32) {
        let k = self.per_pixel();
        let (width, height) = (self.canvas.width() / k, self.canvas.height() / k);
        (held(self.centre.0, self.still.0 as f32, width), held(self.centre.1, self.still.1 as f32, height))
    }

    /// Where the still lands in the canvas's frame: its corner on a device
    /// pixel, and the DIPs one still pixel takes.
    pub fn placement(&self) -> DocumentView {
        let (k, centre, middle) = (self.per_pixel(), self.centre(), self.middle());
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        DocumentView {
            origin: LogicalPoint { x: scale.snap(middle.x - centre.0 * k), y: scale.snap(middle.y - centre.1 * k) },
            scale: k,
        }
    }

    /// The still's rectangle in the canvas's frame.
    pub fn still_rect(&self) -> LogicalRect {
        let view = self.placement();
        LogicalRect {
            left: view.origin.x,
            top: view.origin.y,
            right: view.origin.x + self.still.0 as f32 * view.scale,
            bottom: view.origin.y + self.still.1 as f32 * view.scale,
        }
    }

    /// The still pixel under `point`, in the canvas's DIPs.
    pub fn still_at(&self, point: LogicalPoint) -> (f32, f32) {
        let (k, centre, middle) = (self.per_pixel(), self.centre(), self.middle());
        (centre.0 + (point.x - middle.x) / k, centre.1 + (point.y - middle.y) / k)
    }

    // ===================
    //  Zooming.
    // ===================

    /// Zoom to `zoom`, kept between the limits, so the still point under
    /// `about` stays under it; the canvas's middle when there is none.
    pub fn zoom_to(&mut self, zoom: f32, about: Option<LogicalPoint>) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let middle = self.middle();
        let at = about.unwrap_or(middle);
        let under = self.still_at(at);
        let k = zoom * self.pixel();
        self.mode = Mode::Fixed(zoom);
        self.centre = (under.0 - (at.x - middle.x) / k, under.1 - (at.y - middle.y) / k);
    }

    /// `notches` wheel notches in (out when negative) about `about`. Out at
    /// Fit does nothing; in from a Fit under 25 percent goes to 25, and from
    /// one at or over it steps from the Fit zoom. Whether the view changed.
    pub fn wheel(&mut self, notches: f32, about: LogicalPoint) -> bool {
        let from = self.zoom();
        if self.is_fit() && notches <= 0.0 {
            return false;
        }
        let target = if self.is_fit() && from < MIN_ZOOM { MIN_ZOOM } else { from * NOTCH.powf(notches) };
        self.zoom_to(target, Some(about));
        true
    }

    /// One step along 25, 50, 100, 200, 400 and 800 percent, about the middle.
    pub fn step(&mut self, bigger: bool) {
        let now = self.zoom();
        let next = match bigger {
            true => STEPS.iter().copied().find(|step| *step > now * (1.0 + SAME)),
            false => STEPS.iter().rev().copied().find(|step| *step < now * (1.0 - SAME)),
        };
        if let Some(next) = next {
            self.zoom_to(next, None);
        }
    }

    /// A zoom the menu offers.
    pub fn choose(&mut self, stop: ZoomStop) {
        match stop {
            ZoomStop::Fit => self.mode = Mode::Fit,
            ZoomStop::Percent(percent) => self.zoom_to(f32::from(percent) / 100.0, None),
        }
    }

    /// Whether `stop` is the zoom now.
    pub fn is_at(&self, stop: ZoomStop) -> bool {
        match stop {
            ZoomStop::Fit => self.is_fit(),
            ZoomStop::Percent(percent) => !self.is_fit() && self.percent() == u32::from(percent),
        }
    }

    // ===================
    //  Panning.
    // ===================

    /// Scroll by `by` DIPs, the still following the pointer's way. Whether
    /// the view moved; a still at Fit never does.
    pub fn scroll(&mut self, by: (f32, f32)) -> bool {
        if self.is_fit() {
            return false;
        }
        let (before, k) = (self.centre(), self.per_pixel());
        self.centre = (before.0 + by.0 / k, before.1 + by.1 / k);
        self.centre() != before
    }

    /// A pan starts with the pointer at `at`.
    pub fn begin_pan(&mut self, at: LogicalPoint) {
        self.grab = Some(at);
    }

    /// The pointer moved to `at` during a pan; whether the view moved.
    pub fn pan_to(&mut self, at: LogicalPoint) -> bool {
        let Some(from) = self.grab.replace(at) else {
            return false;
        };
        self.scroll((from.x - at.x, from.y - at.y))
    }

    /// The pan ends; whether one was held.
    pub fn end_pan(&mut self) -> bool {
        self.grab.take().is_some()
    }

    /// The scroll thumbs of the part of the still that shows, only along an
    /// axis it overflows.
    pub fn thumbs(&self) -> Thumbs {
        let (k, centre) = (self.per_pixel(), self.centre());
        let along = |size: u32, canvas: (f32, f32), at: f32| -> Option<(f32, f32)> {
            let (content, view) = (size as f32 * k, canvas.1 - canvas.0);
            if content <= view + SAME {
                return None;
            }
            let track = view - THUMB_INSET * 2.0;
            let length = (track * view / content).max(THUMB_LEAST).min(track);
            let scrolled = (at * k - view / 2.0) / (content - view);
            Some((canvas.0 + THUMB_INSET + (track - length) * scrolled.clamp(0.0, 1.0), length))
        };
        let (canvas, right, bottom) = (self.canvas, self.canvas.right - THUMB_INSET, self.canvas.bottom - THUMB_INSET);
        Thumbs {
            vertical: along(self.still.1, (canvas.top, canvas.bottom), centre.1)
                .map(|(top, length)| LogicalRect { left: right - THUMB_WIDTH, top, right, bottom: top + length }),
            horizontal: along(self.still.0, (canvas.left, canvas.right), centre.0)
                .map(|(left, length)| LogicalRect { left, top: bottom - THUMB_WIDTH, right: left + length, bottom }),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MAX_ZOOM, MIN_ZOOM, ZOOM_STOPS, ZoomStop, ZoomView};
    use crate::render::{LogicalPoint, LogicalRect};

    /// The canvas of a 1000 by 640 window at 100 percent.
    const CANVAS: LogicalRect = LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 };

    fn view(still: (u32, u32), dpi: u32) -> ZoomView {
        let mut view = ZoomView::new(still, dpi);
        view.set_canvas(CANVAS);
        view
    }

    fn point(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    #[test]
    fn a_still_that_fits_opens_at_100_and_a_larger_one_at_fit_never_past_100() {
        assert_eq!(view((800, 450), 96).percent(), 100);
        assert_eq!(view((100, 50), 96).percent(), 100, "a small still is never enlarged");
        let mut large = ZoomView::new((1920, 1080), 96);
        large.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1888.0, bottom: 976.0 });
        assert_eq!(large.percent(), 78, "(891 - 48) / 1080, the height being the tighter");
        assert_eq!(view((1200, 675), 144).percent(), 100, "the 150 percent screen's still is 800 x 450 DIPs");
        assert!(large.is_fit());
    }

    #[test]
    fn fit_has_no_floor_but_an_explicit_zoom_stays_between_25_and_800() {
        let mut wide = view((11520, 2160), 96);
        assert!(wide.percent() < 25, "{}", wide.percent());
        wide.zoom_to(0.01, None);
        assert_eq!(wide.zoom(), MIN_ZOOM);
        wide.zoom_to(100.0, None);
        assert_eq!(wide.zoom(), MAX_ZOOM);
        assert_eq!(wide.percent(), 800);
    }

    #[test]
    fn a_wheel_turn_keeps_the_still_point_under_the_pointer() {
        let mut zoom = view((4000, 3000), 96);
        zoom.zoom_to(1.0, None);
        let at = point(300.0, 200.0);
        let before = zoom.still_at(at);
        zoom.wheel(2.0, at);
        let after = zoom.still_at(at);
        assert!((zoom.zoom() - 1.5625).abs() < 1e-4, "two notches of 1.25");
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01, "{before:?} {after:?}");
        zoom.wheel(-2.0, at);
        assert!((zoom.zoom() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_wheel_out_at_fit_does_nothing_and_in_from_a_small_fit_goes_to_25_and_from_a_larger_one_steps_from_fit() {
        let mut small = view((4000, 3000), 96);
        assert!(!small.wheel(-1.0, point(300.0, 200.0)));
        assert!(small.is_fit(), "still at Fit");
        assert!(small.wheel(1.0, point(300.0, 200.0)));
        assert_eq!(small.percent(), 25, "a Fit of 16 goes to the floor");
        let mut large = view((1920, 1080), 96);
        large.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1888.0, bottom: 976.0 });
        let fit = large.zoom();
        assert!((fit - 0.78).abs() < 0.005);
        assert!(large.wheel(1.0, point(300.0, 200.0)));
        assert!((large.zoom() - fit * 1.25).abs() < 1e-4, "{} from {fit}", large.zoom());
        assert!(!large.is_fit());
    }

    #[test]
    fn a_wheel_in_and_out_from_a_fixed_zoom_keeps_the_point_under_the_pointer() {
        let mut zoom = view((4000, 3000), 96);
        zoom.zoom_to(2.0, None);
        let at = point(700.0, 450.0);
        let under = zoom.still_at(at);
        for notches in [1.0, 3.0, -2.0, -1.0] {
            assert!(zoom.wheel(notches, at));
            let now = zoom.still_at(at);
            assert!((now.0 - under.0).abs() < 0.01 && (now.1 - under.1).abs() < 0.01, "{notches}: {now:?} against {under:?}");
        }
        assert!((zoom.zoom() - 2.0 * 1.25f32.powf(1.0)).abs() < 1e-3);
    }

    #[test]
    fn the_steps_go_through_25_50_100_200_400_800_and_stop_at_the_ends() {
        let mut zoom = view((4000, 3000), 96);
        assert!(zoom.percent() < 25);
        let mut seen = Vec::new();
        for _ in 0..8 {
            zoom.step(true);
            seen.push(zoom.percent());
        }
        assert_eq!(seen, [25, 50, 100, 200, 400, 800, 800, 800]);
        for _ in 0..8 {
            zoom.step(false);
        }
        assert_eq!(zoom.percent(), 25);
    }

    #[test]
    fn the_menu_s_stops_choose_fit_or_a_percent_and_one_is_current() {
        let mut zoom = view((4000, 3000), 96);
        assert!(zoom.is_at(ZoomStop::Fit) && !zoom.is_at(ZoomStop::Percent(100)));
        zoom.choose(ZoomStop::Percent(200));
        assert_eq!(zoom.percent(), 200);
        assert_eq!(ZOOM_STOPS.iter().filter(|stop| zoom.is_at(**stop)).count(), 1);
        zoom.choose(ZoomStop::Fit);
        assert!(zoom.is_fit());
    }

    #[test]
    fn a_change_of_screen_keeps_the_zoom_in_device_pixels_and_the_middle_and_fit_refits() {
        let mut zoom = view((4000, 3000), 96);
        zoom.zoom_to(2.0, Some(point(540.0, 350.0)));
        let (percent, centre, k) = (zoom.percent(), zoom.centre(), zoom.per_pixel());
        zoom.set_dpi(144);
        assert_eq!((zoom.percent(), zoom.centre()), (percent, centre));
        assert!((zoom.per_pixel() - k / 1.5).abs() < 1e-5, "fewer DIPs for the same device pixels");
        let mut fit = view((1920, 1080), 96);
        let before = fit.percent();
        fit.set_dpi(192);
        assert!(fit.percent() > before, "twice the device pixels in the same canvas fit a larger zoom");
        assert!(fit.is_fit());
    }

    #[test]
    fn the_still_is_centred_while_it_fits_and_never_scrolls_past_its_edges() {
        let mut zoom = view((400, 300), 96);
        zoom.zoom_to(1.0, None);
        let rect = zoom.still_rect();
        assert_eq!((rect.width(), rect.height()), (400.0, 300.0));
        assert!(((rect.left + rect.right) / 2.0 - (CANVAS.left + CANVAS.right) / 2.0).abs() <= 0.5, "centred to a device pixel");
        assert!(!zoom.scroll((50.0, 50.0)), "nothing to scroll while it all shows");
        let mut big = view((4000, 3000), 96);
        big.zoom_to(1.0, None);
        for _ in 0..100 {
            big.scroll((-500.0, -500.0));
        }
        let (left, top) = (big.still_rect().left, big.still_rect().top);
        assert_eq!((left, top), (CANVAS.left, CANVAS.top), "its corner against the canvas's");
        assert!(big.scroll((10.0, 0.0)));
        for _ in 0..100 {
            big.scroll((500.0, 500.0));
        }
        assert_eq!((big.still_rect().right, big.still_rect().bottom), (CANVAS.right, CANVAS.bottom));
    }

    #[test]
    fn a_pan_drags_the_still_with_the_pointer_and_fit_does_not_pan() {
        let mut fit = view((4000, 3000), 96);
        fit.begin_pan(point(500.0, 300.0));
        assert!(!fit.pan_to(point(400.0, 300.0)), "a still at Fit stays");
        assert!(fit.end_pan() && !fit.end_pan());
        let mut zoom = view((4000, 3000), 96);
        zoom.zoom_to(1.0, None);
        let before = zoom.still_rect();
        zoom.begin_pan(point(500.0, 300.0));
        assert!(zoom.pan_to(point(450.0, 320.0)));
        let after = zoom.still_rect();
        assert_eq!((after.left - before.left, after.top - before.top), (-50.0, 20.0));
        assert!(!zoom.pan_to(point(450.0, 320.0)), "no move, no change");
    }

    #[test]
    fn the_thumbs_show_only_along_an_axis_the_still_overflows_and_follow_the_scroll() {
        let mut zoom = view((400, 300), 96);
        zoom.zoom_to(1.0, None);
        assert_eq!(zoom.thumbs().vertical, None);
        assert_eq!(zoom.thumbs().horizontal, None);
        let mut tall = view((400, 4000), 96);
        tall.zoom_to(1.0, None);
        assert_eq!(tall.thumbs().horizontal, None, "it fits across");
        for _ in 0..200 {
            tall.scroll((0.0, -500.0));
        }
        let top = tall.thumbs().vertical.expect("a vertical thumb");
        assert_eq!((top.width(), top.right), (4.0, CANVAS.right - 4.0));
        assert_eq!(top.top, CANVAS.top + 4.0, "at the start of its track");
        for _ in 0..200 {
            tall.scroll((0.0, 500.0));
        }
        let end = tall.thumbs().vertical.expect("a vertical thumb");
        assert!((end.bottom - (CANVAS.bottom - 4.0)).abs() < 1e-3, "at the end of its track: {end:?}");
        assert_eq!(end.height(), top.height());
    }

    #[test]
    fn the_still_s_corner_lands_on_a_device_pixel_at_every_scale() {
        for dpi in [96, 120, 144, 168, 192] {
            let mut zoom = view((801, 453), dpi);
            zoom.zoom_to(1.0, None);
            let rect = zoom.still_rect();
            let factor = dpi as f32 / 96.0;
            for value in [rect.left * factor, rect.top * factor] {
                assert!((value - value.round()).abs() < 1e-3, "{dpi}: {value}");
            }
        }
    }
}
