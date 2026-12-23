//! Dragging a window button along the bar to reorder it. A press on a slot's
//! button becomes a drag once the pointer has moved 8 DIP along the bar; the
//! button then rides under the pointer on a layer of its own, and the buttons
//! it passes slide 150 ms to their new places, each on its own layer, while
//! the base leaves their places empty. Releasing on the bar drops it where it
//! is, and the application keeps the new order; releasing off the bar, or
//! losing the pointer, flies every button home, and the application ends the
//! flight on its own timer. A drag stays among the buttons shown, never into
//! the overflow tile, and a Wide bar's rows and a hive do not drag. Resting
//! over another button or a hive also aims there (`drag_merge`).

// -- Crate Imports --
use super::Bar;
use super::layout::PlacedElement;
use super::spec::Orientation;
use super::window_list::{OVERFLOW_KEY, WindowSlot};
use crate::render::{LogicalPoint, LogicalRect};

/// How far the pointer moves along the bar before a press becomes a drag.
const LIFT: f32 = 8.0;
/// How far past the band a release still drops on the bar.
pub(super) const DROP_REACH: f32 = 24.0;
/// The most buttons that slide at once, each on a layer of its own.
pub(super) const SLIDE_KEYS: u32 = 32;

/// A button that slides, from where it showed to where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slide {
    pub(super) key: u64,
    pub(super) from: LogicalRect,
    pub(super) to: LogicalRect,
    /// Its layer is new this frame, or moved: paint and start it.
    pub(super) started: bool,
}

/// A press on a button, and the drag it became.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ButtonDrag {
    /// The pressed slot and where the press went down.
    pub(super) pressed: Option<(u64, LogicalPoint)>,
    pub(super) lifted: bool,
    /// The slots in the order the drag shows them.
    pub(super) order: Vec<u64>,
    /// How far along the bar the pointer has moved since the press.
    travel: f32,
    pub(super) slides: Vec<Slide>,
    pub(super) ridden_painted: bool,
    /// The buttons are flying home until `end_flight`.
    pub(super) returning: bool,
    /// Another button or a hive the dragged one rests over.
    pub(super) merge: Option<super::drag_merge::MergeAim>,
    /// A new aim began this move: its rest starts timing.
    pub(super) merge_began: bool,
}

impl Bar {
    fn main_of(&self, point: LogicalPoint) -> f32 {
        match self.spec.orientation() {
            Orientation::Horizontal => point.x,
            Orientation::Vertical => point.y,
        }
    }

    /// The shown slot buttons, in order along the bar.
    pub(super) fn slot_elements(&self) -> Vec<PlacedElement> {
        self.window_elements()
            .filter(|element| element.path.item != OVERFLOW_KEY)
            .filter(|element| {
                self.window_list
                    .slot(element.path.item)
                    .is_some_and(reorderable)
            })
            .copied()
            .collect()
    }

    /// A press went down on the window button with `key`.
    pub(super) fn drag_press(&mut self, key: u64, position: LogicalPoint) {
        let draggable = !self.spec.is_wide()
            && self.window_list.slot(key).is_some_and(reorderable)
            && !self.window_list.is_placeholder(key);
        self.drag = ButtonDrag {
            pressed: draggable.then_some((key, position)),
            ..ButtonDrag::default()
        };
    }

    /// The pointer moved with the press held. Returns whether the bar
    /// repaints.
    pub(super) fn drag_move(&mut self, position: LogicalPoint) -> bool {
        let Some((key, start)) = self.drag.pressed else {
            return false;
        };
        let travel = self.main_of(position) - self.main_of(start);
        if !self.drag.lifted {
            if travel.abs() < LIFT {
                return false;
            }
            self.drag.lifted = true;
            self.drag.order = self.reorderable_keys();
        }
        self.drag.travel = travel;
        let elements = self.slot_elements();
        let places: Vec<LogicalRect> = elements.iter().map(|element| element.visual).collect();
        let ridden = self.ridden_rect(&elements);
        let centres: Vec<f32> = places
            .iter()
            .map(|rect| self.main_of(centre(*rect)))
            .collect();
        let others: Vec<f32> = centres
            .iter()
            .zip(&elements)
            .filter(|(_, element)| element.path.item != key)
            .map(|(centre, _)| *centre)
            .collect();
        let at = ridden.map_or(0, |rect| {
            insertion_index(&others, self.main_of(centre(rect)))
        });
        let mut order: Vec<u64> = self
            .drag
            .order
            .iter()
            .copied()
            .filter(|slot| *slot != key)
            .collect();
        order.insert(at.min(order.len()), key);
        if order != self.drag.order {
            self.slide_to(&order, &places);
            self.drag.order = order;
        }
        let aim = ridden.and_then(|rect| self.merge_target(key, rect, &places));
        self.drag.merge_began |= self.aim_merge(aim);
        true
    }

    /// Where each button that changed place slides to, among `places`.
    pub(super) fn slide_to(&mut self, order: &[u64], places: &[LogicalRect]) {
        let shown = |order: &[u64], key: u64| order.iter().position(|slot| *slot == key);
        let dragged = self.drag.pressed.map(|(key, _)| key);
        for key in order.iter().copied().filter(|key| Some(*key) != dragged) {
            let current = self
                .drag
                .slides
                .iter()
                .find(|slide| slide.key == key)
                .map(|slide| slide.to);
            let (Some(old), Some(new)) = (shown(&self.drag.order, key), shown(order, key)) else {
                continue;
            };
            if (old == new && current.is_none()) || new >= places.len() || old >= places.len() {
                continue;
            }
            let from = current.unwrap_or(places[old]);
            self.drag.slides.retain(|slide| slide.key != key);
            if self.drag.slides.len() < SLIDE_KEYS as usize {
                self.drag.slides.push(Slide {
                    key,
                    from,
                    to: places[new],
                    started: true,
                });
            }
        }
    }

