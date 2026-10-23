//! A label's size through the input a person uses, on the page and in a tab:
//! its corner handle, pressed and dragged, sizes it a cell at a time from
//! 2 x 1 to the whole grid it sits on, a new label's or group's while its
//! name field is still open; Ctrl+Shift with an arrow does the same; its
//! menu's Full width, chosen again once checked, narrows it back to the width
//! it had, as a group's and a panel's do; Esc during a resize changes nothing,
//! and Ctrl+Z asks for the step back. Out of edit mode a label is inert: no
//! handle, no drag, no size keys.

#[cfg(test)]
mod tests {
    use crate::config::{CellPlacement, LayoutEdit, StartItem, resolve_start_layout};
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::start::drag::drag_harness::{Harness, point};
    use crate::ui::start::start_menu_copy::{FULL_WIDTH, NEW_GROUP, NEW_LABEL};
    use crate::ui::start::{
        StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent, Target,
    };

    /// A label of 4 x 1 at the top left of an empty page.
    const ALONE: &str = "[page.p1]\norder = 1\n\
        [label.l]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x1\ntext = Head\n";

    /// A 6 x 4 tab panel whose one tab holds a label of 2 x 1.
    const IN_TAB: &str = "[page.p1]\norder = 1\n\
        [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 6x4\n\
        [tab.t]\nparent = container.c\norder = 1\nname = One\n\
        [label.l]\nparent = tab.t\norder = 1\ncol = 0\nrow = 0\nsize = 2x1\ntext = Head\n";

    fn control_shift() -> StartModifiers {
        StartModifiers { control: true, shift: true, alt: false }
    }

    /// Where `wanted` answers, as a rectangle.
    fn hit_box(harness: &Harness, wanted: Target) -> Option<LogicalRect> {
        harness.start.hits.iter().find(|(_, target)| *target == wanted).map(|(rect, _)| *rect)
    }

