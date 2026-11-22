//! The rings a recording draws where the person clicks. A click is a press
//! of the left or right button at a point on the virtual desktop, in
//! physical pixels, stamped on the recording's clock in 100-nanosecond units.
//! It is kept when it lands inside the recorded area and outside the
//! recording's own bar, and was pressed neither while the recording was
//! paused nor before its first frame after the pause; its point is then the
//! area's pixel under it. At a tick each kept click
//! is a ring of its age: it grows from a radius of 5 to 13 units (one unit a
//! pixel at 96 DPI, so 12 to 28 pixels across its outer edge) on an
//! ease-out, fades from full to nothing, and is gone after 400 ms. Left is a
//! solid ring, right a dashed one, each over a wider halo that keeps it
//! readable on a bright page. No ring alive means nothing is drawn.

// -- Std Imports --
use std::f32::consts::PI;

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};

/// How long a ring lives, in 100-nanosecond units: 400 ms.
pub const RING_LIFE: i64 = 4_000_000;
/// The ring's radius at the press and the growth to its last, in units.
const START_RADIUS: f32 = 5.0;
const GROWTH: f32 = 8.0;
/// The ring's line and its halo's, in units.
const RING_LINE: f32 = 2.0;
const HALO_LINE: f32 = 4.0;
/// A dashed ring's dash and gap on a circle measured as 96: eight dashes.
const DASH_SHARE: f32 = 8.0 / 96.0;
const GAP_SHARE: f32 = 4.0 / 96.0;
/// The DPI at which a unit is a pixel.
const BASE_DPI: f32 = 96.0;

/// The button pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickButton {
    Left,
    Right,
}

/// A press of a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click {
    /// When it was pressed, on the recording's clock in 100-nanosecond units.
    pub stamp: i64,
    /// Where, on the virtual desktop in physical pixels.
    pub point: VirtualPoint,
    pub button: ClickButton,
}

/// One ring as it is drawn on a frame, in the area's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Its centre, from the area's top-left corner.
    pub centre: (f32, f32),
    /// The radius of its line's middle.
    pub radius: f32,
    /// The ring's line width, and its halo's beneath it.
    pub line: f32,
    pub halo: f32,
    /// From 1 at the press to 0 at the end of its life.
    pub opacity: f32,
    /// A dashed ring's dash and gap along its line; `None` for a solid one.
    pub dash: Option<(f32, f32)>,
}

/// A kept click, its point in the area's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pressed {
    stamp: i64,
    centre: (f32, f32),
    button: ClickButton,
}

/// The clicks of one recording and the rings they make.
#[derive(Clone, Debug, PartialEq)]
pub struct RingSet {
    /// The recorded area on the virtual desktop, in physical pixels.
    area: VirtualRect,
    /// Pixels to a unit, from the area's screen's DPI.
    scale: f32,
    pressed: Vec<Pressed>,
    /// Paused, and not yet back to a frame.
    paused: bool,
    /// Clicks stamped at or before this were pressed while paused or before
    /// the first frame after it.
    paused_until: Option<i64>,
}

impl RingSet {
    /// The rings of a recording of `area`, on a screen at `dpi`.
    pub fn new(area: VirtualRect, dpi: u32) -> RingSet {
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / BASE_DPI };
        RingSet { area, scale, pressed: Vec::new(), paused: false, paused_until: None }
    }

    /// Keep `click` when it makes a ring: inside the area, outside `bar`,
    /// the recording's own bar where it stood at the press, and pressed
    /// neither while paused nor before the first frame after a pause.
    /// Returns whether it was kept.
    pub fn press(&mut self, click: Click, bar: Option<VirtualRect>) -> bool {
        let inside = self.area.contains(click.point);
        let on_bar = bar.is_some_and(|bar| bar.contains(click.point));
        let paused = self.paused || self.paused_until.is_some_and(|until| click.stamp <= until);
        let kept = inside && !on_bar && !paused;
        if kept {
            let centre = ((click.point.x - self.area.left) as f32 + 0.5, (click.point.y - self.area.top) as f32 + 0.5);
            self.pressed.push(Pressed { stamp: click.stamp, centre, button: click.button });
        }
        kept
    }

    /// The recording is paused at `now`: the rings alive end, and a click
    /// pressed from now until the first frame after the pause makes none.
    pub fn pause(&mut self, now: i64) {
        self.pressed.clear();
        self.paused = true;
        self.paused_until = Some(self.paused_until.map_or(now, |until| until.max(now)));
    }

    /// The rings alive on the frame at `tick`, oldest first; the clicks
    /// whose ring has ended are let go. A click pressed after the tick waits
    /// for a later one. The first frame after a pause is where it ends.
    pub fn rings_at(&mut self, tick: i64) -> Vec<Ring> {
        if std::mem::take(&mut self.paused) {
            self.paused_until = self.paused_until.map(|until| until.max(tick));
        }
        self.pressed.retain(|pressed| tick - pressed.stamp < RING_LIFE);
        let scale = self.scale;
        self.pressed.iter().filter_map(|pressed| ring_of(*pressed, tick - pressed.stamp, scale)).collect()
    }
}

