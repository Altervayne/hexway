//! Drags across the seam, driven as a hand would: a tile over the side panel
//! is copied there and flies home, the grid keeping it; a group is refused
//! in words, as are a full row, a launcher, a session action and a tile the
//! panel holds, as soon as they are over it; a panel item over the grid
//! shows "Pin to Start" and pins a medium tile at that cell, the panel
//! keeping it, or says the page has no room there while it hovers; a tile
//! released on another page's dot goes to that page's first free cell, said
//! with its line.

#[cfg(test)]
mod tests {
    use crate::config::{LayoutEdit, SideSpot, StartItem, TileTarget, resolve_start_layout};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::QuickAction;
    use crate::ui::start::apps::StartApp;
    use crate::ui::start::commands::{SideSlot, SideTarget};
    use crate::ui::start::drag::Spot;
    use crate::ui::start::drag::drag_harness::{Harness, centre, page_of, point};
    use crate::ui::start::edit::MenuAction;
    use crate::ui::start::side::{SideDrop, SideHold};
    use crate::ui::start::{SideAction, StartAction};

    fn action(label: &str) -> SideTarget {
        SideTarget::Action { label: label.to_owned(), action: QuickAction::Snip }
    }

    /// A row of `icons` icons, then three actions.
    fn panel(icons: usize) -> Vec<SideSlot> {
        let mut side = vec![SideSlot::Icons((0..icons).map(|index| action(&format!("i{index}"))).collect())];
        side.extend(["a", "b", "c"].map(|label| SideSlot::Action(action(label))));
        side
    }

    fn with_panel(text: &str, icons: usize) -> Harness {
        let mut harness = Harness::new(text, true);
        harness.start.runs.commands.side = panel(icons);
        harness
    }

    /// Over the side panel, between "a" and "b": the row is 64..112, "a"
    /// 112..152.
    const BETWEEN: LogicalPoint = LogicalPoint { x: 728.0, y: 150.0 };

