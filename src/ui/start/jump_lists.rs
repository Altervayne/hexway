//! The apps' jump lists in Start's menus. The application hands Start each
//! app's sections as it last read them, by the app's jump list ID, the
//! presenting rule applied, and again whenever its reads change, so a menu
//! opens complete at once; opening one asks for a fresh read, for the next.
//! A tile's menu outside edit mode, an All apps row's and an app result's
//! open with the app's well: the header naming the app, its sections under
//! their headings, folded into "{count} more" until the well stands within
//! Start's height, each "more" opening its rest in the cascade. A right-click
//! or the menu key on a recent or frequent item opens its own choices in the
//! cascade, Open and Remove from this list; on any other item they do
//! nothing.

// -- Crate Imports --
use super::apps::StartApp;
use super::catalog::ResultLine;
use super::draw::{START_JUMP_HEIGHTS, well_room};
use super::edit::{MenuAction, MenuRow, WellRow};
use super::{IconOf, Start, StartAction, StartOutcome, Target};
use crate::config::{StartItem, StartTile, TileTarget};
use crate::jump::{Heading, JumpItem, JumpSection, JumpTarget, fit_sections};
use crate::locale::Catalog;
use crate::ui::copy::{JUMP_FREQUENT, JUMP_MORE, JUMP_OPEN, JUMP_RECENT, JUMP_REMOVE, JUMP_TASKS};

/// One app's jump list as Start shows it: the ID it is kept under, and its
/// sections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartJumpList {
    pub id: String,
    pub sections: Vec<JumpSection>,
}

/// What a jump list in Start's menus asks of the application, for the app
/// whose list it is, by its ID and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JumpAsk {
    /// Read the list again, for the next menu.
    Read { id: String },
    /// Run `item`; a recent or frequent one may then be offered to come off
    /// its list, should it not open.
    Run { id: String, app: String, item: JumpItem, removable: bool },
    /// Take the item kept as `target` off its list.
    Remove { id: String, app: String, target: JumpTarget },
}

/// A section's heading in the menu's language, or the app's own name.
pub fn jump_heading(heading: &Heading, catalog: &Catalog) -> String {
    match heading {
        Heading::Recent => catalog.text(JUMP_RECENT).to_owned(),
        Heading::Frequent => catalog.text(JUMP_FREQUENT).to_owned(),
        Heading::Tasks => catalog.text(JUMP_TASKS).to_owned(),
        Heading::Named(name) => name.clone(),
    }
}

/// The rows of `app`'s well from `list`, its sections folded into "more"
/// until the well stands within `room`: the header, then each section's
/// heading, items and "{count} more".
fn well_rows(app: &StartApp, list: &StartJumpList, room: f32, catalog: &Catalog) -> Vec<MenuRow> {
    let mut sections = list.sections.clone();
    if sections.is_empty() {
        return Vec::new();
    }
    fit_sections(&mut sections, START_JUMP_HEIGHTS, room);
    let ask = |ask: JumpAsk| MenuAction::Request(StartAction::Jump(ask));
    let item_row = |item: &JumpItem, removable: bool| {
        let (id, name) = (list.id.clone(), app.name.clone());
        let run = ask(JumpAsk::Run { id: id.clone(), app: name.clone(), item: item.clone(), removable });
        let remove = ask(JumpAsk::Remove { id, app: name, target: item.target.clone() });
        let choices = match removable {
            true => vec![MenuRow::new(catalog.text(JUMP_OPEN), None, run.clone()), MenuRow::new(catalog.text(JUMP_REMOVE), None, remove)],
            false => Vec::new(),
        };
        MenuRow::new(&item.title, None, run).in_well(WellRow::Item { icon: item.icon.clone().map(IconOf::Jump), choices })
    };
    let header = WellRow::Header(Some(IconOf::App(app.parsing_name.clone())));
    let mut rows = vec![MenuRow::maybe(&app.name, None, None).in_well(header)];
    for section in &sections {
        let removable = section.heading.removable();
        rows.push(MenuRow::maybe(&jump_heading(&section.heading, catalog), None, None).in_well(WellRow::Caption));
        rows.extend(section.items.iter().map(|item| item_row(item, removable)));
        if !section.more.is_empty() {
            let rest = section.more.iter().map(|item| item_row(item, removable)).collect();
            let label = catalog.count(JUMP_MORE, section.more.len(), []);
            rows.push(MenuRow::new(&label, None, MenuAction::Cascade(rest)).in_well(WellRow::More));
        }
    }
    rows
}