/// How far through its life a ring of `age` is, from 0 to 1.
fn progress(age: i64) -> f32 {
    (age as f32 / RING_LIFE as f32).clamp(0.0, 1.0)
}

/// The radius at `progress`, in units: an ease-out from 5 to 13.
fn grown_radius(progress: f32) -> f32 {
    START_RADIUS + GROWTH * (1.0 - (1.0 - progress).powi(3))
}

/// The ring of `pressed` at `age`, with `scale` pixels to a unit; none
/// before its press or after its life.
fn ring_of(pressed: Pressed, age: i64, scale: f32) -> Option<Ring> {
    if !(0..RING_LIFE).contains(&age) {
        return None;
    }
    let progress = progress(age);
    let radius = grown_radius(progress) * scale;
    let around = 2.0 * PI * radius;
    let dash = (pressed.button == ClickButton::Right).then_some((around * DASH_SHARE, around * GAP_SHARE));
    Some(Ring { centre: pressed.centre, radius, line: RING_LINE * scale, halo: HALO_LINE * scale, opacity: 1.0 - progress, dash })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Click, ClickButton, RING_LIFE, Ring, RingSet, VirtualPoint, VirtualRect};

    /// 100-nanosecond units in a millisecond.
    const MS: i64 = 10_000;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn click(stamp_ms: i64, x: i32, y: i32, button: ClickButton) -> Click {
        Click { stamp: stamp_ms * MS, point: VirtualPoint { x, y }, button }
    }

    fn outer(ring: &Ring) -> f32 {
        2.0 * ring.radius + ring.line
    }

    #[test]
    fn a_ring_grows_from_12_to_28_pixels_across_fades_and_ends_at_400_ms() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 96);
        assert!(rings.press(click(1_000, 10, 10, ClickButton::Left), None));
        let at = |rings: &mut RingSet, ms: i64| rings.rings_at((1_000 + ms) * MS);
        let start = at(&mut rings, 0)[0];
        assert!((outer(&start) - 12.0).abs() < 1e-3 && (start.opacity - 1.0).abs() < 1e-6);
        assert_eq!((start.line, start.halo, start.centre), (2.0, 4.0, (10.5, 10.5)));
        let middle = at(&mut rings, 200)[0];
        assert!((outer(&middle) - 26.0).abs() < 1e-3 && (middle.opacity - 0.5).abs() < 1e-6, "{middle:?}");
        let last = at(&mut rings, 399)[0];
        assert!((outer(&last) - 28.0).abs() < 0.01 && last.opacity < 0.01, "{last:?}");
        assert!(at(&mut rings, 400).is_empty(), "gone at 400 ms");
        assert!(at(&mut rings, 100).is_empty(), "and let go for good");
    }

    #[test]
    fn the_ring_is_sized_by_the_screen_s_dpi() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 144);
        rings.press(click(0, 50, 50, ClickButton::Left), None);
        let start = rings.rings_at(0)[0];
        assert!((outer(&start) - 18.0).abs() < 1e-3, "12 at 150%: 18");
        assert_eq!((start.line, start.halo), (3.0, 6.0));
        assert!((outer(&rings.rings_at(RING_LIFE - 1)[0]) - 42.0).abs() < 0.01, "28 at 150%: 42");
    }

    #[test]
    fn left_is_solid_and_right_is_dashed_in_eight_dashes_round_the_ring() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 96);
        rings.press(click(0, 20, 20, ClickButton::Left), None);
        rings.press(click(0, 60, 20, ClickButton::Right), None);
        let shown = rings.rings_at(100 * MS);
        assert_eq!(shown[0].dash, None);
        let (dash, gap) = shown[1].dash.expect("dashed");
        let around = 2.0 * std::f32::consts::PI * shown[1].radius;
        assert!((8.0 * (dash + gap) - around).abs() < 1e-3 && (dash - 2.0 * gap).abs() < 1e-4);
    }

    #[test]
    fn a_click_maps_onto_the_area_s_pixels_on_a_screen_left_of_the_primary() {
        let mut rings = RingSet::new(rect(-1800, 100, -1000, 700), 96);
        assert!(rings.press(click(0, -1800, 100, ClickButton::Left), None), "the top-left pixel");
        assert!(rings.press(click(0, -1001, 699, ClickButton::Left), None), "the bottom-right pixel");
        let centres: Vec<(f32, f32)> = rings.rings_at(0).iter().map(|ring| ring.centre).collect();
        assert_eq!(centres, [(0.5, 0.5), (799.5, 599.5)]);
        for (x, y) in [(-1801, 300), (-1000, 300), (-1400, 99), (-1400, 700), (200, 300)] {
            assert!(!rings.press(click(0, x, y, ClickButton::Left), None), "({x}, {y}) is outside the area");
        }
        assert_eq!(rings.rings_at(0).len(), 2);
    }

    #[test]
    fn a_click_on_the_recording_s_own_bar_makes_no_ring_inside_the_area_or_out() {
        let mut rings = RingSet::new(rect(0, 0, 1000, 800), 96);
        let bar = Some(rect(400, 700, 600, 740));
        assert!(!rings.press(click(0, 500, 720, ClickButton::Left), bar), "the bar inside the area");
        assert!(!rings.press(click(0, 500, 820, ClickButton::Left), Some(rect(400, 810, 600, 850))), "the bar outside");
        assert!(rings.press(click(0, 500, 690, ClickButton::Right), bar), "just above the bar");
        assert!(rings.press(click(0, 500, 720, ClickButton::Left), None), "no bar placed yet");
    }

    #[test]
    fn a_pause_ends_the_rings_alive_and_drops_the_clicks_pressed_in_it() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 96);
        rings.press(click(1_000, 10, 10, ClickButton::Left), None);
        rings.pause(1_100 * MS);
        assert!(rings.rings_at(1_100 * MS).is_empty(), "the ring alive at the pause ends");
        rings.pause(1_200 * MS);
        assert!(!rings.press(click(1_150, 10, 10, ClickButton::Left), None), "pressed while paused");
        assert!(!rings.press(click(1_200, 10, 10, ClickButton::Left), None), "at the last paused tick");
        assert!(!rings.press(click(1_210, 10, 10, ClickButton::Left), None), "after it, before the first frame back");
        assert!(rings.rings_at(1_233 * MS).is_empty());
        assert!(!rings.press(click(1_220, 10, 10, ClickButton::Left), None), "taken late, still before the frame back");
        assert!(rings.press(click(1_234, 10, 10, ClickButton::Left), None), "after the resume");
        rings.pause(1_000 * MS);
        assert!(!rings.press(click(1_150, 10, 10, ClickButton::Left), None), "an earlier mark never shortens the pause");
    }

    #[test]
    fn a_click_just_after_the_last_paused_tick_makes_no_ring_on_the_first_frame_back() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 96);
        rings.pause(1_000 * MS);
        rings.press(Click { stamp: 1_000 * MS + 1, point: VirtualPoint { x: 10, y: 10 }, button: ClickButton::Left }, None);
        assert!(rings.rings_at(1_033 * MS).is_empty());
    }

    #[test]
    fn a_click_stamped_after_the_tick_waits_for_a_later_frame() {
        let mut rings = RingSet::new(rect(0, 0, 400, 300), 96);
        rings.press(click(500, 10, 10, ClickButton::Left), None);
        assert!(rings.rings_at(480 * MS).is_empty(), "not yet pressed on this frame");
        assert_eq!(rings.rings_at(533 * MS).len(), 1, "kept for the next");
    }
}
