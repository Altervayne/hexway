//! A press, its drag and its release as one mark. The gesture keeps every
//! sample of the pointer in still pixels and builds the mark the tool makes
//! of them on demand, so the preview and the finished mark are one geometry
//! and Shift can come and go during a drag. Shift holds a pen or highlighter
//! stroke to a straight run along a horizontal, vertical or 45 degree line
//! from the press, snaps an arrow's angle to 45 degree steps and squares a
//! rectangle or ellipse into a square or circle. A step is placed where the
//! pointer comes up. A Hide drag spans its two corners as a solid block or a
//! pixelated region.

// -- Crate Imports --
use super::tools::NewMark;
use crate::config::EditorTool;
use crate::screen_tools::{MarkKind, Pixel, StillPoint, StillRect};

/// The least a drag spans, in still pixels, to make an arrow or a box: a
/// click is not one.
const MIN_DRAG: f32 = 2.0;
/// The most samples a drag keeps; past it the last one follows the pointer.
const MAX_SAMPLES: usize = 65_536;

/// One drag of a drawing tool. The tool, its Line toggle, its ink and its
/// width are those of the press, whatever the strip says while it lasts.
#[derive(Clone, Debug, PartialEq)]
pub struct Gesture {
    tool: EditorTool,
    line: bool,
    ink: Pixel,
    width: f32,
    /// The still's size: no mark leaves it.
    limit: (f32, f32),
    /// The press first, the pointer's latest place last.
    samples: Vec<StillPoint>,
    shift: bool,
    /// The cell size of a Hide drag that pixelates; none covers with a solid block.
    block: Option<u32>,
}

impl Gesture {
    /// A drag of `tool` starting at `at` on a still of `still` pixels, with
    /// `ink` and `width` for its mark.
    pub fn begin(tool: EditorTool, line: bool, (ink, width): (Pixel, f32), still: (u32, u32), at: StillPoint) -> Gesture {
        Gesture { tool, line, ink, width, limit: (still.0 as f32, still.1 as f32), samples: vec![at], shift: false, block: None }
    }

    /// The drag pixelates in cells of `block` pixels when it is a Hide drag.
    pub fn pixelating(mut self, block: Option<u32>) -> Gesture {
        self.block = block;
        self
    }

    /// The mark the drag makes as it stands, with its ink and width.
    pub fn made(&self) -> Option<NewMark> {
        self.kind().map(|kind| NewMark { kind, ink: self.ink, width: self.width })
    }

    /// The pointer is at `at`, with Shift held or not. Whether the mark
    /// changed.
    pub fn drag(&mut self, at: StillPoint, shift: bool) -> bool {
        let changed = self.current() != at || self.shift != shift;
        if self.current() != at {
            if self.samples.len() < MAX_SAMPLES {
                self.samples.push(at);
            } else if let Some(last) = self.samples.last_mut() {
                *last = at;
            }
        }
        self.shift = shift;
        changed
    }

    /// Shift went down or up with the pointer still. Whether the mark changed.
    pub fn hold_shift(&mut self, shift: bool) -> bool {
        std::mem::replace(&mut self.shift, shift) != shift
    }

    fn start(&self) -> StillPoint {
        self.samples[0]
    }

    fn current(&self) -> StillPoint {
        self.samples[self.samples.len() - 1]
    }

    /// The mark the drag makes as it stands, or none while it is too small
    /// to be one.
    pub fn kind(&self) -> Option<MarkKind> {
        let (start, current) = (self.start(), self.current());
        match self.tool {
            EditorTool::Pen => Some(MarkKind::Pen { points: self.stroke() }),
            EditorTool::Highlighter => (self.samples.len() > 1).then(|| MarkKind::Highlighter { points: self.stroke() }),
            EditorTool::Arrow => {
                let to = if self.shift { snap_angle(start, current, self.limit) } else { current };
                (distance(start, to) >= MIN_DRAG).then_some(MarkKind::Arrow { from: start, to, line: self.line })
            }
            EditorTool::Rectangle | EditorTool::Ellipse => {
                let corner = if self.shift { square_corner(start, current, self.limit) } else { current };
                let bounds = StillRect::from_corners(start, corner);
                let made = match self.tool {
                    EditorTool::Rectangle => MarkKind::Rectangle { bounds },
                    _ => MarkKind::Ellipse { bounds },
                };
                (bounds.width().max(bounds.height()) >= MIN_DRAG).then_some(made)
            }
            EditorTool::Step => Some(MarkKind::Step { centre: current }),
            EditorTool::Hide => {
                let bounds = StillRect::from_corners(start, current);
                let hidden = match self.block {
                    Some(block) => MarkKind::Mosaic { bounds, block },
                    None => MarkKind::Solid { bounds },
                };
                (bounds.width().max(bounds.height()) >= MIN_DRAG).then_some(hidden)
            }
            _ => None,
        }
    }

