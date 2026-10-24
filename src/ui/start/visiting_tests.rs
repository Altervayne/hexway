//! A short screen, driven as the application drives it: a tile placed in a
//! row the screen lacks shows on the next page with room, its tip names its
//! place, and the page bar says so once with Show; a tall screen shows it at
//! home; an edit elsewhere never writes it, and dragging it does.

#[cfg(test)]
mod tests {
    use crate::config::{LayoutEdit, StartLayout, VisitHome, resolve_start_layout};
    use crate::ui::start::drag::drag_harness::{Harness, centre};
    use crate::ui::start::edit::MenuAction;

    /// A medium on the first row, and one on rows 9 and 10 of the stored
    /// grid.
    const DEEP: &str = "[page.p1]\norder = 1\n\
        [tile.top]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Top!App\nlabel = Top\n\
        [tile.deep]\nparent = page.p1\norder = 2\ncol = 4\nrow = 9\nsize = medium\ntarget = app:Deep!App\nlabel = Deep\n";

    /// The page and the cell `settings.ini` gives the tile `record`.
    fn stored(harness: &Harness, record: &str) -> (usize, (u32, u32)) {
        let layout: StartLayout = resolve_start_layout(harness.store.start(), &[]);
        for (number, page) in layout.pages.iter().enumerate() {
            if let Some(at) = page.items.iter().position(|item| item.record() == Some(record)) {
                return (number, (page.cells[at].column, page.cells[at].row));
            }
        }
        panic!("{record} is stored nowhere");
    }

    #[test]
    fn a_tile_in_rows_the_screen_lacks_visits_the_next_page_and_says_so_once() {
        let harness = Harness::sized(DEEP, true, 8);
        assert_eq!(harness.start.layout.pages.len(), 2, "a page past the last holds it");
        assert_eq!(harness.start.layout.pages[1].items[0].record(), Some("tile.deep"));
        let home = harness.start.arrange.homes[1][0];
        assert_eq!(home, Some(VisitHome { page: 0, row: 9, rows: 2, column: 4, columns: 2 }));
        let line = harness.start.arrange.footer.as_ref().expect("the page bar says so");
        assert_eq!(line.shows_page, Some(1), "with Show, for the page it is on");
        assert_eq!(line.text, "1 tile needs more rows than this screen has; it is on page 2 for now.");

        let mut shown = harness;
        shown.start.page = 1;
        let tip = shown.start.visiting_tip(0).expect("its mark's tip");
        assert_eq!(tip, "Placed in rows 10 to 11 of page 1; this screen shows 8 rows.");

        let tall = Harness::sized(DEEP, true, 12);
        assert_eq!(tall.start.layout.pages.len(), 1, "twelve rows show it at home");
        assert!(tall.start.arrange.homes.iter().flatten().all(Option::is_none));
        assert!(tall.start.arrange.footer.is_none());
    }

    /// What deleting the page shown would ask.
    fn delete_question(harness: &Harness) -> Option<String> {
        harness.start.more_rows().into_iter().find_map(|row| match row.action {
            Some(MenuAction::ConfirmEdit { edit: LayoutEdit::DeletePage { .. }, question, .. }) => Some(question),
            _ => None,
        })
    }

    #[test]
    fn deleting_a_page_counts_the_tiles_it_keeps_wherever_they_show() {
        let text = format!(
            "{DEEP}[page.p2]\norder = 2\n\
             [tile.other]\nparent = page.p2\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:O!App\nlabel = O\n"
        );
        let mut harness = Harness::sized(&text, true, 8);
        assert_eq!(harness.start.layout.pages[1].items.len(), 2, "Deep visits the second page");
        assert_eq!(delete_question(&harness).as_deref(), Some("Delete this page and its 2 tiles?"), "Deep included");
        harness.start.page = 1;
        assert_eq!(delete_question(&harness).as_deref(), Some("Delete this page and its tile?"), "the visitor is not its");

        let mut added = Harness::sized(DEEP, true, 8);
        added.start.page = 1;
        assert_eq!(delete_question(&added), None, "a page only visitors make is no page to delete");
    }

    #[test]
    fn a_drop_on_the_shown_row_of_a_straddling_visitors_home_is_refused_and_it_keeps_its_place() {
        let text = "[page.p1]\norder = 1\n\
            [tile.a]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:A!App\nlabel = A\n\
            [tile.b]\nparent = page.p1\norder = 2\ncol = 0\nrow = 7\nsize = medium\ntarget = app:B!App\nlabel = B\n";
        let mut harness = Harness::sized(text, true, 8);
        assert_eq!(harness.start.layout.pages[1].items[0].record(), Some("tile.b"), "b visits page 2");
        let row_six = crate::render::LogicalPoint { x: 60.0, y: 104.0 + 6.0 * 48.0 + 44.0 };
        harness.lift_to(centre(0), row_six);
        let plan = harness.start.arrange.drag.as_ref().and_then(|drag| drag.plan.clone());
        assert!(plan.is_some_and(|plan| !plan.fits()), "the critical outline over b's row");
        harness.release(row_six);
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        assert_eq!(stored(&harness, "tile.a"), (0, (0, 0)));
        assert_eq!(stored(&harness, "tile.b"), (0, (0, 7)), "b's home is whole when room returns");
    }

    #[test]
    fn an_edit_elsewhere_never_writes_the_visitor_and_a_drag_of_it_does() {
        let mut harness = Harness::sized(DEEP, true, 8);
        harness.lift_to(centre(0), centre(1));
        harness.release(centre(1));
        assert_eq!(stored(&harness, "tile.top"), (0, (2, 0)), "the drag moved Top");
        assert_eq!(stored(&harness, "tile.deep"), (0, (4, 9)), "Deep keeps its place");

        harness.start.page = 1;
        harness.refresh_hits();
        harness.lift_to(centre(0), centre(2));
        harness.release(centre(2));
        let (page, cell) = stored(&harness, "tile.deep");
        assert_eq!((page, cell), (1, (4, 0)), "dragged, it is written where it was dropped");
    }
}
