//! A tile aimed inside an open group, through the pointer: the slot under the
//! lifted tile's centre takes it, the tiles between slide aside at once on
//! their own layers above the panel with the page's slide, a slot keeps the
//! aim until the centre goes 12 DIP past its cell, and the release lands in
//! the gap shown, mid-slide too. Esc or leaving the panel ends the slide, and
//! the page's slides and the group's never cut each other short.

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::drag_harness::{Harness, centre, page_of, point};
    use crate::config::{LayoutEdit, StartItem};
    use crate::render::theme::Palette;
    use crate::render::{Easing, LayerMotion, LogicalPoint, LogicalRect, Timing};
    use crate::ui::start::drag::{DragTarget, Spot};
    use crate::ui::start::layers_arrange::{GROUP_REFLOW_KEYS, OVERLAY_KEY};
    use crate::ui::start::motion::{Motion, ReflowTile};
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

    /// Four tiles on the page, then a group of six.
    fn page_with_group() -> String {
        let mut text = page_of(4);
        text.push_str("[folder.f]\nparent = page.p1\norder = 5\nsize = medium\nname = Box\n");
        for inner in 1..=6 {
            text.push_str(&format!(
                "[tile.in{inner}]\nparent = folder.f\norder = {inner}\nsize = medium\ntarget = app:In{inner}!App\nlabel = In{inner}\n"
            ));
        }
        text
    }

    fn slot(harness: &Harness, index: usize) -> LogicalRect {
        harness.start.folder_item_rect(index).expect("the panel shows")
    }

    /// The group open and its first tile lifted: held 10 DIP right of its
    /// centre, as `lift` leaves it, so its centre is 10 DIP left of the
    /// pointer.
    fn lifted_in_group() -> Harness {
        let mut harness = Harness::new(&page_with_group(), true);
        harness.start.open_folder(4);
        harness.refresh_hits();
        let first = slot(&harness, 0);
        let centre = point(first.left + 44.0, first.top + 44.0);
        harness.start.motion.overlay_dirty = false;
        harness.press(centre, false);
        harness.move_to(point(centre.x + 10.0, centre.y));
        assert!(harness.start.arrange.drag.is_some(), "the tile lifted");
        harness
    }

    /// The pointer that puts the lifted tile's centre `across` DIP right of
    /// the first slot's left, at the first row's middle.
    fn centre_at(harness: &Harness, across: f32) -> LogicalPoint {
        let first = slot(harness, 0);
        point(first.left + across + 10.0, first.top + 44.0)
    }

    fn insert(harness: &Harness) -> Option<usize> {
        let drag = harness.start.arrange.drag.as_ref()?;
        (drag.target == DragTarget::Folder).then_some(drag.folder_insert)
    }

    /// Where the gap shows among the group's slots.
    fn gap(harness: &Harness) -> Option<usize> {
        harness.start.folder_order(6).iter().position(Option::is_none)
    }

    /// The group's tiles sliding now: index, from, to.
    fn sliding(harness: &Harness) -> Vec<(usize, LogicalRect, LogicalRect)> {
        let reflow = harness.start.motion.reflow.iter();
        reflow.filter_map(|tile| Some((tile.group_tile?, tile.from, tile.to))).collect()
    }

    #[test]
    fn a_tile_lifted_in_its_group_opens_the_gap_in_its_own_slot_and_the_panel_draws_it_at_once() {
        let harness = lifted_in_group();
        assert_eq!(insert(&harness), Some(0));
        assert_eq!(gap(&harness), Some(0));
        assert!(sliding(&harness).is_empty(), "nothing moves under a tile lifted in place");
        assert!(harness.start.motion.overlay_dirty, "the panel draws the gap on the lifting move");
    }

    #[test]
    fn the_tiles_between_slide_aside_live_and_the_drop_lands_in_the_gap_shown() {
        let mut harness = lifted_in_group();
        let places: Vec<LogicalRect> = (0..3).map(|index| slot(&harness, index)).collect();
        harness.start.motion.overlay_dirty = false;
        let third = centre_at(&harness, 2.0 * 96.0 + 44.0);
        harness.move_to(third);
        assert_eq!(insert(&harness), Some(2), "the slot under the tile's centre");
        assert_eq!(gap(&harness), Some(2), "the gap shows where the aim is");
        let mut moved = sliding(&harness);
        moved.sort_by_key(|(index, ..)| *index);
        assert_eq!(moved, vec![(1, places[1], places[0]), (2, places[2], places[1])], "each slides one slot back");
        assert!(harness.start.motion.overlay_dirty, "the panel draws again without them");

        // They slide above the group's panel, as the page's tiles slide.
        let scene = harness.start.build_scene(&Palette::CORRIDOR);
        let panel = scene.layers.iter().position(|layer| layer.key == OVERLAY_KEY).expect("the panel shows");
        let slides: Vec<_> =
            scene.layers.iter().enumerate().filter(|(_, layer)| GROUP_REFLOW_KEYS.contains(&layer.key)).collect();
        assert_eq!(slides.len(), 2);
        for (at, layer) in slides {
            assert!(at > panel, "above the panel");
            let LayerMotion::From { timing, .. } = &layer.motion else {
                panic!("a slide: {:?}", layer.motion);
            };
            assert_eq!(*timing, Timing::new(150, Easing::Decelerate));
        }

        harness.release(third);
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::MoveIntoFolder { index: Some(2), .. })),
            "{:?}",
            harness.edits
        );
        assert!(sliding(&harness).is_empty(), "the slide ends with the drag");
        let Some(StartItem::Folder { tiles, .. }) = harness.start.open_folder_item() else {
            panic!("the group stays open");
        };
        let records: Vec<_> = tiles.iter().filter_map(|tile| tile.record.as_deref()).collect();
        assert_eq!(records[..3], ["tile.in2", "tile.in3", "tile.in1"], "it lands where the gap showed");
    }

    #[test]
    fn a_slot_keeps_the_aim_until_the_centre_goes_twelve_dip_past_its_cell() {
        let mut harness = lifted_in_group();
        // The cells meet 92 DIP right of the first slot's left.
        harness.move_to(centre_at(&harness, 98.0));
        assert_eq!(insert(&harness), Some(0), "6 DIP over the border, the first slot holds");
        harness.move_to(centre_at(&harness, 106.0));
        assert_eq!(insert(&harness), Some(1), "14 DIP over, the second takes it");
        for across in [86.0, 98.0, 84.0, 100.0, 86.0] {
            harness.move_to(centre_at(&harness, across));
            assert_eq!(insert(&harness), Some(1), "a tile held on the border at {across} never flickers");
            assert_eq!(gap(&harness), Some(1));
        }
        harness.release(centre_at(&harness, 86.0));
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::MoveIntoFolder { index: Some(1), .. })),
            "the drop lands in the gap shown, not the slot a fresh aim would pick: {:?}",
            harness.edits
        );

        let mut back = lifted_in_group();
        back.move_to(centre_at(&back, 106.0));
        back.move_to(centre_at(&back, 78.0));
        assert_eq!(insert(&back), Some(0), "14 DIP back over, the first slot takes it again");
    }

    #[test]
    fn esc_mid_slide_ends_the_slide_closes_the_gap_and_the_panel_draws_again() {
        let mut harness = lifted_in_group();
        harness.move_to(centre_at(&harness, 2.0 * 96.0 + 44.0));
        assert!(!sliding(&harness).is_empty(), "the slide is under way");
        harness.start.motion.overlay_dirty = false;
        let escape = StartKeyEvent::Pressed {
            key: StartKey::Escape,
            modifiers: StartModifiers::default(),
            repeat: false,
        };
        let outcome = harness.start.on_key_at(escape, harness.now);
        harness.apply(outcome);
        assert!(harness.start.arrange.drag.is_none(), "the drag ended");
        assert!(sliding(&harness).is_empty());
        assert!(harness.start.motion.overlay_dirty);
        assert_eq!(gap(&harness), None);
    }

    #[test]
    fn a_glide_out_of_the_panel_to_the_page_closes_the_group_and_ends_its_slides() {
        let mut harness = lifted_in_group();
        let third = centre_at(&harness, 2.0 * 96.0 + 44.0);
        harness.move_to(third);
        assert!(!sliding(&harness).is_empty(), "the slide is under way");
        harness.glide(third, centre(0), 4);
        assert!(harness.start.arrange.folder.is_none(), "the group closed");
        assert!(harness.start.motion.reflow.iter().all(|tile| tile.group_tile.is_none()));
    }

    #[test]
    fn a_wide_tile_dragged_into_a_group_aims_by_its_centre_not_the_pointer() {
        let mut text = String::from(
            "[page.p1]\norder = 1\n\
             [tile.w]\nparent = page.p1\norder = 1\nsize = wide\ntarget = app:W!App\nlabel = W\n\
             [folder.f]\nparent = page.p1\norder = 2\nsize = medium\nname = Box\n",
        );
        for inner in 1..=3 {
            text.push_str(&format!(
                "[tile.in{inner}]\nparent = folder.f\norder = {inner}\nsize = medium\ntarget = app:In{inner}!App\n"
            ));
        }
        let mut harness = Harness::new(&text, true);
        let places = harness.start.item_places();
        let (wide, folder) = (places[0].1, places[1].1);
        let on_folder = point((folder.left + folder.right) / 2.0, (folder.top + folder.bottom) / 2.0);
        // Held 30 DIP right of its left once lifted: its centre sits 62 DIP
        // right of the pointer.
        harness.lift_to(point(wide.left + 20.0, wide.top + 44.0), on_folder);
        harness.rest(800);
        assert!(harness.start.arrange.folder.is_some(), "the group sprang open");
        harness.refresh_hits();
        let first = slot(&harness, 0);
        let at = point(first.left + 40.0, first.top + 44.0);
        harness.move_to(at);
        assert_eq!(insert(&harness), Some(1), "the pointer is over the first slot, the tile's centre over the second");
        harness.release(at);
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::MoveIntoFolder { index: Some(1), .. })),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_release_during_the_slide_lands_in_the_gap_shown() {
        let mut harness = lifted_in_group();
        let fourth = centre_at(&harness, 3.0 * 96.0 + 44.0);
        harness.move_to(fourth);
        assert!(!sliding(&harness).is_empty(), "the slide is under way");
        let shown = gap(&harness);
        assert_eq!(shown, Some(3));
        harness.release(fourth);
        let dropped = match harness.edits.last() {
            Some(LayoutEdit::MoveIntoFolder { index, .. }) => *index,
            other => panic!("{other:?}"),
        };
        assert_eq!(dropped, shown);
    }

    #[test]
    fn a_group_slide_and_a_page_slide_each_keep_the_other_running() {
        let rect = |left: f32| LogicalRect { left, top: 0.0, right: left + 88.0, bottom: 88.0 };
        let page = |index| ReflowTile { item: Spot::page(index), group_tile: None, from: rect(0.0), to: rect(96.0) };
        let group = |index| ReflowTile { item: Spot::page(4), group_tile: Some(index), from: rect(96.0), to: rect(0.0) };
        let now = Instant::now();
        let at = |milliseconds| now + Duration::from_millis(milliseconds);
        let mut motion = Motion::default();
        motion.start_reflow(vec![page(0), page(1)], at(150));
        // The scene started the page's slides.
        motion.reflow_started = false;
        motion.start_reflow(vec![group(2)], at(200));
        assert_eq!(motion.reflow_tile(false, 0), Some(&page(0)));
        assert_eq!(motion.reflow_tile(false, 1), Some(&page(1)));
        assert_eq!(motion.reflow_tile(true, 0), Some(&group(2)));
        assert!(!motion.reflow_started, "the page's slides run on, never started again");
        assert!(motion.group_reflow_started);
        assert_eq!(motion.reflow_until, Some(at(200)));

        motion.group_reflow_started = false;
        motion.start_reflow(vec![page(3)], at(180));
        assert_eq!(motion.reflow_tile(true, 0), Some(&group(2)), "the group's slide runs on");
        assert!(!motion.group_reflow_started);
        assert_eq!(motion.reflow_tile(false, 0), Some(&page(3)));
        assert_eq!(motion.reflow_tile(false, 1), None, "the page's earlier slides gave way");
        assert_eq!(motion.reflow_until, Some(at(200)), "the longer slide sets the end");
    }
}
