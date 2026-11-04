//! Which window, and which parts of it, lie under a point of the frozen
//! desktop. The windows are read once at the freeze and held top first, so
//! the topmost window at a point is the first whose frame holds it. A child
//! rectangle is clipped to its window's frame when the window is made, since
//! a child can reach past the frame and what lies outside is not on the
//! frozen window. Windows that ask not to be captured are listed for a
//! region, so the person is told they will show blank.

// -- Crate Imports --
use crate::screen_tools::{VirtualPoint, VirtualRect};

/// One window as it was at the freeze.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitWindow {
    /// Identifies the window to the caller.
    id: isize,
    frame: VirtualRect,
    children: Vec<VirtualRect>,
    capturable: bool,
}

#[cfg_attr(not(test), expect(dead_code, reason = "no overlay hit-tests windows yet"))]
impl HitWindow {
    /// A window with `frame` and its child rectangles. Each child is cut to
    /// the frame, and one that leaves nothing is dropped.
    pub fn new(id: isize, frame: VirtualRect, children: &[VirtualRect], capturable: bool) -> HitWindow {
        let children = children.iter().filter_map(|child| intersection(frame, *child)).collect();
        HitWindow { id, frame, children, capturable }
    }

    pub fn id(&self) -> isize {
        self.id
    }

    pub fn frame(&self) -> VirtualRect {
        self.frame
    }

    /// Whether the window lets itself be captured.
    pub fn capturable(&self) -> bool {
        self.capturable
    }

    /// The child rectangles holding `point`, the outermost first: a larger
    /// one holds the smaller ones inside it, and equal ones keep the order
    /// they were read in.
    pub fn children_at(&self, point: VirtualPoint) -> Vec<VirtualRect> {
        let mut holding: Vec<VirtualRect> = self.children.iter().copied().filter(|child| child.contains(point)).collect();
        holding.sort_by_key(|child| std::cmp::Reverse(area_of(*child)));
        holding
    }
}

/// The topmost of `windows` (top first) whose frame holds `point`.
#[cfg_attr(not(test), expect(dead_code, reason = "no overlay hit-tests windows yet"))]
pub fn window_at(windows: &[HitWindow], point: VirtualPoint) -> Option<&HitWindow> {
    windows.iter().find(|window| window.frame.contains(point))
}

/// The windows that refuse capture and reach into `area`, top first.
#[cfg_attr(not(test), expect(dead_code, reason = "no overlay hit-tests windows yet"))]
pub fn uncapturable_in(windows: &[HitWindow], area: VirtualRect) -> Vec<&HitWindow> {
    windows
        .iter()
        .filter(|window| !window.capturable && intersection(window.frame, area).is_some())
        .collect()
}

/// The rectangle both `first` and `second` hold, or `None` when they share
/// no pixel.
fn intersection(first: VirtualRect, second: VirtualRect) -> Option<VirtualRect> {
    let shared = VirtualRect {
        left: first.left.max(second.left),
        top: first.top.max(second.top),
        right: first.right.min(second.right),
        bottom: first.bottom.min(second.bottom),
    };
    (shared.left < shared.right && shared.top < shared.bottom).then_some(shared)
}

fn area_of(rect: VirtualRect) -> i64 {
    (i64::from(rect.right) - i64::from(rect.left)) * (i64::from(rect.bottom) - i64::from(rect.top))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HitWindow, uncapturable_in, window_at};
    use crate::screen_tools::{VirtualPoint, VirtualRect};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn at(x: i32, y: i32) -> VirtualPoint {
        VirtualPoint { x, y }
    }

    #[test]
    fn the_topmost_window_holding_the_point_wins() {
        let windows = [
            HitWindow::new(1, area(100, 100, 300, 300), &[], true),
            HitWindow::new(2, area(0, 0, 400, 400), &[], true),
        ];
        assert_eq!(window_at(&windows, at(150, 150)).map(HitWindow::id), Some(1), "the front window");
        assert_eq!(window_at(&windows, at(50, 50)).map(HitWindow::id), Some(2));
        assert_eq!(window_at(&windows, at(300, 300)).map(HitWindow::id), Some(2), "right and bottom are outside");
        assert_eq!(window_at(&windows, at(400, 400)), None);
        assert_eq!(window_at(&[], at(0, 0)), None);
    }

    #[test]
    fn children_are_clipped_to_their_window() {
        let window = HitWindow::new(
            1,
            area(100, 100, 300, 300),
            &[area(50, 50, 150, 150), area(250, 250, 500, 500), area(0, 0, 90, 90), area(310, 100, 400, 200)],
            true,
        );
        assert_eq!(window.children_at(at(120, 120)), [area(100, 100, 150, 150)]);
        assert_eq!(window.children_at(at(280, 280)), [area(250, 250, 300, 300)]);
        assert!(window.children_at(at(80, 80)).is_empty(), "outside the frame, so outside the window");
        assert!(window.children_at(at(350, 150)).is_empty(), "a child wholly outside is dropped");
        assert!(window.children_at(at(200, 200)).is_empty());
    }

    #[test]
    fn children_come_outermost_first() {
        let window = HitWindow::new(
            1,
            area(0, 0, 100, 100),
            &[area(40, 40, 60, 60), area(0, 0, 100, 100), area(30, 30, 70, 70)],
            true,
        );
        assert_eq!(
            window.children_at(at(50, 50)),
            [area(0, 0, 100, 100), area(30, 30, 70, 70), area(40, 40, 60, 60)]
        );
    }

    #[test]
    fn windows_that_refuse_capture_are_found_in_an_area() {
        let windows = [
            HitWindow::new(1, area(0, 0, 50, 50), &[], false),
            HitWindow::new(2, area(60, 60, 200, 200), &[], true),
            HitWindow::new(3, area(100, 100, 300, 300), &[], false),
        ];
        let found: Vec<isize> = uncapturable_in(&windows, area(40, 40, 120, 120)).iter().map(|window| window.id()).collect();
        assert_eq!(found, [1, 3]);
        assert!(uncapturable_in(&windows, area(50, 0, 60, 60)).is_empty(), "touching is not reaching in");
        assert!(windows[1].capturable() && !windows[0].capturable());
        assert_eq!(windows[0].frame(), area(0, 0, 50, 50));
    }
}