    fn copies(harness: &Harness) -> Vec<SideAction> {
        harness
            .actions
            .iter()
            .filter_map(|action| match action {
                StartAction::SidePanel(side) => Some(side.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tile_dropped_on_the_panel_is_copied_and_flies_home() {
        let mut harness = with_panel(&page_of(3), 2);
        let before = harness.targets();
        harness.lift_to(centre(1), BETWEEN);
        let aim = harness.start.arrange.side_aim.expect("aimed at the panel");
        assert_eq!((aim.drop, aim.refused), (Some(SideDrop::Between { index: 2, y: 152.0 }), None));
        let cue = harness.start.side_cue().expect("a cue");
        assert_eq!((cue.words.as_str(), cue.refusal), ("Add to the side panel", None));
        harness.release(BETWEEN);
        let target = TileTarget::App("A1!App".to_owned());
        assert_eq!(copies(&harness), [SideAction::Copy { target, name: "T1".to_owned(), spot: SideSpot::Between(2) }]);
        assert!(harness.edits.is_empty(), "the grid keeps the tile: {:?}", harness.edits);
        assert_eq!(harness.targets(), before);
        assert!(harness.start.arrange.flight.is_some(), "the tile flies home");
        assert!(harness.start.arrange.drag.is_none() && harness.start.arrange.side_aim.is_none());
    }

    #[test]
    fn a_group_and_a_full_row_are_refused_in_words() {
        let group = "[page.p1]\norder = 1\n[folder.g]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = G\n\
            [tile.t]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:T!App\nlabel = T\n";
        let mut harness = with_panel(group, 2);
        harness.lift_to(centre(0), BETWEEN);
        let cue = harness.start.side_cue().expect("a cue");
        assert_eq!(cue.refusal, Some("Groups, labels and tab panels stay on the grid"));
        harness.release(BETWEEN);
        assert!(copies(&harness).is_empty());
        let mut full = with_panel(&page_of(2), 5);
        let row = point(728.0, 88.0);
        full.lift_to(centre(0), row);
        assert_eq!(full.start.arrange.side_aim.and_then(|aim| aim.drop), Some(SideDrop::Full(0)));
        assert_eq!(full.start.side_cue().and_then(|cue| cue.refusal), Some("This row is full."));
        full.release(row);
        assert!(copies(&full).is_empty(), "nothing copied into a full row");
    }

    /// What the cue under a tile lifted from `from` over the panel refuses
    /// in, and what its release there copies.
    fn refused_over_the_panel(mut harness: Harness, from: LogicalPoint) -> (Option<&'static str>, Vec<SideAction>) {
        harness.lift_to(from, BETWEEN);
        let refusal = harness.start.side_cue().and_then(|cue| cue.refusal);
        assert_eq!(harness.start.arrange.side_aim.and_then(|aim| aim.drop), None, "no line where nothing lands");
        harness.release(BETWEEN);
        (refusal, copies(&harness))
    }

    #[test]
    fn a_launcher_a_session_action_and_a_tile_the_panel_holds_refuse_as_they_come_over_it() {
        let mut held = with_panel(&page_of(2), 2);
        held.start.runs.commands.side_held = vec![TileTarget::App("A1!App".to_owned())];
        let (refusal, copied) = refused_over_the_panel(held, centre(1));
        assert_eq!((refusal, copied.is_empty()), (Some("That is on the side panel already."), true));
        let mut launcher = with_panel(&page_of(2), 2);
        if let Some(StartItem::Tile(tile)) = launcher.start.layout.pages[0].items.get_mut(1) {
            tile.locked = true;
        }
        let (refusal, copied) = refused_over_the_panel(launcher, centre(1));
        assert_eq!((refusal, copied.is_empty()), (Some("Tiles set in config.ini stay on the grid."), true));
        // A session action never reaches the grid as a tile that runs: Start
        // shows one as unavailable, and it aims at nothing.
        let session = "[page.p1]\norder = 1\n[tile.t]\nparent = page.p1\norder = 1\nsize = medium\ntarget = builtin:shut_down\nlabel = Off\n";
        let (refusal, copied) = refused_over_the_panel(with_panel(session, 2), centre(0));
        assert_eq!((refusal, copied.is_empty()), (None, true));
    }

    #[test]
    fn a_tile_and_an_app_offer_add_to_the_side_panel_off_when_it_is_there_and_none_for_a_launcher() {
        let mut harness = with_panel(&page_of(2), 2);
        let add = |rows: Vec<crate::ui::start::edit::MenuRow>| rows.into_iter().find(|row| row.label == "Add to the side panel");
        let row = add(harness.start.tile_rows(Spot::page(1))).expect("on a tile's menu");
        let copy = SideAction::Copy { target: TileTarget::App("A1!App".to_owned()), name: "T1".to_owned(), spot: SideSpot::Between(4) };
        assert_eq!(row.action, Some(MenuAction::Request(StartAction::SidePanel(copy))));
        let calculator = StartApp {
            name: "Calculator".to_owned(),
            parsing_name: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned(),
            link_target: None,
            module: None,
            is_new: false,
            jump_id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned(),
        };
        let row = add(harness.start.app_rows(&calculator)).expect("on a packaged app's menu");
        assert!(row.action.is_some(), "added without a drag");
        harness.start.runs.commands.side_held = vec![calculator.target()];
        assert!(add(harness.start.app_rows(&calculator)).is_some_and(|row| row.action.is_none()), "off once it is there");
        if let Some(StartItem::Tile(tile)) = harness.start.layout.pages[0].items.get_mut(1) {
            tile.target = Some(TileTarget::Launcher("launcher.files".to_owned()));
        }
        assert!(add(harness.start.tile_rows(Spot::page(1))).is_none(), "a launcher stays on the grid");
    }

    #[test]
    fn a_panel_item_over_taken_cells_says_there_is_no_room_before_it_is_let_go() {
        let mut harness = with_panel(&page_of(2), 2);
        harness.start.begin_side_drag(SideHold { index: 1, entry: None }, point(728.0, 132.0));
        harness.start.side_drag_moved(centre(0));
        let cue = harness.start.side_cue().expect("a cue");
        assert_eq!((cue.words.as_str(), cue.refusal), ("Pin to Start", Some("There is no room on this page for that; nothing moved.")));
    }

    #[test]
    fn a_panel_item_over_the_grid_pins_a_medium_tile_there_or_says_there_is_no_room() {
        let mut harness = with_panel(&page_of(2), 2);
        harness.start.begin_side_drag(SideHold { index: 1, entry: None }, point(728.0, 132.0));
        let free = point(16.0 + 4.0 * 48.0 + 20.0, 104.0 + 3.0 * 48.0 + 20.0);
        harness.start.side_drag_moved(free);
        assert_eq!(harness.start.arrange.side_drag.and_then(|drag| drag.drop), Some(SideDrop::Grid { cell: (4, 3) }));
        assert_eq!(harness.start.side_cue().map(|cue| cue.words), Some("Pin to Start".to_owned()));
        let outcome = harness.start.side_drag_released(free);
        let pin = SideAction::Pin { index: 1, entry: None, page: 0, cell: Some((4, 3)) };
        assert_eq!(outcome.action, StartAction::SidePanel(pin), "the panel keeps its item");
        harness.start.begin_side_drag(SideHold { index: 0, entry: Some(1) }, point(680.0, 88.0));
        let taken = centre(0);
        let outcome = harness.start.side_drag_released(taken);
        assert_eq!(outcome.action, StartAction::None, "T0 is there");
        let said = harness.start.arrange.footer.as_ref().map(|line| line.text.clone());
        assert_eq!(said.as_deref(), Some("There is no room on this page for that; nothing moved."));
    }

    #[test]
    fn a_tile_released_on_another_pages_dot_goes_to_its_first_free_cell() {
        let mut text = page_of(2);
        text.push_str("[page.p2]\norder = 2\n[tile.x]\nparent = page.p2\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:X!App\nlabel = X\n");
        let mut harness = Harness::new(&text, true);
        let dot = LogicalRect { left: 300.0, top: 690.0, right: 316.0, bottom: 706.0 };
        harness.dots = vec![(dot, 1)];
        harness.refresh_hits();
        harness.lift_to(centre(1), point(308.0, 698.0));
        harness.release(point(308.0, 698.0));
        assert!(matches!(harness.edits.last(), Some(LayoutEdit::Place { page: 1, cell: None, .. })), "{:?}", harness.edits);
        let layout = resolve_start_layout(harness.store.start(), &[]);
        let at = layout.pages[1].items.iter().position(|item| item.record() == Some("tile.t1")).expect("on page 2");
        assert_eq!((layout.pages[1].cells[at].column, layout.pages[1].cells[at].row), (2, 0), "its first free cell");
        let said = harness.start.arrange.footer.as_ref().map(|line| line.text.clone());
        assert_eq!(said.as_deref(), Some("T1 moved to page 2."));
    }
}
