//! A window button menu's jump list, from the app's last read list, in the
//! app's well: a header naming the app, then its sections, each under its
//! heading, a section's rest behind its "{count} more" row; past a gap and no
//! line, the menu's own rows, Close last. On a top bar the two blocks swap,
//! the menu's own rows nearest the button, and the well's own order stays.
//! Such a menu has 32 DIP rows and an icon column. A menu too tall for its screen
//! moves items into "more", Recent's first; the menu's own rows are never
//! cut. Recent and Frequent are left out while the person presents, or when
//! Windows never said whether they do.
//! Choosing an item hides the menu, then runs it on the launcher; one that
//! cannot open says so on the run chip, as does one taken off its list.
//! Start's menus ask the same of it: a fresh read, a run once Start closes,
//! a removal.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_stand::clear_of_docks;
use super::super::start_close::StartClose;
use super::jump_worker::{OpenJumpMenu, ShownItem};
use crate::app::windows::app_lookup::{IdSource, start_app_jump_list_id};
use crate::config::DockEdge;
use crate::jump::{JumpItem, JumpSection, JumpTarget, SectionRules, fit_sections, jump_sections};
use crate::locale::Catalog;
use crate::platform::{WindowHandle, presenting_now};
use crate::render::DpiScale;
use crate::ui::copy::{JUMP_ITEM_GONE, JUMP_MORE, JUMP_REMOVED, NEW_WINDOW, Phrase};
use crate::ui::{FlyoutKind, FlyoutRow, IconOf, JUMP_HEIGHTS, JumpAsk, LineOffer, MenuAction, WindowFlyout, jump_heading};

/// How long the chip says an item was taken off its list, and that one
/// could not open.
const REMOVED_SHOWN_FOR: Duration = Duration::from_secs(5);
const GONE_SHOWN_FOR: Duration = Duration::from_secs(8);

impl AppState {
    /// `own`, the menu's own rows for the button `key` on `bar`, with its
    /// app's jump list, and when it carries one, its items' own icons by
    /// place; a fresh read is asked for, for the next open.
    pub(in crate::app::state) fn with_jump_list(
        &mut self,
        bar: WindowHandle,
        key: u64,
        own: Vec<FlyoutRow>,
    ) -> (Vec<FlyoutRow>, Option<Vec<Option<IconOf>>>) {
        let found = self.slot_jump_list_id(bar, key);
        if let Some((id, source)) = &found {
            self.request_jump_list((id, *source));
        }
        let instance = self.bars.iter().find(|instance| instance.handle == bar);
        let top = instance.is_some_and(|instance| instance.spec.edge == DockEdge::Top);
        let screen = instance.map_or(f32::MAX, |instance| {
            let area = clear_of_docks(&self.bars, instance.monitor_bounds, instance.work_area_beside());
            DpiScale::from_dots_per_inch(instance.dpi).physical_to_logical(area.height())
        });
        let slot = self.slot_on(bar, key);
        let app = slot.as_ref().map(|slot| self.slot_app_name(slot)).unwrap_or_default();
        let ours = slot.as_ref().is_some_and(|slot| self.can_launch_again(slot));
        let header = FlyoutRow::JumpHeader { name: app.clone(), icon: self.shown_slot(bar, key).and_then(|shown| shown.icon) };
        let (catalog, style) = (self.catalog(), self.settings.effective.look.start_style);
        // The room the jump list has is what the menu's own rows leave.
        let own_menu = WindowFlyout::new(FlyoutKind::Menu, own.clone(), style, None, catalog).with_jump_rows(true);
        let room = screen - own_menu.size().height;
        let Some(jump) = &mut self.workers.jump_lists else {
            return (own, None);
        };
        jump.menu = None;
        let Some((id, list)) = found.and_then(|(id, _)| jump.cache.list(&id).map(|list| (id, list))) else {
            return (own, None);
        };
        let rules = SectionRules { presenting: presenting_now(), new_window: ours.then(|| catalog.text(NEW_WINDOW)) };
        let mut sections = jump_sections(list, rules);
        if sections.is_empty() {
            return (own, None);
        }
        fit_sections(&mut sections, JUMP_HEIGHTS, room);
        let (rows, shown) = menu_rows((header, &sections), own, top, catalog);
        let icons = shown.items.iter().map(|shown| shown.item.icon.clone().map(IconOf::Jump)).collect();
        jump.menu = Some((bar, key, OpenJumpMenu { id, app, ..shown }));
        (rows, Some(icons))
    }

