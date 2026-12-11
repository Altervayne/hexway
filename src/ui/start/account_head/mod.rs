//! Where the account sits in Start for each `AccountLayout`, pure, in DIPs
//! on the frame: the control's plate, the avatar, the name and its look, the
//! rename field, where the account's menu opens, and the top of the items
//! under it. Panel layouts hang off the side panel's left edge (their numbers
//! are in `seat`); "in search" sits in the search row and "footer" on the
//! foot line, so the side head is empty for both. The notch's avatar hangs
//! above the frame, `overhang` DIPs: half its side, which the notch's size
//! sets.

// Submodules.
mod seat;
#[cfg(test)]
mod tests;

// -- Crate Imports --
use self::seat::Seat;
use super::geometry::{COLUMN_WIDTH, SEARCH_HEIGHT, SIDE_INSET, SIDE_WIDTH};
use super::side_panel::{FOOT_FROM_BOTTOM, GEAR_LEFT, INNER_LEFT, NAME_LEFT, POWER_LEFT};
use crate::config::{AccountLayout, NotchSize};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widgets::AVATAR_SIDE;

/// The query's left edge in the search row.
const QUERY_LEFT: f32 = 48.0;
/// The foot line when the account joins it: the plate's and the name's
/// right edges, the field's two edges, Gear and Power's lefts, the height.
const FOOT_PLATE_RIGHT: f32 = 164.0;
const FOOT_NAME_RIGHT: f32 = 160.0;
const FOOT_FIELD_LEFT: f32 = 54.0;
const FOOT_FIELD_RIGHT: f32 = 162.0;
const FOOT_GEAR_LEFT: f32 = 172.0;
const FOOT_POWER_LEFT: f32 = 208.0;
const FOOT_HEIGHT: f32 = 32.0;
/// The notch's bite: a circle centred on the frame's top edge, on the
/// panel's middle, this much wider all round than the avatar it rings.
pub(in crate::ui::start) const BITE_GAP: f32 = 4.0;
/// The gap between the plate or row and the menu under it.
const MENU_GAP: f32 = 4.0;

/// How the name is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NameFace {
    /// One line, the head's regular name.
    Compact,
    /// Up to two lines, 16 over 22.
    Row,
    /// One line, 15 over 20, with the sub line under it.
    TwoLines,
    /// One line, centred, 18 over 24.
    Stacked,
}

/// The name's room and how it is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeadName {
    pub(super) rect: LogicalRect,
    pub(super) face: NameFace,
    pub(super) lines: u8,
    pub(super) centred: bool,
    /// Whether "Windows account" shows under the name.
    pub(super) sub_line: bool,
}

/// Where the account's menu opens from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MenuAnchor {
    pub(super) point: LogicalPoint,
    /// The menu grows upward from `point`, which is its bottom-left.
    pub(super) opens_up: bool,
}

/// Every rect the account's layout gives, in frame DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeadGeometry {
    pub(super) layout: AccountLayout,
    /// The plate drawn in the side panel's head; none when that head is
    /// empty (in search, footer).
    pub(super) plate: Option<LogicalRect>,
    /// What the account answers, wherever it sits.
    pub(super) hit: LogicalRect,
    /// The avatar's square slot, `avatar_side` wide and tall.
    pub(super) avatar: LogicalRect,
    pub(super) avatar_side: f32,
    /// The name; none when the search row's text greets instead.
    pub(super) name: Option<HeadName>,
    /// The rename field, over the name (in search, over the query).
    pub(super) field: LogicalRect,
    pub(super) menu: MenuAnchor,
    /// The top of the items, from the frame's top.
    pub(super) items_top: f32,
    /// How far the avatar hangs above the frame.
    pub(super) overhang: f32,
    /// The notch's bite: the circle's bounds, centred on the frame's top.
    pub(super) bite: Option<LogicalRect>,
    /// The lefts of Gear and Power on the foot line.
    pub(super) gear_left: f32,
    pub(super) power_left: f32,
}

