//! Where the lifted tray icon's window sits: centred on the pointer, or
//! riding above it on a Wide bar, kept inside the work area. When the room
//! above the pointer runs out, it sits as close above as fits, and below the
//! pointer when not even that fits. Pure, in physical pixels.

// -- Crate Imports --
use crate::platform::ScreenRectangle;
use crate::render::DpiScale;

/// How far above the pointer the icon's centre rides on a Wide bar, in DIPs.
const GRID_RISE: f32 = 40.0;

/// The rise in physical pixels at `dpi`: positive lifts the icon above the
/// pointer; zero off a Wide bar.
pub(super) fn ghost_rise(grid: bool, dpi: u32) -> i32 {
    if grid { DpiScale::from_dots_per_inch(dpi).logical_to_physical(GRID_RISE) } else { 0 }
}

/// The window of a `side` pixels square icon held at `point` with a `rise`,
/// inside `area`.
pub(super) fn ghost_place(point: (i32, i32), side: i32, rise: i32, area: ScreenRectangle) -> ScreenRectangle {
    let half = side / 2;
    let mut top = point.1 - rise - half;
    if rise > 0 && top < area.top {
        top = area.top;
        if top + side > point.1 {
            top = point.1;
        }
    }
    let top = top.clamp(area.top, (area.bottom - side).max(area.top));
    let left = (point.0 - half).clamp(area.left, (area.right - side).max(area.left));
    ScreenRectangle { left, top, right: left + side, bottom: top + side }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ghost_place, ghost_rise};
    use crate::platform::ScreenRectangle;

    const AREA: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1000, bottom: 800 };

    #[test]
    fn the_rise_lifts_only_on_a_grid_and_grows_with_the_scale() {
        assert_eq!(ghost_rise(true, 96), 40);
        assert_eq!(ghost_rise(true, 240), 100);
        assert_eq!(ghost_rise(false, 144), 0);
        assert!(ghost_rise(true, 120) > 0, "positive lifts");
    }

    #[test]
    fn on_a_grid_the_icon_rides_above_the_pointer() {
        let placed = ghost_place((500, 400), 32, 40, AREA);
        assert_eq!((placed.left, placed.top, placed.right, placed.bottom), (484, 344, 516, 376));
        assert!(placed.bottom < 400, "clear of the pointer's row");
        let level = ghost_place((500, 400), 32, 0, AREA);
        assert_eq!((level.top, level.bottom), (384, 416), "centred off a grid");
    }

    #[test]
    fn near_the_top_it_sits_as_close_above_as_fits_then_below() {
        let close = ghost_place((500, 50), 32, 40, AREA);
        assert_eq!((close.top, close.bottom), (0, 32), "as high as the work area lets it");
        let below = ghost_place((500, 20), 32, 40, AREA);
        assert_eq!((below.top, below.bottom), (20, 52), "no room above: under the pointer");
    }

    #[test]
    fn it_stays_inside_the_work_area_at_the_sides_and_the_bottom() {
        let corner = ghost_place((995, 795), 32, 40, AREA);
        assert_eq!((corner.left, corner.right), (968, 1000));
        assert!(corner.bottom <= 800 && corner.top >= 0);
        let left = ghost_place((3, 400), 32, 40, AREA);
        assert_eq!(left.left, 0);
    }
}
