//! Smart selection's steps through the levels under the pointer. The hover
//! lights the innermost level (none under the size floor is a level); the
//! wheel turned away and Page Up step out toward the window, the wheel
//! turned toward the person and Page Down step back in, neither past an end.
//! The first step out of the innermost passes every element under one and a
//! half times its area, such as the stroke a field is drawn in a few DIP
//! round its fill, so one notch always lights a visibly larger box. What is
//! lit stays lit while the pointer stays inside it in the same window after
//! a step out, and whenever the levels are read again under a pointer that
//! has not moved (a late answer, a new freeze), whether or not the levels
//! read there list it; leaving it lights the innermost again. A lit
//! element's plate stands under it where its label is above (`plate_room`),
//! read once per lit rectangle.

// -- Crate Imports --
use super::super::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
use super::box_edges::dips_to_pixels;
use super::box_index::SAME_BOX;
use super::capture_kinds::Desk;
use super::plate_room::ink_above;
use super::selection::{Selection, Taken, lit};
use super::smart_area::{Levels, area_of, levels_at};
use super::snap_tool::SnapTool;

/// The least growth of the first step out, in area, as a fraction: 3 / 2.
const FIRST_STEP_GROWTH: (i64, i64) = (3, 2);

/// Which level is lit and how it came to be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct LitLevel {
    /// The depth lit, 0 being the outer level.
    depth: usize,
    /// The person stepped away from the innermost.
    pub(super) stepped: bool,
    /// The last rectangle whose strip above was read for ink, and the answer.
    ink: Option<(VirtualRect, bool)>,
}

impl LitLevel {
    /// Forget the ink read: the frames under it changed.
    pub(super) fn frames_changed(&mut self) {
        self.ink = None;
    }
}

/// The depths the steps light, innermost first and ending at the outer
/// level, 0.
pub(super) fn rungs(levels: &Levels) -> Vec<usize> {
    let deepest = levels.deepest();
    if deepest == 0 {
        return vec![0];
    }
    let size = |depth: usize| area_of(levels.at_depth(depth).0);
    let (more, less) = FIRST_STEP_GROWTH;
    let first = (1..deepest).rev().find(|depth| size(*depth) * less >= size(deepest) * more).unwrap_or(0);
    std::iter::once(deepest).chain((0..=first).rev()).collect()
}

impl SnapTool {
    /// Region aims at `at`, `still` when the pointer has not moved: the
    /// levels under it are read again, and the innermost is lit unless what
    /// was lit holds there.
    pub(super) fn aim_region<Pixels: AsRef<[u8]>>(&mut self, at: VirtualPoint, desk: Desk<'_, Pixels>, still: bool) -> Option<Selection> {
        let holding = self.lit.stepped || still;
        let held = self.shown.as_ref().filter(|shown| holding && shown.area.contains(at)).map(|shown| (shown.taken, shown.area));
        let outer = self.levels.as_ref().map(|levels| levels.outer);
        self.levels = levels_at(desk, self.found.as_ref(), at);
        let same_window = self.levels.as_ref().map(|levels| levels.outer) == outer;
        let depth = held.filter(|_| same_window).and_then(|held| self.hold(held, at, desk.frames));
        let deepest = self.levels.as_ref().map_or(0, Levels::deepest);
        self.lit.stepped = self.lit.stepped && depth.is_some();
        self.lit.depth = depth.unwrap_or(deepest);
        self.lit_now(desk.frames)
    }

    /// Hold `area`, lit as `taken`, among the levels read at `at`. Returns
    /// its depth.
    fn hold<Pixels: AsRef<[u8]>>(&mut self, (taken, area): (Taken, VirtualRect), at: VirtualPoint, frames: &FrameSet<Pixels>) -> Option<usize> {
        let same = dips_to_pixels(SAME_BOX, frames.frame_holding(at)?.dpi());
        let levels = self.levels.as_mut()?;
        match taken {
            Taken::Element(kind) => levels.hold(kind, area, same),
            Taken::Window(_) | Taken::Desktop if area == levels.outer_area => Some(0),
            _ => None,
        }
    }

