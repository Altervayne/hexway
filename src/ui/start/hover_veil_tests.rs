//! The hover veil, through the pointer: a tile or a group takes it over the
//! rect it is drawn in, on the page or in the tab a panel shows, in and out
//! of edit mode; a tab's pill, "More tabs" and "+" take it over their pills,
//! and none while a tab moves; a tab panel's band and well and a label take
//! none; a tile in a tab is cut at the grid's foot as it is drawn.

#[cfg(test)]
mod tests {
    use crate::config::BarStyle;
    use crate::render::theme::Palette;
    use crate::render::{LogicalPoint, LogicalRect, LogicalSize};
    use crate::ui::start::drag::drag_harness::Harness;
    use crate::ui::start::tab_panel::PILL_HEIGHT;
    use crate::ui::start::{START_SIZE, Target};

    /// A 12 x 4 panel of two tabs, the first holding a medium tile, a medium
    /// group and a 2 x 1 label on its first row; under it on the page a
    /// medium tile and a 4 x 1 label.
    const LAYOUT: &str = "[page.p1]\norder = 1\n\
        [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x4\n\
        [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
        [tab.two]\nparent = container.c\norder = 2\nname = Communication\n\
        [tile.mail]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Mail!App\nlabel = Mail\n\
        [folder.f]\nparent = tab.one\norder = 2\ncol = 2\nrow = 0\nsize = medium\nname = Box\n\
        [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n\
        [label.inner]\nparent = tab.one\norder = 3\ncol = 5\nrow = 0\nsize = 2x1\ntext = Head\n\
        [tile.page]\nparent = page.p1\norder = 2\ncol = 0\nrow = 4\nsize = medium\ntarget = app:Page!App\nlabel = Page\n\
        [label.outer]\nparent = page.p1\norder = 3\ncol = 2\nrow = 4\nsize = 4x1\ntext = Page\n";

    /// The tab's medium tile, its group, its label, an empty cell of its
    /// well, and the strip's band past the pills.
    const IN_TAB_TILE: LogicalPoint = LogicalPoint { x: 60.0, y: 196.0 };
    const IN_TAB_GROUP: LogicalPoint = LogicalPoint { x: 156.0, y: 196.0 };
    const IN_TAB_LABEL: LogicalPoint = LogicalPoint { x: 300.0, y: 172.0 };
    const WELL: LogicalPoint = LogicalPoint { x: 420.0, y: 220.0 };
    const BAND: LogicalPoint = LogicalPoint { x: 500.0, y: 120.0 };
    /// The page's medium tile and its label.
    const PAGE_TILE: LogicalPoint = LogicalPoint { x: 60.0, y: 340.0 };
    const PAGE_LABEL: LogicalPoint = LogicalPoint { x: 204.0, y: 316.0 };

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    /// A 4 x 2 panel too narrow for its three tabs' pills.
    const NARROW: &str = "[page.p1]\norder = 1\n\
        [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x2\n\
        [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
        [tab.two]\nparent = container.c\norder = 2\nname = Communication\n\
        [tab.three]\nparent = container.c\norder = 3\nname = Web & Storage\n";

    fn middle(rect: LogicalRect) -> LogicalPoint {
        LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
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
            assert_eq!(veil, Some(rect(16.0, 152.0, 104.0, 240.0)), "editing {editing}");
            let well = harness.start.strip_of(0).expect("the strip is measured").well;
            let veil = harness.start.hover_veil().expect("a veil");
            assert!(veil.on_plate && veil.radius == 8.0);
            assert!(veil.bounds.left >= well.left && veil.bounds.right <= well.right);
            assert!(veil.bounds.top >= well.top && veil.bounds.bottom <= well.bottom);
            let (target, veil) = hover(&mut harness, IN_TAB_GROUP);
            assert_eq!(target, Some(Target::Inner(0, 1)));
            assert_eq!(veil, Some(rect(112.0, 152.0, 200.0, 240.0)), "editing {editing}");
        }
    }

