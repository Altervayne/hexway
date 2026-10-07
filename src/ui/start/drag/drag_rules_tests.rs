//! The drag rules one at a time, each at its threshold: the lift distance, the
//! merge dwell and the stillness that restarts it, the edge and page-dot
//! dwells and how far beside Start the edge zones reach, where a page flip or
//! a new page is never offered, the aim memory after a reflow, a still pointer
//! that never keeps reflowing, the release that takes a pending insertion, the
//! folder's halves and spring, the resize mapping, use mode (no merges, no
//! unpinning or resizing keys) and Lock Start layout.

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
    fn use_mode_never_merges_and_a_lifted_folder_never_rings() {
        let mut harness = Harness::new(&page_of(8), false);
        harness.lift_to(centre(0), centre(5));
        harness.rest(900);
        assert_eq!(merge(&harness), None, "use mode never merges");
        let mut folder = Harness::new(&page_with_folder(1), true);
        folder.lift_to(centre(4), centre(2));
        folder.rest(900);
        assert_eq!(merge(&folder), None, "a folder never merges");
    }

    #[test]
    fn passing_an_edge_zone_onto_the_ghost_keeps_the_merge_ring() {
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
        assert_eq!(merge(&harness), Some(5), "the ghost keeps the merge");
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
            top: 590.0,
            right: 312.0,
            bottom: 602.0,
        };
        harness.dots.push((dot, 1));
        harness.refresh_hits();
        harness.lift_to(centre(0), point(306.0, 596.0));
        harness.rest(360);
        assert_eq!(harness.start.page, 0, "not before 400 ms");
        harness.rest(64);
        assert_eq!(harness.start.page, 1);
    }

    // #############
    // # Insertion #
    // #############

    #[test]
    fn for_a_moment_after_a_reflow_targets_are_the_places_the_eye_followed() {
        let mut harness = Harness::new(&page_of(8), true);
        // The left quarter of T3: the insertion moves before it.
        harness.lift_to(centre(0), point(16.0 + 3.0 * 96.0 + 7.0, centre(3).y));
        harness.rest(160);
        let drag = harness.start.arrange.drag.as_ref().expect("lifted");
        assert_eq!(drag.insert_index, 2, "the insertion settled");
        // Where T2 was before the reflow, the ghost is now; the eye still
        // follows T2 there.
        harness.move_to(point(16.0 + 2.0 * 96.0 + 30.0, centre(2).y));
        let drag = harness.start.arrange.drag.as_ref().expect("lifted");
        assert_eq!(drag.over_tile, Some(2));
        assert_eq!(
            drag.dwell.map(|dwell| dwell.zone),
            Some(DwellZone::Merge(2))
        );
    }

    #[test]
    fn where_the_ghost_was_before_a_reflow_the_tile_there_now_is_aimed_at() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), point(16.0 + 3.0 * 96.0 + 7.0, centre(3).y));
        harness.rest(160);
        // The ghost sat in the first slot before the reflow; T1 sits there now.
        harness.move_to(centre(0));
        let drag = harness.start.arrange.drag.as_ref().expect("lifted");
        assert_eq!(drag.over_tile, Some(1));
    }

    #[test]
    fn a_quick_release_takes_the_pending_insertion() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), point(centre(5).x, centre(5).y + 60.0));
        harness.rest(200);
        let quarter = point(centre(3).x - 36.0, centre(3).y);
        harness.glide(point(centre(5).x, centre(5).y + 60.0), quarter, 4);
        harness.release(quarter);
        assert!(
            matches!(
                harness.edits.last(),
                Some(LayoutEdit::Move { index: 2, .. })
            ),
            "{:?}",
            harness.edits
        );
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
                    .map(|drag| drag.insert_index)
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
    fn a_folder_springs_open_and_its_halves_place_a_tile_before_or_after() {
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
        assert_eq!(insert(&harness), Some(0), "the left half goes before");
        harness.move_to(point(slot.left + 64.0, slot.top + 44.0));
        assert_eq!(insert(&harness), Some(1), "the right half goes after");
        harness.release(point(slot.left + 64.0, slot.top + 44.0));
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
                Some(LayoutEdit::Resize {
                    size: TileSize::Wide,
                    ..
                })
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
            Some(LayoutEdit::Move { .. })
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