    /// What the levels light at the lit depth, its plate's place read from
    /// `frames` once per rectangle.
    pub(super) fn lit_now<Pixels: AsRef<[u8]>>(&mut self, frames: &FrameSet<Pixels>) -> Option<Selection> {
        let levels = self.levels.as_ref()?;
        let mut shown = lit(levels, self.lit.depth.min(levels.deepest()));
        shown.label_above = match self.lit.ink {
            Some((area, ink)) if area == shown.area => ink,
            _ => {
                let corner = VirtualPoint { x: shown.area.left, y: shown.area.top };
                let element = matches!(shown.taken, Taken::Element(_));
                let ink = element && frames.frame_holding(corner).is_some_and(|frame| ink_above(frame, shown.area));
                self.lit.ink = Some((shown.area, ink));
                ink
            }
        };
        Some(shown)
    }

    /// The levels under the pointer count more than one: there is a step.
    pub(super) fn can_step(&self) -> bool {
        self.levels.as_ref().is_some_and(|levels| levels.deepest() > 0)
    }

    /// Page Down or the wheel toward the person steps in, Page Up or the
    /// wheel away steps out, to the next level the steps light, neither past
    /// an end. Returns whether it moved.
    pub fn step<Pixels: AsRef<[u8]>>(&mut self, inward: bool, desk: Desk<'_, Pixels>) -> bool {
        let Some(levels) = self.levels.as_ref().filter(|_| self.aiming()) else {
            return false;
        };
        let (ladder, at) = (rungs(levels), self.lit.depth);
        let next = match inward {
            true => ladder.iter().copied().filter(|depth| *depth > at).min(),
            false => ladder.iter().copied().filter(|depth| *depth < at).max(),
        };
        let Some(depth) = next else {
            return false;
        };
        (self.lit.depth, self.lit.stepped) = (depth, depth != levels.deepest());
        self.shown = self.lit_now(desk.frames);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::rungs;
    use crate::screen_tools::session::frame_set::VirtualRect;
    use crate::screen_tools::snap::smart_area::{ElementKind, Levels, Outer};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn levels(elements: &[VirtualRect]) -> Levels {
        let elements = elements.iter().map(|element| (ElementKind::VisualBox, *element)).collect();
        Levels { outer: Outer::Window(0), outer_area: area(0, 0, 1000, 800), elements }
    }

    #[test]
    fn the_first_step_out_passes_a_box_under_one_and_a_half_times_the_innermost_s_area() {
        // A dialog, a panel, a field's stroke 4 pixels round the field, the field.
        let (dialog, panel, stroke, field) = (area(100, 100, 560, 460), area(120, 140, 532, 372), area(136, 196, 524, 240), area(140, 200, 520, 236));
        assert_eq!(rungs(&levels(&[dialog, panel, stroke, field])), [4, 2, 1, 0], "field, panel, dialog, window");
        assert_eq!(rungs(&levels(&[dialog, panel, field])), [3, 2, 1, 0], "nothing to pass");
        assert_eq!(rungs(&levels(&[stroke, field])), [2, 0], "only the window is larger enough");
        // 1.5 times exactly is a step.
        assert_eq!(rungs(&levels(&[area(0, 0, 150, 100), area(0, 0, 100, 100)])), [2, 1, 0]);
        assert_eq!(rungs(&levels(&[area(0, 0, 149, 100), area(0, 0, 100, 100)])), [2, 0]);
        assert_eq!(rungs(&levels(&[])), [0], "the window alone: no step");
    }

    #[test]
    fn a_held_element_keeps_its_rectangle_joins_the_levels_and_drops_what_overlaps_it() {
        let (panel, card, field) = (area(100, 100, 500, 400), area(110, 110, 300, 300), area(120, 120, 290, 160));
        let mut alike = levels(&[panel, area(111, 112, 299, 298)]);
        assert_eq!(alike.hold(ElementKind::Control, card, 3), Some(2), "the near-equal box gives its place back");
        assert_eq!(alike.elements, [(ElementKind::VisualBox, panel), (ElementKind::VisualBox, card)]);
        let mut absent = levels(&[panel, field, area(200, 150, 400, 350)]);
        assert_eq!(absent.hold(ElementKind::VisualBox, card, 3), Some(2), "added between the panel and the field");
        assert_eq!(absent.elements, [(ElementKind::VisualBox, panel), (ElementKind::VisualBox, card), (ElementKind::VisualBox, field)]);
        assert_eq!(absent.hold(ElementKind::VisualBox, area(0, 0, 1000, 800), 3), Some(0), "the window is the outer level");
        assert_eq!(absent.hold(ElementKind::VisualBox, area(900, 700, 1100, 900), 3), None, "outside the window");
    }
}
