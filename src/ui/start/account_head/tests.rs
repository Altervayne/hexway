//! The account head's geometry per layout: every rect, the avatar on its
//! axis, and what each layout costs the items against Compact.

// -- Crate Imports --
use super::{HeadGeometry, NameFace, break_name};
use crate::config::{AccountLayout, NotchSize};
use crate::render::LogicalRect;
use crate::ui::QuickAction;
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::start::geometry::{SIDE_WIDTH, start_size};
use crate::ui::start::side_panel::{AXIS, side_layout};

const ROWS: [u32; 4] = [6, 8, 10, 12];
const LAYOUTS: [AccountLayout; 7] = [
    AccountLayout::Compact,
    AccountLayout::Row,
    AccountLayout::TwoLines,
    AccountLayout::Stacked,
    AccountLayout::Notch,
    AccountLayout::InSearch,
    AccountLayout::Footer,
];

fn at(side_left: f32, [left, top, right, bottom]: [f32; 4]) -> LogicalRect {
    LogicalRect { left: side_left + left, top, right: side_left + right, bottom }
}

fn head(layout: AccountLayout) -> HeadGeometry {
    HeadGeometry::of(layout, NotchSize::Medium, 0.0, start_size(8).height)
}

fn action(label: &str) -> SideSlot {
    SideSlot::Action(SideTarget::Action { label: label.to_owned(), action: QuickAction::Lock })
}

fn icons() -> SideSlot {
    SideSlot::Icons((0..5).map(|index| SideTarget::Action { label: index.to_string(), action: QuickAction::Snip }).collect())
}

/// The fresh install's list: seven actions around a divider.
fn fresh() -> Vec<SideSlot> {
    let mut items: Vec<SideSlot> = ["a", "b", "c", "d"].map(action).into();
    items.push(SideSlot::Divider);
    items.extend(["e", "f", "g"].map(action));
    items
}

/// Eleven items: five actions, a divider, four actions, an icon row.
fn eleven() -> Vec<SideSlot> {
    let mut items: Vec<SideSlot> = ["a", "b", "c", "d", "e"].map(action).into();
    items.push(SideSlot::Divider);
    items.extend(["f", "g", "h", "i"].map(action));
    items.push(icons());
    items
}

/// The items shown (dividers apart) and the entries in "+N", at `rows`.
fn cost(layout: AccountLayout, items: &[SideSlot], rows: u32) -> (usize, usize) {
    let height = start_size(rows).height;
    let top = HeadGeometry::of(layout, NotchSize::Medium, 0.0, height).items_top;
    let placed = side_layout(items, height, top);
    let shown = placed.slots.iter().filter(|slot| items[slot.index] != SideSlot::Divider).count();
    (shown, placed.more.map_or(0, |more| more.count))
}

fn table(layout: AccountLayout, items: &[SideSlot]) -> [(usize, usize); 4] {
    ROWS.map(|rows| cost(layout, items, rows))
}

#[test]
fn each_panel_layout_sits_where_the_mockup_puts_it() {
    // plate, avatar (side, left, top), name, field, menu top, items top.
    let cases = [
        (AccountLayout::Compact, [12.0, 8.0, 244.0, 48.0], (28.0, 18.0, 14.0), [56.0, 8.0, 232.0, 48.0], [52.0, 14.0, 236.0, 42.0], 52.0, 64.0),
        (AccountLayout::Row, [4.0, 8.0, 244.0, 64.0], (40.0, 12.0, 16.0), [64.0, 8.0, 236.0, 64.0], [64.0, 20.0, 236.0, 52.0], 68.0, 80.0),
        (AccountLayout::TwoLines, [4.0, 8.0, 244.0, 60.0], (40.0, 12.0, 14.0), [64.0, 8.0, 236.0, 60.0], [64.0, 18.0, 236.0, 50.0], 64.0, 76.0),
        (AccountLayout::Stacked, [12.0, 8.0, 244.0, 116.0], (56.0, 100.0, 16.0), [20.0, 80.0, 236.0, 104.0], [16.0, 76.0, 240.0, 108.0], 120.0, 132.0),
        (AccountLayout::Notch, [12.0, 34.0, 244.0, 64.0], (56.0, 100.0, -28.0), [20.0, 36.0, 236.0, 60.0], [16.0, 32.0, 240.0, 64.0], 68.0, 76.0),
    ];
    for side_left in [0.0, 600.0] {
        for (layout, plate, (side, left, top), name, field, menu_top, items_top) in cases {
            let found = HeadGeometry::of(layout, NotchSize::Medium, side_left, 440.0);
            assert_eq!(found.plate, Some(at(side_left, plate)), "{layout:?} plate");
            assert_eq!(found.hit, at(side_left, plate), "{layout:?} hit");
            assert_eq!(found.avatar_side, side, "{layout:?} avatar side");
            let avatar = at(side_left, [left, top, left + side, top + side]);
            assert_eq!(found.avatar, avatar, "{layout:?} avatar");
            assert_eq!(found.name.map(|name| name.rect), Some(at(side_left, name)), "{layout:?} name");
            assert_eq!(found.field, at(side_left, field), "{layout:?} field");
            assert_eq!((found.menu.point.x, found.menu.point.y, found.menu.opens_up), (side_left + 12.0, menu_top, false));
            assert_eq!(found.items_top, items_top, "{layout:?} items top");
        }
    }
}

