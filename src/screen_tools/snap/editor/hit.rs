//! What lies under a point: the handle of a selected mark, else the topmost
//! mark. Every test takes a slack in still pixels, so a thin stroke is easy to
//! land on whatever the zoom. Arrows carry two handles, boxes eight, and a
//! text two at its sides, which set the width its lines wrap at, its height
//! being its text's; a pen stroke, a highlighter stroke or a step badge moves
//! whole and carries none. Each handle shows the pointer its own shape.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::grip_shape::GripShape;
use super::mark::{Mark, MarkId, MarkKind};
use super::simplify::distance_to_line;
use super::still::{StillPoint, StillRect};

/// A grip on a selected mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Start,
    End,
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

/// What a point landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Handle(MarkId, Handle),
    Body(MarkId),
}

/// The grips of `mark` and where each sits.
pub fn handles(mark: &Mark) -> Vec<(Handle, StillPoint)> {
    match &mark.kind {
        MarkKind::Arrow { from, to, .. } => vec![(Handle::Start, *from), (Handle::End, *to)],
        MarkKind::Rectangle { bounds } | MarkKind::Ellipse { bounds } | MarkKind::Solid { bounds } | MarkKind::Mosaic { bounds, .. } => {
            let (middle_x, middle_y) = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
            let at = |x, y| StillPoint { x, y };
            vec![
                (Handle::TopLeft, at(bounds.left, bounds.top)),
                (Handle::Top, at(middle_x, bounds.top)),
                (Handle::TopRight, at(bounds.right, bounds.top)),
                (Handle::Right, at(bounds.right, middle_y)),
                (Handle::BottomRight, at(bounds.right, bounds.bottom)),
                (Handle::Bottom, at(middle_x, bounds.bottom)),
                (Handle::BottomLeft, at(bounds.left, bounds.bottom)),
                (Handle::Left, at(bounds.left, middle_y)),
            ]
        }
        MarkKind::Text { bounds, .. } => {
            let middle_y = (bounds.top + bounds.bottom) / 2.0;
            vec![(Handle::Right, StillPoint { x: bounds.right, y: middle_y }), (Handle::Left, StillPoint { x: bounds.left, y: middle_y })]
        }
        MarkKind::Pen { .. } | MarkKind::Highlighter { .. } | MarkKind::Step { .. } => Vec::new(),
    }
}

/// The shape the pointer shows over `handle`: the arrows of the way its side
/// or corner moves, and the move cross for an arrow's end, which goes any way.
pub fn grip_shape_of(handle: Handle) -> GripShape {
    match handle {
        Handle::Left | Handle::Right => GripShape::Horizontal,
        Handle::Top | Handle::Bottom => GripShape::Vertical,
        Handle::TopLeft | Handle::BottomRight => GripShape::NwSe,
        Handle::TopRight | Handle::BottomLeft => GripShape::NeSw,
        Handle::Start | Handle::End => GripShape::Move,
    }
}

/// The mark with `handle` pulled to `to`. A box dragged past its opposite
/// edge flips instead of turning inside out.
pub fn dragged(mark: &Mark, handle: Handle, to: StillPoint) -> Mark {
    if let MarkKind::Arrow { from, to: end, line } = &mark.kind {
        let (from, end) = match handle {
            Handle::Start => (to, *end),
            _ => (*from, to),
        };
        return Mark { kind: MarkKind::Arrow { from, to: end, line: *line }, ..mark.clone() };
    }
    let frame = mark.frame();
    let (mut left, mut top, mut right, mut bottom) = (frame.left, frame.top, frame.right, frame.bottom);
    match handle {
        Handle::TopLeft | Handle::Left | Handle::BottomLeft => left = to.x,
        Handle::TopRight | Handle::Right | Handle::BottomRight => right = to.x,
        _ => {}
    }
    match handle {
        Handle::TopLeft | Handle::Top | Handle::TopRight => top = to.y,
        Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => bottom = to.y,
        _ => {}
    }
    mark.fitted(StillRect::from_corners(StillPoint { x: left, y: top }, StillPoint { x: right, y: bottom }))
}

