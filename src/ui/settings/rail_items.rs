//! The rail's list laid out: every page with its subpages indented under it,
//! under Modules the pages of the modules added, while their list is open,
//! on pitches that are multiples of 4 so every plate lands on whole pixels,
//! between the search field and About at the foot. A list taller than its
//! room scrolls on its own. Positions are in window DIPs, before the list's
//! scroll.

// -- Crate Imports --
use super::pages::Page;
use crate::config::ModuleSet;
use crate::render::LogicalRect;

/// Where the list's room begins, under the search field, and its first plate.
pub(in crate::ui) const LIST_TOP: f32 = 92.0;
const FIRST_PLATE: f32 = 104.0;
/// A page's plate and pitch, and a subpage's.
const PAGE_PLATE: f32 = 32.0;
const PAGE_PITCH: f32 = 36.0;
const CHILD_PLATE: f32 = 28.0;
const CHILD_PITCH: f32 = 32.0;
/// The room under the last plate, and the foot below the list that About
/// keeps.
const END_PADDING: f32 = 4.0;
const FOOT: f32 = 56.0;
/// The plates' sides.
const PLATE_LEFT: f32 = 12.0;
const PLATE_RIGHT: f32 = 236.0;
/// Where a parent's glyph is centred across, which the guide line follows.
pub(in crate::ui) const GUIDE_LEFT: f32 = PLATE_LEFT + 26.0;
/// Where the chevron's plate begins, to the end of its page's, and its size.
const FOLD_LEFT: f32 = 204.0;
const FOLD_PLATE: f32 = 28.0;

/// One page of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct RailItem {
    pub(in crate::ui) page: Page,
    pub(in crate::ui) plate: LogicalRect,
    /// A subpage: no glyph, quieter ink, under its parent.
    pub(in crate::ui) child: bool,
    /// Whether its subpages show, on a page whose chevron opens and closes
    /// them; `None` without one.
    pub(in crate::ui) fold: Option<bool>,
}

impl RailItem {
    /// The chevron's plate, on a page that has one.
    pub(in crate::ui) fn fold_plate(&self) -> LogicalRect {
        let top = self.plate.top + (self.plate.height() - FOLD_PLATE) / 2.0;
        LogicalRect { left: FOLD_LEFT, top, right: FOLD_LEFT + FOLD_PLATE, bottom: top + FOLD_PLATE }
    }
}

/// The list for the top-level `pages` (About apart), each followed by its
/// subpages: a module's only while it is `added` and the modules' list is
/// `open`.
pub(in crate::ui) fn rail_items(pages: &[Page], added: ModuleSet, open: bool) -> Vec<RailItem> {
    let mut items = Vec::new();
    let mut top = FIRST_PLATE;
    for page in pages.iter().copied().filter(|page| *page != Page::About) {
        let children = page.children().iter().filter(|child| child.module().is_none_or(|module| added.has(module)));
        let children: Vec<Page> = children.copied().collect();
        let fold = (page == Page::Modules && !children.is_empty()).then_some(open);
        items.push(RailItem { page, plate: plate(top, PAGE_PLATE), child: false, fold });
        top += PAGE_PITCH;
        for child in children.into_iter().filter(|_| fold != Some(false)) {
            items.push(RailItem { page: child, plate: plate(top, CHILD_PLATE), child: true, fold: None });
            top += CHILD_PITCH;
        }
    }
    items
}

fn plate(top: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: PLATE_LEFT,
        top,
        right: PLATE_RIGHT,
        bottom: top + height,
    }
}

/// The list's room in a window `height` tall: from under the search field to
/// above About.
pub(in crate::ui) fn list_room(height: f32) -> (f32, f32) {
    (LIST_TOP, (height - FOOT).max(LIST_TOP))
}

/// How far the list scrolls in a window `height` tall.
pub(in crate::ui) fn list_scroll_limit(items: &[RailItem], height: f32) -> f32 {
    let (top, bottom) = list_room(height);
    let content = items.last().map_or(0.0, |item| item.plate.bottom + END_PADDING - top);
    (content - (bottom - top)).max(0.0)
}

/// About's plate at the rail's foot.
pub(in crate::ui) fn about_plate(height: f32) -> LogicalRect {
    plate(height - 48.0, PAGE_PLATE)
}

/// The pages listed in the order Up and Down walk them, About last.
pub(in crate::ui) fn walk_order(items: &[RailItem]) -> Vec<Page> {
    items.iter().map(|item| item.page).chain([Page::About]).collect()
}

