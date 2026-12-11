//! The account in each layout Start draws: where its field, menu and plate
//! sit, where the items begin under it, the picture's decode size, and the
//! notch's avatar over the frame's edge.

use super::AccountView;
use super::account_tests::with_account;
use crate::config::{AccountLayout, NotchSize};
use crate::render::{DpiScale, LogicalPoint, LogicalRect, TextStyle};
use crate::ui::start::{AvatarPicture, IconOf, Start, Target};

fn in_layout(layout: AccountLayout) -> Start {
    let mut start = with_account(AccountView::default());
    start.account.layout = layout;
    start
}

fn side_left(start: &Start) -> f32 {
    start.geometry().side.left
}

fn rect([left, top, right, bottom]: [f32; 4], origin: f32) -> LogicalRect {
    LogicalRect { left: origin + left, top, right: origin + right, bottom }
}

#[test]
fn the_field_sits_over_the_name_of_each_layout() {
    let fields = [
        (AccountLayout::Compact, [52.0, 14.0, 236.0, 42.0]),
        (AccountLayout::Row, [64.0, 20.0, 236.0, 52.0]),
        (AccountLayout::TwoLines, [64.0, 18.0, 236.0, 50.0]),
        (AccountLayout::Stacked, [16.0, 76.0, 240.0, 108.0]),
        (AccountLayout::Notch, [16.0, 32.0, 240.0, 64.0]),
    ];
    for (layout, numbers) in fields {
        let start = in_layout(layout);
        assert_eq!(start.account_field_rect(), rect(numbers, side_left(&start)), "{layout:?}");
    }
}

#[test]
fn the_menu_opens_under_the_account_at_each_layouts_anchor() {
    let tops = [
        (AccountLayout::Compact, 52.0),
        (AccountLayout::Row, 68.0),
        (AccountLayout::TwoLines, 64.0),
        (AccountLayout::Stacked, 120.0),
        (AccountLayout::Notch, 68.0),
    ];
    for (layout, top) in tops {
        let mut start = in_layout(layout);
        start.open_account_menu(false);
        let anchor = start.arrange.menu.as_ref().expect("a menu").anchor;
        assert_eq!(anchor, LogicalPoint { x: side_left(&start) + 12.0, y: top }, "{layout:?}");
    }
}

#[test]
fn the_account_answers_its_plate_and_the_items_begin_under_it() {
    let heads = [
        (AccountLayout::Compact, [12.0, 8.0, 244.0, 48.0], 64.0),
        (AccountLayout::Row, [4.0, 8.0, 244.0, 64.0], 80.0),
        (AccountLayout::TwoLines, [4.0, 8.0, 244.0, 60.0], 76.0),
        (AccountLayout::Stacked, [12.0, 8.0, 244.0, 116.0], 132.0),
        (AccountLayout::Notch, [12.0, 34.0, 244.0, 64.0], 76.0),
    ];
    for (layout, plate, items_top) in heads {
        let start = in_layout(layout);
        assert_eq!(start.side_place(Target::Account), Some(rect(plate, side_left(&start))), "{layout:?}");
        assert_eq!(start.side_layout().top, items_top, "{layout:?}");
    }
}

#[test]
fn the_head_gives_the_name_its_own_room_and_the_avatar_its_own_side() {
    let sides = [(AccountLayout::Compact, 28.0), (AccountLayout::Row, 40.0), (AccountLayout::TwoLines, 40.0), (AccountLayout::Stacked, 56.0), (AccountLayout::Notch, 56.0)];
    for (layout, side) in sides {
        let head = in_layout(layout).account_head();
        assert_eq!(head.avatar_side, side, "{layout:?}");
        assert_eq!((head.avatar.width(), head.avatar.height()), (side, side), "{layout:?}");
        let name = head.name.expect("a name").rect;
        let plate = head.plate.expect("a plate");
        assert!(plate.left <= name.left && name.right <= plate.right, "{layout:?} the name stays on the plate");
    }
}

#[test]
fn the_rename_field_types_larger_in_the_roomier_heads() {
    for (layout, style) in [
        (AccountLayout::Compact, TextStyle::Body),
        (AccountLayout::Row, TextStyle::Search),
        (AccountLayout::TwoLines, TextStyle::Search),
        (AccountLayout::Stacked, TextStyle::Search),
        (AccountLayout::Notch, TextStyle::Search),
    ] {
        let mut start = in_layout(layout);
        assert_eq!(start.field_text_style(), TextStyle::Body, "{layout:?} before it opens");
        start.begin_account_name(false);
        assert_eq!(start.field_text_style(), style, "{layout:?}");
        assert_eq!(start.name_field_rect(), Some(start.account_field_rect()), "{layout:?} the field sits where the head says");
    }
}

