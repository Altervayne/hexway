//! Where each live icon shows, and in what order. An icon's place is the
//! person's record for it when its place reads; else off for one of Windows'
//! own icons Hexway shows its own of; else Windows' own choice (an icon
//! promoted on Windows' taskbar starts on the bar), else the hidden icons, as
//! new icons go on Windows 11. Within a place, icons with an ordered record
//! come first by their order, then every other icon in the order it arrived.
//! An icon its app hides shows nowhere and keeps its place.

// -- Crate Imports --
use crate::config::TrayPlace;

/// What decides one icon's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlaceFacts {
    /// The person's record for it: its place, when it reads, and its order.
    pub(crate) record: Option<(Option<TrayPlace>, Option<u32>)>,
    /// One of Windows' own icons Hexway shows its own of.
    pub(crate) windows_duplicate: bool,
    /// Windows shows it on its own taskbar.
    pub(crate) promoted: bool,
    pub(crate) arrival: u64,
    /// Its app hides it.
    pub(crate) hidden_by_app: bool,
}

/// The icons on the bar, the hidden ones and the ones off, each an index
/// into the facts, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TrayArrangement {
    pub(crate) bar: Vec<usize>,
    pub(crate) hidden: Vec<usize>,
    /// On no bar and among no hidden icons: no chevron, panel or result
    /// shows them.
    pub(crate) off: Vec<usize>,
}

/// Arrange the icons `facts` describes.
pub(crate) fn arrange(facts: &[PlaceFacts]) -> TrayArrangement {
    let place_of = |icon: &PlaceFacts| match icon.record {
        Some((Some(place), _)) => Some(place),
        _ if icon.windows_duplicate => None,
        _ if icon.promoted => Some(TrayPlace::Bar),
        _ => Some(TrayPlace::Hidden),
    };
    let order_of = |index: &usize| {
        let icon = &facts[*index];
        let order = icon.record.and_then(|(_, order)| order);
        (order.is_none(), order.unwrap_or(u32::MAX), icon.arrival)
    };
    let mut arrangement = TrayArrangement::default();
    for (index, icon) in facts.iter().enumerate().filter(|(_, icon)| !icon.hidden_by_app) {
        match place_of(icon) {
            Some(TrayPlace::Bar) => arrangement.bar.push(index),
            Some(TrayPlace::Hidden) => arrangement.hidden.push(index),
            None => arrangement.off.push(index),
        }
    }
    arrangement.bar.sort_by_key(order_of);
    arrangement.hidden.sort_by_key(order_of);
    arrangement.off.sort_by_key(order_of);
    arrangement
}

/// A move of one icon: the place it joins in its new order, where in it the
/// moved icon now is, and the place it left in its order after the move
/// (empty for a move within one place).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaceMove<T> {
    pub(crate) joined: Vec<T>,
    pub(crate) moved: usize,
    pub(crate) left: Vec<T>,
}

/// Move the icon at `index` of the bar's icons (or of the hidden ones when
/// `from_bar` is false) to `to`, at `at` among its icons or at its end;
/// `None` when no icon is at `index`.
pub(crate) fn place_move<T: Clone>(
    (bar, hidden): (&[T], &[T]),
    (from_bar, index): (bool, usize),
    to: TrayPlace,
    at: Option<usize>,
) -> Option<PlaceMove<T>> {
    let (mut bar, mut hidden) = (bar.to_vec(), hidden.to_vec());
    let source = if from_bar { &mut bar } else { &mut hidden };
    if index >= source.len() {
        return None;
    }
    let icon = source.remove(index);
    let crossing = from_bar != (to == TrayPlace::Bar);
    let left = match (crossing, from_bar) {
        (false, _) => Vec::new(),
        (true, true) => bar.clone(),
        (true, false) => hidden.clone(),
    };
    let mut joined = if to == TrayPlace::Bar { bar } else { hidden };
    let moved = at.unwrap_or(joined.len()).min(joined.len());
    joined.insert(moved, icon);
    Some(PlaceMove { joined, moved, left })
}