#[test]
fn compact_is_todays_head_and_its_items_start_where_they_always_did() {
    let found = head(AccountLayout::Compact);
    assert_eq!(found.items_top, 64.0);
    assert_eq!((found.overhang, found.bite), (0.0, None));
    assert_eq!((found.gear_left, found.power_left), (16.0, 64.0));
    let name = found.name.expect("a name");
    assert_eq!((name.face, name.lines, name.centred, name.sub_line), (NameFace::Compact, 1, false, false));
}

#[test]
fn name_faces_follow_the_layout() {
    let faces = |layout| {
        let name = head(layout).name.expect("a name");
        (name.face, name.lines, name.centred, name.sub_line)
    };
    assert_eq!(faces(AccountLayout::Row), (NameFace::Row, 2, false, false));
    assert_eq!(faces(AccountLayout::TwoLines), (NameFace::TwoLines, 1, false, true));
    assert_eq!(faces(AccountLayout::Stacked), (NameFace::Stacked, 1, true, false));
    assert_eq!(faces(AccountLayout::Notch), (NameFace::Stacked, 1, true, false));
}

#[test]
fn the_avatar_centres_on_the_axis_or_the_panel() {
    for layout in [AccountLayout::Compact, AccountLayout::Row, AccountLayout::TwoLines, AccountLayout::Footer] {
        let avatar = head(layout).avatar;
        assert_eq!((avatar.left + avatar.right) / 2.0, AXIS, "{layout:?}");
    }
    for layout in [AccountLayout::Stacked, AccountLayout::Notch] {
        let avatar = head(layout).avatar;
        assert_eq!((avatar.left + avatar.right) / 2.0, SIDE_WIDTH / 2.0, "{layout:?}");
    }
}

#[test]
fn the_notch_hangs_28_over_the_edge_with_a_bite_of_radius_32_on_the_panels_middle() {
    let found = HeadGeometry::of(AccountLayout::Notch, NotchSize::Medium, 600.0, 440.0);
    assert_eq!(found.overhang, 28.0);
    assert_eq!(found.avatar.top, -found.overhang);
    assert_eq!(found.bite, Some(LogicalRect { left: 696.0, top: -32.0, right: 760.0, bottom: 32.0 }));
    assert_eq!(found.avatar.top + found.avatar_side / 2.0, 0.0, "the avatar centres on the edge");
    for layout in LAYOUTS.into_iter().filter(|layout| *layout != AccountLayout::Notch) {
        let other = head(layout);
        assert_eq!((other.overhang, other.bite), (0.0, None), "{layout:?}");
    }
}