impl Start {
    /// The apps' jump lists as last read.
    pub fn set_jump_lists(&mut self, lists: Vec<StartJumpList>) {
        self.jump_lists = lists;
    }

    /// The installed app a menu on `target` is for: an All apps row's, an
    /// app result's, or the app a tile opens.
    fn jump_app_of(&self, target: Target) -> Option<&StartApp> {
        let app_name = |tile: &StartTile| match &tile.target {
            Some(TileTarget::App(name)) => Some(name.clone()),
            _ => None,
        };
        let name = match target {
            Target::AppRow(index) => return self.apps.apps.get(index),
            Target::Row(index) => match self.lines.get(index) {
                Some(ResultLine::Entry(entry)) => return entry.app.as_deref(),
                _ => return None,
            },
            Target::Tile(_) | Target::Inner(..) => match self.spot_item(target.spot()?)? {
                StartItem::Tile(tile) => app_name(tile)?,
                _ => return None,
            },
            Target::FolderItem(inner) => match self.open_folder_item()? {
                StartItem::Folder { tiles, .. } => app_name(tiles.get(inner)?)?,
                _ => return None,
            },
            _ => return None,
        };
        self.apps.apps.iter().find(|app| app.parsing_name.eq_ignore_ascii_case(&name))
    }

    /// `rows`, a menu on `target`, led by its app's well when Start holds
    /// the app's list, and the ID to read again for the next menu. Edit mode
    /// never launches, so a tile's menu there has none.
    pub(super) fn with_jump_well(&self, target: Option<Target>, mut rows: Vec<MenuRow>) -> (Vec<MenuRow>, Option<String>) {
        let tile = matches!(target, Some(Target::Tile(_) | Target::Inner(..) | Target::FolderItem(_)));
        let Some(app) = target.filter(|_| !(tile && self.arrange.editing)).and_then(|target| self.jump_app_of(target)) else {
            return (rows, None);
        };
        let key = app.jump_id.to_lowercase();
        let list = self.jump_lists.iter().find(|list| list.id.to_lowercase() == key);
        let mut well = list.map_or_else(Vec::new, |list| well_rows(app, list, well_room(self.size.height), self.catalog));
        if !well.is_empty() {
            // The gap beside the well divides the blocks, not a line.
            if let Some(first) = rows.first_mut() {
                first.separated = false;
            }
            well.extend(rows);
            rows = well;
        }
        (rows, Some(app.jump_id.clone()))
    }

