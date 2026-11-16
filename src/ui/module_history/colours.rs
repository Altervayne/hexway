//! The Colours view's lists as data: the starred colours above the picked
//! ones, each a section whose rows are 32 high under a header, and what
//! each filter counts. A colour starred and picked is listed in both groups,
//! each row under a key of its own. The docked detail column's width follows
//! the main area so the list beside it never drops under 200 DIPs, and the
//! column never overlaps it.

// -- Crate Imports --
use super::layout::{HEADER, Line, Placed};
use super::model::{HistoryFilter, HistoryKind, HistoryModel, HistorySort, Section, WindowItem};

/// A colour row's height.
pub(super) const ROW: f32 = 32.0;
/// The docked column's width, and the least it narrows to; the list keeps at
/// least `LIST_LEAST`.
pub(super) const DOCK_WIDTH: f32 = 280.0;
pub(super) const DOCK_LEAST: f32 = 240.0;
const LIST_LEAST: f32 = 200.0;

/// The width of the docked column in a main area `main` wide, its hairline
/// not counted.
pub(super) fn dock_width(main: f32) -> f32 {
    (main - LIST_LEAST - 1.0).clamp(DOCK_LEAST, DOCK_WIDTH)
}

/// Which of the Colours view's two groups a row is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ColourGroup {
    Favourites,
    History,
}

impl ColourGroup {
    /// The group a colour of `kind` is listed in.
    pub(in crate::ui) fn of(kind: HistoryKind) -> ColourGroup {
        if kind == HistoryKind::Favourite { ColourGroup::Favourites } else { ColourGroup::History }
    }
}

impl HistoryFilter {
    /// Whether the rail counts `item` under this filter: Colours counts the
    /// colours picked, not the stars.
    pub(super) fn counts(self, item: &WindowItem) -> bool {
        match self {
            HistoryFilter::Colours => item.kind.in_colour_history(),
            other => other.admits(item),
        }
    }

    /// Whether the filter shows the Colours view, with its docked column.
    pub(in crate::ui) fn is_colours_view(self) -> bool {
        matches!(self, HistoryFilter::Colours | HistoryFilter::Favourites)
    }
}

/// `shown`, the colours in the order the view lists them under `sort`, as
/// sections: the starred ones first, then the picked ones, each group in the
/// order given and none at all when it holds nothing. Under a sort by time
/// the colours with no time follow the dated ones whichever way it runs,
/// in the order Hexpick lists them (the model's).
pub(super) fn colour_sections(model: &HistoryModel, shown: &mut [usize], sort: HistorySort) -> Vec<Section> {
    let by_time = sort.groups_by_day();
    shown.sort_by_key(|place| match model.item(*place).map(|item| item.kind) {
        Some(HistoryKind::Favourite) => (0, 0),
        Some(HistoryKind::Untimed) if by_time => (2, *place),
        Some(HistoryKind::Untimed) => (1, 0),
        _ => (1, 0),
    });
    let in_group = |group: ColourGroup| -> Vec<usize> {
        shown.iter().copied().filter(|place| model.item(*place).is_some_and(|item| ColourGroup::of(item.kind) == group)).collect()
    };
    [ColourGroup::Favourites, ColourGroup::History]
        .into_iter()
        .map(|group| Section { group: None, date: None, items: in_group(group) })
        .filter(|section| !section.items.is_empty())
        .collect()
}