    /// The press ended at `position`: the dragged slot's key and new index
    /// when dropped on the bar; off the bar, every button flies home.
    pub(super) fn drag_release(&mut self, position: LogicalPoint) -> Option<(u64, usize)> {
        if !self.drag.lifted || self.drag.returning {
            self.drag = ButtonDrag::default();
            return None;
        }
        if !self.drops_on_bar(position) {
            self.fly_home();
            return None;
        }
        let drag = std::mem::take(&mut self.drag);
        let (key, _) = drag.pressed?;
        self.listed_index(&drag.order, key).map(|index| (key, index))
    }

    /// The drag ends with nothing moved, its buttons flying home. Returns
    /// whether one was under way.
    pub(super) fn drag_cancel(&mut self) -> bool {
        if !self.drag.lifted || self.drag.returning {
            return std::mem::take(&mut self.drag).lifted;
        }
        self.fly_home();
        true
    }

    /// Whether a button is being dragged: no preview comes up meanwhile.
    pub fn is_dragging(&self) -> bool {
        self.drag.lifted && !self.drag.returning
    }

    /// The slots in the order the bar shows them now: those that never move
    /// first, as they are, then the dragged order.
    pub(super) fn shown_order(&self, keys: Vec<u64>) -> Vec<u64> {
        if !self.drag.lifted {
            return keys;
        }
        let mut shown: Vec<u64> = keys
            .into_iter()
            .filter(|key| !self.drag.order.contains(key))
            .collect();
        shown.extend(&self.drag.order);
        shown
    }

    /// The slots a drag can move, in the order shown: the windows' buttons,
    /// never a hive's or Hexway's own, which keep their places first.
    /// The dock folds slots from anywhere in its row, so there a drag moves
    /// only those it shows.
    pub(super) fn reorderable_keys(&self) -> Vec<u64> {
        let folded = if self.spec.is_dock() { self.overflow_slots() } else { Vec::new() };
        self.listed_keys().filter(|key| !folded.contains(key)).collect()
    }

    /// Every slot a drag could move, folded or not, in the list's order.
    fn listed_keys(&self) -> impl Iterator<Item = u64> {
        self.window_list.shown().slots.iter().filter(|slot| reorderable(slot)).map(|slot| slot.key)
    }

    /// Where `key` goes in the whole list, folded slots counted, dropped where
    /// `order` shows it: just after the slot it follows there, else just before
    /// the one it leads.
    fn listed_index(&self, order: &[u64], key: u64) -> Option<usize> {
        let at = order.iter().position(|slot| *slot == key)?;
        let mut others = self.listed_keys().filter(|slot| *slot != key);
        Some(match (at.checked_sub(1), order.get(at + 1)) {
            (Some(before), _) => others.position(|slot| slot == order[before]).map_or(at, |index| index + 1),
            (None, Some(after)) => others.position(|slot| slot == *after).unwrap_or(at),
            (None, None) => at,
        })
    }

    /// Whether the base leaves `key`'s place empty: it rides or slides.
    pub(super) fn drag_hides(&self, key: u64) -> bool {
        self.drag.lifted
            && (self.drag.pressed.map(|(pressed, _)| pressed) == Some(key)
                || self.drag.slides.iter().any(|slide| slide.key == key))
    }

    /// The ridden button's rect: its place in the order, moved with the
    /// pointer.
    pub(super) fn ridden_rect(&self, elements: &[PlacedElement]) -> Option<LogicalRect> {
        let (key, _) = self.drag.pressed?;
        let origin = self
            .reorderable_keys()
            .iter()
            .position(|slot| *slot == key)?;
        let place = elements.get(origin)?.visual;
        let travel = self.drag.travel;
        Some(match self.spec.orientation() {
            Orientation::Horizontal => LogicalRect {
                left: place.left + travel,
                right: place.right + travel,
                ..place
            },
            Orientation::Vertical => LogicalRect {
                top: place.top + travel,
                bottom: place.bottom + travel,
                ..place
            },
        })
    }
}

/// Whether a drag can move `slot`: a hive's button and Hexway's own keep
/// their places at the head of the list.
fn reorderable(slot: &WindowSlot) -> bool {
    slot.hive.is_none() && !slot.own
}

pub(super) fn centre(rect: LogicalRect) -> LogicalPoint {
    LogicalPoint {
        x: (rect.left + rect.right) / 2.0,
        y: (rect.top + rect.bottom) / 2.0,
    }
}

/// Where a button whose centre is at `main` goes among the others, whose
/// centres are `others` in order: before the first it has not passed.
fn insertion_index(others: &[f32], main: f32) -> usize {
    others
        .iter()
        .position(|other| main < *other)
        .unwrap_or(others.len())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::insertion_index;

    #[test]
    fn a_button_goes_before_the_first_centre_it_has_not_passed() {
        let others = [22.0, 66.0, 110.0];
        assert_eq!(insertion_index(&others, 0.0), 0);
        assert_eq!(insertion_index(&others, 23.0), 1);
        assert_eq!(insertion_index(&others, 65.9), 1);
        assert_eq!(insertion_index(&others, 200.0), 3);
    }

    #[test]
    fn a_centre_level_with_another_goes_after_it() {
        assert_eq!(insertion_index(&[22.0, 66.0], 22.0), 1);
    }
}
