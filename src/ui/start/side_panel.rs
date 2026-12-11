//! The side panel's layout, pure, in DIPs from the panel's left edge and the
//! frame's top: the account head, the person's items between it and the
//! foot (an action 40 tall, an icon row 48 a line, a divider 24), and Gear
//! and Power on the page bar's middle line. Avatar, action icons, the first
//! icon column and Gear all centre on one axis, 32 in; an icon row's cells
//! are the grid's own 40 on its 48 pitch, five across the 232 inside. The
//! panel never scrolls and never narrows: when the items need more height
//! than it has, the last that fit give their place to "+N", which opens the
//! rest as a menu, and a divider never ends what shows. Edit mode adds marks
//! and "+ Add" on the foot line, never a row, so it folds nothing more into
//! "+N". Its contents never mirror: only the divider moves with the side.

// -- Crate Imports --
use super::commands::SideSlot;
use crate::render::LogicalRect;

/// The span inside the panel every row takes, 12 from each side.
pub(super) const INNER_LEFT: f32 = 12.0;
pub(super) const INNER_RIGHT: f32 = 244.0;
/// The head: its plate, the avatar's centre and the name.
pub(super) const HEAD_TOP: f32 = 8.0;
pub(super) const HEAD_BOTTOM: f32 = 48.0;
pub(super) const AXIS: f32 = 32.0;
pub(super) const NAME_LEFT: f32 = 56.0;
pub(super) const NAME_RIGHT: f32 = 232.0;
/// The items end on the grid's foot; the head says where they start.
const FOOT_ROOM: f32 = 56.0;
/// The foot's buttons sit this far above the frame's bottom.
pub(super) const FOOT_FROM_BOTTOM: f32 = 40.0;
pub(super) const ACTION_HEIGHT: f32 = 40.0;
const ICONS_LINE: f32 = 48.0;
const DIVIDER_HEIGHT: f32 = 24.0;
/// An action's icon and label.
pub(super) const ICON_SIDE: f32 = 20.0;
pub(super) const ICON_LEFT: f32 = 22.0;
pub(super) const LABEL_LEFT: f32 = 56.0;
pub(super) const LABEL_RIGHT: f32 = 232.0;
/// An icon row's cells.
pub(super) const CELL: f32 = 40.0;
pub(super) const CELL_PITCH: f32 = 48.0;
pub(super) const CELLS_ACROSS: usize = 5;
/// Gear and Power on the foot line.
pub(super) const BUTTON: f32 = 32.0;
pub(super) const GEAR_LEFT: f32 = 16.0;
pub(super) const POWER_LEFT: f32 = 64.0;
/// Edit mode: an item's remove button at the end of its row, the name
/// stopping short of it, and "+ Add" on the foot line after Power, so edit
/// mode takes no item's room.
pub(super) const BADGE_LEFT: f32 = 214.0;
pub(super) const EDIT_LABEL_RIGHT: f32 = 206.0;
pub(super) const ADD_LEFT: f32 = 104.0;
pub(super) const ADD_RIGHT: f32 = 244.0;

/// Where one item shows: its place in the list, its top and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SidePlace {
    pub(super) index: usize,
    pub(super) top: f32,
    pub(super) height: f32,
}

/// "+N": where it shows, how many entries it holds, and the first item it
/// holds by its place in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SideMore {
    pub(super) top: f32,
    pub(super) count: usize,
    pub(super) from: usize,
}

/// The panel's items as a frame of `height` shows them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SideLayout {
    pub(super) slots: Vec<SidePlace>,
    pub(super) more: Option<SideMore>,
    /// The room the items have, from the header's line to the grid's foot.
    pub(super) top: f32,
    pub(super) bottom: f32,
    /// The top of the foot's buttons, on the page bar's middle line.
    pub(super) foot_top: f32,
}

/// An item's height: an action 40, an icon row 48 a line of five, a divider
/// 24, the same in use and in edit mode.
pub(super) fn item_height(item: &SideSlot) -> f32 {
    match item {
        SideSlot::Action(_) => ACTION_HEIGHT,
        SideSlot::Icons(entries) => ICONS_LINE * entries.len().div_ceil(CELLS_ACROSS).max(1) as f32,
        SideSlot::Divider => DIVIDER_HEIGHT,
    }
}

/// How many entries an item adds to "+N".
fn entry_count(item: &SideSlot) -> usize {
    match item {
        SideSlot::Action(_) => 1,
        SideSlot::Icons(entries) => entries.len(),
        SideSlot::Divider => 0,
    }
}