    /// Run the item the open menu shows at `place`: the menu hides first. A
    /// recent or frequent one is remembered, so the chip can offer to take
    /// it off its list should it not open.
    pub(in crate::app::state) fn run_jump_choice(&mut self, place: u16) {
        let shown = self.shown_jump_item(place).map(|shown| (shown.item.clone(), shown.removable));
        let menu = self.workers.jump_lists.as_ref().and_then(|jump| jump.menu.as_ref());
        let names = menu.map(|(_, _, menu)| (menu.id.clone(), menu.app.clone()));
        self.close_flyout(false);
        let Some((item, removable)) = shown else {
            return;
        };
        self.launch_jump_item(item, names.filter(|_| removable));
    }

    /// What a jump list in Start's menus asks: a fresh read for the next
    /// menu, an item run once Start closes, or an item taken off its list.
    pub(in crate::app::state) fn on_start_jump_ask(&mut self, ask: JumpAsk) {
        match ask {
            JumpAsk::Read { id } => {
                let app = self.windows.lookup.app_named(&id);
                let source = app.map_or(IdSource::StartApp, |app| start_app_jump_list_id(app).1);
                self.request_jump_list((&id, source));
            }
            JumpAsk::Run { id, app, item, removable } => {
                self.close_start(StartClose::HandOver);
                self.launch_jump_item(item, removable.then_some((id, app)));
            }
            JumpAsk::Remove { id, app, target } => self.request_jump_removal(id, app, target),
        }
    }

    /// Run `item` on the launcher. A recent or frequent one, of the app
    /// `names` gives by its ID and name, is remembered, so the chip can offer
    /// to take it off its list should it not open.
    fn launch_jump_item(&mut self, item: JumpItem, names: Option<(String, String)>) {
        if let Some(jump) = &mut self.workers.jump_lists {
            jump.last_run = names.map(|(id, app)| (id, app, item.target.clone()));
        }
        if let Some(launcher) = &self.workers.launcher {
            launcher.request(super::super::launch_serve::LauncherRequest::JumpItem(item));
        }
    }

    /// The item the open menu shows at `place`.
    pub(super) fn shown_jump_item(&self, place: u16) -> Option<&ShownItem> {
        let (_, _, menu) = self.workers.jump_lists.as_ref()?.menu.as_ref()?;
        menu.items.get(usize::from(place))
    }

