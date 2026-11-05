//! Smart selection's levels under the pointer, outer to inner: the window,
//! then the elements inside it, then the free rectangle a drag draws. The
//! outer level is the topmost window holding the point, or the screen where
//! no window is. Its elements are the child windows holding the point, read
//! at the freeze, and the like-colour box under it: the runs of like pixels
//! through the point on both axes, read from the frozen screen. An element
//! outside its window's frame is ignored, as is one no smaller than the
//! window itself, one that repeats another, and one too thin to be more than
//! a stroke of text. Where UI Automation answered for the window, the
//! controls it found holding the point are elements too, its name for a
//! control winning over a child window of the same rectangle. Elements come
//! outermost first, so stepping in goes from the larger to the smaller and
//! never wraps.

// -- Crate Imports --
use super::super::edges::{Axis, run_through};
use super::super::session::frame_set::{FrameSet, VirtualPoint, VirtualRect};
use super::control_roles::ControlRole;
use super::window_hits::{HitWindow, intersection, window_at};

/// A like-colour box narrower or shorter than this, in pixels, is a stroke
/// of a glyph, not an element.
const SMALLEST_ELEMENT: i32 = 8;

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
    /// The like-colour box under the pointer.
    ColourBox,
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
}

/// The levels under `point`, or `None` off every screen. `found` is what UI
/// Automation last found, used only where it is about the window there.
pub fn levels_at<Pixels: AsRef<[u8]>>(
    frames: &FrameSet<Pixels>,
    windows: &[HitWindow],
    found: Option<&FoundElements>,
    point: VirtualPoint,
) -> Option<Levels> {
    let screen = frames.frames().iter().position(|frame| frame.bounds().contains(point))?;
    let frame = &frames.frames()[screen];
    let (outer, outer_area, children, automation) = match window_at(windows, point) {
        Some(window) => {
            let place = windows.iter().position(|candidate| std::ptr::eq(candidate, window)).unwrap_or(0);
            let about = found.filter(|found| found.window == window.id()).map_or(&[][..], |found| &found.elements);
            let holding = about.iter().enumerate().filter(|(_, element)| element.area.contains(point));
            let automation: Vec<(usize, VirtualRect)> = holding.map(|(index, element)| (index, element.area)).collect();
            (Outer::Window(place), window.frame(), window.children_at(point), automation)
        }
        None => (Outer::Desktop(screen), frame.bounds(), Vec::new(), Vec::new()),
    };
    let mut elements: Vec<(ElementKind, VirtualRect)> = Vec::new();
    let mut keep = |kind: ElementKind, area: VirtualRect| {
        let inside = area == intersection(area, outer_area).unwrap_or(outer_area) && area != outer_area;
        let new = !elements.iter().any(|(_, kept)| *kept == area);
        if inside && new {
            elements.push((kind, area));
        }
    };
    // UI Automation's first: of two elements with one rectangle, the first
    // kept is the one named.
    automation.into_iter().for_each(|(index, area)| keep(ElementKind::Automation(index), area));
    children.into_iter().for_each(|child| keep(ElementKind::Control, child));
    if let Some(found) = colour_box(frame, point).and_then(|found| intersection(found, outer_area)) {
        let wide = found.right - found.left >= SMALLEST_ELEMENT && found.bottom - found.top >= SMALLEST_ELEMENT;
        if wide {
            keep(ElementKind::ColourBox, found);
        }
    }
    elements.sort_by_key(|(_, area)| std::cmp::Reverse(area_of(*area)));
    Some(Levels { outer, outer_area, elements })
}

/// The box of like pixels round `point` on one screen: the run through it
/// across and the run through it down.
fn colour_box<Pixels: AsRef<[u8]>>(
    frame: &super::super::session::frame_set::Frame<Pixels>,
    point: VirtualPoint,
) -> Option<VirtualRect> {
    let across = run_through(frame, point, Axis::Horizontal)?;
    let down = run_through(frame, point, Axis::Vertical)?;
    Some(VirtualRect { left: across.start, top: down.start, right: across.end + 1, bottom: down.end + 1 })
}

