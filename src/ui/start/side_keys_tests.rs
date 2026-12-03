//! The side panel's keys with the panel on the left: an icon row's icons
//! walk to its grid-facing end and cross there, never past the outer end;
//! Up from the first item reaches the account, Up from Power leaves the foot
//! line; the arrow toward the grid lands on a tile; the wheel over the panel
//! turns no page; a long "+N" menu on a short Start wraps into columns.

#[cfg(test)]
mod tests {
    use crate::config::{AccountLayout, PanelSide, StartItem, StartTile, TileAppearance, TileSize};
    use crate::ui::QuickAction;
    use crate::ui::start::side_keys::{AccountStop, account_stop};
    use crate::ui::start::commands::{SideSlot, SideTarget};
    use crate::ui::start::drag::drag_harness::{Harness, page_of, point};
    use crate::ui::start::start_tests::{opened, press};
    use crate::render::LogicalRect;
    use crate::ui::start::{Start, StartKey, StartPointerEvent, Target, start_size};
    use std::time::Duration;

    fn tile(label: &str) -> StartItem {
        StartItem::Tile(StartTile {
            size: TileSize::Medium,
            label: label.to_owned(),
            target: None,
            locked: false,
            record: Some(format!("tile.{label}")),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: TileAppearance::default(),
        })
    }

    fn action(label: &str) -> SideTarget {
        SideTarget::Action { label: label.to_owned(), action: QuickAction::Lock }
    }

    /// Start with the panel on the left: a row of three icons, then one
    /// action; four tiles on the page.
    fn left_panel() -> Start {
        let mut start = opened(["A", "B", "C", "D"].map(tile).into());
        start.side = PanelSide::Left;
        start.runs.commands.side = vec![
            SideSlot::Icons(vec![action("one"), action("two"), action("three")]),
            SideSlot::Action(action("four")),
        ];
        start
    }

    fn key(start: &mut Start, key: StartKey) -> Option<Target> {
        start.on_key(press(key, false));
        start.focus
    }

    #[test]
    fn an_icon_row_crosses_to_the_grid_at_its_grid_facing_end_only() {
        let mut start = left_panel();
        start.focus = Some(Target::SideIcon(0, 0));
        assert_eq!(key(&mut start, StartKey::Left), Some(Target::SideIcon(0, 0)), "the outer end stays");
        assert_eq!(key(&mut start, StartKey::Right), Some(Target::SideIcon(0, 1)));
        assert_eq!(key(&mut start, StartKey::Right), Some(Target::SideIcon(0, 2)));
        assert!(matches!(key(&mut start, StartKey::Right), Some(Target::Tile(_))), "the grid-facing end crosses");
    }

    #[test]
    fn up_from_the_first_item_reaches_the_account_and_up_from_power_skips_gear() {
        let mut start = left_panel();
        start.focus = Some(Target::SideIcon(0, 0));
        assert_eq!(key(&mut start, StartKey::Up), Some(Target::Account));
        start.focus = Some(Target::Power);
        assert_eq!(key(&mut start, StartKey::Up), Some(Target::SideItem(1)), "the foot line is left at once");
        start.focus = Some(Target::Power);
        assert_eq!(key(&mut start, StartKey::Left), Some(Target::Gear), "away from the grid, along the line");
    }

    #[test]
    fn a_long_more_menu_on_a_short_start_wraps_into_columns_inside_the_frame() {
        let mut start = opened(Vec::new());
        start.size = start_size(6);
        start.runs.commands.side = (0..30).map(|index| SideSlot::Action(action(&format!("item {index}")))).collect();
        start.open_side_more();
        let (plate, rows) = start.context_menu_layout().expect("the menu opens");
        assert!(rows.len() > 20, "{} rows", rows.len());
        let frame = |rect: LogicalRect| rect.left >= 0.0 && rect.top >= 0.0 && rect.right <= start.size.width && rect.bottom <= start.size.height;
        assert!(frame(plate), "{plate:?}");
        assert!(rows.iter().all(|row| frame(*row)), "every row reachable");
        assert!(rows.iter().any(|row| row.left > rows[0].left), "more than one column");
    }

