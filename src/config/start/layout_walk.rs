//! One walk over every tile a layout holds, wherever it sits: on a page, in
//! a tab of a tab panel (shown or not), or inside a group in either. What
//! asks about the tiles Start holds (running marks and badges, search,
//! pinning, an import's "already on Start", the page delete's count) goes
//! through here, so a new place a tile can sit is walked everywhere at once.
//! A label holds no tile.

// -- Crate Imports --
use super::arrange::{ItemAddress, TabSpot};
use super::layout::{StartItem, StartLayout, StartPage, StartTile};
use super::panel::StartTab;

impl StartItem {
    /// The tiles the item holds on its own: itself, or a group's shown
    /// tiles in order; none for a label or a tab panel.
    pub fn own_tiles(&self) -> &[StartTile] {
        match self {
            StartItem::Tile(tile) => std::slice::from_ref(tile),
            StartItem::Folder { tiles, .. } => tiles,
            StartItem::Label(_) | StartItem::Panel(_) => &[],
        }
    }

    fn own_tiles_mut(&mut self) -> &mut [StartTile] {
        match self {
            StartItem::Tile(tile) => std::slice::from_mut(tile),
            StartItem::Folder { tiles, .. } => tiles,
            StartItem::Label(_) | StartItem::Panel(_) => &mut [],
        }
    }

    /// A tab panel's tabs; none for anything else.
    pub fn tabs(&self) -> &[StartTab] {
        match self {
            StartItem::Panel(panel) => &panel.tabs,
            _ => &[],
        }
    }

    /// Every tile the item holds: its own, then those in each of a panel's
    /// tabs, in tab order.
    pub fn tiles(&self) -> impl Iterator<Item = &StartTile> {
        let in_tabs = self.tabs().iter().flat_map(|tab| tab.items.iter());
        self.own_tiles().iter().chain(in_tabs.flat_map(StartItem::own_tiles))
    }

    pub fn tiles_mut(&mut self) -> impl Iterator<Item = &mut StartTile> {
        let (own, tabs): (&mut [StartTile], &mut [StartTab]) = match self {
            StartItem::Panel(panel) => (&mut [], &mut panel.tabs),
            item => (item.own_tiles_mut(), &mut []),
        };
        let in_tabs = tabs.iter_mut().flat_map(|tab| tab.items.iter_mut());
        own.iter_mut().chain(in_tabs.flat_map(StartItem::own_tiles_mut))
    }
}

impl StartPage {
    /// Every tile on the page, a group's and a panel's included, in order.
    pub fn tiles(&self) -> impl Iterator<Item = &StartTile> {
        self.items.iter().flat_map(StartItem::tiles)
    }
}

impl StartLayout {
    /// Every tile the layout shows, page by page, a group's and a panel's
    /// included.
    pub fn tiles(&self) -> impl Iterator<Item = &StartTile> {
        self.pages.iter().flat_map(StartPage::tiles)
    }

    pub fn tiles_mut(&mut self) -> impl Iterator<Item = &mut StartTile> {
        self.pages
            .iter_mut()
            .flat_map(|page| page.items.iter_mut())
            .flat_map(StartItem::tiles_mut)
    }

