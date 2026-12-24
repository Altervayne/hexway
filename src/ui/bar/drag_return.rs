//! A reorder drag that did not drop on the bar: whether a release lands on
//! it, and the flight home, every button that moved sliding back to its own
//! place until the application ends the flight.

// -- Crate Imports --
use super::Bar;
use super::button_drag::{ButtonDrag, DROP_REACH, Slide};
use crate::render::{LogicalPoint, LogicalRect};

impl Bar {
    /// Whether a release at `position` drops on the bar: on its band, or close
    /// to it.
    pub(super) fn drops_on_bar(&self, position: LogicalPoint) -> bool {
        let size = self.bar_size;
        position.x >= -DROP_REACH
            && position.y >= self.spec.overhang() - DROP_REACH
            && position.x <= size.width + DROP_REACH
            && position.y <= size.height + DROP_REACH
    }

    /// Every button that moved, the ridden one included, slides back to its
    /// place; the next pointer event lets them rest in the base.
    pub(super) fn fly_home(&mut self) {
        let elements = self.slot_elements();
        let places: Vec<LogicalRect> = elements.iter().map(|element| element.visual).collect();
        let original = self.reorderable_keys();
        let ridden = self.ridden_rect(&elements);
        let pressed = self.drag.pressed.map(|(key, _)| key);
        self.slide_to(&original, &places);
        if let (Some(key), Some(from)) = (pressed, ridden) {
            let home = original.iter().position(|slot| *slot == key);
            if let Some(to) = home.and_then(|index| places.get(index)) {
                self.drag.slides.retain(|slide| slide.key != key);
                self.drag.slides.push(Slide {
                    key,
                    from,
                    to: *to,
                    started: true,
                });
            }
        }
        self.drag.order = original;
        self.drag.pressed = None;
        self.drag.returning = true;
        self.drag.merge = None;
    }

    /// The flight home is over: the buttons rest in the base, and a change
    /// the drag held may land. Returns whether any were flying.
    pub fn end_flight(&mut self) -> bool {
        if !self.drag.returning {
            return false;
        }
        self.drag = ButtonDrag::default();
        self.follow_list_hold();
        true
    }
}