    /// A stroke's points: every sample, or with Shift a straight run from
    /// the press.
    fn stroke(&self) -> Vec<StillPoint> {
        let (start, current) = (self.start(), self.current());
        if self.shift && current != start { vec![start, snap_angle(start, current, self.limit)] } else { self.samples.clone() }
    }
}

fn distance(from: StillPoint, to: StillPoint) -> f32 {
    (to.x - from.x).hypot(to.y - from.y)
}

/// `to` swung about `from` onto the nearest of the eight 45 degree
/// directions, its distance kept unless the still's edge (`limit`) cuts it
/// short. An axis comes out exact.
pub fn snap_angle(from: StillPoint, to: StillPoint, limit: (f32, f32)) -> StillPoint {
    const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const DIRECTIONS: [(f32, f32); 8] =
        [(1.0, 0.0), (DIAGONAL, DIAGONAL), (0.0, 1.0), (-DIAGONAL, DIAGONAL), (-1.0, 0.0), (-DIAGONAL, -DIAGONAL), (0.0, -1.0), (DIAGONAL, -DIAGONAL)];
    let (run_x, run_y) = (to.x - from.x, to.y - from.y);
    let length = run_x.hypot(run_y);
    if length == 0.0 {
        return to;
    }
    let eighths = (run_y.atan2(run_x) / std::f32::consts::FRAC_PI_4).round() as i32;
    let (along_x, along_y) = DIRECTIONS[eighths.rem_euclid(8) as usize];
    // How far along the run the still's edges let it go, at most all of it.
    let room = |run: f32, at: f32, size: f32| match run {
        run if run > 0.0 => (size - at) / run,
        run if run < 0.0 => at / -run,
        _ => f32::INFINITY,
    };
    let (run_x, run_y) = (length * along_x, length * along_y);
    let share = room(run_x, from.x, limit.0).min(room(run_y, from.y, limit.1)).clamp(0.0, 1.0);
    StillPoint { x: (from.x + run_x * share).clamp(0.0, limit.0), y: (from.y + run_y * share).clamp(0.0, limit.1) }
}

