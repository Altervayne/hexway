//! Tab panels: an item on a page whose first row is a strip of tabs and
//! whose other rows show one tab's own grid of tiles, groups and labels, on
//! the page's own cells. A panel sits on a page only; a tab names its panel,
//! and an item in a tab names its tab, one truth per link. Each tab's grid
//! is as wide as the panel and a row shorter, so a panel can only shrink to
//! what its tabs hold. A panel with no usable tab shows one with no record,
//! named by its place, which the next edit writes. A tab's name is kept as
//! written when read; an edit or an import writes it through one
//! normalization, as a label's text.

// -- Crate Imports --
use super::StartRecordSink;
use super::flow::CellPlacement;
use super::footprint::{Footprint, PANEL_FOOTPRINTS, read_footprint};
use super::grid::Anchor;
use super::layout::StartItem;
use super::layout_records::{read_cell, read_order, report_known_keys};
use super::names::{RecordName, StartClass, parse_reference};
use super::occupancy::GridBounds;
use super::problem::StartProblem;
use crate::config::ini::IniSection;
use crate::config::values::non_empty_value;

/// The most characters an edit or an import writes into a tab's name.
pub const TAB_NAME_CAP: usize = 32;

// #########
// # Shown #
// #########

/// A tab panel as Start shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct StartPanel {
    pub size: Footprint,
    /// Every tab, in order; there is always at least one.
    pub tabs: Vec<StartTab>,
    /// Its record, `container.<id>`.
    pub record: String,
}

/// One tab of a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct StartTab {
    /// Its own name; empty for one Hexway names by its place.
    pub name: String,
    /// Its record, `tab.<id>`, or `None` for the tab a panel with no usable
    /// one shows.
    pub record: Option<String>,
    pub items: Vec<StartItem>,
    /// Where each item sits on the tab's grid, in the items' order.
    pub cells: Vec<CellPlacement>,
}

impl StartPanel {
    /// The grid each of its tabs holds its items on.
    pub fn grid(&self) -> GridBounds {
        tab_grid(self.size)
    }

    /// The first tab, by its place, whose items would not fit at their cells
    /// were the panel `size`: a shrink stops before it.
    pub fn blocking_tab(&self, size: Footprint) -> Option<usize> {
        blocking(self.tabs.iter().map(|tab| tab.cells.as_slice()), size)
    }
}

/// The grid a tab of a panel of `size` holds its items on: the panel's
/// width, a row shorter for the tab strip.
pub fn tab_grid(size: Footprint) -> GridBounds {
    GridBounds {
        columns: size.columns,
        rows: size.rows.saturating_sub(1),
    }
}

/// The first of `tabs`, by its place, with a cell a panel of `size` would
/// not hold.
pub(in crate::config) fn blocking<'a>(
    tabs: impl Iterator<Item = &'a [CellPlacement]>,
    size: Footprint,
) -> Option<usize> {
    let grid = tab_grid(size);
    tabs.enumerate()
        .find(|(_, cells)| cells.iter().any(|cell| !grid.holds(*cell)))
        .map(|(index, _)| index)
}

/// A tab's name as an edit or an import writes it: every control character
/// a space, the ends trimmed, at most `TAB_NAME_CAP` characters. Empty means
/// Hexway names the tab by its place.
pub fn normalize_tab_name(name: &str) -> String {
    let spaced: String = name
        .chars()
        .map(|character| if character.is_control() { ' ' } else { character })
        .collect();
    spaced.trim().chars().take(TAB_NAME_CAP).collect::<String>().trim_end().to_owned()
}

// ###########
// # Records #
// ###########

/// A tab panel as written. Its parent is always a page.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct ContainerRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) page: String,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) size: Footprint,
    /// The cell it names on its page, `col` then `row`.
    pub(in crate::config) cell: Option<Anchor>,
    pub(in crate::config) line_number: usize,
}

/// A tab as written. Its parent is always a panel.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct TabRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) container: String,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) name: Option<String>,
    pub(in crate::config) line_number: usize,
}

const CONTAINER_KEYS: [&str; 5] = ["parent", "order", "col", "row", "size"];
const TAB_KEYS: [&str; 3] = ["parent", "order", "name"];

/// A panel, or `None` when it names no page to sit on.
pub(in crate::config) fn read_container(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<ContainerRecord> {
    report_known_keys(section, &CONTAINER_KEYS, sink);
    let Some(parent) = non_empty_value(section, "parent") else {
        sink.problem(section, StartProblem::MissingKey { key: "parent" });
        return None;
    };
    let Some(page) = parse_reference(&parent, StartClass::Page) else {
        let nested = [StartClass::Tab, StartClass::Container, StartClass::Folder]
            .into_iter()
            .any(|class| parse_reference(&parent, class).is_some());
        let problem = match nested {
            true => StartProblem::PanelInPanel { parent },
            false => StartProblem::BadParent { value: parent },
        };
        sink.problem(section, problem);
        return None;
    };
    Some(ContainerRecord {
        id: name.id.clone(),
        page,
        order: read_order(section, sink),
        size: read_footprint(section, sink, PANEL_FOOTPRINTS),
        cell: read_cell(section, sink),
        line_number: section.line_number,
    })
}

/// A tab, or `None` when it names no panel to sit in.
pub(in crate::config) fn read_tab(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<TabRecord> {
    report_known_keys(section, &TAB_KEYS, sink);
    let Some(parent) = non_empty_value(section, "parent") else {
        sink.problem(section, StartProblem::MissingKey { key: "parent" });
        return None;
    };
    let Some(container) = parse_reference(&parent, StartClass::Container) else {
        sink.problem(section, StartProblem::BadParent { value: parent });
        return None;
    };
    Some(TabRecord {
        id: name.id.clone(),
        container,
        order: read_order(section, sink),
        name: non_empty_value(section, "name"),
        line_number: section.line_number,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TAB_NAME_CAP, blocking, normalize_tab_name, tab_grid};
    use crate::config::start::flow::CellPlacement;
    use crate::config::start::footprint::Footprint;

    fn cell(column: u32, row: u32, columns: u32, rows: u32) -> CellPlacement {
        CellPlacement {
            column,
            row,
            columns,
            rows,
        }
    }

    #[test]
    fn a_tab_is_the_panel_s_width_and_a_row_shorter() {
        let grid = tab_grid(Footprint::new(12, 5));
        assert_eq!((grid.columns, grid.rows), (12, 4));
    }

    #[test]
    fn a_panel_shrinks_only_to_what_its_tabs_hold() {
        let first = [cell(0, 0, 2, 2), cell(4, 0, 2, 2)];
        let second = [cell(0, 2, 4, 2)];
        let tabs = || [first.as_slice(), second.as_slice()].into_iter();
        assert_eq!(blocking(tabs(), Footprint::new(6, 5)), None);
        assert_eq!(blocking(tabs(), Footprint::new(6, 4)), Some(1), "the second tab's row 2 needs 5 rows");
        assert_eq!(blocking(tabs(), Footprint::new(4, 5)), Some(0));
        assert_eq!(blocking(std::iter::empty(), Footprint::new(4, 3)), None);
    }

    #[test]
    fn a_tab_name_loses_line_breaks_and_padding_and_stops_at_the_cap() {
        assert_eq!(normalize_tab_name("  Web\r\n& Storage\t"), "Web  & Storage");
        assert_eq!(normalize_tab_name("\n"), "");
        assert_eq!(normalize_tab_name(&"x".repeat(40)).chars().count(), TAB_NAME_CAP);
    }
}