fn area_of(rect: VirtualRect) -> i64 {
    (i64::from(rect.right) - i64::from(rect.left)) * (i64::from(rect.bottom) - i64::from(rect.top))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ElementKind, FoundArea, FoundElements, Levels, Outer, levels_at};
    use crate::screen_tools::snap::control_roles::ControlRole;
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::snap::window_hits::HitWindow;
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    /// A grey screen with a teal window from 100 to 500 across and 100 to
    /// 400 down, an orange swatch in it from 150 to 250 and 150 to 230, and
    /// a thin orange rule from 300 to 400 at row 300 to 302.
    fn desk() -> FrameSet<Vec<u8>> {
        let shapes = [
            (area(100, 100, 500, 400), TEAL),
            (area(150, 150, 250, 230), ORANGE),
            (area(300, 300, 400, 302), ORANGE),
        ];
        FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &shapes)])
    }

    fn window(children: &[VirtualRect]) -> [HitWindow; 1] {
        [HitWindow::new(7, area(100, 100, 500, 400), children, true)]
    }

    #[test]
    fn the_window_comes_first_then_its_child_then_the_colour_box_inside() {
        let windows = window(&[area(120, 120, 300, 300)]);
        let levels = levels_at(&desk(), &windows, None, point(200, 200)).expect("on a screen");
        assert_eq!((levels.outer, levels.outer_area), (Outer::Window(0), area(100, 100, 500, 400)));
        let wanted = vec![(ElementKind::Control, area(120, 120, 300, 300)), (ElementKind::ColourBox, area(150, 150, 250, 230))];
        assert_eq!(levels.elements, wanted, "outermost first");
        assert_eq!(levels.at_depth(0), (area(100, 100, 500, 400), None));
        assert_eq!(levels.at_depth(2), (area(150, 150, 250, 230), Some(ElementKind::ColourBox)));
        assert_eq!(levels.at_depth(9), levels.at_depth(2), "no step past the innermost");
        assert_eq!(levels.deepest(), 2);
    }

    #[test]
    fn a_colour_box_the_size_of_its_window_a_thin_stroke_and_a_repeat_are_no_elements() {
        let windows = window(&[]);
        let quiet = levels_at(&desk(), &windows, None, point(450, 120)).expect("on a screen");
        assert!(quiet.elements.is_empty(), "the blank page is the window: the quiet case");
        let rule = levels_at(&desk(), &windows, None, point(350, 301)).expect("on a screen");
        assert!(rule.elements.is_empty(), "two pixels tall is a stroke");
        let same = window(&[area(150, 150, 250, 230)]);
        let once = levels_at(&desk(), &same, None, point(200, 200)).expect("on a screen");
        assert_eq!(once.elements, [(ElementKind::Control, area(150, 150, 250, 230))], "listed once, as the child");
    }

    #[test]
    fn an_element_reaching_outside_its_window_is_cut_to_it_and_a_child_outside_is_ignored() {
        // A window that covers only part of the swatch.
        let windows = [HitWindow::new(3, area(100, 100, 200, 400), &[area(300, 300, 400, 400)], true)];
        let levels = levels_at(&desk(), &windows, None, point(170, 200)).expect("on a screen");
        assert_eq!(levels.elements, [(ElementKind::ColourBox, area(150, 150, 200, 230))]);
        assert!(levels_at(&desk(), &windows, None, point(320, 320)).is_some_and(|levels| levels.outer == Outer::Desktop(0)));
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
        let levels = levels_at(&desk(), &windows, Some(&found), point(170, 170)).expect("on a screen");
        let wanted = vec![
            (ElementKind::Automation(0), area(110, 110, 490, 390)),
            (ElementKind::Automation(1), area(120, 120, 300, 300)),
            (ElementKind::ColourBox, area(150, 150, 250, 230)),
            (ElementKind::Automation(2), area(160, 160, 200, 200)),
        ];
        assert_eq!(levels.elements, wanted, "outermost first; the named one for the child's rectangle; none past the window");
        let elsewhere = FoundElements { window: 8, ..found.clone() };
        let other = levels_at(&desk(), &windows, Some(&elsewhere), point(170, 170)).expect("on a screen");
        assert_eq!(other, levels_at(&desk(), &windows, None, point(170, 170)).expect("on a screen"), "about another window");
        let away = levels_at(&desk(), &windows, Some(&found), point(450, 120)).expect("on a screen");
        assert_eq!(away.elements, [(ElementKind::Automation(0), area(110, 110, 490, 390))], "only what holds the point");
    }

    #[test]
    fn with_no_window_the_screen_is_the_outer_level_and_off_every_screen_there_is_none() {
        let levels: Levels = levels_at(&desk(), &[], None, point(50, 50)).expect("on a screen");
        assert_eq!((levels.outer, levels.outer_area), (Outer::Desktop(0), area(0, 0, 600, 500)));
        assert!(levels_at(&desk(), &[], None, point(700, 50)).is_none());
    }
}
