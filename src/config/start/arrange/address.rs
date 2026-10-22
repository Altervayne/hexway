//! What an edit names its items and pages by: the place Start shows them
//! in, with the record expected there, so an edit made against a layout the
//! file has since changed is refused rather than applied to the wrong item.

/// An item by the place Start shows it in: its page, its index among the
/// page's shown items (a tab panel's, for an item in one of its tabs), its
/// tab and place there when it is in one, its index among a folder's shown
/// tiles when it is in one, and the record expected there (`None` for one
/// with no record).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemAddress {
    pub page: usize,
    pub index: usize,
    pub tab: Option<TabSpot>,
    pub folder_index: Option<usize>,
    pub record: Option<String>,
}

/// An item's place in a tab panel: the tab's index, and the item's index
/// among the tab's shown items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabSpot {
    pub tab: usize,
    pub index: usize,
}

/// A tab by its panel's address, its place among the panel's tabs, and the
/// record expected there (`None` for the tab a panel with none shows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabAddress {
    pub panel: ItemAddress,
    pub index: usize,
    pub record: Option<String>,
}

/// A page by its place, and the record expected there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageAddress {
    pub index: usize,
    pub record: Option<String>,
}