#[test]
fn the_notch_hangs_its_avatar_over_the_top_edge_in_a_bite_on_the_panels_middle() {
    let start = in_layout(AccountLayout::Notch);
    let left = side_left(&start);
    assert_eq!(start.notch_avatar(), Some(rect([100.0, -28.0, 156.0, 28.0], left)), "half above the frame");
    assert_eq!(start.notch_bite(), Some(rect([96.0, -32.0, 160.0, 32.0], left)), "a 4 DIP gap ring around it");
    assert_eq!(crate::ui::head_overhang(AccountLayout::Notch, NotchSize::Medium), 28.0);
    for layout in [AccountLayout::Compact, AccountLayout::Stacked, AccountLayout::Footer] {
        assert_eq!((in_layout(layout).notch_bite(), in_layout(layout).notch_avatar()), (None, None), "{layout:?}");
        for size in [NotchSize::Small, NotchSize::Medium, NotchSize::Large] {
            assert_eq!(crate::ui::head_overhang(layout, size), 0.0, "{layout:?} {size:?}");
        }
    }
}

#[test]
fn the_notch_hangs_half_its_picture_over_the_edge_at_each_size_and_its_bite_follows() {
    // Size, overhang, bite radius, items top.
    for (size, overhang, radius, items_top) in [
        (NotchSize::Small, 22.0, 26.0, 70.0),
        (NotchSize::Medium, 28.0, 32.0, 76.0),
        (NotchSize::Large, 36.0, 40.0, 84.0),
    ] {
        let mut start = in_layout(AccountLayout::Notch);
        start.account.notch_size = size;
        let middle = side_left(&start) + 128.0;
        let avatar = LogicalRect { left: middle - overhang, top: -overhang, right: middle + overhang, bottom: overhang };
        assert_eq!(start.notch_avatar(), Some(avatar), "{size:?}: half above the frame");
        let bite = LogicalRect { left: middle - radius, top: -radius, right: middle + radius, bottom: radius };
        assert_eq!(start.notch_bite(), Some(bite), "{size:?}: a 4 DIP gap ring around it");
        assert_eq!(crate::ui::head_overhang(AccountLayout::Notch, size), overhang, "{size:?}");
        assert_eq!(start.account_head().items_top, items_top, "{size:?}");
    }
}

#[test]
fn the_footer_account_answers_on_the_foot_line_beside_gear_and_power() {
    let start = in_layout(AccountLayout::Footer);
    let (left, foot_top) = (side_left(&start), start.size.height - 40.0);
    assert!(start.foot_account());
    assert_eq!(start.side_place(Target::Account), Some(rect([12.0, foot_top, 164.0, foot_top + 32.0], left)));
    assert_eq!(start.side_place(Target::Gear), Some(rect([172.0, foot_top, 204.0, foot_top + 32.0], left)));
    assert_eq!(start.side_place(Target::Power), Some(rect([208.0, foot_top, 240.0, foot_top + 32.0], left)));
    assert_eq!(start.side_layout().top, 16.0, "the head is gone: the items move up");
    assert_eq!(start.foot_lefts(), (left + 172.0, left + 208.0));
}

#[test]
fn the_footer_field_is_108_wide_and_its_menu_opens_up_from_the_foot() {
    let mut start = in_layout(AccountLayout::Footer);
    let (left, foot_top) = (side_left(&start), start.size.height - 40.0);
    assert_eq!(start.account_field_rect(), rect([54.0, foot_top, 162.0, foot_top + 32.0], left));
    assert_eq!(start.account_field_rect().width(), 108.0);
    start.open_account_menu(false);
    let anchor = start.arrange.menu.as_ref().expect("a menu").anchor;
    assert_eq!(anchor, LogicalPoint { x: left + 12.0, y: foot_top - 4.0 });
    let (plate, _) = start.context_menu_layout().expect("a plate");
    assert_eq!(plate.bottom, foot_top - 4.0, "the plate grows upward from the anchor");
    assert!(plate.top >= 8.0);
}

#[test]
fn edit_mode_keeps_the_foot_without_the_account_until_it_ends() {
    let mut start = in_layout(AccountLayout::Footer);
    let left = side_left(&start);
    start.arrange.editing = true;
    assert!(!start.foot_account());
    assert_eq!(start.foot_lefts(), (left + 16.0, left + 64.0));
    assert!(!start.side_stops().contains(&Target::Account));
    assert_eq!(start.side_place(Target::Gear).map(|place| place.left), Some(left + 16.0));
    start.arrange.editing = false;
    assert!(start.foot_account());
    assert_eq!(start.foot_lefts(), (left + 172.0, left + 208.0));
    assert!(start.side_stops().contains(&Target::Account));
}

#[test]
fn the_windows_picture_is_decoded_for_the_avatar_the_layout_draws() {
    let scale = DpiScale::from_dots_per_inch(96);
    let sides = [(AccountLayout::Compact, 28), (AccountLayout::Row, 40), (AccountLayout::TwoLines, 40), (AccountLayout::Stacked, 56), (AccountLayout::Notch, 56)];
    for (layout, pixels) in sides {
        let mut start = in_layout(layout);
        start.set_account(AccountView { picture: AvatarPicture::Windows { generation: 1 }, ..AccountView::default() });
        let asked: Vec<u32> = start
            .wanted_icons(scale)
            .into_iter()
            .filter(|request| matches!(request.of, IconOf::AccountPicture { .. }))
            .map(|request| request.pixels)
            .collect();
        assert_eq!(asked, [pixels], "{layout:?}");
    }
}