/// An icon that is off joining `to`, at `at` among its icons or at its end;
/// it leaves no place behind.
pub(crate) fn join_place<T: Clone>((bar, hidden): (&[T], &[T]), icon: T, to: TrayPlace, at: Option<usize>) -> PlaceMove<T> {
    let mut joined = if to == TrayPlace::Bar { bar.to_vec() } else { hidden.to_vec() };
    let moved = at.unwrap_or(joined.len()).min(joined.len());
    joined.insert(moved, icon);
    PlaceMove { joined, moved, left: Vec::new() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PlaceFacts, PlaceMove, arrange, join_place, place_move};
    use crate::config::TrayPlace;

    fn facts(record: Option<(Option<TrayPlace>, Option<u32>)>, promoted: bool, arrival: u64) -> PlaceFacts {
        PlaceFacts { record, windows_duplicate: false, promoted, arrival, hidden_by_app: false }
    }

    fn duplicate(record: Option<(Option<TrayPlace>, Option<u32>)>, arrival: u64) -> PlaceFacts {
        PlaceFacts { windows_duplicate: true, ..facts(record, true, arrival) }
    }

    #[test]
    fn windows_own_duplicate_is_off_unless_a_record_with_a_place_brings_it_back() {
        let icons = [
            duplicate(None, 0),
            duplicate(Some((Some(TrayPlace::Bar), None)), 1),
            duplicate(Some((Some(TrayPlace::Hidden), None)), 2),
            duplicate(Some((None, Some(1))), 3),
            facts(None, false, 4),
        ];
        let arranged = arrange(&icons);
        assert_eq!(arranged.off, [3, 0], "no record, or one whose place does not read; Windows' choice never counts");
        assert_eq!(arranged.bar, [1]);
        assert_eq!(arranged.hidden, [2, 4]);
    }

    #[test]
    fn a_record_wins_then_windows_choice_then_hidden() {
        let icons = [
            facts(None, false, 0),
            facts(None, true, 1),
            facts(Some((Some(TrayPlace::Hidden), None)), true, 2),
            facts(Some((Some(TrayPlace::Bar), None)), false, 3),
            facts(Some((None, Some(1))), true, 4),
        ];
        let arranged = arrange(&icons);
        assert_eq!(arranged.bar, [4, 1, 3], "an unreadable place falls back to Windows' choice; ordered first");
        assert_eq!(arranged.hidden, [0, 2]);
    }

    #[test]
    fn ordered_records_lead_their_place_then_arrival_order() {
        let bar = |order: Option<u32>, arrival: u64| facts(Some((Some(TrayPlace::Bar), order)), false, arrival);
        let icons = [bar(None, 0), bar(Some(2), 1), bar(None, 2), bar(Some(1), 3), facts(None, true, 4)];
        assert_eq!(arrange(&icons).bar, [3, 1, 0, 2, 4]);
    }

    #[test]
    fn an_icon_its_app_hides_shows_nowhere() {
        let mut hidden = facts(Some((Some(TrayPlace::Bar), Some(1))), false, 0);
        hidden.hidden_by_app = true;
        let arranged = arrange(&[hidden, facts(None, false, 1)]);
        assert!(arranged.bar.is_empty());
        assert_eq!(arranged.hidden, [1]);
    }

    #[test]
    fn a_move_across_places_joins_one_and_leaves_the_other_in_order() {
        let (bar, hidden) = (['a', 'b', 'c'], ['x', 'y']);
        let to_hidden = place_move((&bar, &hidden), (true, 1), TrayPlace::Hidden, None).expect("moved");
        assert_eq!(to_hidden, PlaceMove { joined: vec!['x', 'y', 'b'], moved: 2, left: vec!['a', 'c'] });
        let to_bar = place_move((&bar, &hidden), (false, 0), TrayPlace::Bar, Some(1)).expect("moved");
        assert_eq!(to_bar, PlaceMove { joined: vec!['a', 'x', 'b', 'c'], moved: 1, left: vec!['y'] });
    }

    #[test]
    fn a_move_within_one_place_reorders_it_and_leaves_nothing() {
        let (bar, hidden) = (['a', 'b', 'c'], ['x']);
        let reordered = place_move((&bar, &hidden), (true, 2), TrayPlace::Bar, Some(0)).expect("moved");
        assert_eq!(reordered, PlaceMove { joined: vec!['c', 'a', 'b'], moved: 0, left: Vec::new() });
        let past_the_end = place_move((&bar, &hidden), (true, 0), TrayPlace::Bar, Some(9)).expect("moved");
        assert_eq!((past_the_end.joined, past_the_end.moved), (vec!['b', 'c', 'a'], 2), "held at the end");
        assert_eq!(place_move((&bar, &hidden), (false, 3), TrayPlace::Bar, None), None, "no icon there");
    }

    #[test]
    fn an_icon_that_was_off_joins_a_place_and_leaves_none() {
        let (bar, hidden) = (['a', 'b'], ['x']);
        assert_eq!(join_place((&bar, &hidden), 'v', TrayPlace::Bar, None), PlaceMove { joined: vec!['a', 'b', 'v'], moved: 2, left: Vec::new() });
        let hidden_first = join_place((&bar, &hidden), 'v', TrayPlace::Hidden, Some(0));
        assert_eq!(hidden_first, PlaceMove { joined: vec!['v', 'x'], moved: 0, left: Vec::new() });
    }
}
