//! The drag rules groups and labels add, each at its threshold: the lifted
//! tile shrinks only once the pointer has settled for 135 ms and grows again
//! when it moves, the cue is ready only once the 500 ms hold is done, a
//! release right after the hold still groups though no deadline fired, a
//! group's size handle keeps it on the grid at the last column, and a label
//! or a group dropped into a group's panel flies home and says why.

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::drag_harness::{Harness, centre, page_of, point};
    use crate::config::{Footprint, LayoutEdit};
    use crate::locale::Catalog;
    use crate::ui::start::Rendition;

    fn rendition(harness: &Harness) -> Option<Rendition> {
        harness.start.lifted().map(|lifted| lifted.rendition)
    }

    fn ready(harness: &Harness) -> Option<bool> {
        harness.start.arrange.drag.as_ref()?.merge_cue().map(|cue| cue.ready)
    }

    #[test]
    fn the_lifted_tile_shrinks_only_once_the_pointer_settles_and_grows_when_it_moves() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        harness.rest(96);
        assert_eq!(rendition(&harness), Some(Rendition::Full), "112 ms still: not settled");
        harness.rest(48);
        assert_eq!(rendition(&harness), Some(Rendition::Merging), "160 ms still: settled");
        harness.move_to(point(centre(5).x + 6.0, centre(5).y));
        assert_eq!(rendition(&harness), Some(Rendition::Full), "a move past 4 DIP starts the settle again");
    }

    #[test]
    fn the_cue_is_ready_only_once_the_hold_is_done() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        harness.rest(448);
        assert_eq!(ready(&harness), Some(false), "464 ms: still holding");
        harness.rest(64);
        assert_eq!(ready(&harness), Some(true), "past 500 ms: ready");
    }

    #[test]
    fn a_release_after_the_hold_but_before_its_deadline_fires_still_groups() {
        let mut harness = Harness::new(&page_of(8), true);
        harness.lift_to(centre(0), centre(5));
        assert_eq!(ready(&harness), Some(false));
        // Time passes with no deadline fired, as when the release comes first.
        harness.now += Duration::from_millis(520);
        harness.release(centre(5));
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::MakeFolder { .. })),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_group_at_the_last_column_grows_only_downward() {
        let text = "[page.p1]\norder = 1\n\
            [folder.g]\nparent = page.p1\norder = 1\ncol = 11\nrow = 0\nsize = 1x1\nname = Edge\n\
            [tile.a]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:A!App\n";
        let mut harness = Harness::new(text, true);
        let handle = point(580.0, 180.0);
        harness.press(handle, false);
        harness.glide(handle, point(700.0, 230.0), 8);
        let footprint = harness.start.arrange.drag.as_ref().map(|drag| drag.footprint);
        assert_eq!(footprint, Some((1, 2)), "held to the grid's last column");
        harness.release(point(700.0, 230.0));
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::Resize { size, .. }) if *size == Footprint::new(1, 2)),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_label_dropped_into_a_group_s_panel_flies_home_and_says_groups_hold_tiles() {
        let text = "[page.p1]\norder = 1\n\
            [label.l]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x1\ntext = Head\n\
            [folder.g]\nparent = page.p1\norder = 2\ncol = 0\nrow = 2\nsize = medium\nname = Box\n\
            [tile.a]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:A!App\n\
            [tile.b]\nparent = folder.g\norder = 2\nsize = medium\ntarget = app:B!App\n";
        let mut harness = Harness::new(text, true);
        let label = point(100.0, 164.0);
        harness.lift_to(label, point(100.0, 400.0));
        harness.start.open_folder(1);
        harness.refresh_hits();
        let slot = harness.start.folder_item_rect(1).expect("the panel shows");
        let into = point(slot.left + 40.0, slot.top + 40.0);
        harness.glide(point(100.0, 400.0), into, 6);
        let before = harness.targets();
        harness.release(into);
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        assert_eq!(harness.targets(), before);
        assert!(harness.start.arrange.flight.is_some(), "it flies home");
        let said = harness.start.arrange.footer.as_ref().map(|line| line.text.clone());
        assert_eq!(said.as_deref(), Some(Catalog::english().text(crate::ui::start::start_copy::GROUPS_HOLD_TILES)));
    }
}
