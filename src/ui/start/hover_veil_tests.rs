//! The hover veil, through the pointer: a tile or a group takes it over the
//! rect it is drawn in, on the page or in the tab a panel shows, in and out
//! of edit mode; a tab panel's band and well and a label take none; a tile
//! in a tab is cut at the grid's foot as it is drawn.

#[cfg(test)]
mod tests {
    use crate::config::BarStyle;
    use crate::render::{LogicalPoint, LogicalRect, LogicalSize};
    use crate::ui::start::drag::drag_harness::Harness;
    use crate::ui::start::{START_SIZE, Target};

    /// A 12 x 4 panel whose tab holds a medium tile, a medium group and a
    /// 2 x 1 label on its first row; under it on the page a medium tile and
    /// a 4 x 1 label.
    const LAYOUT: &str = "[page.p1]\norder = 1\n\
        [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x4\n\
        [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
        [tile.mail]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Mail!App\nlabel = Mail\n\
        [folder.f]\nparent = tab.one\norder = 2\ncol = 2\nrow = 0\nsize = medium\nname = Box\n\
        [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n\
        [label.inner]\nparent = tab.one\norder = 3\ncol = 5\nrow = 0\nsize = 2x1\ntext = Head\n\
        [tile.page]\nparent = page.p1\norder = 2\ncol = 0\nrow = 4\nsize = medium\ntarget = app:Page!App\nlabel = Page\n\
        [label.outer]\nparent = page.p1\norder = 3\ncol = 2\nrow = 4\nsize = 4x1\ntext = Page\n";

    /// The tab's medium tile, its group, its label, an empty cell of its
    /// well, and the strip's band past the pills.
    const IN_TAB_TILE: LogicalPoint = LogicalPoint { x: 60.0, y: 236.0 };
    const IN_TAB_GROUP: LogicalPoint = LogicalPoint { x: 156.0, y: 236.0 };
    const IN_TAB_LABEL: LogicalPoint = LogicalPoint { x: 300.0, y: 212.0 };
    const WELL: LogicalPoint = LogicalPoint { x: 420.0, y: 260.0 };
    const BAND: LogicalPoint = LogicalPoint { x: 500.0, y: 160.0 };
    /// The page's medium tile and its label.
    const PAGE_TILE: LogicalPoint = LogicalPoint { x: 60.0, y: 380.0 };
    const PAGE_LABEL: LogicalPoint = LogicalPoint { x: 204.0, y: 356.0 };

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    /// The target under `at` once the pointer rests there, and the veil's
    /// bounds.
    fn hover(harness: &mut Harness, at: LogicalPoint) -> (Option<Target>, Option<LogicalRect>) {
        harness.move_to(at);
        (harness.start.hover, harness.start.hover_veil().map(|veil| veil.bounds))
    }

    #[test]
    fn a_tab_panel_takes_no_veil_in_or_out_of_edit_mode() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            for at in [WELL, BAND] {
                let (target, veil) = hover(&mut harness, at);
                assert_eq!(target, Some(Target::Tile(0)), "the panel answers at {at:?}, editing {editing}");
                assert_eq!(veil, None, "no veil on the panel at {at:?}, editing {editing}");
            }
        }
    }

    #[test]
    fn a_tile_or_a_group_in_a_tab_takes_the_veil_over_its_own_rect() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            let (target, veil) = hover(&mut harness, IN_TAB_TILE);
            assert_eq!(target, Some(Target::Inner(0, 0)));
            assert_eq!(veil, Some(rect(16.0, 192.0, 104.0, 280.0)), "editing {editing}");
            let well = harness.start.strip_of(0).expect("the strip is measured").well;
            let veil = harness.start.hover_veil().expect("a veil");
            assert!(veil.on_plate && veil.radius == 8.0);
            assert!(veil.bounds.left >= well.left && veil.bounds.right <= well.right);
            assert!(veil.bounds.top >= well.top && veil.bounds.bottom <= well.bottom);
            let (target, veil) = hover(&mut harness, IN_TAB_GROUP);
            assert_eq!(target, Some(Target::Inner(0, 1)));
            assert_eq!(veil, Some(rect(112.0, 192.0, 200.0, 280.0)), "editing {editing}");
        }
    }

    #[test]
    fn a_page_tile_keeps_its_veil_over_its_own_rect() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            let (target, veil) = hover(&mut harness, PAGE_TILE);
            assert_eq!(target, Some(Target::Tile(1)));
            assert_eq!(veil, Some(rect(16.0, 336.0, 104.0, 424.0)), "editing {editing}");
            let hit = harness.start.hits.iter().find(|(_, hit)| *hit == Target::Tile(1)).map(|(bounds, _)| *bounds);
            assert_eq!(veil, hit, "the same rect the pointer answers on");
        }
    }

    #[test]
    fn a_label_takes_no_veil_on_the_page_or_in_a_tab() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            for at in [PAGE_LABEL, IN_TAB_LABEL] {
                let (target, veil) = hover(&mut harness, at);
                assert!(target.is_some(), "the label answers at {at:?}, editing {editing}");
                assert_eq!(veil, None, "no veil on a label at {at:?}, editing {editing}");
            }
        }
    }

    #[test]
    fn the_console_veil_has_square_corners_on_the_page_and_in_a_tab() {
        let mut harness = Harness::new(LAYOUT, false);
        harness.start.style = BarStyle::Console;
        for at in [IN_TAB_TILE, PAGE_TILE] {
            harness.move_to(at);
            let veil = harness.start.hover_veil().expect("a veil");
            assert!(veil.on_plate && veil.radius == 0.0, "at {at:?}");
        }
        // The console frames the hovered tile strongly, so the page repaints.
        harness.start.motion.page_dirty = false;
        harness.move_to(IN_TAB_GROUP);
        assert!(harness.start.motion.page_dirty);
    }

    #[test]
    fn a_tile_in_a_tab_is_veiled_only_down_to_the_grid_foot() {
        let mut harness = Harness::new(LAYOUT, false);
        // A short Start: the footer, and with it the grid's foot, at 256.
        harness.start.size = LogicalSize { height: 300.0, ..START_SIZE };
        harness.start.measure_strips_by(&mut |text| text.chars().count() as f32 * 7.0);
        harness.start.hover = Some(Target::Inner(0, 0));
        let veil = harness.start.hover_veil().map(|veil| veil.bounds);
        assert_eq!(veil, Some(rect(16.0, 192.0, 104.0, 256.0)));
    }
}