/// The lines of `sections` one under another: a header, then a row for each
/// colour, and the height they make.
pub(super) fn place_colour_lines(sections: &[Section]) -> (Vec<Placed>, f32) {
    let mut placed = Vec::new();
    let mut top = 0.0;
    for (index, section) in sections.iter().enumerate() {
        placed.push(Placed { top, height: HEADER, line: Line::Header(index) });
        top += HEADER;
        for place in &section.items {
            placed.push(Placed { top, height: ROW, line: Line::Row(*place) });
            top += ROW;
        }
    }
    (placed, top)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DOCK_LEAST, DOCK_WIDTH, ColourGroup, ROW, colour_sections, dock_width, place_colour_lines};
    use crate::ui::module_history::layout::{HEADER, Line, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE, main_width};
    use crate::ui::module_history::model::{HistoryFilter, HistoryKind, HistoryModel, HistorySort};
    use crate::ui::module_history::sample_tests::{TODAY, colour};

    fn kinded(key: u64, kind: HistoryKind) -> crate::ui::WindowItem {
        let mut made = colour(key, "#112233", (17, 34, 51), TODAY, false);
        made.kind = kind;
        made
    }

    #[test]
    fn the_stars_come_first_whatever_the_order_the_model_lists_them_in() {
        let items = vec![kinded(1, HistoryKind::Colour), kinded(2, HistoryKind::Untimed), kinded(3, HistoryKind::Favourite)];
        let model = HistoryModel::new(items, TODAY);
        let mut shown = model.shown(HistoryFilter::Colours, "", HistorySort::Newest);
        let sections = colour_sections(&model, &mut shown, HistorySort::Newest);
        let keys =|section: usize| -> Vec<u64> { sections[section].items.iter().filter_map(|place| model.item(*place)).map(|item| item.row.key).collect() };
        assert_eq!((keys(0), keys(1)), (vec![3], vec![1, 2]), "the stars, then the history, each in its order");
        assert_eq!(shown.iter().filter_map(|place| model.item(*place)).map(|item| item.row.key).collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(ColourGroup::of(HistoryKind::Favourite), ColourGroup::Favourites);
        assert_eq!(ColourGroup::of(HistoryKind::Untimed), ColourGroup::History);
    }

    #[test]
    fn the_colours_with_no_time_follow_the_dated_ones_under_newest_and_oldest_in_hexpicks_order() {
        let items = vec![
            kinded(1, HistoryKind::Colour),
            kinded(2, HistoryKind::Colour),
            kinded(3, HistoryKind::Untimed),
            kinded(4, HistoryKind::Untimed),
            kinded(5, HistoryKind::Favourite),
        ];
        let model = HistoryModel::new(items, TODAY);
        for (sort, expected) in [(HistorySort::Newest, [5, 1, 2, 3, 4]), (HistorySort::Oldest, [5, 2, 1, 3, 4])] {
            let mut shown = model.shown(HistoryFilter::Colours, "", sort);
            colour_sections(&model, &mut shown, sort);
            let keys: Vec<u64> = shown.iter().filter_map(|place| model.item(*place)).map(|item| item.row.key).collect();
            assert_eq!(keys, expected, "{sort:?}");
        }
    }

    #[test]
    fn a_group_with_nothing_has_no_header_and_rows_are_32_under_headers_of_24() {
        let model = HistoryModel::new(vec![kinded(1, HistoryKind::Colour), kinded(2, HistoryKind::Colour)], TODAY);
        let mut shown = model.shown(HistoryFilter::Colours, "", HistorySort::Newest);
        let sections = colour_sections(&model, &mut shown, HistorySort::Newest);
        assert_eq!(sections.len(), 1, "no stars, so no Favourites header");
        let (placed, height) = place_colour_lines(&sections);
        assert_eq!(height, HEADER + 2.0 * ROW);
        assert_eq!(placed[0].line, Line::Header(0));
        assert_eq!(placed[2].top, HEADER + ROW);
    }

    #[test]
    fn the_rail_counts_the_picked_colours_and_the_stars_apart_and_all_leaves_the_stars_out() {
        let items = vec![kinded(1, HistoryKind::Colour), kinded(2, HistoryKind::Untimed), kinded(3, HistoryKind::Favourite), kinded(4, HistoryKind::Favourite)];
        let counts = HistoryModel::new(items, TODAY).counts();
        assert_eq!(counts, [1, 0, 0, 0, 2, 2, 0], "all lists only what has a time; Colours the picked, Favourites the stars");
    }

    #[test]
    fn the_docked_column_never_overlaps_the_list_at_880_and_at_640() {
        for size in [MODULES_HISTORY_SIZE, MODULES_HISTORY_MINIMUM_SIZE] {
            let main = main_width(size.width);
            let dock = dock_width(main);
            assert!((DOCK_LEAST..=DOCK_WIDTH).contains(&dock), "{}: {dock}", size.width);
            let list = main - dock - 1.0;
            assert!(list >= 199.0, "{}: the list keeps {list}", size.width);
            assert!(list + 1.0 + dock <= main, "{}: nothing overlaps", size.width);
        }
        assert_eq!(dock_width(main_width(880.0)), DOCK_WIDTH, "the column keeps its 280 where there is room");
    }
}
