//! The drag rules one at a time, each at its threshold: the lift distance, the
//! merge dwell and the stillness that restarts it, a ready merge ending with
//! its page (a flip from a dot or an edge, another page), the edge and page-dot
//! dwells and how far beside Start the edge zones reach, where a page flip or
//! a new page is never offered, a drop that snaps to its cell and pushes the
//! tiles it covers (or is refused with no room), a still pointer that never
//! keeps replanning, the folder's halves and spring, the resize mapping, use
//! mode (merging after the same hold and cue as edit mode, never on a click,
//! no unpinning or resizing keys) and Lock Start layout.

#[cfg(test)]
mod tests {
    use super::super::drag_harness::{Harness, centre, page_of, point};
    use crate::config::{LayoutEdit, TileSize};
    use crate::render::LogicalRect;
    use crate::ui::start::drag::DwellZone;
    use crate::ui::start::{
        StartAction, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent, Target,
    };

    fn merge(harness: &Harness) -> Option<usize> {
        harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.merge)
            .map(|spot| spot.index)
    }

    fn key(harness: &mut Harness, key: StartKey, modifiers: StartModifiers) {
        let event = StartKeyEvent::Pressed {
            key,
            modifiers,
            repeat: false,
        };
        let outcome = harness.start.on_key_at(event, harness.now);
        harness.apply(outcome);
    }

    /// A page of tiles of `sizes`, `T0` onward.
    fn page_of_sizes(sizes: &[&str]) -> String {
        let mut text = String::from("[page.p1]\norder = 1\n");
        for (index, size) in sizes.iter().enumerate() {
            text.push_str(&format!(
                "[tile.t{index}]\nparent = page.p1\norder = {}\nsize = {size}\ntarget = app:A{index}!App\nlabel = T{index}\n",
                index + 1
            ));
        }
        text
    }

    /// A page of four mediums and a folder of `count` tiles at index 4.
    fn page_with_folder(count: usize) -> String {
        let mut text = page_of(4);
        text.push_str("[folder.f]\nparent = page.p1\norder = 5\nsize = medium\nname = Box\n");
        for inner in 1..=count {
            text.push_str(&format!(
                "[tile.in{inner}]\nparent = folder.f\norder = {inner}\nsize = medium\ntarget = app:In{inner}!App\nlabel = In{inner}\n"
            ));
        }
        text
    }

    // ##########
    // # Lifting #
    // ##########

    #[test]
    fn a_jittery_click_still_launches_and_eight_dip_lifts() {
        let mut harness = Harness::new(&page_of(4), false);
        harness.press(centre(1), false);
        harness.move_to(point(centre(1).x + 5.0, centre(1).y + 5.0));
        assert!(harness.start.arrange.drag.is_none(), "7 DIP is not a drag");
        harness.release(point(centre(1).x + 5.0, centre(1).y + 5.0));
        assert!(
            matches!(harness.actions.as_slice(), [StartAction::Run(_)]),
            "{:?}",
            harness.actions
        );
        let mut lifted = Harness::new(&page_of(4), false);
        lifted.press(centre(1), false);
        lifted.move_to(point(centre(1).x + 8.0, centre(1).y));
        assert!(lifted.start.arrange.drag.is_some(), "8 DIP lifts");
    }

    // #########
    // # Merge #
    // #########

    #[test]
    fn a_merge_arms_after_five_hundred_milliseconds_of_stillness() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        harness.rest(450);
        assert_eq!(merge(&harness), None, "not before 500 ms");
        harness.rest(80);
        assert_eq!(merge(&harness), Some(5));
    }

    #[test]
    fn a_drifting_pointer_never_arms_the_merge_and_a_tremor_does() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        let middle = centre(6);
        harness.glide(centre(5), point(middle.x - 20.0, middle.y), 8);
        // A drift of 1 DIP a frame across the middle half, 40 frames.
        for step in 0..40 {
            harness.move_to(point(middle.x - 20.0 + step as f32, middle.y));
        }
        assert_eq!(
            merge(&harness),
            None,
            "a drift past 4 DIP restarts the dwell"
        );
        // A tremor of 2 DIP each way is stillness: the merge arms.
        let here = point(middle.x + 19.0, middle.y);
        for step in 0..36 {
            let wobble = if step % 2 == 0 { 2.0 } else { -2.0 };
            harness.move_to(point(here.x, here.y + wobble));
        }
        assert_eq!(
            merge(&harness),
            Some(6),
            "a tremor inside 4 DIP is stillness"
        );
    }

    #[test]
    fn use_mode_merges_after_the_same_hold_and_cue_as_edit_mode() {
        for editing in [false, true] {
            let mut harness = Harness::new(&page_of(8), editing);
            harness.lift_to(centre(0), centre(5));
            let cue = harness.start.merge_target().map(|(cue, _)| (cue.spot.index, cue.ready));
            assert_eq!(cue, Some((5, false)), "the cue from the first moment, editing {editing}");
            assert!(harness.start.trace().is_some(), "the outline traces, editing {editing}");
            harness.rest(450);
            assert_eq!(merge(&harness), None, "not before 500 ms, editing {editing}");
            harness.rest(80);
            assert_eq!(merge(&harness), Some(5), "editing {editing}");
            let cue = harness.start.merge_target().map(|(cue, _)| cue.ready);
            assert_eq!(cue, Some(true), "release to group, editing {editing}");
            harness.release(centre(5));
            assert!(
                matches!(harness.edits.last(), Some(LayoutEdit::MakeFolder { .. })),
                "editing {editing}: {:?}",
                harness.edits
            );
            assert_eq!(harness.targets().len(), 8, "nothing is lost");
        }
    }

    #[test]
    fn in_use_mode_a_release_before_the_hold_or_a_click_never_groups() {
        let mut early = Harness::new(&page_of(8), false);
        early.lift_to(centre(0), centre(5));
        early.rest(300);
        early.release(centre(5));
        assert!(early.edits.is_empty(), "{:?}", early.edits);
        assert!(early.start.arrange.flight.is_some(), "it flies home");
        let mut click = Harness::new(&page_of(8), false);
        click.press(centre(5), false);
        click.rest(900);
        click.release(centre(5));
        assert!(click.edits.is_empty(), "{:?}", click.edits);
        assert!(matches!(click.actions.as_slice(), [StartAction::Run(_)]), "{:?}", click.actions);
    }

    #[test]
    fn in_use_mode_a_tile_joins_a_group_and_its_panel_springs_open() {
        let mut harness = Harness::new(&page_with_folder(3), false);
        harness.lift_to(centre(0), centre(4));
        harness.rest(550);
        let cue = harness.start.merge_target().map(|(cue, _)| cue);
        assert!(cue.is_some_and(|cue| cue.ready && harness.start.merges_into_group(cue)), "release to add");
        harness.release(centre(4));
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::MoveIntoFolder { index: None, .. })),
            "{:?}",
            harness.edits
        );
        let mut sprung = Harness::new(&page_with_folder(3), false);
        sprung.lift_to(centre(0), centre(4));
        sprung.rest(800);
        assert!(sprung.start.arrange.folder.is_some(), "the group sprang open");
    }

    #[test]
    fn in_use_mode_a_tile_lifted_out_of_a_group_groups_with_another() {
        let mut harness = Harness::new(&page_with_folder(3), false);
        harness.start.open_folder(4);
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        harness.lift_to(point(slot.left + 44.0, slot.top + 44.0), centre(1));
        harness.rest(550);
        assert_eq!(merge(&harness), Some(1));
        harness.release(centre(1));
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::MakeFolder { dragged, .. }) if dragged.folder_index == Some(0)
            ),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn in_use_mode_a_page_tile_groups_with_a_tile_in_a_tab() {
        let text = "[page.p1]\norder = 1\n\
            [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x4\n\
            [tab.one]\nparent = container.c\norder = 1\nname = One\n\
            [tile.in]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:In!App\nlabel = In\n\
            [tile.out]\nparent = page.p1\norder = 2\ncol = 0\nrow = 4\nsize = medium\ntarget = app:Out!App\nlabel = Out\n";
        let mut harness = Harness::new(text, false);
        let inner = harness.start.inner_place(0, 0).expect("the tab's tile");
        let middle = point((inner.left + inner.right) / 2.0, (inner.top + inner.bottom) / 2.0);
        harness.lift_to(point(60.0, 340.0), middle);
        harness.rest(550);
        let cue = harness.start.merge_target().map(|(cue, _)| (cue.spot.index, cue.spot.inner, cue.ready));
        assert_eq!(cue, Some((0, Some(0), true)));
        harness.release(middle);
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::MakeFolder { .. })), "{:?}", harness.edits);
    }

    /// Two pages of eight mediums, `A0` and `B0` onward, page 2's dot drawn.
    fn two_pages(editing: bool) -> Harness {
        let mut text = page_of(8);
        text.push_str("[page.p2]\norder = 2\n");
        for index in 0..8 {
            text.push_str(&format!(
                "[tile.b{index}]\nparent = page.p2\norder = {}\nsize = medium\ntarget = app:B{index}!App\nlabel = B{index}\n",
                index + 1
            ));
        }
        let mut harness = Harness::new(&text, editing);
        harness.dots.push((PAGE_TWO_DOT, 1));
        harness.refresh_hits();
        harness
    }

    const PAGE_TWO_DOT: LogicalRect = LogicalRect { left: 300.0, top: 542.0, right: 312.0, bottom: 554.0 };

    /// A0 held ready over A5, then page 2 shown by `flip`, then the pointer
    /// straight onto B5's middle: no merge is ready, and a release at once
    /// groups nothing.
    fn assert_a_ready_merge_ends_with_its_page(editing: bool, flip: impl Fn(&mut Harness)) {
        let mut harness = two_pages(editing);
        harness.lift_to(centre(0), centre(5));
        harness.rest(550);
        assert_eq!(merge(&harness), Some(5), "ready on page 1, editing {editing}");
        flip(&mut harness);
        assert_eq!(harness.start.page, 1, "editing {editing}");
        assert_eq!(merge(&harness), None, "the flip ends it, editing {editing}");
        harness.move_to(centre(5));
        let cue = harness.start.merge_target().map(|(cue, _)| cue.ready);
        assert_eq!(cue, Some(false), "B5 holds from the start, editing {editing}");
        harness.release(centre(5));
        assert!(
            !harness.edits.iter().any(|edit| matches!(edit, LayoutEdit::MakeFolder { .. })),
            "editing {editing}: {:?}",
            harness.edits
        );
    }

    #[test]
    fn a_ready_merge_ends_with_a_flip_from_a_page_dot() {
        for editing in [false, true] {
            assert_a_ready_merge_ends_with_its_page(editing, |harness| {
                harness.move_to(point(306.0, 548.0));
                harness.rest(450);
            });
        }
    }

    #[test]
    fn a_ready_merge_ends_with_a_flip_from_the_edge() {
        for editing in [false, true] {
            assert_a_ready_merge_ends_with_its_page(editing, |harness| {
                harness.move_to(point(590.0, 300.0));
                harness.rest(650);
            });
        }
    }

    #[test]
    fn a_ready_merge_ends_once_the_pointer_dwells_at_an_edge_before_any_flip() {
        for editing in [false, true] {
            let mut harness = two_pages(editing);
            harness.lift_to(centre(0), centre(5));
            harness.rest(550);
            assert_eq!(merge(&harness), Some(5));
            harness.move_to(point(590.0, 300.0));
            harness.rest(200);
            assert_eq!(harness.start.page, 0, "no flip yet, editing {editing}");
            assert_eq!(merge(&harness), None, "editing {editing}");
            harness.release(point(590.0, 300.0));
            assert!(
                !harness.edits.iter().any(|edit| matches!(edit, LayoutEdit::MakeFolder { .. })),
                "editing {editing}: {:?}",
                harness.edits
            );
        }
    }

    #[test]
    fn a_merge_aimed_on_one_page_never_counts_on_another() {
        for editing in [false, true] {
            let mut harness = two_pages(editing);
            harness.lift_to(centre(0), centre(5));
            harness.rest(550);
            assert_eq!(merge(&harness), Some(5));
            // The page changes under a still pointer, with no flip of the drag's own.
            harness.start.page = 1;
            harness.refresh_hits();
            harness.move_to(point(centre(5).x + 1.0, centre(5).y));
            let cue = harness.start.merge_target().map(|(cue, _)| cue.ready);
            assert_eq!(cue, Some(false), "B5 is another target, editing {editing}");
        }
    }

    #[test]
    fn a_lifted_folder_never_rings() {
        let mut folder = Harness::new(&page_with_folder(1), true);
        folder.lift_to(centre(4), centre(2));
        folder.rest(900);
        assert_eq!(merge(&folder), None, "a folder never merges");
    }

    #[test]
    fn passing_an_edge_zone_onto_free_cells_plans_a_drop_there_instead_of_the_merge() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        harness.rest(600);
        assert_eq!(merge(&harness), Some(5));
        harness.move_to(point(590.0, 300.0));
        let dwell = harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.dwell);
        assert!(matches!(
            dwell.map(|dwell| dwell.zone),
            Some(DwellZone::RightEdge { .. })
        ));
        harness.move_to(centre(0));
        assert_eq!(merge(&harness), None, "free cells drop rather than merge");
        let planned = harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.plan.as_ref().map(|plan| plan.anchor));
        assert!(planned.is_some());
    }

    // #################
    // # Edges and dots #
    // #################

    #[test]
    fn the_left_zone_reaches_beside_start_and_flips_at_six_hundred_milliseconds() {
        let mut text = page_of(3);
        text.push_str("[page.p2]\norder = 2\n[tile.z]\nparent = page.p2\norder = 1\nsize = medium\ntarget = app:Z!App\nlabel = Z\n");
        let mut harness = Harness::new(&text, true);
        harness.start.page = 1;
        harness.refresh_hits();
        // The glide enters the zone four steps before it stops there.
        harness.lift_to(centre(0), point(-20.0, 300.0));
        harness.rest(500);
        assert_eq!(harness.start.page, 1, "not before 600 ms");
        harness.rest(120);
        assert_eq!(harness.start.page, 0, "20 DIP beside Start flips at 600 ms");
    }

    #[test]
    fn the_first_page_offers_no_flip_back() {
        let mut harness = Harness::new(&page_of(3), true);
        harness.lift_to(centre(0), point(-20.0, 300.0));
        let drag = harness
            .start
            .arrange
            .drag
            .as_ref()
            .expect("the tile is lifted");
        assert!(drag.dwell.is_none(), "{:?}", drag.dwell);
        harness.rest(700);
        assert_eq!(harness.start.page, 0);
    }

    #[test]
    fn a_last_page_holding_only_the_lifted_tile_offers_no_new_page() {
        let mut harness = Harness::new(&page_of(1), true);
        harness.lift_to(centre(0), point(590.0, 300.0));
        harness.rest(700);
        assert_eq!(harness.start.page_count(), 1);
        let mut more = Harness::new(&page_of(2), true);
        more.lift_to(centre(0), point(590.0, 300.0));
        more.rest(700);
        assert_eq!(more.start.page_count(), 2, "with other tiles, a new page");
    }

    #[test]
    fn resting_on_a_page_dot_shows_its_page_at_four_hundred_milliseconds() {
        let mut text = page_of(3);
        text.push_str("[page.p2]\norder = 2\n[tile.z]\nparent = page.p2\norder = 1\nsize = medium\ntarget = app:Z!App\nlabel = Z\n");
        let mut harness = Harness::new(&text, true);
        let dot = LogicalRect {
            left: 300.0,
            top: 542.0,
            right: 312.0,
            bottom: 554.0,
        };
        harness.dots.push((dot, 1));
        harness.refresh_hits();
        harness.lift_to(centre(0), point(306.0, 548.0));
        harness.rest(360);
        assert_eq!(harness.start.page, 0, "not before 400 ms");
        harness.rest(64);
        assert_eq!(harness.start.page, 1);
    }

    // #########
    // # Drops #
    // #########

    /// Where the pointer holds T0, lifted by `lift_to` from its centre, so
    /// its top-left sits on `cell`.
    fn holding_first_at(column: u32, row: u32) -> crate::render::LogicalPoint {
        point(16.0 + column as f32 * 48.0 + 54.0, 104.0 + row as f32 * 48.0 + 44.0)
    }

    fn cell_of(harness: &Harness, label: &str) -> (u32, u32) {
        let layout = crate::config::resolve_start_layout(harness.store.start(), &[]);
        let page = &layout.pages[0];
        let index = page
            .items
            .iter()
            .position(|item| match item {
                crate::config::StartItem::Tile(tile) => tile.label == label,
                crate::config::StartItem::Folder { name, .. } => name == label,
                crate::config::StartItem::Label(_) | crate::config::StartItem::Panel(_) => false,
            })
            .expect("on the first page");
        (page.cells[index].column, page.cells[index].row)
    }

    #[test]
    fn a_drop_on_free_cells_lands_where_the_tile_snaps_and_the_gap_stays() {
        let mut harness = Harness::new(&page_of(8), true);
        let target = holding_first_at(4, 4);
        harness.lift_to(centre(0), point(target.x + 9.0, target.y - 7.0));
        harness.release(point(target.x + 9.0, target.y - 7.0));
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::Place {
                    cell: Some((4, 4)),
                    ..
                })
            ),
            "{:?}",
            harness.edits
        );
        assert_eq!(cell_of(&harness, "T0"), (4, 4));
        assert_eq!(cell_of(&harness, "T1"), (2, 0), "nothing closes the gap");
    }

    #[test]
    fn a_drop_on_a_tile_shows_it_pushed_aside_before_the_release() {
        let mut harness = Harness::new(&page_of(8), false);
        // Over T1's right quarter, clear of its merge zone, T0 still snaps to
        // the cell T1 holds.
        let aim = point(holding_first_at(2, 0).x + 18.0, holding_first_at(2, 0).y);
        harness.lift_to(centre(0), aim);
        let ghost = harness
            .start
            .preview_slots()
            .into_iter()
            .find(|slot| slot.item.is_none())
            .expect("the ghost");
        assert_eq!((ghost.placed.column, ghost.placed.row), (2, 0));
        let pushed = harness
            .start
            .preview_slots()
            .into_iter()
            .find(|slot| slot.item == Some(1))
            .expect("T1");
        assert!(pushed.pushed);
        assert_eq!((pushed.placed.column, pushed.placed.row), (0, 0), "its nearest free cell");
        assert!(!harness.start.motion.reflow.is_empty(), "it slides there");
        harness.release(aim);
        assert_eq!(cell_of(&harness, "T0"), (2, 0));
        assert_eq!(cell_of(&harness, "T1"), (0, 0));
    }

    #[test]
    fn a_drop_the_page_has_no_room_for_is_refused_and_the_tile_flies_home() {
        let mut harness = Harness::new(&page_of(36), false);
        let before = harness.targets();
        harness.lift_to(centre(0), holding_first_at(1, 0));
        let plan = harness
            .start
            .arrange
            .drag
            .as_ref()
            .and_then(|drag| drag.plan.clone())
            .expect("a plan");
        assert!(!plan.fits(), "T1 has nowhere to go");
        harness.release(holding_first_at(1, 0));
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        assert_eq!(harness.targets(), before);
        assert!(harness.start.arrange.flight.is_some(), "it flies home");
        let footer = harness.start.arrange.footer.as_ref().expect("and Start says why");
        assert!(!footer.offers_step, "with nothing to undo");
    }

    #[test]
    fn a_move_key_steps_the_focused_tile_by_its_size_making_room_as_a_drop_does() {
        let mut harness = Harness::new(&page_of(4), true);
        harness.start.focus = Some(Target::Tile(0));
        let move_key = StartModifiers {
            alt: true,
            shift: true,
            ..StartModifiers::default()
        };
        key(&mut harness, StartKey::Right, move_key);
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::Place {
                    cell: Some((2, 0)),
                    ..
                })
            ),
            "{:?}",
            harness.edits
        );
        assert_eq!(cell_of(&harness, "T0"), (2, 0), "a medium steps two cells");
        assert_eq!(cell_of(&harness, "T1"), (0, 0), "the tile it lands on takes its place");
        assert_eq!(harness.start.focus, Some(Target::Tile(1)), "the focus follows it");
        key(&mut harness, StartKey::Up, move_key);
        assert_eq!(harness.edits.len(), 1, "at the top it stays");
    }

    #[test]
    fn a_move_key_on_a_full_page_swaps_the_tile_with_the_one_it_lands_on() {
        let mut harness = Harness::new(&page_of_sizes(&["large"; 6]), true);
        harness.start.focus = Some(Target::Tile(0));
        let move_key = StartModifiers {
            alt: true,
            shift: true,
            ..StartModifiers::default()
        };
        key(&mut harness, StartKey::Right, move_key);
        assert_eq!(cell_of(&harness, "T0"), (4, 0), "{:?}", harness.edits);
        assert_eq!(cell_of(&harness, "T1"), (0, 0));
    }

    #[test]
    fn a_move_key_at_the_right_edge_takes_the_tile_to_the_next_page() {
        let mut text = page_of_sizes(&["medium"]);
        text.push_str("[page.p2]\norder = 2\n");
        text = text.replace("label = T0\n", "label = T0\ncol = 10\nrow = 2\n");
        let mut harness = Harness::new(&text, true);
        harness.start.focus = Some(Target::Tile(0));
        let move_key = StartModifiers {
            alt: true,
            shift: true,
            ..StartModifiers::default()
        };
        key(&mut harness, StartKey::Right, move_key);
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::Place {
                    page: 1,
                    cell: Some((0, 2)),
                    ..
                })
            ),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_tile_lifted_out_of_a_folder_of_two_previews_what_the_drop_commits() {
        let text = "[page.p1]\norder = 1\n\
            [folder.f]\nparent = page.p1\norder = 1\nsize = wide\ncol = 0\nrow = 0\nname = Box\n\
            [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
            [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n\
            [tile.c]\nparent = page.p1\norder = 2\nsize = medium\ntarget = app:C!App\nlabel = C\n\
            col = 4\nrow = 0\n";
        let mut harness = Harness::new(text, true);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        let target = holding_first_at(6, 0);
        let below = point(target.x, 560.0);
        harness.lift_to(point(slot.left + 44.0, slot.top + 44.0), below);
        harness.glide(below, target, 6);
        let preview = harness.start.preview_slots();
        let cell_shown = |item: Option<usize>| {
            let slot = preview.iter().find(|slot| slot.item == item);
            let slot = slot.unwrap_or_else(|| panic!("{item:?} in {preview:?}"));
            (slot.placed.column, slot.placed.row)
        };
        let (ghost, folder, other) = (cell_shown(None), cell_shown(Some(0)), cell_shown(Some(1)));
        harness.release(target);
        assert!(!harness.edits.is_empty(), "the drop commits");
        assert_eq!(cell_of(&harness, "A"), ghost);
        assert_eq!(cell_of(&harness, "Box"), folder, "the group stays where it showed, B in it");
        assert_eq!(cell_of(&harness, "C"), other);
    }

    #[test]
    fn a_folder_left_with_a_hidden_tile_previews_staying_as_the_drop_keeps_it() {
        let text = "[page.p1]\norder = 1\n\
            [folder.f]\nparent = page.p1\norder = 1\nsize = wide\ncol = 0\nrow = 0\nname = Box\n\
            [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
            [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n\
            [tile.h]\nparent = folder.f\norder = 3\nsize = medium\ntarget = config:launcher.gone\n\
            [tile.c]\nparent = page.p1\norder = 2\nsize = medium\ntarget = app:C!App\nlabel = C\n\
            col = 4\nrow = 0\n";
        let mut harness = Harness::new(text, true);
        harness.start.open_folder(0);
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        let target = holding_first_at(3, 1);
        let below = point(target.x, 560.0);
        harness.lift_to(point(slot.left + 44.0, slot.top + 44.0), below);
        harness.glide(below, target, 6);
        let preview = harness.start.preview_slots();
        let folder = preview
            .iter()
            .find(|slot| slot.item == Some(0))
            .map(|slot| (slot.placed.column, slot.placed.row, slot.placed.columns))
            .expect("the folder previewed");
        harness.release(target);
        assert!(!harness.edits.is_empty(), "the drop commits");
        let layout = crate::config::resolve_start_layout(harness.store.start(), &[]);
        let page = &layout.pages[0];
        let index = page
            .items
            .iter()
            .position(|item| matches!(item, crate::config::StartItem::Folder { .. }))
            .expect("the folder stays, holding B and the hidden tile");
        let cell = page.cells[index];
        assert_eq!((cell.column, cell.row, cell.columns), folder);
        assert_eq!(folder.2, 4, "still wide");
    }

    #[test]
    fn a_tile_dropped_back_on_its_own_cell_changes_nothing() {
        let mut harness = Harness::new(&page_of(4), true);
        harness.lift_to(centre(0), holding_first_at(0, 0));
        harness.release(holding_first_at(0, 0));
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
    }

    /// From random places on a page of `sizes`, a pointer that stops reflows
    /// the page at most once.
    fn assert_a_still_pointer_never_keeps_reflowing(sizes: &[&str]) {
        let text = page_of_sizes(sizes);
        let mut seed = 0x1234_5678_u32;
        let mut next = |bound: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % bound.max(1)
        };
        for _ in 0..300 {
            let mut harness = Harness::new(&text, true);
            let places = harness.start.item_places();
            let (_, from) = places[next(places.len() as u32) as usize];
            let at = point(20.0 + next(560) as f32, 150.0 + next(380) as f32);
            harness.lift_to(point(from.left + 10.0, from.top + 10.0), at);
            harness.rest(400);
            let insertion = |harness: &Harness| {
                harness
                    .start
                    .arrange
                    .drag
                    .as_ref()
                    .and_then(|drag| drag.plan.as_ref().map(|plan| plan.anchor))
            };
            let mut last = insertion(&harness);
            let mut changes = 0;
            for _ in 0..120 {
                harness.tick();
                let now = insertion(&harness);
                if now != last {
                    changes += 1;
                    last = now;
                }
            }
            assert!(
                changes <= 1,
                "a still pointer at {at:?} reflowed {changes} times"
            );
        }
    }

    #[test]
    fn a_still_pointer_never_keeps_reflowing_on_a_mixed_page() {
        assert_a_still_pointer_never_keeps_reflowing(&[
            "medium", "small", "wide", "small", "small", "large", "medium", "small", "wide",
            "medium", "small", "medium",
        ]);
    }

    #[test]
    fn a_still_pointer_never_keeps_reflowing_among_wide_and_medium_tiles() {
        assert_a_still_pointer_never_keeps_reflowing(&[
            "wide", "medium", "medium", "wide", "medium", "medium", "large", "medium", "medium",
            "medium", "medium", "medium",
        ]);
    }

    #[test]
    fn a_still_pointer_never_keeps_reflowing_among_medium_tiles() {
        assert_a_still_pointer_never_keeps_reflowing(&["medium"; 12]);
    }

    #[test]
    fn a_still_pointer_never_keeps_reflowing_among_small_and_medium_tiles() {
        assert_a_still_pointer_never_keeps_reflowing(&[
            "small", "medium", "small", "medium", "small", "medium", "small", "medium", "small",
            "medium", "small", "medium",
        ]);
    }

    // ###########
    // # Folders #
    // ###########

    #[test]
    fn a_folder_springs_open_and_the_slot_under_the_tile_takes_it() {
        let mut harness = Harness::new(&page_with_folder(3), true);
        harness.lift_to(centre(0), centre(4));
        harness.rest(800);
        assert!(
            harness.start.arrange.folder.is_some(),
            "the folder sprang open"
        );
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        harness.move_to(point(slot.left + 20.0, slot.top + 44.0));
        let insert = |harness: &Harness| {
            harness
                .start
                .arrange
                .drag
                .as_ref()
                .map(|drag| drag.folder_insert)
        };
        assert_eq!(insert(&harness), Some(0), "the first slot");
        harness.move_to(point(slot.left + 64.0, slot.top + 44.0));
        assert_eq!(insert(&harness), Some(0), "still the first slot, under the tile");
        let second = point(slot.left + 96.0 + 54.0, slot.top + 44.0);
        harness.move_to(second);
        assert_eq!(insert(&harness), Some(1), "the second slot");
        harness.release(second);
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::MoveIntoFolder { index: Some(1), .. })
            ),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_tile_lifted_out_of_its_folder_never_springs_that_folder_open() {
        let mut harness = Harness::new(&page_with_folder(3), true);
        let before = harness.targets();
        harness.start.open_folder(4);
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        harness.lift_to(
            point(slot.left + 44.0, slot.top + 44.0),
            point(centre(2).x, 560.0),
        );
        harness.glide(point(centre(2).x, 560.0), centre(4), 6);
        harness.rest(900);
        assert!(
            harness.start.arrange.folder.is_none(),
            "its own folder stays shut"
        );
        harness.release(centre(4));
        assert_eq!(harness.targets(), before);
    }

    // ##########
    // # Resize #
    // ##########

    #[test]
    fn a_size_handle_dragged_four_cells_across_and_two_down_reads_as_wide() {
        let mut harness = Harness::new(&page_of_sizes(&["medium", "medium"]), true);
        let handle = harness
            .start
            .hits
            .iter()
            .find(|(_, target)| *target == Target::ResizeHandle(0))
            .map(|(bounds, _)| *bounds)
            .expect("the medium tile has a size handle");
        let origin = harness.start.item_places()[0].1;
        let grab = point(
            (handle.left + handle.right) / 2.0,
            (handle.top + handle.bottom) / 2.0,
        );
        harness.press(grab, false);
        harness.move_to(point(grab.x + 12.0, grab.y + 12.0));
        let to = point(origin.left + 188.0, origin.top + 92.0);
        harness.move_to(to);
        harness.release(to);
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::Resize { size, .. }) if *size == TileSize::Wide.footprint()
            ),
            "{:?}",
            harness.edits
        );
    }

    // ############
    // # Use mode #
    // ############

    #[test]
    fn use_mode_keys_never_unpin_or_resize() {
        let mut harness = Harness::new(&page_of(4), false);
        harness.start.focus = Some(Target::Tile(1));
        key(&mut harness, StartKey::Delete, StartModifiers::default());
        let control = StartModifiers {
            control: true,
            ..StartModifiers::default()
        };
        key(&mut harness, StartKey::Bigger, control);
        key(&mut harness, StartKey::Smaller, control);
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        harness.start.enter_edit_mode();
        harness.start.focus = Some(Target::Tile(1));
        key(&mut harness, StartKey::Bigger, control);
        assert!(matches!(
            harness.edits.last(),
            Some(LayoutEdit::Resize { .. })
        ));
    }

    #[test]
    fn with_the_layout_locked_a_use_mode_drag_and_move_do_nothing() {
        let mut harness = Harness::new(&page_of(4), false);
        harness.start.arrange.layout_locked = true;
        harness.press(centre(1), false);
        harness.glide(centre(1), centre(3), 6);
        assert!(harness.start.arrange.drag.is_none(), "no drag");
        harness.release(centre(3));
        assert!(
            harness.actions.is_empty(),
            "nor a click: {:?}",
            harness.actions
        );
        harness.start.focus = Some(Target::Tile(1));
        let move_right = StartModifiers {
            alt: true,
            shift: true,
            ..StartModifiers::default()
        };
        key(&mut harness, StartKey::Right, move_right);
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        // Edit mode still arranges.
        harness.start.enter_edit_mode();
        harness.lift_to(centre(0), point(centre(3).x + 36.0, centre(3).y));
        harness.rest(200);
        harness.release(point(centre(3).x + 36.0, centre(3).y));
        assert!(matches!(
            harness.edits.last(),
            Some(LayoutEdit::Place { .. })
        ));
        assert!(matches!(
            harness
                .start
                .on_pointer_at(StartPointerEvent::Exited, harness.now)
                .action,
            StartAction::None
        ));
    }

    #[test]
    fn with_the_layout_locked_undo_and_redo_walk_only_in_edit_mode() {
        let control = StartModifiers {
            control: true,
            ..StartModifiers::default()
        };
        let mut harness = Harness::new(&page_of(4), false);
        harness.start.arrange.layout_locked = true;
        key(&mut harness, StartKey::Undo, control);
        key(&mut harness, StartKey::Redo, control);
        assert!(harness.actions.is_empty(), "{:?}", harness.actions);
        harness.start.enter_edit_mode();
        key(&mut harness, StartKey::Undo, control);
        key(&mut harness, StartKey::Redo, control);
        assert_eq!(harness.actions, [StartAction::Undo, StartAction::Redo]);
        let mut unlocked = Harness::new(&page_of(4), false);
        key(&mut unlocked, StartKey::Undo, control);
        assert_eq!(unlocked.actions, [StartAction::Undo]);
    }
}
