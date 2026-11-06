//! Smart selection's levels under the pointer, outer to inner: the window,
//! then the elements inside it, then the free rectangle a drag draws. The
//! outer level is the topmost window holding the point, or the screen where
//! no window is. Its elements are what holds the point inside it: the
//! controls UI Automation found where it answered for the window, the child
//! windows read at the freeze, and the visual boxes read from the frozen
//! screen once they are there. Each is cut to the outer level's frame, and
//! one under the size floor (32 x 20 DIP) is no element: the hover never
//! lights a glyph or a check box, but what holds it. Two
//! whose four sides lie within 3 DIP are one element: it keeps the name of
//! the one that has one (UI Automation's, then a child window's) and the
//! rectangle of a visual box, which is what the screen shows. One that
//! repeats the outer level is no element, and one that partly overlaps an
//! element already kept is dropped, so the elements nest strictly. They come
//! outermost first.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use super::super::session::frame_set::{VirtualPoint, VirtualRect};
use super::box_edges::dips_to_pixels;
use super::box_index::{SAME_BOX, SizeFloor, alike, holds};
use super::capture_kinds::Desk;
use super::control_roles::ControlRole;
use super::window_hits::{intersection, window_at};

/// What the outer level is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outer {
    /// A window, by its place in the window list.
    Window(usize),
    /// No window: the screen, by its place among the frames.
    Desktop(usize),
}

/// Where an element came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    /// A child window.
    Control,
    /// A box drawn on the frozen screen.
    VisualBox,
    /// A control UI Automation found, by its place in what it found.
    Automation(usize),
}

/// One control UI Automation found: where it is on the desktop, its name, its
/// role when it has one of Hexway's, and Windows' own word for its role, the
/// words empty when the app gives none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundArea {
    pub area: VirtualRect,
    pub name: String,
    pub role: Option<ControlRole>,
    pub windows_role: String,
}

/// What UI Automation found inside one window under one point, outermost
/// first. Read live, so a control may have moved since the freeze.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundElements {
    /// The window, by its handle's value.
    pub window: isize,
    pub elements: Vec<FoundArea>,
}

/// The levels under one point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    pub outer: Outer,
    pub outer_area: VirtualRect,
    /// The elements inside the outer level, outermost first.
    pub elements: Vec<(ElementKind, VirtualRect)>,
}

impl Levels {
    /// The area and the element at `depth`: 0 is the outer level, `None`
    /// for the element kind there. A depth past the last element is the last.
    pub fn at_depth(&self, depth: usize) -> (VirtualRect, Option<ElementKind>) {
        match depth.min(self.elements.len()) {
            0 => (self.outer_area, None),
            inner => {
                let (kind, area) = self.elements[inner - 1];
                (area, Some(kind))
            }
        }
    }

    /// The deepest depth there is.
    pub fn deepest(&self) -> usize {
        self.elements.len()
    }

    /// Hold `area`, an element of `kind` lit a moment ago, among these
    /// levels: one alike it (within `same` pixels) takes its rectangle back,
    /// else it joins them and any element partly overlapping it goes, so they
    /// still nest. Returns its depth; the outer level's own area is 0, and
    /// one outside it is not held.
    pub(super) fn hold(&mut self, kind: ElementKind, area: VirtualRect, same: i32) -> Option<usize> {
        if area == self.outer_area {
            return Some(0);
        }
        if !holds(self.outer_area, area) {
            return None;
        }
        match self.elements.iter().position(|(_, kept)| alike(*kept, area, same)) {
            Some(place) => self.elements[place].1 = area,
            None => {
                self.elements.retain(|(_, kept)| holds(*kept, area) || holds(area, *kept));
                self.elements.push((kind, area));
            }
        }
        self.elements.sort_by_key(|(_, kept)| Reverse(area_of(*kept)));
        self.elements.iter().position(|(_, kept)| *kept == area).map(|place| place + 1)
    }
}