impl HeadGeometry {
    /// The geometry of `layout`, the notch's picture `notch_size`, for a side
    /// panel whose left edge is at `side_left` in a frame `frame_height` tall.
    pub(super) fn of(layout: AccountLayout, notch_size: NotchSize, side_left: f32, frame_height: f32) -> HeadGeometry {
        let at = |[left, top, right, bottom]: [f32; 4]| LogicalRect {
            left: side_left + left,
            top,
            right: side_left + right,
            bottom,
        };
        let Some(seat) = Seat::of(layout, notch_size) else {
            return Self::away(layout, side_left, frame_height);
        };
        let (side, left, top) = seat.avatar;
        let plate = at(seat.plate);
        let bite = (seat.overhang > 0.0).then(|| {
            let middle = side_left + SIDE_WIDTH / 2.0;
            let radius = side / 2.0 + BITE_GAP;
            LogicalRect {
                left: middle - radius,
                top: -radius,
                right: middle + radius,
                bottom: radius,
            }
        });
        HeadGeometry {
            layout,
            plate: Some(plate),
            hit: plate,
            avatar: square(side_left + left, top, side),
            avatar_side: side,
            name: Some(HeadName {
                rect: at(seat.name),
                face: seat.face,
                lines: seat.lines,
                centred: seat.centred,
                sub_line: seat.sub_line,
            }),
            field: at(seat.field),
            menu: MenuAnchor {
                point: LogicalPoint { x: side_left + INNER_LEFT, y: seat.menu_top },
                opens_up: false,
            },
            items_top: seat.items_top,
            overhang: seat.overhang,
            bite,
            gear_left: side_left + GEAR_LEFT,
            power_left: side_left + POWER_LEFT,
        }
    }

    /// The layouts that leave the side head empty: in search puts the avatar
    /// in the search row, footer puts the account on the foot line.
    fn away(layout: AccountLayout, side_left: f32, frame_height: f32) -> HeadGeometry {
        let foot_top = frame_height - FOOT_FROM_BOTTOM;
        let column_left = if side_left > 0.0 { side_left - COLUMN_WIDTH } else { SIDE_WIDTH };
        let base = HeadGeometry {
            layout,
            plate: None,
            hit: LogicalRect::default(),
            avatar: LogicalRect::default(),
            avatar_side: AVATAR_SIDE,
            name: None,
            field: LogicalRect::default(),
            menu: MenuAnchor { point: LogicalPoint { x: 0.0, y: 0.0 }, opens_up: false },
            items_top: 16.0,
            overhang: 0.0,
            bite: None,
            gear_left: side_left + GEAR_LEFT,
            power_left: side_left + POWER_LEFT,
        };
        if layout == AccountLayout::InSearch {
            let avatar = square(column_left + SIDE_INSET, (SEARCH_HEIGHT - AVATAR_SIDE) / 2.0, AVATAR_SIDE);
            return HeadGeometry {
                hit: avatar,
                avatar,
                field: LogicalRect {
                    left: column_left + QUERY_LEFT,
                    top: 0.0,
                    right: column_left + COLUMN_WIDTH - SIDE_INSET,
                    bottom: SEARCH_HEIGHT,
                },
                menu: MenuAnchor {
                    point: LogicalPoint { x: column_left + INNER_LEFT, y: 60.0 },
                    opens_up: false,
                },
                ..base
            };
        }
        let foot = |left: f32, right: f32| LogicalRect {
            left: side_left + left,
            top: foot_top,
            right: side_left + right,
            bottom: foot_top + FOOT_HEIGHT,
        };
        HeadGeometry {
            hit: foot(INNER_LEFT, FOOT_PLATE_RIGHT),
            avatar: square(side_left + 18.0, foot_top + 2.0, AVATAR_SIDE),
            name: Some(HeadName {
                rect: foot(NAME_LEFT, FOOT_NAME_RIGHT),
                face: NameFace::Compact,
                lines: 1,
                centred: false,
                sub_line: false,
            }),
            field: foot(FOOT_FIELD_LEFT, FOOT_FIELD_RIGHT),
            menu: MenuAnchor {
                point: LogicalPoint { x: side_left + INNER_LEFT, y: foot_top - MENU_GAP },
                opens_up: true,
            },
            gear_left: side_left + FOOT_GEAR_LEFT,
            power_left: side_left + FOOT_POWER_LEFT,
            ..base
        }
    }
}

/// A `side` square at (`left`, `top`).
fn square(left: f32, top: f32, side: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right: left + side,
        bottom: top + side,
    }
}

/// A name split over two lines: the longest run of whole words that fits in
/// `room` by `measure`, then the rest, which the line below trims. One word
/// wider than the room stays alone on the first line. A name that fits has
/// no second line.
pub(super) fn break_name(name: &str, room: f32, measure: impl Fn(&str) -> f32) -> (&str, &str) {
    let name = name.trim();
    if measure(name) <= room {
        return (name, "");
    }
    let ends = || {
        name.split_whitespace()
            .map(|word| word.as_ptr() as usize - name.as_ptr() as usize + word.len())
    };
    let fitted = ends().take_while(|end| measure(&name[..*end]) <= room).last();
    let end = fitted.or_else(|| ends().next()).unwrap_or(name.len());
    (&name[..end], name[end..].trim_start())
}