    /// Where the first tile `found` picks sits, as an edit names it: its
    /// page, its item's place there, its tab and place in a panel, and its
    /// place in a group.
    pub fn tile_address(&self, found: impl Fn(&StartTile) -> bool) -> Option<ItemAddress> {
        let held = |item: &StartItem| {
            let inner = item.own_tiles().iter().position(&found)?;
            let in_group = matches!(item, StartItem::Folder { .. }).then_some(inner);
            Some((in_group, item.own_tiles()[inner].record.clone()))
        };
        for (page_index, page) in self.pages.iter().enumerate() {
            for (index, item) in page.items.iter().enumerate() {
                let address = |tab, (folder_index, record)| ItemAddress {
                    page: page_index,
                    index,
                    tab,
                    folder_index,
                    record,
                };
                if let Some(place) = held(item) {
                    return Some(address(None, place));
                }
                for (tab, shown) in item.tabs().iter().enumerate() {
                    for (inner, inside) in shown.items.iter().enumerate() {
                        if let Some(place) = held(inside) {
                            return Some(address(Some(TabSpot { tab, index: inner }), place));
                        }
                    }
                }
            }
        }
        None
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::start::appearance::TileAppearance;
    use crate::config::start::arrange::TabSpot;
    use crate::config::start::flow::CellPlacement;
    use crate::config::start::footprint::Footprint;
    use crate::config::start::label::LabelAlign;
    use crate::config::start::layout::{StartItem, StartLabel, StartLayout, StartPage, StartPanel, StartTile};
    use crate::config::start::panel::StartTab;
    use crate::config::start::size::TileSize;

    fn tile(label: &str) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: label.to_owned(),
            target: None,
            locked: false,
            record: None,
            label_from_app: false,
            default_name: None,
            target_path: None,
            appearance: TileAppearance::default(),
        }
    }

    fn group(tiles: Vec<StartTile>) -> StartItem {
        StartItem::Folder {
            name: "Work".to_owned(),
            size: Footprint::new(12, 2),
            tiles,
            hidden: 0,
            record: "folder.work".to_owned(),
        }
    }

    fn tab(items: Vec<StartItem>) -> StartTab {
        let cells = (0..items.len() as u32)
            .map(|index| CellPlacement {
                column: index * 2,
                row: 0,
                columns: 2,
                rows: 2,
            })
            .collect();
        StartTab {
            name: String::new(),
            record: None,
            items,
            cells,
        }
    }

    fn layout() -> StartLayout {
        let label = StartItem::Label(StartLabel {
            text: "Heading".to_owned(),
            size: Footprint::new(4, 1),
            align: LabelAlign::Left,
            record: "label.heading".to_owned(),
        });
        let panel = StartItem::Panel(StartPanel {
            size: Footprint::new(12, 5),
            tabs: vec![
                tab(vec![StartItem::Tile(tile("e"))]),
                tab(vec![group(vec![tile("f")]), StartItem::Tile(tile("g"))]),
            ],
            record: "container.p".to_owned(),
        });
        StartLayout {
            pages: vec![
                StartPage::flowing(None, vec![StartItem::Tile(tile("a")), label, group(vec![tile("b"), tile("c")])], None),
                StartPage::flowing(None, vec![StartItem::Tile(tile("d")), panel], None),
            ],
            ..StartLayout::default()
        }
    }

    #[test]
    fn the_walk_reaches_every_tile_in_order_groups_and_every_tab_included_and_no_label() {
        let shown: Vec<String> = layout().tiles().map(|tile| tile.label.clone()).collect();
        assert_eq!(shown, ["a", "b", "c", "d", "e", "f", "g"]);
        assert_eq!(layout().pages[0].tiles().count(), 3);
    }

    #[test]
    fn a_change_through_the_walk_reaches_tiles_in_groups_and_tabs() {
        let mut layout = layout();
        layout.tiles_mut().for_each(|tile| tile.label.make_ascii_uppercase());
        let shown: Vec<String> = layout.tiles().map(|tile| tile.label.clone()).collect();
        assert_eq!(shown, ["A", "B", "C", "D", "E", "F", "G"]);
    }

    #[test]
    fn a_tile_is_found_on_its_page_in_its_group_or_in_its_tab() {
        let layout = layout();
        let place = |label: &str| {
            layout
                .tile_address(|tile| tile.label == label)
                .map(|address| (address.page, address.index, address.tab, address.folder_index))
        };
        assert_eq!(place("a"), Some((0, 0, None, None)));
        assert_eq!(place("c"), Some((0, 2, None, Some(1))));
        assert_eq!(place("d"), Some((1, 0, None, None)));
        assert_eq!(place("e"), Some((1, 1, Some(TabSpot { tab: 0, index: 0 }), None)));
        assert_eq!(place("f"), Some((1, 1, Some(TabSpot { tab: 1, index: 0 }), Some(0))));
        assert_eq!(place("g"), Some((1, 1, Some(TabSpot { tab: 1, index: 1 }), None)));
        assert_eq!(place("z"), None);
    }
}
