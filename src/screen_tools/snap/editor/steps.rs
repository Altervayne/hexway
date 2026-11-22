//! The numbers on step badges. A badge keeps no number of its own: it is the
//! count of step marks up to it in the document's order, so deleting one
//! renumbers the rest and an undo puts the numbers back with the marks.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::limits::MAX_STEPS;
use super::mark::{Mark, MarkId};

/// The number on the step badge `id`, from 1, or `None` when `id` is not a step.
pub fn number_of(marks: &[Arc<Mark>], id: MarkId) -> Option<u32> {
    marks.iter().filter(|mark| mark.is_step()).position(|mark| mark.id == id).map(|index| index as u32 + 1)
}

/// How many step badges the marks hold.
pub fn count(marks: &[Arc<Mark>]) -> usize {
    marks.iter().filter(|mark| mark.is_step()).count()
}

/// Whether one more badge fits.
pub fn has_room(marks: &[Arc<Mark>]) -> bool {
    count(marks) < MAX_STEPS
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{count, has_room, number_of};
    use crate::screen_tools::session::frame_set::Pixel;
    use crate::screen_tools::snap::editor::limits::MAX_STEPS;
    use crate::screen_tools::snap::editor::mark::{Mark, MarkId, MarkKind};
    use crate::screen_tools::snap::editor::still::{StillPoint, StillRect};

    const INK: Pixel = Pixel { red: 0, green: 0, blue: 0 };

    fn step(id: u32) -> Arc<Mark> {
        Arc::new(Mark::new(MarkId(id), MarkKind::Step { centre: StillPoint { x: 0.0, y: 0.0 } }, INK, 10.0))
    }

    fn boxed(id: u32) -> Arc<Mark> {
        let bounds = StillRect { left: 0.0, top: 0.0, right: 4.0, bottom: 4.0 };
        Arc::new(Mark::new(MarkId(id), MarkKind::Rectangle { bounds }, INK, 2.0))
    }

    #[test]
    fn numbers_follow_the_order_of_the_steps_alone() {
        let marks = vec![step(1), boxed(2), step(3), boxed(4), step(5)];
        assert_eq!([1, 3, 5].map(|id| number_of(&marks, MarkId(id))), [Some(1), Some(2), Some(3)]);
        assert_eq!(number_of(&marks, MarkId(2)), None);
        let without_first: Vec<Arc<Mark>> = marks.iter().skip(1).cloned().collect();
        assert_eq!(number_of(&without_first, MarkId(3)), Some(1), "deleting a step renumbers the ones after it");
    }

    #[test]
    fn the_hundredth_badge_has_no_room() {
        let mut marks: Vec<Arc<Mark>> = (0..MAX_STEPS as u32 - 1).map(step).collect();
        assert!(has_room(&marks));
        marks.push(step(500));
        assert_eq!(count(&marks), MAX_STEPS);
        assert!(!has_room(&marks));
    }
}