#[test]
fn in_search_and_footer_leave_the_side_head_empty_and_start_the_items_at_16() {
    for layout in [AccountLayout::InSearch, AccountLayout::Footer] {
        let found = head(layout);
        assert_eq!((found.plate, found.items_top), (None, 16.0), "{layout:?}");
    }
    let search = head(AccountLayout::InSearch);
    assert_eq!(search.avatar_side, 28.0);
    assert_eq!(search.avatar, LogicalRect { left: 272.0, top: 14.0, right: 300.0, bottom: 42.0 });
    assert_eq!(search.hit, search.avatar);
    assert_eq!(search.name, None);
    assert_eq!(search.field, LogicalRect { left: 304.0, top: 0.0, right: 840.0, bottom: 56.0 });
    assert_eq!((search.menu.point.x, search.menu.point.y, search.menu.opens_up), (268.0, 60.0, false));
    let right = HeadGeometry::of(AccountLayout::InSearch, NotchSize::Medium, 600.0, 440.0);
    assert_eq!((right.avatar.left, right.menu.point.x), (16.0, 12.0), "the column's left follows the side");
}

#[test]
fn footer_puts_the_account_on_the_foot_line_with_gear_and_power_moved_right() {
    let found = HeadGeometry::of(AccountLayout::Footer, NotchSize::Medium, 0.0, 440.0);
    let foot_top = 400.0;
    assert_eq!(found.hit, LogicalRect { left: 12.0, top: foot_top, right: 164.0, bottom: foot_top + 32.0 });
    assert_eq!(found.avatar, LogicalRect { left: 18.0, top: foot_top + 2.0, right: 46.0, bottom: foot_top + 30.0 });
    let name = found.name.expect("a name");
    assert_eq!(name.rect, LogicalRect { left: 56.0, top: foot_top, right: 160.0, bottom: foot_top + 32.0 });
    assert_eq!(found.field, LogicalRect { left: 54.0, top: foot_top, right: 162.0, bottom: foot_top + 32.0 });
    assert_eq!((found.gear_left, found.power_left), (172.0, 208.0));
    assert_eq!((found.menu.point.x, found.menu.point.y, found.menu.opens_up), (12.0, foot_top - 4.0, true));
}

#[test]
fn the_fresh_list_costs_only_stacked_at_six_rows() {
    let compact = table(AccountLayout::Compact, &fresh());
    assert_eq!(compact, [(7, 0); 4]);
    for layout in LAYOUTS {
        let found = table(layout, &fresh());
        let expected = if layout == AccountLayout::Stacked { [(4, 3), (7, 0), (7, 0), (7, 0)] } else { compact };
        assert_eq!(found, expected, "{layout:?}");
    }
}

#[test]
fn the_eleven_item_list_costs_rows_by_layout() {
    // (items shown, entries in "+N") at 6, 8, 10 and 12 rows.
    let pinned: [(AccountLayout, [(usize, usize); 4]); 7] = [
        (AccountLayout::Compact, [(6, 8), (8, 6), (10, 0), (10, 0)]),
        (AccountLayout::Row, [(6, 8), (8, 6), (10, 0), (10, 0)]),
        (AccountLayout::TwoLines, [(6, 8), (8, 6), (10, 0), (10, 0)]),
        (AccountLayout::Stacked, [(5, 9), (7, 7), (10, 0), (10, 0)]),
        (AccountLayout::Notch, [(6, 8), (8, 6), (10, 0), (10, 0)]),
        (AccountLayout::InSearch, [(7, 7), (10, 0), (10, 0), (10, 0)]),
        (AccountLayout::Footer, [(7, 7), (10, 0), (10, 0), (10, 0)]),
    ];
    for (layout, expected) in pinned {
        assert_eq!(table(layout, &eleven()), expected, "{layout:?}");
    }
}

#[test]
fn the_deltas_against_compact_are_the_rows_a_layout_takes_or_gives() {
    // Items shown less Compact's, at 6, 8, 10 and 12 rows.
    let deltas: [(AccountLayout, [i32; 4]); 7] = [
        (AccountLayout::Compact, [0, 0, 0, 0]),
        (AccountLayout::Row, [0, 0, 0, 0]),
        (AccountLayout::TwoLines, [0, 0, 0, 0]),
        (AccountLayout::Stacked, [-1, -1, 0, 0]),
        (AccountLayout::Notch, [0, 0, 0, 0]),
        (AccountLayout::InSearch, [1, 2, 0, 0]),
        (AccountLayout::Footer, [1, 2, 0, 0]),
    ];
    let base = table(AccountLayout::Compact, &eleven());
    for (layout, expected) in deltas {
        let found = table(layout, &eleven());
        let delta: [i32; 4] = std::array::from_fn(|index| found[index].0 as i32 - base[index].0 as i32);
        assert_eq!(delta, expected, "{layout:?}");
    }
}