/// Where the items of `items` show in a frame `height` tall, from `top`.
pub(super) fn side_layout(items: &[SideSlot], height: f32, top: f32) -> SideLayout {
    let bottom = height - FOOT_ROOM;
    let room = bottom - top;
    let total: f32 = items.iter().map(item_height).sum();
    let mut shown = items.len();
    if total > room {
        let budget = room - ACTION_HEIGHT;
        let mut used = 0.0;
        shown = 0;
        for (index, item) in items.iter().enumerate() {
            used += item_height(item);
            if used > budget {
                break;
            }
            shown = index + 1;
        }
        while shown > 0 && items[shown - 1] == SideSlot::Divider {
            shown -= 1;
        }
    }
    let mut slots = Vec::with_capacity(shown);
    let mut y = top;
    for (index, item) in items.iter().enumerate().take(shown) {
        let height = item_height(item);
        slots.push(SidePlace { index, top: y, height });
        y += height;
    }
    // Only dividers and empty rows left over show nothing, never "+0".
    let count: usize = items[shown..].iter().map(entry_count).sum();
    let more = (count > 0).then_some(SideMore { top: y, count, from: shown });
    SideLayout {
        slots,
        more,
        top,
        bottom,
        foot_top: height - FOOT_FROM_BOTTOM,
    }
}

/// The cell of the icon at `entry` of an icon row whose slot starts at
/// `slot_top`: 40 square on the 48 pitch from 12, four under its line's top.
pub(super) fn icon_cell(slot_top: f32, entry: usize) -> LogicalRect {
    let line = (entry / CELLS_ACROSS) as f32;
    let column = (entry % CELLS_ACROSS) as f32;
    let left = INNER_LEFT + column * CELL_PITCH;
    let top = slot_top + line * ICONS_LINE + 4.0;
    LogicalRect {
        left,
        top,
        right: left + CELL,
        bottom: top + CELL,
    }
}