/// `hit_during` of a still, where every mark counts.
#[cfg(test)]
pub fn hit(marks: &[Arc<Mark>], selected: &[MarkId], at: StillPoint, slack: f32) -> Option<Hit> {
    hit_during(marks, selected, at, slack, None)
}

/// The handle of a selected mark within `slack` of `at`, else the topmost mark
/// whose body is, over a recording at `ms`: a mark that does not show then is
/// neither grabbed by a handle nor landed on. With no time every mark counts.
/// Marks later in the order lie above earlier ones.
pub fn hit_during(marks: &[Arc<Mark>], selected: &[MarkId], at: StillPoint, slack: f32, ms: Option<u64>) -> Option<Hit> {
    let shown = |mark: &&Arc<Mark>| ms.is_none_or(|ms| mark.shows_at(ms));
    for mark in marks.iter().rev().filter(&shown).filter(|mark| selected.contains(&mark.id)) {
        // A box too small to hold two grips apart keeps its inside for moving.
        let frame = mark.frame();
        let crowded = !matches!(mark.kind, MarkKind::Arrow { .. }) && (frame.width() < 2.0 * slack || frame.height() < 2.0 * slack) && frame.contains(at);
        if crowded {
            continue;
        }
        // A narrow text's middle third is its body, so it can still be moved.
        let text_middle = matches!(mark.kind, MarkKind::Text { .. }) && frame.contains(at);
        for (handle, place) in handles(mark) {
            let middle = text_middle && (place.x - at.x).abs() > frame.width() / 3.0;
            if !middle && (place.x - at.x).hypot(place.y - at.y) <= slack {
                return Some(Hit::Handle(mark.id, handle));
            }
        }
    }
    marks.iter().rev().filter(&shown).find(|mark| on_body(mark, at, slack)).map(|mark| Hit::Body(mark.id))
}

/// Whether `at` is inside the triangle or within `slack` of one of its sides.
fn on_triangle(at: StillPoint, corners: [StillPoint; 3], slack: f32) -> bool {
    let side = |from: StillPoint, to: StillPoint| (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x);
    let signs = [side(corners[0], corners[1]), side(corners[1], corners[2]), side(corners[2], corners[0])];
    let inside = signs.iter().all(|sign| *sign >= 0.0) || signs.iter().all(|sign| *sign <= 0.0);
    inside || (0..3).any(|index| distance_to_line(at, corners[index], corners[(index + 1) % 3]) <= slack)
}