#[test]
fn a_name_breaks_after_the_longest_run_of_whole_words_that_fits() {
    let width = |text: &str| text.chars().count() as f32 * 8.0;
    assert_eq!(break_name("Ada Lovelace", 200.0, width), ("Ada Lovelace", ""));
    assert_eq!(break_name("Ada Lovelace Byron", 60.0, width), ("Ada", "Lovelace Byron"));
    assert_eq!(break_name("Ada Lovelace Byron", 120.0, width), ("Ada Lovelace", "Byron"));
    assert_eq!(break_name("Extraordinarily Long", 40.0, width), ("Extraordinarily", "Long"));
    assert_eq!(break_name("  Ada   Lovelace  ", 80.0, width), ("Ada", "Lovelace"));
    assert_eq!(break_name("", 40.0, width), ("", ""));
}

#[test]
fn the_notch_moves_its_head_by_half_the_pictures_growth_and_medium_is_unchanged() {
    // Size: avatar side, overhang, bite radius, then the plate's, name's and
    // field's tops and bottoms, the menu's top and the items' top.
    let cases = [
        (NotchSize::Small, 44.0, 22.0, 26.0, [28.0, 58.0], [30.0, 54.0], [26.0, 58.0], 62.0, 70.0),
        (NotchSize::Medium, 56.0, 28.0, 32.0, [34.0, 64.0], [36.0, 60.0], [32.0, 64.0], 68.0, 76.0),
        (NotchSize::Large, 72.0, 36.0, 40.0, [42.0, 72.0], [44.0, 68.0], [40.0, 72.0], 76.0, 84.0),
    ];
    for (size, side, overhang, radius, [plate_top, plate_bottom], [name_top, name_bottom], [field_top, field_bottom], menu_top, items_top) in cases {
        let found = HeadGeometry::of(AccountLayout::Notch, size, 600.0, 440.0);
        assert_eq!((found.avatar_side, found.overhang), (side, overhang), "{size:?}");
        let middle = 600.0 + SIDE_WIDTH / 2.0;
        let avatar = LogicalRect { left: middle - side / 2.0, top: -overhang, right: middle + side / 2.0, bottom: side - overhang };
        assert_eq!(found.avatar, avatar, "{size:?}: half above the frame, on the panel's middle");
        let bite = LogicalRect { left: middle - radius, top: -radius, right: middle + radius, bottom: radius };
        assert_eq!(found.bite, Some(bite), "{size:?}: a 4 DIP ring around the avatar");
        assert_eq!(found.plate, Some(at(600.0, [12.0, plate_top, 244.0, plate_bottom])), "{size:?}");
        assert_eq!(found.name.map(|name| name.rect), Some(at(600.0, [20.0, name_top, 236.0, name_bottom])), "{size:?}");
        assert_eq!(found.field, at(600.0, [16.0, field_top, 240.0, field_bottom]), "{size:?}");
        assert_eq!((found.menu.point.y, found.items_top), (menu_top, items_top), "{size:?}");
    }
    for layout in LAYOUTS.into_iter().filter(|layout| *layout != AccountLayout::Notch) {
        let medium = HeadGeometry::of(layout, NotchSize::Medium, 600.0, 440.0);
        for size in [NotchSize::Small, NotchSize::Large] {
            assert_eq!(HeadGeometry::of(layout, size, 600.0, 440.0), medium, "{layout:?} ignores the notch's size");
        }
    }
}

#[test]
fn a_large_notch_costs_the_eleven_item_list_a_row_where_a_small_one_costs_none() {
    let at_size = |size| {
        ROWS.map(|rows| {
            let height = start_size(rows).height;
            let top = HeadGeometry::of(AccountLayout::Notch, size, 0.0, height).items_top;
            side_layout(&eleven(), height, top).slots.iter().filter(|slot| eleven()[slot.index] != SideSlot::Divider).count()
        })
    };
    let compact = table(AccountLayout::Compact, &eleven()).map(|(shown, _)| shown);
    assert_eq!(at_size(NotchSize::Small), compact);
    assert_eq!(at_size(NotchSize::Medium), compact);
    assert_eq!(at_size(NotchSize::Large), [5, 8, 10, 10], "one item fewer at six rows");
}
