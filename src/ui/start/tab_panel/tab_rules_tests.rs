//! An item in a tab behaves as one on the page: its corner handle sizes it
//! on the tab's own grid, refused where the tab cannot hold it; the items a
//! drop pushes in a tab slide to their cells; a hold on a pill traces its
//! ring closed and the ring stays; "Icon and image" picks for a tab's tile;
//! Full width is the tab's width. A tab moved from its menu keeps the pill's
//! focus, Ctrl+Tab on a panel of one tab changes nothing, and an item of a
//! full tab dropped on its own pill is not refused.

#[cfg(test)]
mod tests {
    use super::super::super::drag::drag_harness::{Harness, point};
    use super::super::super::layers_cue::pill_ring;
    use super::super::super::picker::PickerHit;
    use crate::config::{LayoutEdit, StartItem, StartLayout, StartPanel, TileSize, resolve_start_layout};
    use crate::locale::{Catalog, TextKey};
    use crate::render::LogicalPoint;
    use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers, Target};

    fn tile(id: &str, parent: &str, order: u32, cell: (u32, u32), size: &str) -> String {
        format!(
            "[tile.{id}]\nparent = {parent}\norder = {order}\ncol = {}\nrow = {}\nsize = {size}\ntarget = app:{id}!App\nlabel = {id}\n",
            cell.0, cell.1
        )
    }

    /// A page with a `size` panel of the tabs `tabs`, the first holding two
    /// mediums, and a medium under it.
    fn panel_text(size: &str, tabs: &[&str], below: u32) -> String {
        let mut text = format!(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = {size}\n"
        );
        for (order, name) in tabs.iter().enumerate() {
            text.push_str(&format!("[tab.t{order}]\nparent = container.c\norder = {}\nname = {name}\n", order + 1));
        }
        text.push_str(&tile("mail", "tab.t0", 1, (0, 0), "medium"));
        text.push_str(&tile("drive", "tab.t0", 2, (2, 0), "medium"));
        text.push_str(&tile("page", "page.p1", 2, (0, below), "medium"));
        text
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

    fn middle(rect: crate::render::LogicalRect) -> LogicalPoint {
        point((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0)
    }

    fn hit(harness: &Harness, wanted: Target) -> LogicalPoint {
        let rect = harness.start.hits.iter().find(|(_, target)| *target == wanted).expect("it answers").0;
        middle(rect)
    }

    fn key(harness: &mut Harness, key: StartKey, modifiers: StartModifiers) -> bool {
        let event = StartKeyEvent::Pressed { key, modifiers, repeat: false };
        let outcome = harness.start.on_key_at(event, harness.now);
        let redraw = outcome.redraw;
        harness.apply(outcome);
        redraw
    }

    fn menu_row(harness: &Harness, label: &str) -> (usize, bool) {
        let rows = &harness.start.arrange.menu.as_ref().expect("a menu").rows;
        let at = rows.iter().position(|row| row.label == label).unwrap_or_else(|| panic!("{label} in the menu"));
        (at, rows[at].checked)
    }

    #[test]
    fn a_tab_items_handle_sizes_it_on_the_tabs_grid_and_a_size_the_tab_cannot_hold_is_refused() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton"], 4), true);
        let handle = hit(&harness, Target::InnerHandle(0, 0));
        harness.press(handle, false);
        harness.glide(handle, point(204.0, 244.0), 12);
        let drag = harness.start.arrange.drag.as_ref().expect("the handle lifted");
        assert_eq!(drag.size, TileSize::Wide);
        assert_eq!(drag.plan.as_ref().map(|plan| (plan.tab, plan.fits())), Some((Some((0, 0)), true)));
        harness.release(point(204.0, 244.0));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::Resize { item, .. }) if item.tab.is_some()));
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let proton = &panel(&layout).tabs[0];
        let sizes: Vec<(u32, u32, u32)> = proton.cells.iter().map(|cell| (cell.column, cell.row, cell.columns)).collect();
        assert_eq!(sizes[0], (0, 0, 4), "the tile is wide on the tab's grid");
        assert!(sizes[1].0 >= 4 || sizes[1].1 >= 2, "the tile it covered was pushed: {sizes:?}");

        let handle = hit(&harness, Target::InnerHandle(0, 0));
        harness.press(handle, false);
        harness.glide(handle, point(204.0, 340.0), 12);
        let plan = harness.start.arrange.drag.as_ref().and_then(|drag| drag.plan.clone()).expect("a plan");
        assert!(!plan.fits(), "a large tile has no room in a tab three rows tall");
        let edits = harness.edits.len();
        harness.release(point(204.0, 340.0));
        assert_eq!(harness.edits.len(), edits, "refused: nothing changes");
    }

    #[test]
    fn the_items_a_drop_pushes_in_a_tab_slide_to_their_cells() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton"], 4), true);
        harness.lift_to(point(60.0, 340.0), point(120.0, 196.0));
        let sliding: Vec<_> = harness.start.motion.reflow.iter().filter(|tile| tile.item.inner.is_some()).collect();
        assert!(!sliding.is_empty(), "the pushed items slide on their own layers");
        harness.release(point(120.0, 196.0));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::PlaceInTab { .. })), "{:?}", harness.edits);
    }

    #[test]
    fn a_hold_on_a_pill_traces_its_ring_and_the_ring_stays_once_done() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton", "Communication"], 4), true);
        let pill = harness.start.strip_of(0).and_then(|strip| strip.pill(1)).expect("the pill");
        harness.lift_to(point(60.0, 340.0), middle(pill));
        harness.rest(160);
        let trace = harness.start.trace().expect("the hold traces its ring");
        assert_eq!(trace.ring, pill_ring(pill));
        harness.rest(320);
        assert!(harness.start.trace().is_none(), "the trace has closed");
        assert!(harness.start.pill_hold_done(0, 1), "its ring stays while the pointer does");
        assert_eq!(harness.start.shown_tab(0), Some(1));
        harness.move_to(point(60.0, 340.0));
        assert!(!harness.start.pill_hold_done(0, 1), "leaving the pill lets it go");
    }

    #[test]
    fn a_tile_in_a_tab_picks_its_icon_and_image_like_any_tile() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton"], 4), true);
        let inner = hit(&harness, Target::Inner(0, 0));
        harness.start.open_menu_on(Some(Target::Inner(0, 0)), inner);
        let words = Catalog::english().text(TextKey::new("start.menu.icon_and_image")).to_owned();
        let (row, _) = menu_row(&harness, &words);
        let outcome = harness.start.activate_menu_row(row, harness.now);
        harness.apply(outcome);
        assert!(harness.start.picker.open.is_some(), "the picker opens on the tab's tile");
        let outcome = harness.start.picker_click(PickerHit::Glyph(0));
        harness.apply(outcome);
        let picked = harness.edits.last();
        assert!(matches!(picked, Some(LayoutEdit::SetAppearance { item, .. }) if item.tab.is_some()), "{picked:?}");
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let StartItem::Tile(mail) = &panel(&layout).tabs[0].items[0] else {
            panic!("a tile");
        };
        assert!(mail.appearance.icon.is_some(), "the look is the tab tile's own");
    }

    #[test]
    fn full_width_in_a_tab_is_checked_at_the_tabs_width() {
        let text = "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 6x4\n\
                    [tab.t]\nparent = container.c\norder = 1\n\
                    [folder.g]\nparent = tab.t\norder = 1\ncol = 0\nrow = 0\nsize = 6x2\nname = Wide\n";
        let mut harness = Harness::new(text, true);
        let inner = hit(&harness, Target::Inner(0, 0));
        harness.start.open_menu_on(Some(Target::Inner(0, 0)), inner);
        let words = Catalog::english().text(TextKey::new("start.menu.full_width")).to_owned();
        assert!(menu_row(&harness, &words).1, "six wide is the whole of a 6 x 4 panel's tab");
    }

    #[test]
    fn a_tab_moved_from_its_menu_keeps_the_pills_focus_for_f2() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton", "Communication"], 4), false);
        key(&mut harness, StartKey::Down, StartModifiers::default());
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)));
        key(&mut harness, StartKey::ContextMenu, StartModifiers::default());
        let words = Catalog::english().text(TextKey::new("start.menu.move_right")).to_owned();
        let (row, _) = menu_row(&harness, &words);
        let outcome = harness.start.activate_menu_row(row, harness.now);
        harness.apply(outcome);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let names: Vec<&str> = panel(&layout).tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["Communication", "Proton"]);
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 1)), "the focus went with the tab");
        key(&mut harness, StartKey::Rename, StartModifiers::default());
        assert!(harness.start.renaming_tab(0, 1), "F2 renames the tab that moved");
    }

    #[test]
    fn ctrl_tab_on_a_panel_of_one_tab_changes_nothing() {
        let mut harness = Harness::new(&panel_text("12x4", &["Proton"], 4), false);
        key(&mut harness, StartKey::Down, StartModifiers::default());
        let control = StartModifiers { control: true, ..StartModifiers::default() };
        assert!(!key(&mut harness, StartKey::Tab, control), "no redraw");
        assert_eq!(harness.start.focus, Some(Target::Pill(0, 0)));
    }

    #[test]
    fn a_tile_with_no_room_clear_of_a_panel_is_refused_aloud_and_never_pushes_it() {
        let mut text = String::from(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 1\nsize = 12x3\n\
             [tab.t0]\nparent = container.c\norder = 1\nname = Proton\n",
        );
        text.push_str(&tile("mail", "tab.t0", 1, (0, 0), "medium"));
        text.push_str(&tile("page", "page.p1", 2, (0, 5), "medium"));
        let mut harness = Harness::new(&text, true);
        harness.lift_to(point(60.0, 388.0), point(60.0, 120.0));
        let drag = harness.start.arrange.drag.as_ref().expect("still held");
        assert_eq!(drag.target, crate::ui::start::drag::DragTarget::Page, "the ghost stays on the grid");
        assert!(drag.plan.as_ref().is_some_and(|plan| !plan.fits()), "the critical outline: {:?}", drag.plan);
        harness.release(point(60.0, 120.0));
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        let no_room = Catalog::english().text(TextKey::new("start.refusal.no_room"));
        assert_eq!(harness.start.arrange.footer.as_ref().map(|line| line.text.as_str()), Some(no_room));
        let (column, row) = harness.start.layout.pages[0].cells.first().map(|cell| (cell.column, cell.row)).expect("placed");
        assert_eq!((column, row), (0, 1), "the panel stays where it was");
    }

    #[test]
    fn alt_shift_onto_a_panel_is_refused_aloud() {
        let mut harness = Harness::new(&panel_text("12x3", &["Proton"], 3), true);
        harness.start.focus = Some(Target::Tile(1));
        let moving = StartModifiers { alt: true, shift: true, control: false };
        key(&mut harness, StartKey::Up, moving);
        assert!(harness.edits.iter().any(|edit| matches!(edit, LayoutEdit::Place { .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert_eq!((layout.pages[0].cells[0].column, layout.pages[0].cells[0].row), (0, 0), "the panel stays");
        let said = harness.start.arrange.footer.as_ref().map(|line| line.text.as_str());
        assert_eq!(said, Some("There is no room on this page for that; nothing moved."), "said aloud");
    }

    #[test]
    fn an_item_of_a_full_tab_dropped_on_its_own_pill_is_not_refused() {
        let mut harness = Harness::new(&panel_text("4x3", &["Proton"], 3), true);
        let pill = harness.start.strip_of(0).and_then(|strip| strip.pill(0)).expect("the pill");
        harness.lift_to(point(60.0, 196.0), middle(pill));
        harness.release(middle(pill));
        let no_room = Catalog::english().text(TextKey::new("start.refusal.no_room"));
        let said = harness.start.arrange.footer.as_ref().map(|line| line.text.as_str());
        assert_ne!(said, Some(no_room), "its own cell is room");
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::PlaceInTab { cell: None, .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        assert_eq!(panel(&layout).tabs[0].items.len(), 2, "nothing left the tab");
    }
}
