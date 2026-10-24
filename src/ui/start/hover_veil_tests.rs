//! The hover veil, through the pointer: a tile or a group takes it over the
//! rect it is drawn in, on the page or in the tab a panel shows, in and out
//! of edit mode; a tab's pill, "More tabs" and "+" take it over their pills,
//! and none while a tab moves; a tab panel's band and well and a label take
//! none; a tile in a tab is cut at the grid's foot as it is drawn; a tile in
//! an open group takes the page's veil above the group's panel, never for a
//! row out of view.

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

    /// A group of sixteen on the page: four rows, three in view when open.
    fn group_of_sixteen() -> String {
        let mut text = String::from(
            "[page.p1]\norder = 1\n[folder.f]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = Box\n",
        );
        for index in 0..16 {
            text.push_str(&format!(
                "[tile.g{index}]\nparent = folder.f\norder = {}\nsize = medium\ntarget = app:G{index}!App\nlabel = G{index}\n",
                index + 1
            ));
        }
        text
    }

    /// How many veil layers the scene holds.
    fn veil_layers(harness: &mut Harness) -> usize {
        use crate::ui::start::layers::VEIL_KEYS;
        let scene = harness.start.build_scene(&Palette::CORRIDOR);
        scene.layers.iter().filter(|layer| VEIL_KEYS.contains(&layer.key)).count()
    }

    #[test]
    fn a_wheel_turn_in_an_open_group_moves_the_veil_to_the_tile_under_the_pointer_with_no_trail() {
        use crate::ui::start::StartPointerEvent;
        let mut harness = Harness::new(&group_of_sixteen(), false);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let at = middle(harness.start.folder_item_rect(5).expect("in view"));
        assert_eq!(hover(&mut harness, at).0, Some(Target::FolderItem(5)));
        assert_eq!(veil_layers(&mut harness), 1);
        let now = std::time::Instant::now();
        harness.start.on_pointer_at(StartPointerEvent::Wheel { delta: -120, control: false }, now);
        harness.refresh_hits();
        let under = harness.start.hit_test(at);
        assert!(matches!(under, Some(Target::FolderItem(index)) if index != 5), "{under:?}");
        assert_eq!(harness.start.hover, under, "the hover follows the tiles");
        let Some(Target::FolderItem(index)) = under else { unreachable!() };
        let veil = harness.start.hover_veil().expect("a veil");
        assert_eq!(veil.bounds, harness.start.folder_item_rect(index).expect("in view"), "on the tile under the pointer");
        assert_eq!(veil_layers(&mut harness), 1, "snapped: no veil fades behind it");
        // A fine scroll moves the veil step by step, never leaving a trail.
        for _ in 0..12 {
            harness.start.scroll_folder(12);
            assert!(veil_layers(&mut harness) <= 1);
        }
    }

    #[test]
    fn a_closed_group_takes_its_tiles_veil_at_once() {
        let mut harness = Harness::new(&group_of_sixteen(), false);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let at = middle(harness.start.folder_item_rect(2).expect("in view"));
        hover(&mut harness, at);
        assert_eq!(veil_layers(&mut harness), 1);
        harness.start.close_folder();
        assert_eq!(veil_layers(&mut harness), 0, "nothing fades over the page");
    }

    #[test]
    fn a_tile_in_an_open_group_takes_the_page_s_veil_above_the_group_s_panel() {
        use crate::ui::start::layers::VEIL_KEYS;
        use crate::ui::start::layers_arrange::OVERLAY_KEY;
        let text = group_of_sixteen();
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut harness = Harness::new(&text, false);
            harness.start.style = style;
            harness.start.open_folder(0);
            harness.refresh_hits();
            let tile = harness.start.folder_item_rect(5).expect("in view");
            let (target, veil) = hover(&mut harness, middle(tile));
            assert_eq!(target, Some(Target::FolderItem(5)));
            assert_eq!(veil, Some(tile), "{style:?}: the tile's own rect");
            let shown = harness.start.hover_veil().expect("a veil");
            assert_eq!(shown.radius, if style == BarStyle::Console { 0.0 } else { 8.0 }, "the page tile's shape");
            assert!(shown.on_plate, "the page tile's strength");
            let scene = harness.start.build_scene(&Palette::CORRIDOR);
            let at = |key| scene.layers.iter().position(|layer| layer.key == key);
            let (panel, veiled) = (at(OVERLAY_KEY).expect("the panel"), at(VEIL_KEYS[harness.start.motion.veil_slot]));
            assert!(veiled.is_some_and(|veil| veil > panel), "{style:?}: above the panel's layer");
        }

        // Scrolled a row down: a tile of the row out of view takes none, a
        // tile of the first row in view is cut to the body with its bleed.
        let mut harness = Harness::new(&text, false);
        harness.start.open_folder(0);
        harness.start.scroll_folder(-120);
        harness.refresh_hits();
        harness.start.hover = Some(Target::FolderItem(0));
        assert!(!harness.start.folder_slot_shown(harness.start.folder_item_rect(0).expect("placed")));
        assert_eq!(harness.start.hover_veil(), None, "a slot out of view never takes the veil");
        let body = harness.start.folder_body_rect().expect("the panel shows");
        // Scrolled back by small steps until the first row's foot is in the
        // bleed alone: drawn nowhere, and veiled nowhere.
        let in_bleed = (0..400).any(|_| {
            harness.start.scroll_folder(4);
            let first = harness.start.folder_item_rect(0).expect("placed");
            first.bottom > body.top + 0.5 && !harness.start.folder_slot_shown(first)
        });
        assert!(in_bleed, "a scroll leaves the first row in the bleed");
        assert_eq!(harness.start.hover_veil(), None, "a slot in the bleed alone takes no veil");
        harness.start.scroll_folder(-120);
        harness.start.hover = Some(Target::FolderItem(4));
        let cut = harness.start.hover_veil().expect("the row in view").bounds;
        assert!(cut.top >= body.top && cut.bottom <= body.bottom);
        // The group's own tile on the page keeps its veil among the page's
        // layers.
        harness.start.close_folder();
        harness.refresh_hits();
        let group = harness.start.item_places()[0].1;
        let (target, _) = hover(&mut harness, middle(group));
        assert_eq!(target, Some(Target::Tile(0)));
        assert!(!harness.start.hover_veil().expect("the group's veil").in_group);
    }
}