/// The levels under `point`, or `None` off every screen. `found` is what UI
/// Automation last found, used only where it is about the window there.
pub fn levels_at<Pixels: AsRef<[u8]>>(desk: Desk<'_, Pixels>, found: Option<&FoundElements>, point: VirtualPoint) -> Option<Levels> {
    let frames = desk.frames.frames();
    let screen = frames.iter().position(|frame| frame.bounds().contains(point))?;
    let frame = &frames[screen];
    let (outer, outer_area, children, automation) = match window_at(desk.windows, point) {
        Some(window) => {
            let place = desk.windows.iter().position(|candidate| std::ptr::eq(candidate, window)).unwrap_or(0);
            let about = found.filter(|found| found.window == window.id()).map_or(&[][..], |found| &found.elements);
            let holding = about.iter().enumerate().filter(|(_, element)| element.area.contains(point));
            let automation: Vec<(usize, VirtualRect)> = holding.map(|(index, element)| (index, element.area)).collect();
            (Outer::Window(place), window.frame(), window.children_at(point), automation)
        }
        None => (Outer::Desktop(screen), frame.bounds(), Vec::new(), Vec::new()),
    };
    let boxes = desk.boxes.get(screen).map_or_else(Vec::new, |index| index.boxes_at(point));
    let same = dips_to_pixels(SAME_BOX, frame.dpi());
    let mut elements: Vec<(ElementKind, VirtualRect)> = Vec::new();
    // In the order of their names: the first kept of two alike is the one
    // that names it.
    let named = automation.into_iter().map(|(index, area)| (ElementKind::Automation(index), area));
    let candidates = named.chain(children.into_iter().map(|child| (ElementKind::Control, child)));
    for (kind, area) in candidates.chain(boxes.into_iter().map(|found| (ElementKind::VisualBox, found))) {
        keep(&mut elements, (outer_area, same, frame.dpi()), kind, area);
    }
    elements.sort_by_key(|(_, area)| Reverse(area_of(*area)));
    Some(Levels { outer, outer_area, elements })
}

/// Take `area` of `kind` among `elements`, cut to `outer_area`, on a screen
/// of `dpi`: as a new element where it nests with every one kept, as the
/// rectangle of the one it repeats (within `same` pixels) where it is a
/// visual box, and not at all under the size floor.
fn keep(elements: &mut Vec<(ElementKind, VirtualRect)>, (outer_area, same, dpi): (VirtualRect, i32, u32), kind: ElementKind, area: VirtualRect) {
    let floor = SizeFloor::default();
    let Some(area) = intersection(area, outer_area).filter(|area| floor.admits(*area, dpi) && !alike(*area, outer_area, same)) else {
        return;
    };
    let nests = |kept: &VirtualRect| holds(*kept, area) || holds(area, *kept);
    match elements.iter().position(|(_, kept)| alike(*kept, area, same)) {
        Some(repeated) => {
            let fits = elements.iter().enumerate().all(|(place, (_, kept))| place == repeated || nests(kept));
            if kind == ElementKind::VisualBox && fits {
                elements[repeated].1 = area;
            }
        }
        None if elements.iter().all(|(_, kept)| nests(kept)) => elements.push((kind, area)),
        None => {}
    }
}