    /// The item kept as `target` could not open: the run chip says so, in
    /// Windows' words, offering to take a recent or frequent one off its
    /// list.
    pub(in crate::app::state) fn on_jump_item_failed(&mut self, target: &JumpTarget) {
        eprintln!("hexway: a jump list item could not be opened");
        let last = self.workers.jump_lists.as_ref().and_then(|jump| jump.last_run.as_ref());
        let removable = last.is_some_and(|(_, _, run)| run == target);
        let offer = removable.then_some(LineOffer::RemoveFromList);
        self.runs.runner.note_failed_line(Phrase::new(JUMP_ITEM_GONE), offer, GONE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// The chip's Remove: the item that could not open comes off its list.
    pub(in crate::app::state) fn remove_gone_jump_item(&mut self) {
        let gone = self.workers.jump_lists.as_mut().and_then(|jump| jump.last_run.take());
        self.runs.runner.withdraw_line(LineOffer::RemoveFromList);
        self.after_runner_input(Vec::new());
        if let Some((id, app, target)) = gone {
            self.request_jump_removal(id, app, target);
        }
    }

    /// An item of `app`'s list was taken off it: the run chip says so.
    pub(super) fn say_jump_item_removed(&mut self, app: String) {
        let line = Phrase::new(JUMP_REMOVED).with("app", app);
        self.runs.runner.note_line(line, None, REMOVED_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }
}

/// The menu's rows for `sections` under their `header`, beside `own`, and
/// the items they name by place with each "more" row's items: a section's
/// items, then its rest. The app's ID and name are left for the caller.
fn menu_rows(
    (header, sections): (FlyoutRow, &[JumpSection]),
    mut own: Vec<FlyoutRow>,
    top: bool,
    catalog: &Catalog,
) -> (Vec<FlyoutRow>, OpenJumpMenu) {
    let (mut rows, mut items, mut more) = (vec![header], Vec::new(), Vec::new());
    let keep = |item: &JumpItem, removable: bool, items: &mut Vec<ShownItem>| {
        let place = u16::try_from(items.len()).unwrap_or(u16::MAX);
        items.push(ShownItem { item: item.clone(), removable });
        place
    };
    for section in sections {
        let removable = section.heading.removable();
        rows.push(FlyoutRow::Category { text: jump_heading(&section.heading, catalog) });
        for item in &section.items {
            let place = keep(item, removable, &mut items);
            rows.push(jump_row(MenuAction::JumpItem(place), item.title.clone()));
        }
        if !section.more.is_empty() {
            let places: Vec<u16> = section.more.iter().map(|item| keep(item, removable, &mut items)).collect();
            let label = catalog.count(JUMP_MORE, places.len(), []);
            rows.push(jump_row(MenuAction::JumpMore(u8::try_from(more.len()).unwrap_or(u8::MAX)), label));
            more.push(places);
        }
    }
    let shown = OpenJumpMenu { items, more, ..OpenJumpMenu::default() };
    // The gap beside the well divides the blocks, not a line.
    if let Some(FlyoutRow::Action { separated, .. }) = own.first_mut() {
        *separated = false;
    }
    if top {
        own.extend(rows);
        return (own, shown);
    }
    rows.extend(own);
    (rows, shown)
}

/// A jump list row: an item, a "more" row, or an item's own choice.
pub(super) fn jump_row(action: MenuAction, label: String) -> FlyoutRow {
    FlyoutRow::Action { action, label, note: None, separated: false, confirm: None, access: None }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{jump_row, menu_rows};
    use crate::jump::{Heading, JumpItem, JumpSection, JumpTarget};
    use crate::locale::Catalog;
    use crate::ui::{FlyoutRow, MenuAction};

    fn items(prefix: &str, count: u8) -> Vec<JumpItem> {
        (0..count).map(|index| JumpItem { title: format!("{prefix} {index}"), target: JumpTarget::Item(vec![index]), icon: None }).collect()
    }

    fn sections() -> Vec<JumpSection> {
        vec![
            JumpSection { heading: Heading::Recent, items: items("doc", 2), more: items("old", 2) },
            JumpSection { heading: Heading::Tasks, items: items("task", 1), more: Vec::new() },
        ]
    }

    /// Each row as what it does, a heading or the header by its text, and
    /// whether a line sits above it.
    fn shape(rows: &[FlyoutRow]) -> Vec<(String, bool)> {
        rows.iter()
            .map(|row| match row {
                FlyoutRow::JumpHeader { name, .. } => (name.clone(), false),
                FlyoutRow::Category { text } => (text.clone(), false),
                FlyoutRow::Action { action, separated, .. } => (format!("{action:?}"), *separated),
                _ => (String::new(), false),
            })
            .collect()
    }

    fn header() -> FlyoutRow {
        FlyoutRow::JumpHeader { name: "Browser".to_owned(), icon: None }
    }

    /// The menu's own rows, the first carrying the line it has after "New
    /// window".
    fn own() -> Vec<FlyoutRow> {
        let mut pin = jump_row(MenuAction::PinToBar, "Pin to bar".to_owned());
        if let FlyoutRow::Action { separated, .. } = &mut pin {
            *separated = true;
        }
        vec![pin, jump_row(MenuAction::CloseWindow, "Close window".to_owned())]
    }

    #[test]
    fn the_app_s_well_opens_with_its_header_above_the_menu_s_own_rows_and_no_line() {
        let (rows, shown) = menu_rows((header(), &sections()), own(), false, Catalog::english());
        let at = |text: &str| (text.to_owned(), false);
        let expected = [
            at("Browser"),
            at("Recent"),
            at("JumpItem(0)"),
            at("JumpItem(1)"),
            at("JumpMore(0)"),
            at("Tasks"),
            at("JumpItem(4)"),
            at("PinToBar"),
            at("CloseWindow"),
        ];
        assert_eq!(shape(&rows), expected, "the gap divides the blocks, not a line");
        assert!(matches!(&rows[4], FlyoutRow::Action { label, .. } if label == "2 more"));
        assert_eq!(shown.more, [vec![2, 3]], "the rest follows its section's items");
        let titles: Vec<&str> = shown.items.iter().map(|shown| shown.item.title.as_str()).collect();
        assert_eq!(titles, ["doc 0", "doc 1", "old 0", "old 1", "task 0"]);
        assert!(shown.items[2].removable && !shown.items[4].removable, "recent items only");
    }

    #[test]
    fn on_a_top_bar_the_blocks_swap_and_the_well_keeps_its_own_order() {
        let (rows, _) = menu_rows((header(), &sections()), own(), true, Catalog::english());
        let shape = shape(&rows);
        let order: Vec<&str> = shape.iter().map(|(text, _)| text.as_str()).collect();
        let well = ["Browser", "Recent", "JumpItem(0)", "JumpItem(1)", "JumpMore(0)", "Tasks", "JumpItem(4)"];
        assert_eq!(order[..2], ["PinToBar", "CloseWindow"], "the menu's own rows nearest the button");
        assert_eq!(order[2..], well, "header, sections, then tasks");
        assert!(shape.iter().all(|(_, line)| !line), "no line anywhere");
    }
}
