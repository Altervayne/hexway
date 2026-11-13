//! The entries the person selected in the history window, by their keys and
//! never by their places, so a list that changes under the selection never
//! moves it to another entry. A click selects one, Ctrl toggles one, Shift
//! takes the run from the anchor (the entry last clicked without Shift) to
//! the one clicked in the order shown, across day groups, and Ctrl+A takes
//! everything shown.

/// A set of keys with the anchor a Shift click measures from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct Selection {
    keys: Vec<u64>,
    anchor: Option<u64>,
}

impl Selection {
    #[cfg(test)]
    pub(in crate::ui) fn keys(&self) -> &[u64] {
        &self.keys
    }

    pub(in crate::ui) fn len(&self) -> usize {
        self.keys.len()
    }

    pub(in crate::ui) fn contains(&self, key: u64) -> bool {
        self.keys.contains(&key)
    }

    /// The key when exactly one entry is selected.
    pub(in crate::ui) fn single(&self) -> Option<u64> {
        match self.keys.as_slice() {
            [key] => Some(*key),
            _ => None,
        }
    }

    /// Select `key` alone.
    pub(in crate::ui) fn only(&mut self, key: u64) {
        self.keys = vec![key];
        self.anchor = Some(key);
    }

    /// Add `key`, or take it away when it is selected.
    pub(in crate::ui) fn toggle(&mut self, key: u64) {
        match self.keys.iter().position(|held| *held == key) {
            Some(at) => {
                self.keys.remove(at);
            }
            None => self.keys.push(key),
        }
        self.anchor = Some(key);
    }

    /// Select the run from the anchor to `key` in `order`, the keys as
    /// shown. With no anchor, or one `order` no longer holds, `key` alone.
    pub(in crate::ui) fn extend_to(&mut self, key: u64, order: &[u64]) {
        let position = |wanted: u64| order.iter().position(|held| *held == wanted);
        let (Some(from), Some(to)) = (self.anchor.and_then(position), position(key)) else {
            return self.only(key);
        };
        self.keys = order[from.min(to)..=from.max(to)].to_vec();
    }

    /// Select everything in `order`, keeping the anchor.
    pub(in crate::ui) fn select_all(&mut self, order: &[u64]) {
        self.keys = order.to_vec();
        self.anchor = self.anchor.filter(|anchor| order.contains(anchor)).or_else(|| order.first().copied());
    }

    /// Select nothing. Whether anything was selected.
    pub(in crate::ui) fn clear(&mut self) -> bool {
        self.anchor = None;
        !std::mem::take(&mut self.keys).is_empty()
    }

    /// Let go of every key `holds` refuses. Whether any went.
    pub(in crate::ui) fn retain(&mut self, holds: impl Fn(u64) -> bool) -> bool {
        let before = self.keys.len();
        self.keys.retain(|key| holds(*key));
        self.anchor = self.anchor.filter(|anchor| holds(*anchor));
        self.keys.len() != before
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Selection;

    const ORDER: [u64; 6] = [10, 11, 12, 13, 14, 15];

    #[test]
    fn a_click_selects_one_and_a_control_click_adds_and_takes_away() {
        let mut selection = Selection::default();
        selection.only(11);
        selection.only(13);
        assert_eq!((selection.keys(), selection.single()), (&[13][..], Some(13)));
        selection.toggle(15);
        selection.toggle(10);
        assert_eq!(selection.len(), 3);
        assert_eq!(selection.single(), None);
        selection.toggle(15);
        assert_eq!(selection.keys(), [13, 10]);
        assert!(selection.contains(10) && !selection.contains(15));
    }

    #[test]
    fn a_shift_click_takes_the_run_from_the_anchor_either_way_across_groups() {
        let mut selection = Selection::default();
        selection.only(11);
        selection.extend_to(14, &ORDER);
        assert_eq!(selection.keys(), [11, 12, 13, 14]);
        selection.extend_to(10, &ORDER);
        assert_eq!(selection.keys(), [10, 11], "the anchor stays where the plain click was");
        selection.toggle(13);
        selection.extend_to(15, &ORDER);
        assert_eq!(selection.keys(), [13, 14, 15], "a control click moves the anchor");
    }

    #[test]
    fn a_shift_click_with_no_anchor_or_a_gone_one_selects_only_what_was_clicked() {
        let mut selection = Selection::default();
        selection.extend_to(12, &ORDER);
        assert_eq!(selection.keys(), [12]);
        selection.only(99);
        selection.extend_to(14, &ORDER);
        assert_eq!(selection.keys(), [14], "99 is not shown");
    }

    #[test]
    fn select_all_takes_what_is_shown_and_clear_says_whether_there_was_anything() {
        let mut selection = Selection::default();
        selection.select_all(&ORDER);
        assert_eq!(selection.len(), 6);
        assert!(selection.clear());
        assert!(!selection.clear(), "nothing left to clear");
        assert_eq!(selection.len(), 0);
    }

    #[test]
    fn a_list_that_loses_entries_shrinks_the_selection_to_what_it_still_holds() {
        let mut selection = Selection::default();
        selection.only(10);
        selection.toggle(12);
        selection.toggle(14);
        assert!(selection.retain(|key| key != 12));
        assert_eq!(selection.keys(), [10, 14]);
        assert!(!selection.retain(|_| true), "nothing went");
        assert!(selection.retain(|key| key == 10));
        selection.extend_to(11, &ORDER);
        assert_eq!(selection.keys(), [11], "the anchor 14 went with its entry: a click alone");
    }
}
