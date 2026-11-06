//! Where the run chip goes: centred on the Start button along the bar, just
//! off the bar on the side away from its edge (the window's own margin holds
//! it 8 DIP off), and kept inside the work area; with no bar, in the work
//! area's bottom-right corner. A surface opened from the bar that would
//! overlap it moves off the bar past it instead; the chip's own menu opens
//! off its plate, on the side away from the bar.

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
    let left = left.clamp(work_area.left, (work_area.right - width).max(work_area.left));
    let top = top.clamp(work_area.top, (work_area.bottom - height).max(work_area.top));
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

/// The chip's window with no bar to sit by: in the bottom-right corner of
/// `work_area`, `size` being its width and height, in physical pixels. The
/// window's own margin holds the plate off the corner.
pub(super) fn chip_in_corner(work_area: ScreenRectangle, (width, height): (i32, i32)) -> ScreenRectangle {
    let left = (work_area.right - width).max(work_area.left);
    let top = (work_area.bottom - height).max(work_area.top);
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

/// A surface opened from the bar at `placement`, moved off the bar past the
/// chip at `chip` when the two would overlap, so neither covers the other;
/// kept inside `work_area`. All in physical pixels.
pub(super) fn clear_of_chip(
    edge: DockEdge,
    placement: ScreenRectangle,
    chip: Option<ScreenRectangle>,
    work_area: ScreenRectangle,
) -> ScreenRectangle {
    let Some(chip) = chip.filter(|chip| overlaps(*chip, placement)) else {
        return placement;
    };
    let (width, height) = (placement.width(), placement.height());
    let (left, top) = match edge {
        DockEdge::Bottom => (placement.left, chip.top - height),
        DockEdge::Top => (placement.left, chip.bottom),
        DockEdge::Left => (chip.right, placement.top),
        DockEdge::Right => (chip.left - width, placement.top),
    };
    let left = left.clamp(work_area.left, (work_area.right - width).max(work_area.left));
    let top = top.clamp(work_area.top, (work_area.bottom - height).max(work_area.top));
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

pub(super) fn overlaps(first: ScreenRectangle, second: ScreenRectangle) -> bool {
    first.left < second.right
        && second.left < first.right
        && first.top < second.bottom
        && second.top < first.bottom
}

/// The chip's plate inside its window at `window`, `margin` in from every
/// side, in physical pixels.
pub(super) fn chip_plate(window: ScreenRectangle, margin: i32) -> ScreenRectangle {
    ScreenRectangle {
        left: window.left + margin,
        top: window.top + margin,
        right: window.right - margin,
        bottom: window.bottom - margin,
    }
}

/// The chip's menu, `size` wide and high, centred on the chip's `plate` and
/// off it on the side away from a bar docked on `edge`, kept inside
/// `work_area`. All in physical pixels.
pub(super) fn chip_menu_placement(
    edge: DockEdge,
    plate: ScreenRectangle,
    work_area: ScreenRectangle,
    size: (i32, i32),
) -> ScreenRectangle {
    let center = ((plate.left + plate.right) / 2, (plate.top + plate.bottom) / 2);
    chip_placement(edge, plate, center, work_area, size)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chip_in_corner, chip_menu_placement, chip_placement, chip_plate, clear_of_chip};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    #[test]
    fn with_no_bar_the_chip_sits_in_the_work_area_s_bottom_right_corner() {
        let work_area = rectangle(0, 0, 1920, 1040);
        assert_eq!(chip_in_corner(work_area, SIZE), rectangle(1720, 980, 1920, 1040));
        let small = rectangle(100, 100, 150, 120);
        assert_eq!(chip_in_corner(small, SIZE), rectangle(100, 100, 300, 160), "never past its top left");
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

    #[test]
    fn a_surface_over_the_chip_moves_off_the_bar_past_it_and_one_clear_of_it_stays() {
        let work = rectangle(0, 0, 1920, 1040);
        let chip = rectangle(300, 980, 500, 1040);
        let card = rectangle(360, 840, 640, 1040);
        assert_eq!(
            clear_of_chip(DockEdge::Bottom, card, Some(chip), work),
            rectangle(360, 780, 640, 980)
        );
        let apart = rectangle(900, 840, 1180, 1040);
        assert_eq!(
            clear_of_chip(DockEdge::Bottom, apart, Some(chip), work),
            apart
        );
        assert_eq!(clear_of_chip(DockEdge::Bottom, card, None, work), card);
        let work = rectangle(48, 0, 1920, 1080);
        let chip = rectangle(48, 470, 248, 530);
        let card = rectangle(48, 400, 328, 600);
        assert_eq!(
            clear_of_chip(DockEdge::Left, card, Some(chip), work),
            rectangle(248, 400, 528, 600)
        );
    }

    const MENU: (i32, i32) = (200, 100);

    #[test]
    fn the_chip_s_plate_sits_its_margin_inside_its_window() {
        assert_eq!(chip_plate(rectangle(300, 980, 500, 1040), 8), rectangle(308, 988, 492, 1032));
    }

    #[test]
    fn the_chip_s_menu_opens_off_its_plate_away_from_the_bar_on_every_edge() {
        let bottom = rectangle(0, 0, 1920, 1040);
        let plate = rectangle(310, 990, 490, 1030);
        assert_eq!(chip_menu_placement(DockEdge::Bottom, plate, bottom, MENU), rectangle(300, 890, 500, 990));
        let top = rectangle(0, 40, 1920, 1080);
        let plate = rectangle(310, 50, 490, 90);
        assert_eq!(chip_menu_placement(DockEdge::Top, plate, top, MENU), rectangle(300, 90, 500, 190));
        let left = rectangle(48, 0, 1920, 1080);
        let plate = rectangle(58, 300, 98, 500);
        assert_eq!(chip_menu_placement(DockEdge::Left, plate, left, MENU), rectangle(98, 350, 298, 450));
        let right = rectangle(0, 0, 1872, 1080);
        let plate = rectangle(1822, 300, 1862, 500);
        assert_eq!(chip_menu_placement(DockEdge::Right, plate, right, MENU), rectangle(1622, 350, 1822, 450));
    }

    #[test]
    fn the_chip_s_menu_stays_inside_the_work_area() {
        let work = rectangle(0, 0, 1920, 1040);
        let at_the_corner = rectangle(10, 990, 90, 1030);
        assert_eq!(
            chip_menu_placement(DockEdge::Bottom, at_the_corner, work, MENU),
            rectangle(0, 890, 200, 990),
            "held in along the bar"
        );
        let short = rectangle(0, 0, 1920, 120);
        let plate = rectangle(310, 70, 490, 110);
        assert_eq!(
            chip_menu_placement(DockEdge::Bottom, plate, short, MENU),
            rectangle(300, 0, 500, 100),
            "held in away from the bar"
        );
        let work = rectangle(48, 0, 1920, 1080);
        let low = rectangle(58, 1000, 98, 1070);
        assert_eq!(chip_menu_placement(DockEdge::Left, low, work, MENU), rectangle(98, 980, 298, 1080));
    }
}
