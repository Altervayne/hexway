//! Tab panels on Start, driven as the application drives them: a click
//! shows a tab and a hover never does, the tab shown is remembered, a tile
//! dragged into the shown tab lands on the tab's own cells, a hold on a pill
//! shows its tab and a release there fills its first free cell, a cancelled
//! drag shows again the tab it switched from, an item dragged out lands on
//! the page, a tile held on a tab's tile groups there, a pill dragged along
//! the strip moves its tab, a panel never shrinks below what a tab holds,
//! and the keys walk the strip and the tab.

#[cfg(test)]
mod tests {
    use super::super::super::drag::drag_harness::{Harness, point};
    use crate::config::{LayoutEdit, StartItem, StartLayout, StartPanel, resolve_start_layout};
    use crate::render::LogicalPoint;
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers, Target};

    /// A page with a 12 x 4 panel of three tabs ("Proton" with two mediums
    /// and a small, "Communication" with one medium, "Web & Storage" empty)
    /// and two mediums under it.
    fn written() -> String {
        let tile = |id: &str, parent: &str, order: u32, cell: (u32, u32), size: &str| {
            format!(
                "[tile.{id}]\nparent = {parent}\norder = {order}\ncol = {}\nrow = {}\nsize = {size}\ntarget = app:{id}!App\nlabel = {id}\n",
                cell.0, cell.1
            )
        };
        let mut text = String::from(
            "[page.p1]\norder = 1\n\
             [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x4\n\
             [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
             [tab.two]\nparent = container.c\norder = 2\nname = Communication\n\
             [tab.three]\nparent = container.c\norder = 3\nname = Web & Storage\n",
        );
        text.push_str(&tile("mail", "tab.one", 1, (0, 0), "medium"));
        text.push_str(&tile("drive", "tab.one", 2, (2, 0), "medium"));
        text.push_str(&tile("pass", "tab.one", 3, (5, 2), "small"));
        text.push_str(&tile("chat", "tab.two", 1, (0, 0), "medium"));
        text.push_str(&tile("page", "page.p1", 2, (0, 4), "medium"));
        text.push_str(&tile("far", "page.p1", 3, (2, 4), "medium"));
        text
    }

    /// The pill of tab `tab`, as last measured.
    fn pill(harness: &Harness, tab: usize) -> LogicalPoint {
        let strip = harness.start.strip_of(0).expect("the panel's strip is measured");
        let rect = strip.pill(tab).expect("the pill shows");
        point((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0)
    }

    /// The middle of a medium at `cell` of the shown tab, and of the page.
    fn in_tab(cell: (u32, u32)) -> LogicalPoint {
        point(16.0 + cell.0 as f32 * 48.0 + 44.0, 152.0 + cell.1 as f32 * 48.0 + 44.0)
    }

    fn on_page(cell: (u32, u32)) -> LogicalPoint {
        point(16.0 + cell.0 as f32 * 48.0 + 44.0, 104.0 + cell.1 as f32 * 48.0 + 44.0)
    }

    fn panel(layout: &StartLayout) -> &StartPanel {
        layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                StartItem::Panel(panel) => Some(panel),
                _ => None,
            })
            .expect("a panel")
    }

    fn records(items: &[StartItem]) -> Vec<String> {
        items.iter().filter_map(|item| item.record().map(str::to_owned)).collect()
    }

    fn click(harness: &mut Harness, at: LogicalPoint) {
        harness.press(at, false);
        harness.release(at);
    }

    fn key(harness: &mut Harness, key: StartKey, modifiers: StartModifiers) {
        let event = StartKeyEvent::Pressed { key, modifiers, repeat: false };
        let outcome = harness.start.on_key_at(event, harness.now);
        harness.apply(outcome);
    }

    fn plain(harness: &mut Harness, pressed: StartKey) {
        key(harness, pressed, StartModifiers::default());
    }

    #[test]
    fn a_click_shows_a_tab_a_hover_never_does_and_the_shown_tab_is_kept() {
        let mut harness = Harness::new(&written(), false);
        assert_eq!(harness.start.shown_tab(0), Some(0), "a panel never picked shows its first tab");
        let communication = pill(&harness, 1);
        click(&mut harness, communication);
        assert_eq!(harness.start.shown_tab(0), Some(1));
        let proton = pill(&harness, 0);
        harness.move_to(proton);
        harness.rest(800);
        assert_eq!(harness.start.shown_tab(0), Some(1), "a hover never switches");
        assert_eq!(harness.start.open_tabs_changed(), Some(vec![("c".to_owned(), "two".to_owned())]));
        assert_eq!(harness.start.open_tabs_changed(), None, "kept once");
        let mut reopened = Harness::new(&written(), false);
        reopened.start.set_open_tabs(vec![("c".to_owned(), "two".to_owned())]);
        assert_eq!(reopened.start.shown_tab(0), Some(1), "the kept tab shows on the next open");
        reopened.start.set_open_tabs(vec![("c".to_owned(), "gone".to_owned())]);
        assert_eq!(reopened.start.shown_tab(0), Some(0), "a tab that is gone shows the first");
    }

    #[test]
    fn a_tile_dragged_up_into_the_second_of_two_stacked_panels_lands_in_its_tab() {
        let text = "[page.p1]\norder = 1\n\
            [container.a]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x3\n\
            [tab.a1]\nparent = container.a\norder = 1\nname = Work\n\
            [container.b]\nparent = page.p1\norder = 2\ncol = 0\nrow = 3\nsize = 9x3\n\
            [tab.b1]\nparent = container.b\norder = 1\nname = Play\n\
            [tile.t]\nparent = page.p1\norder = 3\ncol = 0\nrow = 6\nsize = medium\ntarget = app:T!App\nlabel = T\n";
        let mut harness = Harness::new(text, true);
        let panels_before = resolve_start_layout(harness.store.start(), &[]).pages[0].cells.clone();
        harness.lift_to(point(60.0, 436.0), point(252.0, 340.0));
        harness.release(point(252.0, 340.0));
        assert!(
            matches!(harness.edits.last(), Some(LayoutEdit::PlaceInTab { cell: Some((4, 0)), .. })),
            "{:?}",
            harness.edits
        );
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert_eq!(layout.pages[0].cells[..2], panels_before[..2], "neither panel was pushed");
    }

    #[test]
    fn a_tile_dragged_into_the_shown_tab_lands_on_its_own_cells() {
        let mut harness = Harness::new(&written(), true);
        harness.lift_to(on_page((0, 4)), in_tab((6, 0)));
        harness.release(in_tab((6, 0)));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::PlaceInTab { cell: Some((6, 0)), .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let proton = &panel(&layout).tabs[0];
        let at = proton.items.iter().position(|item| item.record() == Some("tile.page")).expect("in the tab");
        assert_eq!((proton.cells[at].column, proton.cells[at].row), (6, 0));
        assert_eq!(records(&layout.pages[0].items), ["container.c", "tile.far"]);
    }

    #[test]
    fn a_hold_on_a_pill_shows_its_tab_and_a_release_there_fills_its_first_free_cell() {
        let mut harness = Harness::new(&written(), true);
        let web = pill(&harness, 2);
        harness.lift_to(on_page((0, 4)), web);
        harness.rest(200);
        assert_eq!(harness.start.shown_tab(0), Some(0), "200 ms: still holding");
        harness.rest(300);
        assert_eq!(harness.start.shown_tab(0), Some(2), "past 400 ms the tab shows");
        harness.release(web);
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::PlaceInTab { cell: None, .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let storage = &panel(&layout).tabs[2];
        assert_eq!(records(&storage.items), ["tile.page"]);
        assert_eq!((storage.cells[0].column, storage.cells[0].row), (0, 0));
        assert_eq!(harness.start.shown_tab(0), Some(2), "the tab dropped into stays shown");
    }

    #[test]
    fn a_cancelled_drag_shows_again_the_tab_its_hold_switched_from() {
        let mut harness = Harness::new(&written(), true);
        let communication = pill(&harness, 1);
        harness.lift_to(on_page((0, 4)), communication);
        harness.rest(500);
        assert_eq!(harness.start.shown_tab(0), Some(1));
        plain(&mut harness, StartKey::Escape);
        assert!(harness.start.arrange.drag.is_none());
        assert_eq!(harness.start.shown_tab(0), Some(0), "back to the tab it showed");
        assert!(harness.edits.is_empty());
    }

    #[test]
    fn an_item_dragged_out_of_a_tab_lands_on_the_page_and_none_is_lost() {
        let mut harness = Harness::new(&written(), true);
        let before = harness.targets();
        harness.lift_to(in_tab((0, 0)), on_page((6, 4)));
        harness.release(on_page((6, 4)));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::Place { cell: Some((6, 4)), .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert!(records(&layout.pages[0].items).contains(&"tile.mail".to_owned()));
        assert_eq!(records(&panel(&layout).tabs[0].items), ["tile.drive", "tile.pass"]);
        assert_eq!(harness.targets(), before, "every tile is still somewhere");
    }

    #[test]
    fn a_tile_held_on_a_tiles_middle_in_a_tab_groups_there() {
        let mut harness = Harness::new(&written(), true);
        harness.lift_to(on_page((0, 4)), in_tab((2, 0)));
        harness.rest(560);
        harness.release(in_tab((2, 0)));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::MakeFolder { .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let proton = &panel(&layout).tabs[0];
        let group = proton.items.iter().find_map(|item| match item {
            StartItem::Folder { tiles, .. } => Some(tiles.len()),
            _ => None,
        });
        assert_eq!(group, Some(2), "the group sits in the tab with both tiles");
    }

    #[test]
    fn a_pill_dragged_along_the_strip_moves_its_tab() {
        let mut harness = Harness::new(&written(), true);
        let web = pill(&harness, 2);
        let front = point(pill(&harness, 0).x - 30.0, web.y);
        harness.press(web, false);
        harness.glide(web, front, 10);
        assert!(harness.start.arrange.tab_drag.is_some(), "the tab moves along the strip");
        assert!(harness.start.tab_insert_marker(0).is_some(), "its marker shows");
        harness.release(front);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let names: Vec<&str> = panel(&layout).tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["Web & Storage", "Proton", "Communication"]);
    }

    #[test]
    fn a_panel_never_shrinks_below_what_a_tab_holds() {
        let mut harness = Harness::new(&written(), true);
        let grip = harness
            .start
            .hits
            .iter()
            .find(|(_, target)| *target == Target::Grip(0))
            .map(|(rect, _)| point((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0))
            .expect("the grip answers in edit mode");
        harness.press(grip, false);
        harness.glide(grip, point(202.0, 242.0), 12);
        assert_eq!(harness.start.resize_blocked_by().as_deref(), Some("Proton"), "the small tile at 5, 2 holds it");
        harness.release(point(202.0, 242.0));
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert_eq!(panel(&layout).size.cells(), (12, 4), "the panel keeps its size");
    }

    #[test]
    fn the_arrows_land_on_the_strip_walk_the_tabs_and_go_into_the_shown_one() {
        let mut harness = Harness::new(&written(), false);
        plain(&mut harness, StartKey::Down);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)), "the strip is the first stop");
        plain(&mut harness, StartKey::Right);
        assert_eq!((harness.start.focus, harness.start.shown_tab(0)), (Some(Target::Pill(0, 1)), Some(1)));
        plain(&mut harness, StartKey::Left);
        assert_eq!((harness.start.focus, harness.start.shown_tab(0)), (Some(Target::Pill(0, 0)), Some(0)));
        plain(&mut harness, StartKey::Down);
        assert_eq!(harness.start.focus, Some(Target::Inner(0, 0)), "Down goes into the tab");
        plain(&mut harness, StartKey::Right);
        assert_eq!(harness.start.focus, Some(Target::Inner(0, 1)));
        plain(&mut harness, StartKey::Up);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)), "Up from the top row comes back to the strip");
        plain(&mut harness, StartKey::Enter);
        assert_eq!(harness.start.focus, Some(Target::Inner(0, 0)), "Enter goes in too");
        plain(&mut harness, StartKey::Down);
        plain(&mut harness, StartKey::Down);
        assert_eq!(harness.start.focus, Some(Target::Tile(1)), "below the panel, the page");
        plain(&mut harness, StartKey::Up);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)), "from outside, the strip, never inside");
        let control = StartModifiers { control: true, ..StartModifiers::default() };
        key(&mut harness, StartKey::Tab, control);
        assert_eq!((harness.start.focus, harness.start.shown_tab(0)), (Some(Target::Pill(0, 1)), Some(1)));
        key(&mut harness, StartKey::Tab, StartModifiers { shift: true, ..control });
        key(&mut harness, StartKey::Tab, StartModifiers { shift: true, ..control });
        assert_eq!(harness.start.shown_tab(0), Some(2), "round the first tab to the last");
    }

    #[test]
    fn more_tabs_lists_every_tab_and_the_one_picked_keeps_a_place_on_the_strip() {
        let narrow = written().replace("size = 12x4", "size = 6x4");
        let mut harness = Harness::new(&narrow, false);
        let more = harness.start.strip_of(0).and_then(|strip| strip.more.clone()).expect("a 6 x 4 strip folds");
        assert_eq!(more.1, [2], "Web & Storage folds");
        let button = point((more.0.left + more.0.right) / 2.0, (more.0.top + more.0.bottom) / 2.0);
        click(&mut harness, button);
        let rows: Vec<(String, bool)> = harness
            .start
            .arrange
            .menu
            .as_ref()
            .expect("the list opens")
            .rows
            .iter()
            .map(|row| (row.label.clone(), row.checked))
            .collect();
        let shown = |name: &str, checked| (name.to_owned(), checked);
        assert_eq!(rows, [shown("Proton", true), shown("Communication", false), shown("Web & Storage", false)]);
        let outcome = harness.start.activate_menu_row(2, harness.now);
        harness.apply(outcome);
        assert_eq!(harness.start.shown_tab(0), Some(2));
        assert!(harness.start.strip_of(0).and_then(|strip| strip.pill(2)).is_some(), "the shown tab is never folded");
    }

    #[test]
    fn a_new_tab_shows_with_its_name_field_open() {
        let mut harness = Harness::new(&written(), true);
        let plus = harness.start.strip_of(0).and_then(|strip| strip.plus).expect("edit mode shows +");
        click(&mut harness, point((plus.left + plus.right) / 2.0, (plus.top + plus.bottom) / 2.0));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::AddTab { .. })), "{:?}", harness.edits);
        assert_eq!(harness.start.shown_tab(0), Some(3));
        assert!(harness.start.renaming_tab(0, 3));
        let field = harness.start.arrange.name.as_ref().expect("the name field");
        assert_eq!(field.text.text(), "Tab 4");
    }

    #[test]
    fn tab_walks_the_strip_as_one_stop_and_the_pill_takes_its_own_keys() {
        let mut harness = Harness::new(&written(), true);
        plain(&mut harness, StartKey::Tab);
        assert_eq!(harness.start.focus, Some(Target::Tile(0)), "in edit mode the panel itself first");
        plain(&mut harness, StartKey::Tab);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)));
        plain(&mut harness, StartKey::Tab);
        assert_eq!(harness.start.focus, Some(Target::Inner(0, 0)), "then the shown tab's items");
        harness.start.focus = Some(Target::Pill(0, 0));
        let moving = StartModifiers { alt: true, shift: true, ..StartModifiers::default() };
        key(&mut harness, StartKey::Right, moving);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let names: Vec<&str> = panel(&layout).tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["Communication", "Proton", "Web & Storage"]);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 1)), "the focus moves with it");
        plain(&mut harness, StartKey::Rename);
        assert!(harness.start.renaming_tab(0, 1), "F2 opens the tab's name");
        plain(&mut harness, StartKey::Escape);
        plain(&mut harness, StartKey::Delete);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert_eq!(panel(&layout).tabs.len(), 2, "Delete takes the tab apart");
        let page = records(&layout.pages[0].items);
        for record in ["tile.mail", "tile.drive", "tile.pass"] {
            assert!(page.contains(&record.to_owned()), "{record} went back on the page: {page:?}");
        }
    }
}