    #[test]
    fn a_page_tile_keeps_its_veil_over_its_own_rect() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            let (target, veil) = hover(&mut harness, PAGE_TILE);
            assert_eq!(target, Some(Target::Tile(1)));
            assert_eq!(veil, Some(rect(16.0, 296.0, 104.0, 384.0)), "editing {editing}");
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
        let pill = harness.start.strip_of(0).and_then(|strip| strip.pill(1)).expect("the pill shows");
        harness.move_to(middle(pill));
        let veil = harness.start.hover_veil().expect("a veil");
        assert!(!veil.on_plate && veil.radius == 0.0, "a pill's cut corners take a square veil");
        // The console frames the hovered tile strongly, so the page repaints.
        harness.start.motion.page_dirty = false;
        harness.move_to(IN_TAB_GROUP);
        assert!(harness.start.motion.page_dirty);
    }

    #[test]
    fn a_tile_in_a_tab_is_veiled_only_down_to_the_grid_foot() {
        let mut harness = Harness::new(LAYOUT, false);
        // A short Start of two rows: the page bar at 200, the grid's foot 8
        // above it, and the page's bleed down to the bar.
        harness.start.size = LogicalSize { height: 248.0, ..START_SIZE };
        harness.start.measure_strips_by(&mut |text| text.chars().count() as f32 * 7.0);
        harness.start.hover = Some(Target::Inner(0, 0));
        let veil = harness.start.hover_veil().map(|veil| veil.bounds);
        assert_eq!(veil, Some(rect(16.0, 152.0, 104.0, 200.0)));
    }

    #[test]
    fn a_pill_takes_the_veil_over_its_drawn_pill_in_and_out_of_edit_mode() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            let strip = harness.start.strip_of(0).expect("the strip is measured").clone();
            for tab in [0, 1] {
                let pill = strip.pill(tab).expect("the pill shows");
                let (target, _) = hover(&mut harness, middle(pill));
                assert_eq!(target, Some(Target::Pill(0, tab)), "editing {editing}");
                let veil = harness.start.hover_veil().expect("a veil");
                assert_eq!(veil.bounds, pill, "tab {tab}, editing {editing}");
                assert_eq!(veil.bounds.height(), PILL_HEIGHT, "the pill, not the band");
                assert_eq!(veil.radius, PILL_HEIGHT / 2.0);
                assert_eq!(veil.on_plate, tab == 0, "only the shown tab's pill has a plate");
            }
        }
    }

    #[test]
    fn more_tabs_and_plus_take_the_veil_over_their_pills() {
        let mut harness = Harness::new(LAYOUT, true);
        let plus = harness.start.strip_of(0).and_then(|strip| strip.plus).expect("edit mode shows +");
        let (target, veil) = hover(&mut harness, middle(plus));
        assert_eq!(target, Some(Target::AddTab(0)));
        assert_eq!(veil, Some(plus));
        for editing in [false, true] {
            let mut harness = Harness::new(NARROW, editing);
            let more = harness.start.strip_of(0).and_then(|strip| strip.more.as_ref()).map(|(rect, _)| *rect);
            let more = more.expect("the tabs fold into More tabs");
            let (target, veil) = hover(&mut harness, middle(more));
            assert_eq!(target, Some(Target::MoreTabs(0)), "editing {editing}");
            assert_eq!(veil, Some(more), "editing {editing}");
            assert!(!harness.start.hover_veil().expect("a veil").on_plate);
        }
    }

    #[test]
    fn a_pill_dragged_along_the_strip_shows_no_veil() {
        let mut harness = Harness::new(LAYOUT, true);
        let pill = harness.start.strip_of(0).and_then(|strip| strip.pill(1)).expect("the pill shows");
        let at = middle(pill);
        harness.move_to(at);
        harness.start.build_scene(&Palette::CORRIDOR);
        assert!(harness.start.motion.veil.is_some(), "a pill at rest takes the veil");
        harness.press(at, false);
        harness.glide(at, LogicalPoint { x: at.x + 40.0, ..at }, 4);
        assert!(harness.start.arrange.tab_drag.is_some(), "the tab moves");
        // Over a pill and with nothing pressed, the move alone holds the veil back.
        harness.start.hover = Some(Target::Pill(0, 0));
        harness.start.pressed = None;
        harness.start.build_scene(&Palette::CORRIDOR);
        assert!(harness.start.motion.veil.is_none());
    }
}