/// How many pixels `rect` holds.
pub(super) fn area_of(rect: VirtualRect) -> i64 {
    (i64::from(rect.right) - i64::from(rect.left)) * (i64::from(rect.bottom) - i64::from(rect.top))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ElementKind, FoundArea, FoundElements, Levels, Outer, levels_at};
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
    use crate::screen_tools::snap::box_index::BoxIndex;
    use crate::screen_tools::snap::capture_kinds::Desk;
    use crate::screen_tools::snap::control_roles::ControlRole;
    use crate::screen_tools::snap::window_hits::HitWindow;
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// A grey screen at `dpi` with a teal window from 100 to 500 across and
    /// 100 to 400 down, an orange swatch in it from 150 to 250 and 150 to
    /// 230, and a thin orange rule from 300 to 400 at row 300 to 302.
    fn desk(dpi: u32) -> FrameSet<Vec<u8>> {
        let shapes = [
            (area(100, 100, 500, 400), TEAL),
            (area(150, 150, 250, 230), ORANGE),
            (area(300, 300, 400, 302), ORANGE),
        ];
        FrameSet::new(vec![painted((0, 0), (600, 500), dpi, GREY, &shapes)])
    }

    fn window(children: &[VirtualRect]) -> [HitWindow; 1] {
        [HitWindow::new(7, area(100, 100, 500, 400), children, true)]
    }

    /// The levels at `at` on the desk at `dpi`, its boxes read.
    fn levels(dpi: u32, windows: &[HitWindow], found: Option<&FoundElements>, at: VirtualPoint) -> Levels {
        let frames = desk(dpi);
        let boxes: Vec<BoxIndex> = frames.frames().iter().map(BoxIndex::new).collect();
        levels_at(Desk { frames: &frames, windows, boxes: &boxes }, found, at).expect("on a screen")
    }

    #[test]
    fn the_window_comes_first_then_its_child_then_the_visual_box_once_the_boxes_are_read() {
        let windows = window(&[area(120, 120, 300, 300)]);
        let levels = levels(96, &windows, None, point(200, 200));
        assert_eq!((levels.outer, levels.outer_area), (Outer::Window(0), area(100, 100, 500, 400)));
        let wanted = vec![(ElementKind::Control, area(120, 120, 300, 300)), (ElementKind::VisualBox, area(150, 150, 250, 230))];
        assert_eq!(levels.elements, wanted, "outermost first; the window's own box is the window");
        assert_eq!(levels.at_depth(0), (area(100, 100, 500, 400), None));
        assert_eq!(levels.at_depth(2), (area(150, 150, 250, 230), Some(ElementKind::VisualBox)));
        assert_eq!(levels.at_depth(9), levels.at_depth(2), "no step past the innermost");
        assert_eq!(levels.deepest(), 2);
        let frames = desk(96);
        let unread = levels_at(Desk { frames: &frames, windows: &windows, boxes: &[] }, None, point(200, 200));
        assert_eq!(unread.map(|levels| levels.elements), Some(vec![(ElementKind::Control, area(120, 120, 300, 300))]));
    }

    #[test]
    fn a_blank_page_a_thin_stroke_and_a_repeat_add_no_element() {
        let windows = window(&[]);
        assert!(levels(96, &windows, None, point(450, 120)).elements.is_empty(), "the blank page is the window: the quiet case");
        assert!(levels(96, &windows, None, point(350, 301)).elements.is_empty(), "two pixels tall is a stroke");
        let same = window(&[area(150, 150, 250, 230)]);
        let once = levels(96, &same, None, point(200, 200));
        assert_eq!(once.elements, [(ElementKind::Control, area(150, 150, 250, 230))], "listed once, as the child");
    }

    #[test]
    fn a_child_window_within_3_dip_of_a_box_is_one_element_named_by_the_child_with_the_box_s_rectangle() {
        let near = window(&[area(148, 149, 252, 231)]);
        assert_eq!(levels(96, &near, None, point(200, 200)).elements, [(ElementKind::Control, area(150, 150, 250, 230))]);
        let apart = window(&[area(146, 150, 250, 230)]);
        let two = vec![(ElementKind::Control, area(146, 150, 250, 230)), (ElementKind::VisualBox, area(150, 150, 250, 230))];
        assert_eq!(levels(96, &apart, None, point(200, 200)).elements, two, "4 DIP apart: two levels");
        let one = [(ElementKind::Control, area(150, 150, 250, 230))];
        assert_eq!(levels(144, &apart, None, point(200, 200)).elements, one, "3 DIP is 5 pixels at 150 percent");
        let edge = window(&[area(147, 150, 250, 230)]);
        assert_eq!(levels(96, &edge, None, point(200, 200)).elements, one, "exactly 3 DIP off is one");
    }

    #[test]
    fn a_named_control_and_a_child_window_2_dip_apart_keep_the_control_s_rectangle_with_no_box() {
        let control = FoundArea { area: area(122, 120, 300, 300), name: "Card".to_owned(), role: None, windows_role: String::new() };
        let found = FoundElements { window: 7, elements: vec![control] };
        let (frames, windows) = (desk(96), window(&[area(120, 120, 300, 300)]));
        let merged = levels_at(Desk { frames: &frames, windows: &windows, boxes: &[] }, Some(&found), point(200, 200));
        assert_eq!(merged.map(|levels| levels.elements), Some(vec![(ElementKind::Automation(0), area(122, 120, 300, 300))]));
    }

    #[test]
    fn a_check_box_under_the_size_floor_is_no_element_and_what_holds_it_is() {
        let shapes = [(area(100, 100, 500, 400), TEAL), (area(150, 150, 250, 230), ORANGE), (area(160, 160, 176, 176), GREY)];
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &shapes)]);
        let boxes: Vec<BoxIndex> = frames.frames().iter().map(BoxIndex::new).collect();
        let windows = window(&[area(160, 160, 176, 176)]);
        let levels = levels_at(Desk { frames: &frames, windows: &windows, boxes: &boxes }, None, point(168, 168));
        assert_eq!(levels.map(|levels| levels.elements), Some(vec![(ElementKind::VisualBox, area(150, 150, 250, 230))]));
    }

    #[test]
    fn a_box_partly_overlapping_a_child_window_is_dropped_so_the_levels_nest() {
        let windows = window(&[area(200, 120, 300, 300)]);
        assert_eq!(levels(96, &windows, None, point(220, 200)).elements, [(ElementKind::Control, area(200, 120, 300, 300))]);
    }

    #[test]
    fn an_element_reaching_outside_its_window_is_cut_to_it_and_a_child_outside_is_ignored() {
        // A window that covers only part of the swatch.
        let windows = [HitWindow::new(3, area(100, 100, 200, 400), &[area(300, 300, 400, 400)], true)];
        assert_eq!(levels(96, &windows, None, point(170, 200)).elements, [(ElementKind::VisualBox, area(150, 150, 200, 230))]);
        assert_eq!(levels(96, &windows, None, point(320, 320)).outer, Outer::Desktop(0));
    }

    #[test]
    fn ui_automation_s_controls_join_the_levels_by_size_and_name_a_child_window_s_rectangle() {
        let windows = window(&[area(120, 120, 300, 300)]);
        let named = |left, top, right, bottom| FoundArea {
            area: area(left, top, right, bottom),
            name: "Card".to_owned(),
            role: Some(ControlRole::Panel),
            windows_role: "pane".to_owned(),
        };
        let elements = vec![
            named(110, 110, 490, 390),
            named(120, 120, 300, 300),
            named(160, 160, 200, 200),
            named(400, 300, 450, 350),
            named(50, 50, 550, 450),
        ];
        let found = FoundElements { window: 7, elements };
        let merged = levels(96, &windows, Some(&found), point(170, 170));
        let wanted = vec![
            (ElementKind::Automation(0), area(110, 110, 490, 390)),
            (ElementKind::Automation(1), area(120, 120, 300, 300)),
            (ElementKind::VisualBox, area(150, 150, 250, 230)),
            (ElementKind::Automation(2), area(160, 160, 200, 200)),
        ];
        assert_eq!(merged.elements, wanted, "outermost first; the named one for the child's rectangle; none past the window");
        let elsewhere = FoundElements { window: 8, ..found.clone() };
        let other = levels(96, &windows, Some(&elsewhere), point(170, 170));
        assert_eq!(other, levels(96, &windows, None, point(170, 170)), "about another window");
        let away = levels(96, &windows, Some(&found), point(450, 120));
        assert_eq!(away.elements, [(ElementKind::Automation(0), area(110, 110, 490, 390))], "only what holds the point");
    }

    #[test]
    fn a_named_control_alike_a_box_keeps_its_name_and_takes_the_box_s_rectangle() {
        let control = FoundArea { area: area(151, 149, 249, 231), name: "Swatch".to_owned(), role: None, windows_role: String::new() };
        let found = FoundElements { window: 7, elements: vec![control] };
        let merged = levels(96, &window(&[area(150, 150, 250, 230)]), Some(&found), point(200, 200));
        assert_eq!(merged.elements,[(ElementKind::Automation(0), area(150, 150, 250, 230))], "UI Automation over the child and the box");
    }

    #[test]
    fn with_no_window_the_screen_is_the_outer_level_and_off_every_screen_there_is_none() {
        let on_screen = levels(96, &[], None, point(50, 50));
        assert_eq!((on_screen.outer, on_screen.outer_area), (Outer::Desktop(0), area(0, 0, 600, 500)));
        let frames = desk(96);
        assert!(levels_at(Desk { frames: &frames, windows: &[], boxes: &[] }, None, point(700, 50)).is_none());
    }
}
