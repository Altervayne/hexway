//! The tray's pieces that depend on the bar's edge: which way the chevron
//! points (away from the screen edge, toward it while the overflow is open)
//! and where an icon's unread-balloon dot sits (its far-side end corner, a
//! device pixel past the icon on each axis).

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::LogicalRect;

/// Which way a chevron points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChevronPoint {
    Up,
    Down,
    Left,
    Right,
}

/// The chevron's direction on a bar at `edge`: away from the screen edge,
/// or toward it while the overflow is `open`.
pub fn chevron_glyph_toward(edge: DockEdge, open: bool) -> ChevronPoint {
    let away = match edge {
        DockEdge::Bottom => ChevronPoint::Up,
        DockEdge::Top => ChevronPoint::Down,
        DockEdge::Left => ChevronPoint::Right,
        DockEdge::Right => ChevronPoint::Left,
    };
    if !open {
        return away;
    }
    match away {
        ChevronPoint::Up => ChevronPoint::Down,
        ChevronPoint::Down => ChevronPoint::Up,
        ChevronPoint::Left => ChevronPoint::Right,
        ChevronPoint::Right => ChevronPoint::Left,
    }
}

/// The unread dot's side.
const DOT: f32 = 4.0;

/// Where the unread dot of an icon drawn in `icon` sits on a bar at `edge`:
/// at the icon's end along the bar, on the side away from the screen edge,
/// `pixel` (one device pixel) past each of those two sides.
pub fn unread_dot(icon: LogicalRect, edge: DockEdge, pixel: f32) -> LogicalRect {
    let (left, top) = match edge {
        DockEdge::Bottom => (icon.right + pixel - DOT, icon.top - pixel),
        DockEdge::Top => (icon.right + pixel - DOT, icon.bottom + pixel - DOT),
        DockEdge::Left => (icon.right + pixel - DOT, icon.bottom + pixel - DOT),
        DockEdge::Right => (icon.left - pixel, icon.bottom + pixel - DOT),
    };
    LogicalRect { left, top, right: left + DOT, bottom: top + DOT }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChevronPoint, chevron_glyph_toward, unread_dot};
    use crate::config::DockEdge;
    use crate::render::LogicalRect;

    #[test]
    fn the_chevron_points_away_from_the_screen_edge_and_back_while_open() {
        let away: Vec<ChevronPoint> =
            [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right].map(|edge| chevron_glyph_toward(edge, false)).to_vec();
        assert_eq!(away, [ChevronPoint::Up, ChevronPoint::Down, ChevronPoint::Right, ChevronPoint::Left]);
        let open: Vec<ChevronPoint> =
            [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right].map(|edge| chevron_glyph_toward(edge, true)).to_vec();
        assert_eq!(open, [ChevronPoint::Down, ChevronPoint::Up, ChevronPoint::Left, ChevronPoint::Right]);
    }

    #[test]
    fn the_dot_sits_at_the_icon_s_far_side_end_corner_on_every_edge() {
        let icon = LogicalRect { left: 100.0, top: 10.0, right: 116.0, bottom: 26.0 };
        let bottom = unread_dot(icon, DockEdge::Bottom, 1.0);
        assert_eq!((bottom.left, bottom.top, bottom.right, bottom.bottom), (113.0, 9.0, 117.0, 13.0));
        let top = unread_dot(icon, DockEdge::Top, 1.0);
        assert_eq!((top.left, top.top), (113.0, 23.0), "below the icon on a top bar");
        let right = unread_dot(icon, DockEdge::Right, 1.0);
        assert_eq!((right.left, right.top), (99.0, 23.0), "toward the screen's inside, at the end below");
        let left = unread_dot(icon, DockEdge::Left, 1.0);
        assert_eq!((left.left, left.top), (113.0, 23.0));
    }
}