    /// A right-click or the menu key on the open menu's row `row`, or its
    /// cascade's when `in_cascade`: a recent or frequent item's own choices
    /// open in the cascade, in place of what it showed.
    pub(super) fn open_item_choices(&mut self, row: usize, in_cascade: bool, keyboard: bool) -> StartOutcome {
        let Some(menu) = self.arrange.menu.as_mut() else {
            return StartOutcome::unchanged();
        };
        let held = match in_cascade {
            true => menu.cascade.as_ref().and_then(|cascade| cascade.rows.get(row)),
            false => menu.rows.get(row),
        };
        let choices = match held.and_then(|held| held.well.as_ref()) {
            Some(WellRow::Item { choices, .. }) if !choices.is_empty() => choices.clone(),
            _ => return StartOutcome::unchanged(),
        };
        match menu.cascade.as_mut().filter(|_| in_cascade) {
            Some(cascade) => {
                cascade.rows = choices;
                cascade.selected = keyboard.then_some(0);
                cascade.keyboard |= keyboard;
                self.motion.menu_repaint();
                StartOutcome::redraw(true)
            }
            None => self.open_cascade_rows(row, choices, keyboard),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{JumpAsk, StartJumpList, well_rows};
    use crate::config::{StartItem, StartTile, TileSize, TileTarget};
    use crate::jump::{Heading, JumpIcon, JumpItem, JumpSection, JumpTarget};
    use crate::locale::Catalog;
    use crate::render::LogicalPoint;
    use crate::ui::start::apps::{AppList, StartApp};
    use crate::ui::start::draw::START_JUMP_HEIGHTS;
    use crate::ui::start::edit::{MenuAction, MenuRow, WellRow};
    use crate::ui::start::start_tests::opened;
    use crate::ui::start::{IconOf, StartAction, StartButton, StartKey, Target};

    fn items(prefix: &str, count: u8) -> Vec<JumpItem> {
        (0..count)
            .map(|index| JumpItem {
                title: format!("{prefix} {index}"),
                target: JumpTarget::Item(vec![index]),
                icon: Some(JumpIcon::Item(vec![index])),
            })
            .collect()
    }

    fn app() -> StartApp {
        StartApp {
            name: "Browser".to_owned(),
            parsing_name: "Vendor.Browser".to_owned(),
            link_target: None,
            module: None,
            is_new: false,
            jump_id: "Vendor.Browser.Id".to_owned(),
        }
    }

    fn list(sections: Vec<JumpSection>) -> StartJumpList {
        StartJumpList { id: "vendor.browser.id".to_owned(), sections }
    }

    fn sections() -> Vec<JumpSection> {
        vec![
            JumpSection { heading: Heading::Recent, items: items("doc", 2), more: items("old", 1) },
            JumpSection { heading: Heading::Tasks, items: items("task", 1), more: Vec::new() },
        ]
    }

    /// Each row as what it is in the well, and its words.
    fn shape(rows: &[MenuRow]) -> Vec<(&'static str, String)> {
        rows.iter()
            .map(|row| {
                let kind = match &row.well {
                    Some(WellRow::Header(_)) => "header",
                    Some(WellRow::Caption) => "heading",
                    Some(WellRow::Item { choices, .. }) if choices.is_empty() => "item",
                    Some(WellRow::Item { .. }) => "removable",
                    Some(WellRow::More) => "more",
                    None => "own",
                };
                (kind, row.label.clone())
            })
            .collect()
    }

    #[test]
    fn the_well_leads_with_the_header_and_only_recent_and_frequent_items_offer_remove() {
        let rows = well_rows(&app(), &list(sections()), 1000.0, Catalog::english());
        let at = |kind, words: &str| (kind, words.to_owned());
        let expected = [
            at("header", "Browser"),
            at("heading", "Recent"),
            at("removable", "doc 0"),
            at("removable", "doc 1"),
            at("more", "1 more"),
            at("heading", "Tasks"),
            at("item", "task 0"),
        ];
        assert_eq!(shape(&rows), expected);
        assert!(matches!(&rows[0].well, Some(WellRow::Header(Some(IconOf::App(name)))) if name == "Vendor.Browser"));
        assert!(!rows[0].is_selectable() && !rows[1].is_selectable() && rows[2].is_selectable());
        let Some(WellRow::Item { choices, icon }) = &rows[2].well else { panic!("an item") };
        assert_eq!(icon, &Some(IconOf::Jump(JumpIcon::Item(vec![0]))), "its own icon");
        let asks: Vec<_> = choices.iter().filter_map(|row| match &row.action {
            Some(MenuAction::Request(StartAction::Jump(ask))) => Some(ask.clone()),
            _ => None,
        }).collect();
        assert!(matches!(&asks[..], [JumpAsk::Run { removable: true, .. }, JumpAsk::Remove { .. }]), "Open, then Remove");
        assert!(matches!(&rows[4].action, Some(MenuAction::Cascade(rest)) if rest.len() == 1), "the rest in the cascade");
    }

    #[test]
    fn the_well_folds_into_more_until_it_stands_within_start_s_room() {
        let tall = vec![JumpSection { heading: Heading::Recent, items: items("doc", 5), more: Vec::new() }];
        let heights = START_JUMP_HEIGHTS;
        let room = heights.header + heights.padding + heights.heading + 3.0 * heights.row;
        let rows = well_rows(&app(), &list(tall), room, Catalog::english());
        let shown: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(shown, ["Browser", "Recent", "doc 0", "doc 1", "3 more"], "two items and the more row fit");
        assert!(well_rows(&app(), &list(Vec::new()), room, Catalog::english()).is_empty(), "no sections, no well");
    }

    #[test]
    fn an_all_apps_menu_opens_with_the_well_first_and_asks_for_a_fresh_read() {
        let mut start = opened(Vec::new());
        start.apps = AppList { apps: vec![app()], known: true, identities: Vec::new() };
        let anchor = LogicalPoint { x: 40.0, y: 40.0 };
        let outcome = start.open_menu_on(Some(Target::AppRow(0)), anchor);
        assert_eq!(outcome.action, StartAction::Jump(JumpAsk::Read { id: "Vendor.Browser.Id".to_owned() }), "nothing read yet");
        let own = start.arrange.menu.as_ref().map(|menu| menu.rows.len()).expect("open");
        start.close_menu();
        // While presenting the application hands over the tasks alone.
        let presenting = vec![JumpSection { heading: Heading::Tasks, items: items("task", 1), more: Vec::new() }];
        start.set_jump_lists(vec![list(presenting)]);
        start.open_menu_on(Some(Target::AppRow(0)), anchor);
        let menu = start.arrange.menu.as_ref().expect("open");
        let kinds: Vec<&str> = shape(&menu.rows).into_iter().map(|(kind, _)| kind).collect();
        assert_eq!(kinds[..3], ["header", "heading", "item"], "the well first");
        assert_eq!(menu.rows.len(), own + 3, "Start's own rows after it");
        assert!(!menu.rows[3].separated, "a gap, not a line, after the well");
        start.menu_key(StartKey::Down);
        assert_eq!(start.arrange.menu.as_ref().and_then(|menu| menu.selected), Some(2), "Down steps over the header and heading");
        assert!(!start.open_item_choices(2, false, true).redraw, "a task offers no choices");
    }

    #[test]
    fn the_header_and_headings_hit_as_the_plate_and_an_item_as_its_row() {
        let mut start = opened(Vec::new());
        start.apps = AppList { apps: vec![app()], known: true, identities: Vec::new() };
        start.set_jump_lists(vec![list(sections())]);
        start.open_menu_on(Some(Target::AppRow(0)), LogicalPoint { x: 40.0, y: 40.0 });
        start.record_context_menu_hits();
        let (_, boxes) = start.context_menu_layout().expect("open");
        let middle = |index: usize| LogicalPoint { x: (boxes[index].left + boxes[index].right) / 2.0, y: (boxes[index].top + boxes[index].bottom) / 2.0 };
        assert_eq!(start.hit_test(middle(0)), Some(Target::ContextPlate), "the header");
        assert_eq!(start.hit_test(middle(1)), Some(Target::ContextPlate), "a heading");
        assert_eq!(start.hit_test(middle(2)), Some(Target::ContextRow(2)), "an item");
    }

    #[test]
    fn only_a_secondary_click_on_a_menu_row_counts_beyond_the_primary() {
        for row in [Target::ContextRow(2), Target::CascadeRow(0)] {
            assert!(row.takes(StartButton::Primary) && row.takes(StartButton::Secondary));
            assert!(!row.takes(StartButton::Middle), "a middle click runs no row");
        }
        assert!(Target::AppRow(0).takes(StartButton::Middle), "where a middle click counted, it still does");
    }

    #[test]
    fn a_tile_s_menu_has_the_well_outside_edit_mode_only() {
        let tile = StartItem::Tile(StartTile {
            size: TileSize::Medium,
            label: "Browser".to_owned(),
            target: Some(TileTarget::App("vendor.browser".to_owned())),
            locked: false,
            record: Some("tile.b".to_owned()),
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: Default::default(),
        });
        let mut start = opened(vec![tile]);
        start.apps = AppList { apps: vec![app()], known: true, identities: Vec::new() };
        start.set_jump_lists(vec![list(sections())]);
        let anchor = LogicalPoint { x: 40.0, y: 40.0 };
        let header = |start: &crate::ui::start::Start| {
            start.arrange.menu.as_ref().is_some_and(|menu| matches!(menu.rows[0].well, Some(WellRow::Header(_))))
        };
        assert!(matches!(start.open_menu_on(Some(Target::Tile(0)), anchor).action, StartAction::Jump(_)));
        assert!(header(&start), "the app a tile opens, by its name in any case");
        start.close_menu();
        start.arrange.editing = true;
        assert_eq!(start.open_menu_on(Some(Target::Tile(0)), anchor).action, StartAction::None, "no read asked");
        assert!(!header(&start), "edit mode never launches");
    }

    #[test]
    fn a_right_click_on_a_recent_item_opens_open_and_remove_in_the_cascade() {
        let mut start = opened(Vec::new());
        start.apps = AppList { apps: vec![app()], known: true, identities: Vec::new() };
        start.set_jump_lists(vec![list(sections())]);
        start.open_menu_on(Some(Target::AppRow(0)), LogicalPoint { x: 40.0, y: 40.0 });
        start.open_menu_on(Some(Target::ContextRow(2)), LogicalPoint { x: 60.0, y: 90.0 });
        let cascade = start.arrange.menu.as_ref().and_then(|menu| menu.cascade.as_ref()).expect("its choices");
        let words: Vec<&str> = cascade.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(words, ["Open", "Remove from this list"]);
        assert_eq!(cascade.parent, 2);
    }
}