/// The scroll that shows `plate` with 12 DIP to spare, from `scroll`, in a
/// list whose room runs from `top` to `bottom`.
pub(in crate::ui) fn reveal(scroll: f32, plate: LogicalRect, (top, bottom): (f32, f32)) -> f32 {
    if plate.top - 12.0 - scroll < top {
        (plate.top - 12.0 - top).max(0.0)
    } else if plate.bottom + 12.0 - scroll > bottom {
        plate.bottom + 12.0 - bottom
    } else {
        scroll
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RailItem, about_plate, list_room, list_scroll_limit, walk_order};
    use crate::config::{Module, ModuleSet};
    use crate::ui::settings::geometry::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
    use crate::ui::settings::pages::Page;

    const PAGES: [Page; 12] = [
        Page::Appearance,
        Page::Screens,
        Page::Bar,
        Page::Start,
        Page::Commands,
        Page::Hives,
        Page::QuickRing,
        Page::Keyboard,
        Page::Modules,
        Page::Taskbar,
        Page::Setup,
        Page::About,
    ];

    /// The list with every module added and theirs closed.
    fn rail_items(pages: &[Page]) -> Vec<RailItem> {
        super::rail_items(pages, ModuleSet::ALL, false)
    }

    #[test]
    fn modules_lists_the_pages_of_the_modules_added_while_it_is_open() {
        let listed = |added: ModuleSet, open: bool| {
            let items = super::rail_items(&PAGES, added, open);
            let modules: Vec<Page> = items.iter().filter(|item| item.page.module().is_some()).map(|item| item.page).collect();
            (modules, items.iter().find(|item| item.page == Page::Modules).and_then(|item| item.fold))
        };
        assert_eq!(listed(ModuleSet::ALL, true), (vec![Page::Hexpick, Page::Hexsnap, Page::Hexspan, Page::Hexboard], Some(true)));
        assert_eq!(listed(ModuleSet::ALL.without(Module::Hexsnap), true).0, [Page::Hexpick, Page::Hexspan, Page::Hexboard]);
        assert_eq!(listed(ModuleSet::ALL, false), (Vec::new(), Some(false)), "closed, the chevron still opens it");
        assert_eq!(listed(ModuleSet::NONE, true), (Vec::new(), None), "no page to list, no chevron");
        let open = super::rail_items(&PAGES, ModuleSet::ALL, true);
        assert_eq!(open.iter().filter(|item| item.fold.is_some()).count(), 1, "Modules alone folds");
        let at = open.iter().position(|item| item.page == Page::Modules).expect("listed");
        assert_eq!(open[at + 1].plate.top, open[at].plate.top + 36.0);
        assert_eq!(open[at + 2].plate.top, open[at + 1].plate.top + 32.0);
        let chevron = open[at].fold_plate();
        assert_eq!((chevron.left, chevron.top - open[at].plate.top, chevron.width(), chevron.height()), (204.0, 2.0, 28.0, 28.0));
        assert!(open.iter().all(|item| item.plate.top % 4.0 == 0.0));
    }

    #[test]
    fn subpages_sit_under_their_parent_on_whole_pixel_pitches() {
        let items = rail_items(&PAGES);
        let order: Vec<Page> = items.iter().map(|item| item.page).collect();
        assert_eq!(&order[..4], &[Page::Appearance, Page::Colours, Page::StartButton, Page::Screens]);
        assert_eq!(&order[5..8], &[Page::Calendar, Page::QuickSettings, Page::Tray]);
        assert_eq!(&order[order.len() - 4..], &[Page::Keyboard, Page::Modules, Page::Taskbar, Page::Setup]);
        assert!(!order.contains(&Page::About), "About keeps the foot");
        assert_eq!(items[0].plate.top, 104.0);
        assert_eq!((items[1].plate.top, items[1].plate.height()), (140.0, 28.0));
        assert_eq!(items[3].plate.top, 204.0);
        for item in &items {
            assert_eq!(item.plate.top % 4.0, 0.0, "{:?}", item.page);
            assert_eq!(item.child, item.page.parent().is_some());
        }
    }

    #[test]
    fn the_list_scrolls_by_the_lines_it_holds_past_the_height() {
        let mut first_run = vec![Page::GetStarted];
        first_run.extend(PAGES);
        let items = rail_items(&first_run);
        assert_eq!(list_scroll_limit(&rail_items(&PAGES), SETTINGS_SIZE.height), 0.0, "it fits once set up");
        let open = super::rail_items(&PAGES, ModuleSet::ALL, true);
        assert_eq!(list_scroll_limit(&open, SETTINGS_SIZE.height), 124.0, "the modules' open list takes four subpages more");
        assert_eq!(list_scroll_limit(&items, SETTINGS_SIZE.height), 32.0, "Get started takes one line more");
        assert!(list_scroll_limit(&items, SETTINGS_MINIMUM_SIZE.height) > 0.0);
        let (_, bottom) = list_room(SETTINGS_MINIMUM_SIZE.height);
        assert!(bottom <= about_plate(SETTINGS_MINIMUM_SIZE.height).top, "the list never reaches About");
    }

    #[test]
    fn up_and_down_walk_every_page_and_subpage_then_about() {
        let order = walk_order(&rail_items(&PAGES));
        let at = |page| order.iter().position(|candidate| *candidate == page).expect("listed");
        assert_eq!(at(Page::QuickSettings) + 1, at(Page::Tray));
        assert_eq!(at(Page::Tray) + 1, at(Page::Start));
        assert_eq!(order.last(), Some(&Page::About));
    }
}