/// The corner opposite `from` of the square on the longer side of the drag
/// to `to`, in the direction the pointer went, its side cut to what the
/// still's edges (`limit`) leave.
fn square_corner(from: StillPoint, to: StillPoint, limit: (f32, f32)) -> StillPoint {
    let sign = |run: f32| if run < 0.0 { -1.0 } else { 1.0 };
    let (sign_x, sign_y) = (sign(to.x - from.x), sign(to.y - from.y));
    let room_x = if sign_x < 0.0 { from.x } else { limit.0 - from.x };
    let room_y = if sign_y < 0.0 { from.y } else { limit.1 - from.y };
    let side = (to.x - from.x).abs().max((to.y - from.y).abs()).min(room_x).min(room_y).max(0.0);
    StillPoint { x: from.x + side * sign_x, y: from.y + side * sign_y }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Gesture, snap_angle};
    use crate::config::EditorTool;
    use crate::screen_tools::{MarkKind, Pixel, StillPoint, StillRect};

    const LOOK: (Pixel, f32) = (Pixel { red: 9, green: 8, blue: 7 }, 4.0);
    const STILL: (u32, u32) = (1000, 1000);

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    /// The mark of a drag of `tool` from `from` through `via` to the last point.
    fn drag(tool: EditorTool, line: bool, from: StillPoint, via: &[(f32, f32, bool)]) -> Option<MarkKind> {
        let mut gesture = Gesture::begin(tool, line, LOOK, STILL, from);
        via.iter().for_each(|(x, y, shift)| {
            gesture.drag(point(*x, *y), *shift);
        });
        gesture.kind()
    }

    #[test]
    fn a_pen_keeps_every_sample_and_a_click_is_a_dot() {
        let stroke = drag(EditorTool::Pen, false, point(10.0, 10.0), &[(12.0, 14.0, false), (20.0, 15.0, false)]);
        assert_eq!(stroke, Some(MarkKind::Pen { points: vec![point(10.0, 10.0), point(12.0, 14.0), point(20.0, 15.0)] }));
        let dot = drag(EditorTool::Pen, false, point(4.0, 4.0), &[]);
        assert_eq!(dot, Some(MarkKind::Pen { points: vec![point(4.0, 4.0)] }));
    }

    #[test]
    fn a_highlighter_needs_a_drag_and_shift_holds_either_stroke_straight_from_the_press() {
        assert_eq!(drag(EditorTool::Highlighter, false, point(4.0, 4.0), &[]), None);
        let held = drag(EditorTool::Highlighter, false, point(10.0, 10.0), &[(30.0, 14.0, false), (50.0, 12.0, true)]);
        assert_eq!(held, Some(MarkKind::Highlighter { points: vec![point(10.0, 10.0), point(10.0 + 40.0_f32.hypot(2.0), 10.0)] }));
        let down = drag(EditorTool::Pen, false, point(10.0, 10.0), &[(12.0, 40.0, true)]);
        let Some(MarkKind::Pen { points }) = down else { panic!("a pen stroke") };
        assert_eq!((points[0], points[1].x), (point(10.0, 10.0), 10.0), "nearly vertical: exactly vertical");
        let diagonal = drag(EditorTool::Pen, false, point(0.0, 0.0), &[(30.0, 28.0, true)]);
        let Some(MarkKind::Pen { points }) = diagonal else { panic!("a pen stroke") };
        assert!((points[1].x - points[1].y).abs() < 1e-4, "on the 45 degree line");
    }

    #[test]
    fn letting_go_of_shift_gives_the_free_stroke_back() {
        let mut gesture = Gesture::begin(EditorTool::Pen, false, LOOK, STILL, point(0.0, 0.0));
        gesture.drag(point(10.0, 3.0), false);
        assert!(gesture.drag(point(20.0, 6.0), true));
        assert!(gesture.drag(point(20.0, 6.0), false), "only the key changed");
        assert_eq!(gesture.kind(), Some(MarkKind::Pen { points: vec![point(0.0, 0.0), point(10.0, 3.0), point(20.0, 6.0)] }));
        assert!(!gesture.drag(point(20.0, 6.0), false), "nothing changed");
    }

    #[test]
    fn an_arrow_runs_from_the_press_to_the_pointer_and_shift_snaps_its_angle() {
        let free = drag(EditorTool::Arrow, false, point(10.0, 10.0), &[(60.0, 25.0, false)]);
        assert_eq!(free, Some(MarkKind::Arrow { from: point(10.0, 10.0), to: point(60.0, 25.0), line: false }));
        let line = drag(EditorTool::Arrow, true, point(10.0, 10.0), &[(60.0, 25.0, false)]);
        assert_eq!(line, Some(MarkKind::Arrow { from: point(10.0, 10.0), to: point(60.0, 25.0), line: true }));
        let snapped = drag(EditorTool::Arrow, false, point(10.0, 10.0), &[(60.0, 16.0, true)]);
        let Some(MarkKind::Arrow { to, .. }) = snapped else { panic!("an arrow") };
        assert_eq!(to.y, 10.0, "within 22 degrees of flat: flat");
        assert!((to.x - 10.0 - 50.0_f32.hypot(6.0)).abs() < 1e-3, "the length is the pointer's");
        assert_eq!(drag(EditorTool::Arrow, false, point(10.0, 10.0), &[(10.5, 10.5, false)]), None, "a click is no arrow");
    }

    #[test]
    fn a_box_spans_the_two_corners_either_way_and_shift_squares_it() {
        let free = drag(EditorTool::Rectangle, false, point(50.0, 40.0), &[(20.0, 10.0, false), (10.0, 30.0, false)]);
        assert_eq!(free, Some(MarkKind::Rectangle { bounds: rect(10.0, 30.0, 50.0, 40.0) }));
        let square = drag(EditorTool::Rectangle, false, point(50.0, 40.0), &[(10.0, 30.0, true)]);
        assert_eq!(square, Some(MarkKind::Rectangle { bounds: rect(10.0, 0.0, 50.0, 40.0) }), "the longer side, up and to the left");
        let circle = drag(EditorTool::Ellipse, false, point(10.0, 10.0), &[(30.0, 70.0, true)]);
        assert_eq!(circle, Some(MarkKind::Ellipse { bounds: rect(10.0, 10.0, 70.0, 70.0) }));
        assert_eq!(drag(EditorTool::Ellipse, false, point(10.0, 10.0), &[(10.0, 11.0, false)]), None, "a click is no ellipse");
    }

    #[test]
    fn a_step_lands_where_the_pointer_comes_up_and_the_other_tools_make_nothing() {
        assert_eq!(drag(EditorTool::Step, false, point(5.0, 5.0), &[(9.0, 7.0, false)]), Some(MarkKind::Step { centre: point(9.0, 7.0) }));
        for tool in [EditorTool::Select, EditorTool::Text, EditorTool::Crop] {
            assert_eq!(drag(tool, false, point(5.0, 5.0), &[(90.0, 70.0, false)]), None, "{tool:?}");
        }
    }

    #[test]
    fn a_hide_drag_is_a_solid_block_or_a_pixelated_region_between_its_corners_and_a_click_hides_nothing() {
        let hide = |block: Option<u32>, via: &[(f32, f32, bool)]| {
            let mut gesture = Gesture::begin(EditorTool::Hide, false, LOOK, STILL, point(50.0, 40.0)).pixelating(block);
            via.iter().for_each(|(x, y, shift)| {
                gesture.drag(point(*x, *y), *shift);
            });
            gesture.kind()
        };
        let bounds = rect(10.0, 30.0, 50.0, 40.0);
        assert_eq!(hide(None, &[(10.0, 30.0, false)]), Some(MarkKind::Solid { bounds }));
        assert_eq!(hide(Some(12), &[(10.0, 30.0, false)]), Some(MarkKind::Mosaic { bounds, block: 12 }));
        assert_eq!(hide(None, &[(50.5, 40.5, false)]), None, "a click");
        let mut other = Gesture::begin(EditorTool::Rectangle, false, LOOK, STILL, point(0.0, 0.0)).pixelating(Some(8));
        other.drag(point(30.0, 30.0), false);
        assert!(matches!(other.kind(), Some(MarkKind::Rectangle { .. })), "only Hide reads the block");
    }

    #[test]
    fn the_angle_snaps_to_the_nearest_eighth_turn_in_every_direction() {
        let origin = point(500.0, 500.0);
        let limit = (1000.0, 1000.0);
        for (to, wanted) in [((10.0, 1.0), (10.0, 0.0)), ((-10.0, 1.0), (-10.0, 0.0)), ((1.0, 10.0), (0.0, 10.0)), ((1.0, -10.0), (0.0, -10.0))] {
            let got = snap_angle(origin, point(500.0 + to.0, 500.0 + to.1), limit);
            let (x, y) = (got.x - 500.0, got.y - 500.0);
            assert!((x - wanted.0).abs() < 0.2 && (y - wanted.1).abs() < 0.2, "{to:?} -> {got:?}");
        }
        let corner = snap_angle(origin, point(490.0, 491.0), limit);
        assert!(((corner.x - 500.0) - (corner.y - 500.0)).abs() < 1e-3 && corner.x < 500.0, "up and left");
        assert_eq!(snap_angle(origin, origin, limit), origin);
    }

    #[test]
    fn shift_never_takes_a_mark_off_the_still() {
        let near_edge = |tool, from: (f32, f32), to: (f32, f32)| {
            let mut gesture = Gesture::begin(tool, false, LOOK, (100, 80), point(from.0, from.1));
            gesture.drag(point(to.0, to.1), true);
            gesture.kind()
        };
        let Some(MarkKind::Arrow { to, .. }) = near_edge(EditorTool::Arrow, (95.0, 40.0), (140.0, 0.0)) else { panic!("an arrow") };
        assert!((to.x - 100.0).abs() < 1e-3 && (to.y - 35.0).abs() < 1e-3, "the diagonal is cut short by the right edge: {to:?}");
        let Some(MarkKind::Arrow { to, .. }) = near_edge(EditorTool::Arrow, (50.0, 40.0), (120.0, 41.0)) else { panic!("an arrow") };
        assert!((to.x - 100.0).abs() < 1e-3 && to.y == 40.0, "an axis run ends on the edge: {to:?}");
        let square = near_edge(EditorTool::Rectangle, (60.0, 50.0), (100.0, 0.0));
        assert_eq!(square, Some(MarkKind::Rectangle { bounds: rect(60.0, 10.0, 100.0, 50.0) }), "the side of 50 is cut to the 40 left to the right");
        let circle = near_edge(EditorTool::Ellipse, (10.0, 10.0), (0.0, 90.0));
        assert_eq!(circle, Some(MarkKind::Ellipse { bounds: rect(0.0, 10.0, 10.0, 20.0) }), "10 room to the left");
        let Some(MarkKind::Pen { points }) = near_edge(EditorTool::Pen, (95.0, 70.0), (100.0, 80.0)) else { panic!("a pen stroke") };
        assert!(points[1].x <= 100.0 && points[1].y <= 80.0, "{points:?}");
    }

    #[test]
    fn the_mark_keeps_the_ink_and_width_of_the_press() {
        let mut gesture = Gesture::begin(EditorTool::Rectangle, false, LOOK, STILL, point(10.0, 10.0));
        gesture.drag(point(40.0, 40.0), false);
        let made = gesture.made().expect("a rectangle");
        assert_eq!((made.ink, made.width), LOOK);
    }
}