/// What an icon answers: its whole 48 slot, the gaps split between cells.
pub(super) fn icon_hit(cell: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: cell.left - 4.0,
        top: cell.top - 4.0,
        right: cell.right + 4.0,
        bottom: cell.bottom + 4.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ACTION_HEIGHT, AXIS, BUTTON, CELL, CELL_PITCH, GEAR_LEFT, ICON_LEFT, ICON_SIDE, INNER_LEFT, INNER_RIGHT,
        POWER_LEFT, SideLayout, icon_cell, item_height,
    };
    use crate::config::{AccountLayout, NotchSize, PanelSide};
    use crate::ui::QuickAction;
    use crate::ui::start::account_head::HeadGeometry;
    use crate::ui::start::commands::{SideSlot, SideTarget};
    use crate::ui::start::geometry::{START_SIZE, StartGeometry, start_size};

    /// The items under the Compact head.
    fn side_layout(items: &[SideSlot], height: f32) -> SideLayout {
        let top = HeadGeometry::of(AccountLayout::Compact, NotchSize::Medium, 0.0, height).items_top;
        super::side_layout(items, height, top)
    }

    fn action(label: &str) -> SideSlot {
        SideSlot::Action(SideTarget::Action { label: label.to_owned(), action: QuickAction::Lock })
    }

    fn icons(count: usize) -> SideSlot {
        SideSlot::Icons((0..count).map(|index| SideTarget::Action { label: format!("i{index}"), action: QuickAction::Snip }).collect())
    }

    /// The fresh install's panel: four places, a divider, three tools.
    fn fresh() -> Vec<SideSlot> {
        let mut items: Vec<SideSlot> = ["Personal folder", "Downloads", "This PC", "File Explorer"].map(action).into();
        items.push(SideSlot::Divider);
        items.extend(["Control Panel", "Run...", "Windows Settings"].map(action));
        items
    }

    /// The Start11 column: an icon row of five, then places and tools.
    fn start11() -> Vec<SideSlot> {
        let mut items = vec![icons(5), SideSlot::Divider];
        items.extend(["This PC", "File Explorer", "Personal folder", "Downloads", "Documents", "Projects"].map(action));
        items.push(SideSlot::Divider);
        items.extend(["Control Panel", "Run...", "Windows Settings"].map(action));
        items
    }

    /// A long list for "+N" on a short screen.
    fn long() -> Vec<SideSlot> {
        let mut items = vec![icons(5), SideSlot::Divider];
        items.extend(["a", "b", "c", "d", "e", "f", "g", "h"].map(action));
        items.push(SideSlot::Divider);
        items.extend(["i", "j", "k"].map(action));
        items.push(SideSlot::Divider);
        items.extend(["l", "m", "n", "o"].map(action));
        items
    }

    #[test]
    fn the_panel_is_256_with_232_inside_five_cells_of_the_grids_own_pitch() {
        assert_eq!(INNER_RIGHT - INNER_LEFT, 5.0 * 48.0 - 8.0);
        assert_eq!(INNER_LEFT * 2.0 + (INNER_RIGHT - INNER_LEFT), 256.0);
        assert_eq!((CELL, CELL_PITCH), (40.0, 48.0));
        let cells: Vec<f32> = (0..5).map(|entry| icon_cell(0.0, entry).left).collect();
        assert_eq!(cells, [12.0, 60.0, 108.0, 156.0, 204.0]);
        assert_eq!(icon_cell(0.0, 4).right, INNER_RIGHT);
    }

    #[test]
    fn avatar_action_icon_first_cell_and_gear_hang_on_one_axis_and_power_on_the_second_column() {
        let axes = [
            AXIS,
            ICON_LEFT + ICON_SIDE / 2.0,
            INNER_LEFT + CELL / 2.0,
            GEAR_LEFT + BUTTON / 2.0,
        ];
        assert!(axes.iter().all(|axis| *axis == 32.0), "{axes:?}");
        assert_eq!(POWER_LEFT + BUTTON / 2.0, INNER_LEFT + CELL_PITCH + CELL / 2.0);
    }

    #[test]
    fn the_items_end_on_the_grids_foot_and_the_foot_sits_on_the_page_bars_middle_line() {
        for rows in 6..=12 {
            let size = start_size(rows);
            let geometry = StartGeometry::of(size, PanelSide::Right);
            let layout = side_layout(&start11(), size.height);
            assert_eq!(layout.bottom, geometry.body.bottom, "{rows} rows");
            assert_eq!(layout.foot_top + BUTTON / 2.0, (geometry.bar.top + geometry.bar.bottom) / 2.0);
        }
    }

    #[test]
    fn nothing_scrolls_and_more_never_follows_a_divider_and_counts_every_hidden_entry() {
        for items in [fresh(), start11(), long()] {
            for rows in 6..=12 {
                let height = start_size(rows).height;
                let layout = side_layout(&items, height);
                let used: f32 = layout.slots.iter().map(|slot| slot.height).sum::<f32>()
                    + layout.more.map_or(0.0, |_| ACTION_HEIGHT);
                assert!(used <= layout.bottom - layout.top, "{rows} rows: {used}");
                let Some(more) = layout.more else {
                    assert_eq!(layout.slots.len(), items.len());
                    continue;
                };
                let last = layout.slots.last().map(|slot| &items[slot.index]);
                assert_ne!(last, Some(&SideSlot::Divider), "{rows} rows");
                let hidden: usize = items[more.from..]
                    .iter()
                    .map(|item| match item {
                        SideSlot::Action(_) => 1,
                        SideSlot::Icons(entries) => entries.len(),
                        SideSlot::Divider => 0,
                    })
                    .sum();
                assert_eq!(more.count, hidden, "{rows} rows");
            }
        }
    }

    #[test]
    fn the_fresh_panel_fits_the_six_row_floor_and_a_long_one_folds_at_eight() {
        assert!(side_layout(&fresh(), start_size(6).height).more.is_none());
        assert!(side_layout(&long(), start_size(8).height).more.is_some());
        assert!(side_layout(&start11(), START_SIZE.height).more.is_none());
    }

    #[test]
    fn items_that_fill_the_room_exactly_fit_and_one_dip_less_folds_into_more() {
        let eight: Vec<SideSlot> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(action).into();
        let exact = start_size(6).height;
        let fits = side_layout(&eight, exact);
        assert_eq!((fits.bottom - fits.top, fits.more), (8.0 * ACTION_HEIGHT, None));
        let short = side_layout(&eight, exact - 1.0);
        assert_eq!((short.slots.len(), short.more.map(|more| more.count)), (6, Some(2)));
    }

    #[test]
    fn only_dividers_left_over_show_no_more() {
        let mut items: Vec<SideSlot> = ["a", "b", "c", "d", "e", "f", "g"].map(action).into();
        items.extend([SideSlot::Divider, icons(0), SideSlot::Divider]);
        let layout = side_layout(&items, start_size(6).height);
        assert_eq!((layout.slots.len(), layout.more), (7, None), "never \"+0\"");
    }

    #[test]
    fn an_icon_row_of_more_than_five_takes_a_line_for_each_five() {
        assert_eq!(item_height(&icons(0)), 48.0);
        assert_eq!(item_height(&icons(5)), 48.0);
        assert_eq!(item_height(&icons(6)), 96.0);
        assert_eq!(icon_cell(100.0, 5).left, 12.0);
        assert_eq!(icon_cell(100.0, 5).top, 152.0);
    }
}