    #[test]
    fn the_wheel_over_the_panel_turns_no_page() {
        let mut harness = Harness::new(&page_of(40), false);
        let wheel = StartPointerEvent::Wheel { delta: -120, control: false };
        harness.move_to(point(700.0, 300.0));
        harness.pointer(wheel);
        assert_eq!(harness.start.page, 0, "over the panel");
        harness.now += Duration::from_millis(400);
        harness.move_to(point(100.0, 300.0));
        harness.pointer(wheel);
        assert_eq!(harness.start.page, 1, "over the grid");
    }

    #[test]
    fn the_account_is_the_first_stop_in_every_layout_that_keeps_it_in_the_head() {
        for layout in [AccountLayout::Compact, AccountLayout::Row, AccountLayout::TwoLines, AccountLayout::Stacked] {
            let mut start = left_panel();
            start.account.layout = layout;
            let stops = start.side_stops();
            assert_eq!(
                stops,
                [Target::Account, Target::SideIcon(0, 0), Target::SideItem(1), Target::Gear, Target::Power],
                "{layout:?}"
            );
            start.focus = Some(Target::SideIcon(0, 0));
            assert_eq!(key(&mut start, StartKey::Up), Some(Target::Account), "{layout:?}");
        }
    }

    #[test]
    fn the_account_stop_falls_by_layout_in_the_head_on_the_foot_line_or_out_of_the_panel() {
        for layout in [AccountLayout::Compact, AccountLayout::Row, AccountLayout::TwoLines, AccountLayout::Stacked, AccountLayout::Notch] {
            assert_eq!(account_stop(layout), AccountStop::Head, "{layout:?}");
        }
        assert_eq!(account_stop(AccountLayout::Footer), AccountStop::Foot);
        assert_eq!(account_stop(AccountLayout::InSearch), AccountStop::Search);
    }

    #[test]
    fn the_footer_account_is_a_stop_after_the_items_and_walks_the_foot_line() {
        let mut start = left_panel();
        start.account.layout = AccountLayout::Footer;
        assert_eq!(
            start.side_stops(),
            [Target::SideIcon(0, 0), Target::SideItem(1), Target::Account, Target::Gear, Target::Power]
        );
        start.focus = Some(Target::Account);
        assert_eq!(key(&mut start, StartKey::Right), Some(Target::Gear));
        assert_eq!(key(&mut start, StartKey::Left), Some(Target::Account));
        assert_eq!(key(&mut start, StartKey::Down), Some(Target::Account), "nothing under the foot line");
        assert_eq!(key(&mut start, StartKey::Up), Some(Target::SideItem(1)), "Up leaves the line");
        start.focus = Some(Target::SideItem(1));
        assert_eq!(key(&mut start, StartKey::Down), Some(Target::Account));
        start.focus = Some(Target::Power);
        assert_eq!(key(&mut start, StartKey::Up), Some(Target::SideItem(1)), "the whole line is left at once");
    }

    #[test]
    fn the_arrow_toward_the_grid_lands_on_the_tile_nearest_the_line() {
        let mut start = left_panel();
        start.focus = Some(Target::SideItem(1));
        assert!(matches!(key(&mut start, StartKey::Right), Some(Target::Tile(_))));
        start.focus = Some(Target::SideItem(1));
        assert_eq!(key(&mut start, StartKey::Left), Some(Target::SideItem(1)), "away from the grid: nothing");
        start.focus = Some(Target::Tile(0));
        assert!(
            matches!(key(&mut start, StartKey::Left), Some(Target::Account | Target::SideIcon(..) | Target::SideItem(_))),
            "the first column's Left crosses back into the panel"
        );
    }
}
