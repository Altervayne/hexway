//! The rail's list laid out: every page with its subpages indented under it,
//! on pitches that are multiples of 4 so every plate lands on whole pixels,
//! between the search field and About at the foot. A list taller than its
//! room scrolls on its own. Positions are in window DIPs, before the list's
//! scroll.

// -- Crate Imports --
use super::pages::Page;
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

/// One page of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct RailItem {
    pub(in crate::ui) page: Page,
    pub(in crate::ui) plate: LogicalRect,
    /// A subpage: no glyph, quieter ink, under its parent.
    pub(in crate::ui) child: bool,
}

/// The list for the top-level `pages` (About apart), each followed by its
/// subpages.
pub(in crate::ui) fn rail_items(pages: &[Page]) -> Vec<RailItem> {
    let mut items = Vec::new();
    let mut top = FIRST_PLATE;
    for page in pages.iter().copied().filter(|page| *page != Page::About) {
        items.push(RailItem {
            page,
            plate: plate(top, PAGE_PLATE),
            child: false,
        });
        top += PAGE_PITCH;
        for child in page.children() {
            items.push(RailItem {
                page: *child,
                plate: plate(top, CHILD_PLATE),
                child: true,
            });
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

/// Every page in the order Up and Down walk them: each page then its
/// subpages, About last.
pub(in crate::ui) fn walk_order(pages: &[Page]) -> Vec<Page> {
    let mut order: Vec<Page> = rail_items(pages).iter().map(|item| item.page).collect();
    order.push(Page::About);
    order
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
    use super::{about_plate, list_room, list_scroll_limit, rail_items, walk_order};
    use crate::ui::settings::geometry::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
    use crate::ui::settings::pages::Page;

    const PAGES: [Page; 11] = [
        Page::Appearance,
        Page::Screens,
        Page::Bar,
        Page::Start,
        Page::Commands,
        Page::Hives,
        Page::QuickRing,
        Page::Keyboard,
        Page::Taskbar,
        Page::Setup,
        Page::About,
    ];

    #[test]
    fn subpages_sit_under_their_parent_on_whole_pixel_pitches() {
        let items = rail_items(&PAGES);
        let order: Vec<Page> = items.iter().map(|item| item.page).collect();
        assert_eq!(&order[..4], &[Page::Appearance, Page::Colours, Page::StartButton, Page::Screens]);
        assert_eq!(&order[5..8], &[Page::Calendar, Page::QuickSettings, Page::Tray]);
        assert_eq!(order[order.len() - 2], Page::Taskbar, "Windows taskbar after Keyboard");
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
    fn the_list_fits_the_default_height_once_set_up_and_scrolls_when_short() {
        let mut first_run = vec![Page::GetStarted];
        first_run.extend(PAGES);
        let items = rail_items(&first_run);
        assert_eq!(list_scroll_limit(&rail_items(&PAGES), SETTINGS_SIZE.height), 0.0, "every page once set up, no scroll");
        assert_eq!(list_scroll_limit(&items, SETTINGS_SIZE.height), 36.0, "Get started takes one line more");
        assert!(list_scroll_limit(&items, SETTINGS_MINIMUM_SIZE.height) > 0.0);
        let (_, bottom) = list_room(SETTINGS_MINIMUM_SIZE.height);
        assert!(bottom <= about_plate(SETTINGS_MINIMUM_SIZE.height).top, "the list never reaches About");
    }

    #[test]
    fn up_and_down_walk_every_page_and_subpage_then_about() {
        let order = walk_order(&PAGES);
        let at = |page| order.iter().position(|candidate| *candidate == page).expect("listed");
        assert_eq!(at(Page::QuickSettings) + 1, at(Page::Tray));
        assert_eq!(at(Page::Tray) + 1, at(Page::Start));
        assert_eq!(order.last(), Some(&Page::About));
    }
}
