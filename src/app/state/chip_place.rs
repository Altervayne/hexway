//! Where the run chip goes: centred on the Start button along the bar, just
//! off the bar on the side away from its edge (the window's own margin holds
//! it 8 DIP off), and kept inside the work area.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

/// The chip's window for a bar docked on `edge` at `bar`, its Start button
/// centred at `center`, inside `work_area`, `size` being the window's width
/// and height, all in physical pixels.
pub(super) fn chip_placement(
    edge: DockEdge,
    bar: ScreenRectangle,
    center: (i32, i32),
    work_area: ScreenRectangle,
    (width, height): (i32, i32),
) -> ScreenRectangle {
    let (left, top) = match edge {
        DockEdge::Bottom => (center.0 - width / 2, bar.top - height),
        DockEdge::Top => (center.0 - width / 2, bar.bottom),
        DockEdge::Left => (bar.right, center.1 - height / 2),
        DockEdge::Right => (bar.left - width, center.1 - height / 2),
    };
    let left = left.clamp(
        work_area.left,
        (work_area.right - width).max(work_area.left),
    );
    let top = top.clamp(
        work_area.top,
        (work_area.bottom - height).max(work_area.top),
    );
    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::chip_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    const SIZE: (i32, i32) = (200, 60);

    #[test]
    fn the_chip_sits_off_the_bar_on_every_edge() {
        let bottom = rectangle(0, 1040, 1920, 1080);
        let work = rectangle(0, 0, 1920, 1040);
        assert_eq!(
            chip_placement(DockEdge::Bottom, bottom, (400, 1060), work, SIZE),
            rectangle(300, 980, 500, 1040)
        );
        let top = rectangle(0, 0, 1920, 40);
        let work = rectangle(0, 40, 1920, 1080);
        assert_eq!(
            chip_placement(DockEdge::Top, top, (400, 20), work, SIZE),
            rectangle(300, 40, 500, 100)
        );
        let left = rectangle(0, 0, 48, 1080);
        let work = rectangle(48, 0, 1920, 1080);
        assert_eq!(
            chip_placement(DockEdge::Left, left, (24, 500), work, SIZE),
            rectangle(48, 470, 248, 530)
        );
        let right = rectangle(1872, 0, 1920, 1080);
        let work = rectangle(0, 0, 1872, 1080);
        assert_eq!(
            chip_placement(DockEdge::Right, right, (1896, 500), work, SIZE),
            rectangle(1672, 470, 1872, 530)
        );
    }

    #[test]
    fn the_chip_stays_inside_the_work_area() {
        let bottom = rectangle(0, 1040, 1920, 1080);
        let work = rectangle(0, 0, 1920, 1040);
        assert_eq!(
            chip_placement(DockEdge::Bottom, bottom, (20, 1060), work, SIZE),
            rectangle(0, 980, 200, 1040)
        );
        let left = rectangle(0, 0, 48, 1080);
        let work = rectangle(48, 0, 1920, 1080);
        assert_eq!(
            chip_placement(DockEdge::Left, left, (24, 1070), work, SIZE),
            rectangle(48, 1020, 248, 1080)
        );
    }
}
