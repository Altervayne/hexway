//! One walk over every tile a layout holds, wherever it sits: on a page, or
//! inside a group. What asks about the tiles Start holds (running marks and
//! badges, search, pinning, an import's "already on Start", the page delete's
//! count) goes through here, so a new place a tile can sit is walked
//! everywhere at once. A label holds no tile.

// -- Crate Imports --
use super::layout::{StartItem, StartLayout, StartPage, StartTile};

impl StartItem {
    /// The tiles the item holds: itself, a group's shown tiles in order, or
    /// none.
    pub fn tiles(&self) -> &[StartTile] {
        match self {
            StartItem::Tile(tile) => std::slice::from_ref(tile),
            StartItem::Folder { tiles, .. } => tiles,
            StartItem::Label(_) => &[],
        }
    }

    pub fn tiles_mut(&mut self) -> &mut [StartTile] {
        match self {
            StartItem::Tile(tile) => std::slice::from_mut(tile),
            StartItem::Folder { tiles, .. } => tiles,
            StartItem::Label(_) => &mut [],
        }
    }
}

impl StartPage {
    /// Every tile on the page, a group's included, in order.
    pub fn tiles(&self) -> impl Iterator<Item = &StartTile> {
        self.items.iter().flat_map(StartItem::tiles)
    }
}

impl StartLayout {
    /// Every tile the layout shows, page by page, a group's included.
    pub fn tiles(&self) -> impl Iterator<Item = &StartTile> {
        self.pages.iter().flat_map(StartPage::tiles)
    }

    pub fn tiles_mut(&mut self) -> impl Iterator<Item = &mut StartTile> {
        self.pages
            .iter_mut()
            .flat_map(|page| page.items.iter_mut())
            .flat_map(StartItem::tiles_mut)
    }

    /// Where the first tile `found` picks sits: its page, its item's place
    /// on the page, and its place in a group when it is in one.
    pub fn tile_place(&self, found: impl Fn(&StartTile) -> bool) -> Option<(usize, usize, Option<usize>)> {
        for (page_index, page) in self.pages.iter().enumerate() {
            for (index, item) in page.items.iter().enumerate() {
                let Some(inner) = item.tiles().iter().position(&found) else {
                    continue;
                };
                let in_group = matches!(item, StartItem::Folder { .. }).then_some(inner);
                return Some((page_index, index, in_group));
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
    use crate::config::start::footprint::Footprint;
    use crate::config::start::label::LabelAlign;
    use crate::config::start::layout::{StartItem, StartLabel, StartLayout, StartPage, StartTile};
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

    fn layout() -> StartLayout {
        let group = StartItem::Folder {
            name: "Work".to_owned(),
            size: Footprint::new(12, 2),
            tiles: vec![tile("b"), tile("c")],
            hidden: 0,
            record: "folder.work".to_owned(),
        };
        let label = StartItem::Label(StartLabel {
            text: "Heading".to_owned(),
            size: Footprint::new(4, 1),
            align: LabelAlign::Left,
            record: "label.heading".to_owned(),
        });
        StartLayout {
            pages: vec![
                StartPage::flowing(None, vec![StartItem::Tile(tile("a")), label, group], None),
                StartPage::flowing(None, vec![StartItem::Tile(tile("d"))], None),
            ],
            ..StartLayout::default()
        }
    }

    #[test]
    fn the_walk_reaches_every_tile_in_order_a_group_included_and_no_label() {
        let shown: Vec<String> = layout().tiles().map(|tile| tile.label.clone()).collect();
        assert_eq!(shown, ["a", "b", "c", "d"]);
        assert_eq!(layout().pages[0].tiles().count(), 3);
    }

    #[test]
    fn a_change_through_the_walk_reaches_tiles_in_groups() {
        let mut layout = layout();
        layout.tiles_mut().for_each(|tile| tile.label.make_ascii_uppercase());
        let shown: Vec<String> = layout.tiles().map(|tile| tile.label.clone()).collect();
        assert_eq!(shown, ["A", "B", "C", "D"]);
    }

    #[test]
    fn a_tile_is_found_on_its_page_or_in_its_group() {
        let layout = layout();
        assert_eq!(layout.tile_place(|tile| tile.label == "a"), Some((0, 0, None)));
        assert_eq!(layout.tile_place(|tile| tile.label == "c"), Some((0, 2, Some(1))));
        assert_eq!(layout.tile_place(|tile| tile.label == "d"), Some((1, 0, None)));
        assert_eq!(layout.tile_place(|tile| tile.label == "z"), None);
    }
}
