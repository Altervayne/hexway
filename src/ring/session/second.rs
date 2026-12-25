//! Opening a second ring and leaving it: where it stands, which way it faces,
//! and the pointer going to the centre of the ring now in use.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::geometry::{Point, slot_angle};
use super::super::place::place;
use super::{Answer, Second, Session};

impl Session {
    /// Where the second ring of `parent` stands with no pointer to centre on:
    /// straight above the first ring, clear of its hub, or on another side
    /// where the screen ends too soon for that. With no room on any side, the
    /// one that keeps the two centres furthest apart.
    pub(super) fn beside_first(&self, parent: usize) -> Point {
        let count = self.leaves(parent).len() + 1;
        let distance = |angle| self.form.clear_distance(parent, count, angle) * self.units();
        let sides = [0.0, 180.0, 90.0, 270.0].map(|angle| self.first + Point::polar(angle, distance(angle)));
        let lands = |side: Point| self.land(parent, side).0;
        let apart = |side: Point| lands(side).distance_to(self.first);
        let fits = sides.into_iter().find(|&side| lands(side).distance_to(side) < 1.0);
        fits.unwrap_or_else(|| sides.into_iter().reduce(|best, side| if apart(side) > apart(best) { side } else { best }).unwrap_or(self.first))
    }

    /// Where the second ring of `parent` asked for at `at` is centred, and the
    /// angle of its first cell.
    fn land(&self, parent: usize, at: Point) -> (Point, f64) {
        let count = self.leaves(parent).len() + 1;
        let extent = |from| self.form.layout(Some(parent), count, from).extent();
        // Back faces the first ring, and its direction depends on where this
        // ring lands: land it, turn it, then keep the turned ring on screen.
        let away = if at == self.first {
            slot_angle(parent, self.slots.len(), self.first_from + 180.0)
        } else {
            at.angle_to(self.first)
        };
        let landed = place(extent(away), at, self.screen, self.size);
        let from = if landed == self.first { away } else { landed.angle_to(self.first) };
        (place(extent(from), landed, self.screen, self.size), from)
    }

    /// Open the second ring of `parent` at `at`; `pushed` is when, if a push
    /// asked for it.
    pub(super) fn open_second(&mut self, parent: usize, at: Point, pushed: Option<Duration>) -> Answer {
        let (centre, from) = self.land(parent, at);
        self.second = Some(Second { centre, from, parent, pushed });
        self.arrive()
    }

    pub(super) fn back(&mut self) -> Answer {
        self.second = None;
        self.arrive()
    }

    /// Settle on the ring now in use, the pointer going to its centre.
    fn arrive(&mut self) -> Answer {
        let shift = self.centre() - (self.pointer + self.offset);
        self.pointer = self.pointer + shift;
        self.aim = None;
        self.focus = None;
        Answer::Moved(shift)
    }
}