/// Whether `at` is on the mark's drawn shape, outlines by their stroke.
fn on_body(mark: &Mark, at: StillPoint, slack: f32) -> bool {
    if !mark.bounds().inflated(slack).contains(at) {
        return false;
    }
    let reach = mark.width / 2.0 + slack;
    match &mark.kind {
        MarkKind::Pen { points } | MarkKind::Highlighter { points } => match points.as_slice() {
            [only] => (only.x - at.x).hypot(only.y - at.y) <= reach,
            _ => points.windows(2).any(|pair| distance_to_line(at, pair[0], pair[1]) <= reach),
        },
        MarkKind::Arrow { from, to, .. } => {
            distance_to_line(at, *from, *to) <= reach || mark.head().is_some_and(|[tip, left, right]| on_triangle(at, [tip, left, right], slack))
        }
        MarkKind::Rectangle { bounds } => bounds.inflated(slack).contains(at) && !bounds.inflated(-(mark.width + slack)).contains(at),
        MarkKind::Ellipse { bounds } => {
            // The stroke lies inside the bounds, its centre line half a width in.
            let (outer_x, outer_y) = (bounds.width() / 2.0, bounds.height() / 2.0);
            let (offset_x, offset_y) = (at.x - (bounds.left + outer_x), at.y - (bounds.top + outer_y));
            let (radius_x, radius_y) = (outer_x - mark.width / 2.0, outer_y - mark.width / 2.0);
            if radius_x <= 0.0 || radius_y <= 0.0 {
                // The stroke fills it: a solid ellipse.
                let (across_x, across_y) = (outer_x.max(f32::EPSILON), outer_y.max(f32::EPSILON));
                return (offset_x / across_x).hypot(offset_y / across_y) <= 1.0 + slack / across_x.min(across_y).max(1.0);
            }
            ((offset_x / radius_x).hypot(offset_y / radius_y) - 1.0).abs() * radius_x.min(radius_y) <= reach
        }
        MarkKind::Text { bounds, .. } | MarkKind::Solid { bounds } | MarkKind::Mosaic { bounds, .. } => bounds.inflated(slack).contains(at),
        MarkKind::Step { centre } => (centre.x - at.x).hypot(centre.y - at.y) <= mark.width + slack,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Handle, Hit, dragged, handles, hit, hit_during};
    use crate::screen_tools::session::frame_set::Pixel;
    use crate::screen_tools::snap::editor::mark::{Mark, MarkId, MarkKind, TimeSpan};
    use crate::screen_tools::snap::editor::still::{StillPoint, StillRect};

    const INK: Pixel = Pixel { red: 1, green: 2, blue: 3 };

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    fn mark(id: u32, kind: MarkKind, width: f32) -> Arc<Mark> {
        Arc::new(Mark::new(MarkId(id), kind, INK, width))
    }

    #[test]
    fn the_topmost_mark_wins_where_two_overlap() {
        let marks = [mark(1, MarkKind::Solid { bounds: rect(0.0, 0.0, 50.0, 50.0) }, 1.0), mark(2, MarkKind::Mosaic { bounds: rect(20.0, 20.0, 80.0, 80.0), block: 8 }, 1.0)];
        assert_eq!(hit(&marks, &[], point(30.0, 30.0), 2.0), Some(Hit::Body(MarkId(2))));
        assert_eq!(hit(&marks, &[], point(5.0, 5.0), 2.0), Some(Hit::Body(MarkId(1))));
        assert_eq!(hit(&marks, &[], point(90.0, 90.0), 2.0), None);
    }

    #[test]
    fn a_mark_outside_its_span_is_neither_landed_on_nor_grabbed_and_the_one_under_it_is() {
        let timed = |id, from, to| {
            let kind = MarkKind::Solid { bounds: rect(0.0, 0.0, 50.0, 50.0) };
            Arc::new(Mark { span: TimeSpan::new(from, to, 10_000), ..Mark::new(MarkId(id), kind, INK, 1.0) })
        };
        let marks = [timed(1, 0, 10_000), timed(2, 2_000, 4_000)];
        let at = point(25.0, 25.0);
        assert_eq!(hit_during(&marks, &[], at, 2.0, Some(3_000)), Some(Hit::Body(MarkId(2))), "inside its span");
        assert_eq!(hit_during(&marks, &[], at, 2.0, Some(4_000)), Some(Hit::Body(MarkId(1))), "its end is outside it");
        assert_eq!(hit_during(&marks, &[], at, 2.0, Some(1_999)), Some(Hit::Body(MarkId(1))), "before it starts");
        assert_eq!(hit_during(&marks, &[MarkId(2)], point(50.0, 25.0), 3.0, Some(5_000)), Some(Hit::Body(MarkId(1))), "no grip of a hidden mark");
        assert_eq!(hit_during(&marks[1..], &[], at, 2.0, Some(5_000)), None);
        assert_eq!(hit_during(&marks[1..], &[], at, 2.0, None), Some(Hit::Body(MarkId(2))), "no time: every mark counts");
    }

    #[test]
    fn a_thin_stroke_is_landed_on_within_the_slack_and_not_beyond() {
        let marks = [mark(1, MarkKind::Pen { points: vec![point(0.0, 0.0), point(100.0, 0.0)] }, 2.0)];
        assert_eq!(hit(&marks, &[], point(50.0, 5.0), 4.0), Some(Hit::Body(MarkId(1))));
        assert_eq!(hit(&marks, &[], point(50.0, 5.1), 4.0), None);
    }

    #[test]
    fn a_hollow_rectangle_is_hit_on_its_edge_and_not_in_its_middle() {
        let marks = [mark(1, MarkKind::Rectangle { bounds: rect(0.0, 0.0, 100.0, 60.0) }, 4.0)];
        assert_eq!(hit(&marks, &[], point(1.0, 30.0), 2.0), Some(Hit::Body(MarkId(1))));
        assert_eq!(hit(&marks, &[], point(50.0, 30.0), 2.0), None);
    }

    #[test]
    fn an_ellipse_is_hit_on_its_curve() {
        let marks = [mark(1, MarkKind::Ellipse { bounds: rect(0.0, 0.0, 100.0, 100.0) }, 4.0)];
        assert_eq!(hit(&marks, &[], point(100.0, 50.0), 1.0), Some(Hit::Body(MarkId(1))));
        assert_eq!(hit(&marks, &[], point(50.0, 50.0), 1.0), None);
    }

    #[test]
    fn handles_are_two_for_an_arrow_or_a_text_eight_for_a_box_and_none_for_a_stroke_or_a_step() {
        let arrow = Mark::new(MarkId(1), MarkKind::Arrow { from: point(0.0, 0.0), to: point(9.0, 9.0), line: false }, INK, 3.0);
        let boxed = Mark::new(MarkId(2), MarkKind::Rectangle { bounds: rect(0.0, 0.0, 9.0, 9.0) }, INK, 3.0);
        let pen = Mark::new(MarkId(3), MarkKind::Pen { points: vec![point(0.0, 0.0), point(9.0, 9.0)] }, INK, 3.0);
        let light = Mark::new(MarkId(4), MarkKind::Highlighter { points: vec![point(0.0, 0.0), point(9.0, 9.0)] }, INK, 12.0);
        let badge = Mark::new(MarkId(5), MarkKind::Step { centre: point(4.0, 4.0) }, INK, 12.0);
        let text = Mark::new(MarkId(6), MarkKind::Text { bounds: rect(0.0, 0.0, 90.0, 30.0), text: "Hi".to_owned(), plate: true, wrap: None }, INK, 20.0);
        let counts = [&arrow, &boxed, &pen, &light, &badge, &text].map(|mark| handles(mark).len());
        assert_eq!(counts, [2, 8, 0, 0, 0, 2]);
        let marks = [Arc::new(text)];
        assert_eq!(hit(&marks, &[MarkId(6)], point(90.0, 30.0), 3.0), Some(Hit::Body(MarkId(6))), "a selected text's corner moves it");
        assert_eq!(hit(&marks, &[MarkId(6)], point(90.0, 15.0), 3.0), Some(Hit::Handle(MarkId(6), Handle::Right)), "its side sets the width");
    }

    #[test]
    fn a_narrow_text_keeps_its_middle_for_moving_and_its_grips_no_wider_than_a_box_s() {
        let narrow = Mark::new(MarkId(7), MarkKind::Text { bounds: rect(0.0, 0.0, 30.0, 24.0), text: "a".to_owned(), plate: true, wrap: None }, INK, 14.0);
        let boxed = Mark::new(MarkId(8), MarkKind::Rectangle { bounds: rect(100.0, 0.0, 130.0, 24.0) }, INK, 3.0);
        let marks = [Arc::new(narrow), Arc::new(boxed)];
        let selected = [MarkId(7), MarkId(8)];
        assert_eq!(hit(&marks, &selected, point(15.0, 12.0), 8.0), Some(Hit::Body(MarkId(7))), "under three grips wide: the middle moves it");
        assert_eq!(hit(&marks, &selected, point(6.0, 12.0), 8.0), Some(Hit::Handle(MarkId(7), Handle::Left)), "near its side, the grip");
        assert_eq!(hit(&marks, &selected, point(36.0, 12.0), 8.0), Some(Hit::Handle(MarkId(7), Handle::Right)), "outside, the grip's whole reach");
        assert_eq!(hit(&marks, &selected, point(39.0, 12.0), 8.0), None, "no wider than a box's grip");
        assert_eq!(hit(&marks, &selected, point(139.0, 12.0), 8.0), None, "the box's own reach");
        assert_eq!(hit(&marks, &selected, point(138.0, 12.0), 8.0), Some(Hit::Handle(MarkId(8), Handle::Right)));
    }

    #[test]
    fn each_grip_maps_to_the_cursor_of_the_way_it_drags() {
        use crate::screen_tools::snap::grip_shape::GripShape;
        let shapes = [
            (Handle::Left, GripShape::Horizontal),
            (Handle::Right, GripShape::Horizontal),
            (Handle::Top, GripShape::Vertical),
            (Handle::Bottom, GripShape::Vertical),
            (Handle::TopLeft, GripShape::NwSe),
            (Handle::BottomRight, GripShape::NwSe),
            (Handle::TopRight, GripShape::NeSw),
            (Handle::BottomLeft, GripShape::NeSw),
            (Handle::Start, GripShape::Move),
            (Handle::End, GripShape::Move),
        ];
        for (handle, shape) in shapes {
            assert_eq!(super::grip_shape_of(handle), shape, "{handle:?}");
        }
    }

    #[test]
    fn a_selected_mark_s_handle_wins_over_a_body_above_it() {
        let marks = [mark(1, MarkKind::Rectangle { bounds: rect(0.0, 0.0, 100.0, 100.0) }, 4.0), mark(2, MarkKind::Solid { bounds: rect(0.0, 0.0, 100.0, 100.0) }, 1.0)];
        assert_eq!(hit(&marks, &[MarkId(1)], point(100.0, 100.0), 3.0), Some(Hit::Handle(MarkId(1), Handle::BottomRight)));
        assert_eq!(hit(&marks, &[], point(100.0, 100.0), 3.0), Some(Hit::Body(MarkId(2))));
    }

    #[test]
    fn an_arrow_head_is_hit_as_its_triangle_and_not_past_the_tip() {
        let marks = [mark(1, MarkKind::Arrow { from: point(0.0, 50.0), to: point(100.0, 50.0), line: false }, 4.0)];
        assert_eq!(hit(&marks, &[], point(82.0, 56.0), 2.0), Some(Hit::Body(MarkId(1))), "on a wing");
        assert_eq!(hit(&marks, &[], point(106.0, 50.0), 2.0), None, "past the tip");
        assert_eq!(hit(&marks, &[], point(95.0, 56.0), 2.0), None, "beside the head, where a circle would reach");
    }

    #[test]
    fn a_tiny_selected_box_can_still_be_moved_from_inside() {
        let selected = [MarkId(1)];
        for kind in [MarkKind::Solid { bounds: rect(0.0, 0.0, 10.0, 10.0) }, MarkKind::Rectangle { bounds: rect(0.0, 0.0, 10.0, 10.0) }] {
            let marks = [mark(1, kind, 2.0)];
            assert_eq!(hit(&marks, &selected, point(5.0, 5.0), 12.0), Some(Hit::Body(MarkId(1))));
            assert_eq!(hit(&marks, &selected, point(9.0, 9.0), 12.0), Some(Hit::Body(MarkId(1))), "near a corner, inside");
            assert!(matches!(hit(&marks, &selected, point(14.0, 14.0), 12.0), Some(Hit::Handle(MarkId(1), _))), "outside, the grips answer");
        }
    }

    #[test]
    fn dragging_a_handle_moves_one_end_or_one_edge_and_flips_past_the_other() {
        let arrow = Mark::new(MarkId(1), MarkKind::Arrow { from: point(0.0, 0.0), to: point(10.0, 0.0), line: true }, INK, 3.0);
        assert_eq!(dragged(&arrow, Handle::End, point(4.0, 4.0)).kind, MarkKind::Arrow { from: point(0.0, 0.0), to: point(4.0, 4.0), line: true });
        let boxed = Mark::new(MarkId(2), MarkKind::Rectangle { bounds: rect(10.0, 10.0, 30.0, 30.0) }, INK, 3.0);
        assert_eq!(dragged(&boxed, Handle::Right, point(50.0, 99.0)).frame(), rect(10.0, 10.0, 50.0, 30.0));
        assert_eq!(dragged(&boxed, Handle::Left, point(40.0, 0.0)).frame(), rect(30.0, 10.0, 40.0, 30.0));
    }
}