    fn middle(harness: &Harness, wanted: Target) -> LogicalPoint {
        let rect = hit_box(harness, wanted).expect("it answers");
        point((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0)
    }

    /// Press the handle `wanted` on its drawn L, drag it by `by`, and release:
    /// the footprint the drag showed just before the release.
    fn drag_handle(harness: &mut Harness, wanted: Target, by: (f32, f32)) -> Option<(u32, u32)> {
        let rect = hit_box(harness, wanted).expect("the handle answers");
        let from = point(rect.right - 4.0, rect.bottom - 4.0);
        let to = point(from.x + by.0, from.y + by.1);
        harness.press(from, false);
        harness.glide(from, to, 12);
        let shown = harness.start.arrange.drag.as_ref().map(|drag| drag.footprint);
        harness.release(to);
        shown
    }

    fn page_cells(harness: &Harness) -> Vec<(u32, u32, u32, u32)> {
        let layout = resolve_start_layout(harness.store.start(), &[]);
        layout.pages[0].cells.iter().map(|cell| (cell.column, cell.row, cell.columns, cell.rows)).collect()
    }

    fn tab_cells(harness: &Harness) -> Vec<CellPlacement> {
        let layout = resolve_start_layout(harness.store.start(), &[]);
        match layout.pages[0].items.first() {
            Some(StartItem::Panel(panel)) => panel.tabs[0].cells.clone(),
            _ => Vec::new(),
        }
    }

    /// The columns and rows of the item the store holds under `prefix`.
    fn size_of(harness: &Harness, prefix: &str) -> (u32, u32) {
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let page = &layout.pages[0];
        let at = page.items.iter().position(|item| item.record().is_some_and(|record| record.starts_with(prefix)));
        let cell = page.cells[at.expect("the item")];
        (cell.columns, cell.rows)
    }

    fn key(harness: &mut Harness, key: StartKey, modifiers: StartModifiers) -> StartAction {
        let outcome = harness.start.on_key_at(StartKeyEvent::Pressed { key, modifiers, repeat: false }, harness.now);
        let action = outcome.action.clone();
        harness.apply(outcome);
        action
    }

    /// A primary click at `at`.
    fn click(harness: &mut Harness, at: LogicalPoint) {
        harness.press(at, false);
        harness.release(at);
    }

    /// A secondary click at `at`: the menu of what is there.
    fn right_click(harness: &mut Harness, at: LogicalPoint) {
        let modifiers = StartModifiers::default();
        let button = StartButton::Secondary;
        harness.pointer(StartPointerEvent::Pressed { position: at, button, modifiers, touch: false });
        harness.pointer(StartPointerEvent::Released { position: at, button, modifiers });
    }

    fn full_width_words() -> String {
        Catalog::english().text(FULL_WIDTH).to_owned()
    }

    /// The open menu's row named `label`: its place, whether it is checked and
    /// whether it does anything.
    fn menu_row(harness: &Harness, label: &str) -> (usize, bool, bool) {
        let rows = &harness.start.arrange.menu.as_ref().expect("a menu").rows;
        let at = rows.iter().position(|row| row.label == label).unwrap_or_else(|| panic!("{label} in the menu"));
        (at, rows[at].checked, rows[at].action.is_some())
    }

    /// Choose the open menu's row named `label`.
    fn choose_row(harness: &mut Harness, label: &str) {
        let (row, _, _) = menu_row(harness, label);
        let outcome = harness.start.activate_menu_row(row, harness.now);
        harness.apply(outcome);
    }

    /// Open the menu of what is at `at` and choose its row named `label`.
    fn choose(harness: &mut Harness, at: LogicalPoint, label: &str) {
        right_click(harness, at);
        choose_row(harness, label);
    }

    #[test]
    fn a_new_label_or_groups_handle_sizes_it_in_one_press_while_its_name_is_open() {
        let catalog = Catalog::english();
        let cases = [(NEW_LABEL, "label.", false), (NEW_LABEL, "label.", true), (NEW_GROUP, "folder.", true)];
        for (words, prefix, typed) in cases {
            let mut harness = Harness::new("[page.p1]\norder = 1\n", true);
            let add = middle(&harness, Target::AddTile);
            click(&mut harness, add);
            choose_row(&mut harness, catalog.text(words));
            assert!(harness.start.arrange.name.is_some(), "its name field opens");
            if typed {
                for character in "Games".chars() {
                    let outcome = harness.start.on_key_at(StartKeyEvent::Character(character), harness.now);
                    harness.apply(outcome);
                }
            }
            let before = size_of(&harness, prefix);
            let handle = harness.start.hits.iter().find(|(_, target)| matches!(target, Target::ResizeHandle(_)));
            let handle = handle.map(|(rect, _)| *rect).expect("the new item's handle answers");
            let corner = point(handle.right - 4.0, handle.bottom - 4.0);
            for at in [corner, point(handle.left + 1.0, handle.top + 1.0)] {
                let hit = harness.start.hit_test(at);
                assert!(matches!(hit, Some(Target::ResizeHandle(_))), "the field leaves the handle free: {hit:?}");
            }
            harness.press(corner, false);
            harness.glide(corner, point(corner.x + 96.0, corner.y + 48.0), 12);
            harness.release(point(corner.x + 96.0, corner.y + 48.0));
            assert_eq!(size_of(&harness, prefix), (before.0 + 2, before.1 + 1), "{prefix} typed: {typed}");
            assert!(harness.start.arrange.name.is_none());
            let renamed = harness.edits.iter().any(|edit| matches!(edit, LayoutEdit::RenameItem { name, .. } if name == "Games"));
            assert_eq!(renamed, typed, "the typed name is kept: {:?}", harness.edits);
        }
    }

    #[test]
    fn a_labels_corner_handle_sizes_it_from_two_by_one_to_the_whole_page() {
        let mut harness = Harness::new(ALONE, true);
        assert_eq!(drag_handle(&mut harness, Target::ResizeHandle(0), (96.0, 48.0)), Some((6, 2)));
        assert_eq!(page_cells(&harness), [(0, 0, 6, 2)]);
        let least = drag_handle(&mut harness, Target::ResizeHandle(0), (-1000.0, -1000.0));
        assert_eq!(least, Some((2, 1)), "2 x 1 at the least");
        assert_eq!(page_cells(&harness), [(0, 0, 2, 1)]);
        let most = drag_handle(&mut harness, Target::ResizeHandle(0), (1000.0, 1000.0));
        assert_eq!(most, Some((12, 12)), "the whole grid");
        assert_eq!(page_cells(&harness), [(0, 0, 12, 12)]);
    }

    #[test]
    fn in_a_tab_a_labels_handle_stops_at_the_tabs_own_width_and_rows() {
        let mut harness = Harness::new(IN_TAB, true);
        assert_eq!(drag_handle(&mut harness, Target::InnerHandle(0, 0), (1000.0, 1000.0)), Some((6, 3)));
        let sized: Vec<_> = tab_cells(&harness).iter().map(|cell| (cell.columns, cell.rows)).collect();
        assert_eq!(sized, [(6, 3)]);
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::Resize { item, .. }) if item.tab.is_some()));
    }

    #[test]
    fn ctrl_shift_arrows_size_a_clicked_label_between_two_by_one_and_its_grids_edges() {
        let mut harness = Harness::new(ALONE, true);
        let label = middle(&harness, Target::Tile(0));
        click(&mut harness, label);
        assert_eq!(harness.start.focus, Some(Target::Tile(0)), "a click in edit mode focuses it");
        for _ in 0..4 {
            key(&mut harness, StartKey::Left, control_shift());
        }
        assert_eq!(page_cells(&harness), [(0, 0, 2, 1)], "no narrower than 2");
        key(&mut harness, StartKey::Down, control_shift());
        for _ in 0..12 {
            key(&mut harness, StartKey::Right, control_shift());
        }
        assert_eq!(page_cells(&harness), [(0, 0, 12, 2)], "no wider than the page");

        let mut tab = Harness::new(IN_TAB, true);
        let inner = middle(&tab, Target::Inner(0, 0));
        click(&mut tab, inner);
        assert_eq!(tab.start.focus, Some(Target::Inner(0, 0)));
        for _ in 0..8 {
            key(&mut tab, StartKey::Right, control_shift());
        }
        assert_eq!(tab_cells(&tab).first().map(|cell| cell.columns), Some(6), "no wider than the tab");
    }

    #[test]
    fn a_labels_full_width_chosen_again_narrows_it_back_to_the_width_it_had() {
        let text = "[page.p1]\norder = 1\n\
            [label.l]\nparent = page.p1\norder = 1\ncol = 2\nrow = 1\nsize = 6x1\ntext = Head\n";
        let mut harness = Harness::new(text, true);
        let words = full_width_words();
        let label = middle(&harness, Target::Tile(0));
        right_click(&mut harness, label);
        assert!(menu_row(&harness, "6 x 1").1, "its size, checked");
        assert!(!menu_row(&harness, &words).1);
        harness.settle_transients();
        choose(&mut harness, label, &words);
        assert_eq!(page_cells(&harness), [(0, 1, 12, 1)]);
        let label = middle(&harness, Target::Tile(0));
        right_click(&mut harness, label);
        let (_, checked, acts) = menu_row(&harness, &words);
        assert!(checked && acts, "Full width is checked and still takes a choice");
        harness.settle_transients();
        // A Start closed and opened again keeps the width.
        harness.start.arrange.reset_for_open();
        harness.start.enter_edit_mode();
        harness.refresh_hits();
        choose(&mut harness, label, &words);
        assert_eq!(page_cells(&harness), [(0, 1, 6, 1)], "back to six wide, from the first column");
    }

    #[test]
    fn a_full_width_label_or_group_with_no_width_kept_narrows_to_its_default_width() {
        let text = "[page.p1]\norder = 1\n\
            [label.l]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x2\ntext = Head\n\
            [folder.g]\nparent = page.p1\norder = 2\ncol = 0\nrow = 2\nsize = 12x2\nname = Work\n\
            [tile.a]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:A!App\n";
        let mut harness = Harness::new(text, true);
        let words = full_width_words();
        let label = middle(&harness, Target::Tile(0));
        choose(&mut harness, label, &words);
        assert_eq!(page_cells(&harness)[0], (0, 0, 4, 2), "a label's default width, its rows kept");
        let group = middle(&harness, Target::Tile(1));
        choose(&mut harness, group, &words);
        assert_eq!(page_cells(&harness)[1], (0, 2, 2, 2), "a group's default width");
    }

    #[test]
    fn a_groups_and_a_tab_labels_full_width_chosen_again_narrow_them_back() {
        let text = "[page.p1]\norder = 1\n\
            [folder.g]\nparent = page.p1\norder = 1\ncol = 3\nrow = 0\nsize = 6x2\nname = Work\n\
            [tile.a]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:A!App\n";
        let mut harness = Harness::new(text, true);
        let words = full_width_words();
        let group = middle(&harness, Target::Tile(0));
        choose(&mut harness, group, &words);
        assert_eq!(page_cells(&harness), [(0, 0, 12, 2)]);
        let group = middle(&harness, Target::Tile(0));
        choose(&mut harness, group, &words);
        assert_eq!(page_cells(&harness), [(0, 0, 6, 2)]);

        let mut tab = Harness::new(IN_TAB, true);
        let inner = middle(&tab, Target::Inner(0, 0));
        choose(&mut tab, inner, &words);
        assert_eq!(tab_cells(&tab).first().map(|cell| cell.columns), Some(6), "the tab's width");
        let inner = middle(&tab, Target::Inner(0, 0));
        right_click(&mut tab, inner);
        let (_, checked, acts) = menu_row(&tab, &words);
        assert!(checked && acts, "checked at the tab's width, and still a choice");
        tab.settle_transients();
        choose(&mut tab, inner, &words);
        assert_eq!(tab_cells(&tab).first().map(|cell| cell.columns), Some(2));
    }

    #[test]
    fn esc_during_a_labels_resize_changes_nothing_and_ctrl_z_asks_for_the_step_back() {
        let mut harness = Harness::new(ALONE, true);
        let rect = hit_box(&harness, Target::ResizeHandle(0)).expect("the handle answers");
        let from = point(rect.right - 4.0, rect.bottom - 4.0);
        harness.press(from, false);
        harness.glide(from, point(from.x + 96.0, from.y), 8);
        assert_eq!(harness.start.arrange.drag.as_ref().map(|drag| drag.footprint), Some((6, 1)), "the readout's size");
        key(&mut harness, StartKey::Escape, StartModifiers::default());
        assert!(harness.start.arrange.drag.is_none(), "the ghost and its readout are gone");
        harness.release(point(from.x + 96.0, from.y));
        assert!(harness.edits.is_empty(), "{:?}", harness.edits);
        assert_eq!(page_cells(&harness), [(0, 0, 4, 1)]);

        let label = middle(&harness, Target::Tile(0));
        choose(&mut harness, label, &full_width_words());
        let control = StartModifiers { control: true, ..StartModifiers::default() };
        assert_eq!(key(&mut harness, StartKey::Undo, control), StartAction::Undo);
    }

    #[test]
    fn out_of_edit_mode_a_label_has_no_handle_and_never_lifts_on_the_page_or_in_a_tab() {
        let mut harness = Harness::new(ALONE, false);
        assert!(hit_box(&harness, Target::ResizeHandle(0)).is_none(), "no handle");
        let rect = hit_box(&harness, Target::Label(0)).expect("the label answers its menu");
        let corner = point(rect.right - 4.0, rect.bottom - 4.0);
        harness.press(corner, false);
        harness.glide(corner, point(corner.x + 96.0, corner.y + 48.0), 8);
        assert!(harness.start.arrange.drag.is_none(), "nothing lifts");
        harness.release(point(corner.x + 96.0, corner.y + 48.0));

        let mut tab = Harness::new(IN_TAB, false);
        assert!(hit_box(&tab, Target::InnerHandle(0, 0)).is_none(), "no handle in a tab");
        let inner = middle(&tab, Target::Inner(0, 0));
        tab.press(inner, false);
        tab.glide(inner, point(inner.x + 96.0, inner.y + 96.0), 8);
        assert!(tab.start.arrange.drag.is_none(), "a tab's label never lifts in use");
        tab.release(point(inner.x + 96.0, inner.y + 96.0));
        assert!(tab.edits.is_empty(), "{:?}", tab.edits);

        // The keys never reach it, and leaving edit mode hands its focus to the strip.
        for _ in 0..2 {
            key(&mut tab, StartKey::Down, StartModifiers::default());
            assert_ne!(tab.start.focus, Some(Target::Inner(0, 0)));
        }
        let mut leaving = Harness::new(IN_TAB, true);
        leaving.start.focus = Some(Target::Inner(0, 0));
        leaving.start.end_editing();
        assert_eq!(leaving.start.focus, Some(Target::Pill(0, 0)));
    }
}
