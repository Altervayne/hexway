//! Editing the side panel from Start, driven as a hand and a keyboard would:
//! "+ Add" on the foot line opens up and its cascades take the keys (Right
//! or Enter in, Left or Esc out, a second Esc back on "+ Add", Left and
//! Right across a wrapped cascade's columns, Enter adds and focuses the new
//! item); a cascade opens only after a rest on its row and survives a glide
//! toward it; Delete's focus lands where the item was, else above, else on
//! "+ Add", or on "+N" when that place folds into it; Alt+Shift moves an
//! item or an icon; "+N" in edit mode opens an item's menu and runs nothing;
//! the item menu holds its rows in order; the panel shows the same items at
//! rest and in edit mode.

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::config::{BandEntry, SideEdit, SideItem, TileTarget};
    use crate::render::LogicalPoint;
    use crate::ui::QuickAction;
    use crate::ui::run_chip::{RoutineProgress, StationState};
    use crate::ui::start::commands::{CommandKind, SideList, SideOffer, SideSlot, SideTarget, StartCommand};
    use crate::ui::start::edit::{Landing, MenuAction};
    use crate::ui::start::start_tests::{opened, press};
    use crate::ui::start::{
        SideAction, Start, StartAction, StartKey, StartKeyEvent, StartModifiers, StartOutcome, StartPointerEvent, Target,
        start_size,
    };

    fn action(label: &str) -> SideTarget {
        SideTarget::Action { label: label.to_owned(), action: QuickAction::Snip }
    }

    fn places(count: usize, list: SideList) -> Vec<SideOffer> {
        (0..count)
            .map(|index| SideOffer {
                entry: BandEntry::Builtin(format!("{list:?}{index}")),
                target: action(&format!("{list:?} {index}")),
                list,
            })
            .collect()
    }

    /// Start in edit mode: a row of five icons, a divider, five actions; nine
    /// places and thirteen tools to add.
    fn editing() -> Start {
        let mut start = opened(Vec::new());
        let mut side = vec![SideSlot::Icons((0..5).map(|index| action(&format!("icon {index}"))).collect()), SideSlot::Divider];
        side.extend(["a", "b", "c", "d", "e"].map(|label| SideSlot::Action(action(label))));
        start.runs.commands.side = side;
        start.runs.commands.side_offers = [places(9, SideList::Places), places(13, SideList::Tools)].concat();
        start.enter_edit_mode();
        start
    }

    /// The rows of "+ Add" that open Places and Tools, after App..., File...
    /// and Folder....
    const PLACES: usize = 3;
    const TOOLS: usize = 4;

    fn key(start: &mut Start, key: StartKey) -> StartOutcome {
        let outcome = start.on_key(press(key, false));
        if key == StartKey::Enter {
            start.on_key(StartKeyEvent::Released(StartKey::Enter));
        }
        outcome
    }

    fn moved(key: StartKey) -> StartKeyEvent {
        let modifiers = StartModifiers { shift: true, control: false, alt: true };
        StartKeyEvent::Pressed { key, modifiers, repeat: false }
    }

    fn sent(outcome: StartOutcome) -> Option<SideEdit> {
        match outcome.action {
            StartAction::SidePanel(SideAction::Edit(edit)) => Some(edit),
            _ => None,
        }
    }

    /// The panel shows `side` now, as the application hands it back.
    fn shows(start: &mut Start, side: Vec<SideSlot>) {
        let mut commands = start.runs.commands.clone();
        commands.side = side;
        let layout = start.layout.clone();
        start.show_changes(layout, commands, Landing::default(), Instant::now());
    }

    fn cascade(start: &Start) -> Option<(usize, Option<usize>, bool)> {
        let cascade = start.arrange.menu.as_ref()?.cascade.as_ref()?;
        Some((cascade.parent, cascade.selected, cascade.keyboard))
    }

    #[test]
    fn the_add_menu_and_its_cascades_take_the_keys() {
        let mut start = editing();
        start.focus = Some(Target::SideAdd);
        key(&mut start, StartKey::Enter);
        let menu = start.arrange.menu.as_ref().expect("+ Add opens");
        assert_eq!((menu.selected, menu.opener), (Some(0), Some(Target::SideAdd)));
        for _ in 0..PLACES {
            key(&mut start, StartKey::Down);
        }
        key(&mut start, StartKey::Right);
        assert_eq!(cascade(&start), Some((PLACES, Some(0), true)), "Places opens on its first row");
        key(&mut start, StartKey::Left);
        assert_eq!((cascade(&start), start.arrange.menu.as_ref().and_then(|menu| menu.selected)), (None, Some(PLACES)));
        key(&mut start, StartKey::Right);
        key(&mut start, StartKey::Escape);
        assert!(cascade(&start).is_none() && start.arrange.menu.is_some(), "Esc closes the cascade alone");
        key(&mut start, StartKey::Escape);
        assert!(start.arrange.menu.is_none());
        assert_eq!(start.focus, Some(Target::SideAdd), "the focus is back on + Add");
        key(&mut start, StartKey::Enter);
        for _ in 0..PLACES {
            key(&mut start, StartKey::Down);
        }
        key(&mut start, StartKey::Enter);
        assert_eq!(cascade(&start), Some((PLACES, Some(0), true)), "Enter opens it too");
        let added = sent(key(&mut start, StartKey::Enter)).expect("Enter on a place adds it");
        let item = SideItem::Action(BandEntry::Builtin("Places0".to_owned()));
        assert_eq!(added, SideEdit::Insert { at: 7, item });
        assert!(start.arrange.menu.is_none());
        let mut side = start.runs.commands.side.clone();
        side.push(SideSlot::Action(action("Places 0")));
        shows(&mut start, side);
        assert_eq!(start.focus, Some(Target::SideItem(7)), "the new item has the focus");
    }

    #[test]
    fn a_wrapped_cascade_moves_between_its_columns_and_tab_closes_the_menu() {
        let mut start = editing();
        start.size = start_size(6);
        start.focus = Some(Target::SideAdd);
        key(&mut start, StartKey::Enter);
        for _ in 0..TOOLS {
            key(&mut start, StartKey::Down);
        }
        key(&mut start, StartKey::Right);
        let (_, _, per_column) = start.cascade_layout().expect("Tools opens");
        assert!(per_column < 13, "Tools wraps at six rows");
        key(&mut start, StartKey::Right);
        assert_eq!(cascade(&start), Some((TOOLS, Some(per_column), true)), "Right moves to the next column");
        key(&mut start, StartKey::Left);
        assert_eq!(cascade(&start), Some((TOOLS, Some(0), true)));
        key(&mut start, StartKey::Left);
        assert!(cascade(&start).is_none() && start.arrange.menu.is_some(), "Left from the first column closes it");
        key(&mut start, StartKey::Tab);
        assert!(start.arrange.menu.is_none(), "Tab closes the menu");
        assert_eq!(start.focus, Some(Target::SideAdd));
    }

    #[test]
    fn places_and_tools_each_take_one_column_from_eight_rows_up() {
        for rows in 8..=12 {
            for parent in [PLACES, TOOLS] {
                let mut start = editing();
                start.size = start_size(rows);
                start.open_side_add(false);
                start.open_cascade(parent, false);
                let (_, boxes, per_column) = start.cascade_layout().expect("open");
                assert_eq!(per_column, boxes.len(), "{rows} rows, row {parent}");
            }
        }
    }

    /// The centre of a box.
    fn centre(rect: crate::render::LogicalRect) -> LogicalPoint {
        LogicalPoint { x: (rect.left + rect.right) / 2.0, y: (rect.top + rect.bottom) / 2.0 }
    }

    /// Move the pointer to `at` at `now`, the hits as drawn, firing what came due.
    fn hover(start: &mut Start, at: LogicalPoint, now: Instant) {
        start.hits.clear();
        start.record_context_menu_hits();
        start.on_pointer_at(StartPointerEvent::Moved { position: at }, now);
        if start.deadline().is_some_and(|due| due <= now) {
            start.on_deadline_at(now);
        }
    }

    /// Let the pointer rest where it is until `until`, firing what came due.
    fn rest(start: &mut Start, until: Instant) {
        if start.deadline().is_some_and(|due| due <= until) {
            start.on_deadline_at(until);
        }
    }

    /// Glide from `from` to `to` in 16 ms steps from `now`; returns the time
    /// after, and every cascade seen on the way.
    fn glide(start: &mut Start, (from, to): (LogicalPoint, LogicalPoint), steps: u32, mut now: Instant) -> (Instant, Vec<Option<usize>>) {
        let mut seen = Vec::new();
        for step in 1..=steps {
            let fraction = step as f32 / steps as f32;
            now += Duration::from_millis(16);
            let at = LogicalPoint { x: from.x + (to.x - from.x) * fraction, y: from.y + (to.y - from.y) * fraction };
            hover(start, at, now);
            seen.push(cascade(start).map(|(parent, ..)| parent));
        }
        (now, seen)
    }

    #[test]
    fn a_cascade_opens_on_a_rest_survives_a_glide_toward_it_and_a_rest_elsewhere_swaps_it() {
        for side in [crate::config::PanelSide::Right, crate::config::PanelSide::Left] {
            let mut start = editing();
            start.side = side;
            start.open_side_add(false);
            let rows: Vec<LogicalPoint> = start.context_menu_layout().expect("open").1.into_iter().map(centre).collect();
            let delay = Duration::from_millis(400);
            let now = Instant::now();
            hover(&mut start, rows[PLACES], now);
            rest(&mut start, now + delay / 2);
            assert_eq!(cascade(&start), None, "{side:?}: never on a pass");
            rest(&mut start, now + delay);
            assert_eq!(cascade(&start).map(|(parent, ..)| parent), Some(PLACES), "{side:?}: after the rest");
            let (_, boxes, _) = start.cascade_layout().expect("open");
            let last = centre(*boxes.last().expect("rows"));
            let (now, seen) = glide(&mut start, (rows[PLACES], last), 16, now + delay);
            assert!(seen.iter().all(|parent| *parent == Some(PLACES)), "{side:?}: {seen:?}");
            let reached = start.arrange.menu.as_ref().and_then(|menu| menu.cascade.as_ref()).and_then(|cascade| cascade.selected);
            assert_eq!(reached, Some(boxes.len() - 1), "{side:?}: the glide reaches the last row");
            let now = now + delay;
            rest(&mut start, now);
            assert_eq!(cascade(&start).map(|(parent, ..)| parent), Some(PLACES), "{side:?}: a rest after arriving keeps it");
            let (now, _) = glide(&mut start, (last, rows[PLACES]), 10, now);
            let (now, seen) = glide(&mut start, (rows[PLACES], rows[0]), 10, now);
            assert!(seen.iter().all(|parent| *parent == Some(PLACES)), "{side:?}: a pass over a plain row keeps it");
            rest(&mut start, now + delay);
            assert_eq!(cascade(&start), None, "{side:?}: a rest on a plain row closes it");
            let (now, _) = glide(&mut start, (rows[0], rows[TOOLS]), 8, now + delay);
            rest(&mut start, now + delay);
            assert_eq!(cascade(&start).map(|(parent, ..)| parent), Some(TOOLS), "{side:?}: a rest on Tools opens Tools");
        }
    }

    #[test]
    fn a_rest_on_no_row_after_crossing_one_changes_nothing() {
        let mut start = editing();
        start.open_side_add(false);
        let rows: Vec<LogicalPoint> = start.context_menu_layout().expect("open").1.into_iter().map(centre).collect();
        let delay = Duration::from_millis(400);
        let now = Instant::now();
        hover(&mut start, rows[PLACES], now);
        rest(&mut start, now + delay);
        assert_eq!(cascade(&start).map(|(parent, ..)| parent), Some(PLACES));
        // Down across Routine to the gap before Icon row: inside the menu, on
        // no row.
        let routine = rows[PLACES + 3];
        let (now, _) = glide(&mut start, (rows[PLACES], routine), 6, now + delay);
        let gap = LogicalPoint { x: routine.x, y: (routine.y + rows[PLACES + 4].y) / 2.0 };
        let (now, _) = glide(&mut start, (routine, gap), 2, now);
        assert_eq!(start.hover, Some(Target::ContextPlate));
        rest(&mut start, now + delay);
        assert_eq!(cascade(&start).map(|(parent, ..)| parent), Some(PLACES), "no row, no swap");
    }

    #[test]
    fn a_fresh_panel_shows_the_same_items_at_rest_and_in_edit_mode() {
        let mut start = opened(Vec::new());
        start.size = start_size(6);
        let mut side: Vec<SideSlot> = ["Personal folder", "Downloads", "This PC", "File Explorer"].map(|label| SideSlot::Action(action(label))).into();
        side.push(SideSlot::Divider);
        side.extend(["Control Panel", "Run", "Settings"].map(|label| SideSlot::Action(action(label))));
        start.runs.commands.side = side;
        let at_rest = start.side_layout();
        assert!(at_rest.more.is_none(), "the fresh panel fits six rows");
        start.enter_edit_mode();
        let editing = start.side_layout();
        assert!(editing.more.is_none(), "no +N in edit mode either");
        let places = |layout: &crate::ui::start::side_panel::SideLayout| layout.slots.iter().map(|slot| (slot.index, slot.top)).collect::<Vec<_>>();
        assert_eq!(places(&editing), places(&at_rest));
    }

    #[test]
    fn a_landing_the_panel_folds_away_lands_on_more() {
        let mut start = editing();
        start.size = start_size(6);
        start.runs.commands.side = (0..12).map(|index| SideSlot::Action(action(&format!("item {index}")))).collect();
        start.focus = Some(Target::SideAdd);
        key(&mut start, StartKey::Enter);
        for _ in 0..PLACES {
            key(&mut start, StartKey::Down);
        }
        key(&mut start, StartKey::Enter);
        let added = sent(key(&mut start, StartKey::Enter)).expect("added");
        assert!(matches!(added, SideEdit::Insert { at: 12, .. }), "{added:?}");
        let mut side = start.runs.commands.side.clone();
        side.push(SideSlot::Action(action("Places 0")));
        shows(&mut start, side.clone());
        assert_eq!(start.focus, Some(Target::SideMore), "never an item it does not draw");
        let last = start.side_layout().slots.last().expect("shown").index;
        start.focus = Some(Target::SideItem(last));
        assert_eq!(sent(start.on_key(moved(StartKey::Down))), Some(SideEdit::Move { from: last, to: last + 1 }));
        side.swap(last, last + 1);
        shows(&mut start, side);
        assert_eq!(start.focus, Some(Target::SideMore));
        assert_eq!(key(&mut start, StartKey::Delete).action, StartAction::None, "Delete removes nothing unseen");
    }

    #[test]
    fn add_offers_an_app_a_file_and_a_folder_and_a_new_record_lands_on_the_panel() {
        let mut start = editing();
        start.open_side_add(false);
        let labels: Vec<String> = start.arrange.menu.as_ref().expect("open").rows.iter().map(|row| row.label.clone()).collect();
        assert_eq!(labels[..PLACES + 1], ["App...", "File...", "Folder...", "Places"]);
        start.activate_menu_row(0, Instant::now());
        assert!(start.arrange.all_apps.is_some(), "App... opens All apps");
        let rows = start.record_offer_rows(false);
        let new = rows.last().and_then(|row| row.action.clone());
        let side = StartAction::SidePanel(SideAction::New(crate::ui::start::Creation::QuickCommand));
        assert_eq!(new, Some(MenuAction::Request(side)));
    }

    #[test]
    fn the_panels_side_is_off_with_where_it_is_set_while_config_ini_sets_it() {
        let mut start = editing();
        start.runs.commands.side_fixed = true;
        let put = &start.side_panel_rows()[0];
        assert!(put.action.is_none());
        assert_eq!(put.note.as_deref(), Some("Set in config.ini [start]"));
    }

    #[test]
    fn add_sits_on_the_foot_line_after_power_in_edit_mode_only() {
        for rows in 6..=12 {
            let mut start = editing();
            start.size = start_size(rows);
            let add = start.side_place(Target::SideAdd).expect("placed");
            let power = start.side_place(Target::Power).expect("placed");
            let left = start.geometry().side.left;
            assert_eq!((add.top, add.height()), (power.top, power.height()), "{rows} rows");
            assert!(add.left >= power.right + 8.0 && add.right <= left + 244.0, "{rows} rows: {add:?}");
            let stops = start.side_stops();
            assert_eq!(stops[stops.len() - 3..], [Target::Gear, Target::Power, Target::SideAdd]);
            assert!(stops.contains(&Target::SideItem(1)), "a divider is a stop in edit mode");
            start.leave_edit_mode();
            assert!(!start.side_stops().contains(&Target::SideAdd));
            assert!(!start.side_stops().contains(&Target::SideItem(1)));
        }
    }

    #[test]
    fn delete_lands_on_what_holds_the_place_else_above_else_on_add() {
        let mut start = editing();
        start.focus = Some(Target::SideItem(3));
        assert_eq!(sent(key(&mut start, StartKey::Delete)), Some(SideEdit::Remove { index: 3 }));
        let mut side = start.runs.commands.side.clone();
        side.remove(3);
        shows(&mut start, side.clone());
        assert_eq!(start.focus, Some(Target::SideItem(3)), "the item now in its place");
        start.focus = Some(Target::SideItem(5));
        key(&mut start, StartKey::Delete);
        side.remove(5);
        shows(&mut start, side.clone());
        assert_eq!(start.focus, Some(Target::SideItem(4)), "the last one's goes to the one above");
        start.focus = Some(Target::SideIcon(0, 1));
        assert_eq!(sent(key(&mut start, StartKey::Delete)), Some(SideEdit::RemoveIcon { index: 0, entry: 1 }));
        side[0] = SideSlot::Icons((0..4).map(|index| action(&format!("icon {index}"))).collect());
        shows(&mut start, side);
        assert_eq!(start.focus, Some(Target::SideIcon(0, 1)), "the next icon");
        start.focus = Some(Target::SideItem(0));
        start.runs.commands.side = vec![SideSlot::Divider];
        key(&mut start, StartKey::Delete);
        shows(&mut start, Vec::new());
        assert_eq!(start.focus, Some(Target::SideAdd), "nothing left: + Add");
    }

    #[test]
    fn alt_shift_moves_an_item_and_an_icon_and_the_focus_follows() {
        let mut start = editing();
        start.focus = Some(Target::SideItem(4));
        assert_eq!(sent(start.on_key(moved(StartKey::Up))), Some(SideEdit::Move { from: 4, to: 3 }));
        let mut side = start.runs.commands.side.clone();
        side.swap(3, 4);
        shows(&mut start, side);
        assert_eq!(start.focus, Some(Target::SideItem(3)));
        start.focus = Some(Target::SideIcon(0, 1));
        assert_eq!(sent(start.on_key(moved(StartKey::Right))), Some(SideEdit::MoveIcon { index: 0, from: 1, to: 2 }));
        start.focus = Some(Target::SideIcon(0, 4));
        assert_eq!(sent(start.on_key(moved(StartKey::Right))), None, "past the row's end nothing moves");
        start.focus = Some(Target::SideItem(1));
        assert_eq!(sent(start.on_key(moved(StartKey::Up))), Some(SideEdit::Move { from: 1, to: 0 }));
    }

    #[test]
    fn more_in_edit_mode_opens_an_items_menu_and_runs_nothing() {
        let mut start = editing();
        start.size = start_size(6);
        start.runs.commands.side = (0..12).map(|index| SideSlot::Action(action(&format!("item {index}")))).collect();
        let rows = start.side_more_rows();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| matches!(row.action, Some(MenuAction::ItemMenu(_)))), "{rows:?}");
        start.open_side_more();
        let outcome = start.activate_menu_row(0, Instant::now());
        assert_eq!(outcome.action, StartAction::None, "nothing launches");
        let menu = start.arrange.menu.as_ref().expect("the item's menu");
        assert!(menu.rows.iter().any(|row| row.label == "Move up"), "{:?}", menu.rows);
    }

    #[test]
    fn a_routines_menu_has_rename_its_editor_and_stop_while_it_runs_in_order() {
        let mut start = editing();
        let routine = TileTarget::Routine("morning".to_owned());
        start.runs.commands.commands = vec![StartCommand {
            target: routine.clone(),
            name: "Morning".to_owned(),
            line: String::new(),
            kind: CommandKind::Routine,
            steps: 2,
            usable: true,
            search: None,
            path: None,
            app: None,
        }];
        start.runs.commands.side = vec![SideSlot::Action(SideTarget::Command(routine)), SideSlot::Action(action("b"))];
        start.runs.progress = Some(RoutineProgress {
            routine: "morning".to_owned(),
            stations: vec![StationState::Running, StationState::Pending],
            failed: false,
        });
        let labels: Vec<String> = start.side_item_rows(Target::SideItem(0)).into_iter().map(|row| row.label).collect();
        let order = ["Run", "Stop routine", "Edit routine...", "Rename", "Pin to Start", "Show as an icon", "Move up", "Move down"];
        assert_eq!(labels[..order.len()], order, "{labels:?}");
        assert_eq!(labels[order.len()], "Remove from the side panel");
        let rows = start.side_item_rows(Target::SideItem(0));
        assert!(rows.iter().find(|row| row.label == "Move up").is_some_and(|row| row.action.is_none()), "the first moves no higher");
    }

    #[test]
    fn a_command_opening_a_folder_shows_a_folder_once_the_probe_finds_one() {
        let mut start = opened(Vec::new());
        let opening = |id: &str, path: &str| StartCommand {
            target: TileTarget::Command(id.to_owned()),
            name: id.to_owned(),
            line: String::new(),
            kind: CommandKind::Open,
            steps: 0,
            usable: true,
            search: None,
            path: Some(path.to_owned()),
            app: None,
        };
        start.runs.commands.commands = vec![opening("projects", r"F:\Projects"), opening("notes", r"F:\notes.txt")];
        let (folder, file) = (TileTarget::Command("projects".to_owned()), TileTarget::Command("notes".to_owned()));
        start.runs.commands.side = vec![SideSlot::Icons(vec![SideTarget::Command(folder.clone()), SideTarget::Command(file.clone())])];
        assert_eq!(start.paths_to_probe(), [r"F:\Projects", r"F:\notes.txt"], "the panel's paths are probed");
        let glyph = |start: &Start, target: &TileTarget| *start.side_face(&SideTarget::Command(target.clone())).expect("shown").glyph;
        let (page, folder_glyph) = (crate::ui::glyphs::glyph_set::PAGE, crate::ui::glyphs::glyph_edit::FOLDER);
        assert_eq!(glyph(&start, &folder), page, "unknown until probed");
        assert!(start.set_folders(vec![r"F:\Projects".to_owned()]));
        assert!(!start.set_folders(vec![r"F:\Projects".to_owned()]), "no repaint without a change");
        assert_eq!(glyph(&start, &folder), folder_glyph);
        assert_eq!(glyph(&start, &file), page, "a file keeps the page");
    }

    #[test]
    fn the_panels_own_menu_offers_the_other_side() {
        let mut start = editing();
        let rows = start.side_panel_rows();
        assert_eq!(rows[0].label, "Put the panel on the left");
        start.side = crate::config::PanelSide::Left;
        assert_eq!(start.side_panel_rows()[0].label, "Put the panel on the right");
    }
}
