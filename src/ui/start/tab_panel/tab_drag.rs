//! A tab moved along its strip in edit mode. The pointer's place among the
//! pills shown sets where it goes, before the first pill whose middle is
//! right of it, marked by a 2 x 20 accent bar in that gap; the release moves
//! it there as one edit, and a release where it started changes nothing.

// -- Crate Imports --
use crate::config::LayoutEdit;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::Start;

/// The insertion marker's size, and how far it sits from the pills.
const MARKER_WIDTH: f32 = 2.0;
const MARKER_HEIGHT: f32 = 20.0;
const MARKER_BEFORE: f32 = 5.0;
const MARKER_AFTER: f32 = 3.0;
const MARKER_TOP: f32 = 4.0;

/// A tab being moved along its strip: its panel's index on the page, its
/// own place, and where among the pills shown it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct TabDrag {
    pub(in crate::ui::start) panel: usize,
    pub(in crate::ui::start) from: usize,
    pub(in crate::ui::start) insert: usize,
}

/// Where among `pills` a pointer at `x` puts a tab: before the first whose
/// middle is right of it, or after them all.
fn insert_at(pills: &[(usize, LogicalRect)], x: f32) -> usize {
    pills
        .iter()
        .position(|(_, pill)| x < (pill.left + pill.right) / 2.0)
        .unwrap_or(pills.len())
}

/// The place tab `from` takes among all the tabs when it goes to `insert`
/// among `pills`, which hold the tabs shown by their places.
fn destination(pills: &[(usize, LogicalRect)], from: usize, insert: usize) -> Option<usize> {
    match pills.get(insert) {
        Some((before, _)) if *before > from => Some(before - 1),
        Some((before, _)) => Some(*before),
        None => {
            let last = pills.last()?.0;
            Some(if last >= from { last } else { last + 1 })
        }
    }
}

impl Start {
    /// Start moving tab `tab` of the panel at `panel`.
    pub(in crate::ui::start) fn begin_tab_drag(&mut self, panel: usize, tab: usize) {
        self.arrange.tab_drag = Some(TabDrag {
            panel,
            from: tab,
            insert: tab,
        });
        self.arrange.menu = None;
        self.hover = None;
        self.pressed = None;
    }

    /// The pointer moved to `point` while a tab moves; whether its marker did.
    pub(in crate::ui::start) fn tab_drag_moved(&mut self, point: LogicalPoint) -> bool {
        let Some(drag) = self.arrange.tab_drag else {
            return false;
        };
        let Some(strip) = self.strip_of(drag.panel) else {
            return false;
        };
        let insert = insert_at(&strip.pills, point.x);
        let moved = insert != drag.insert;
        self.arrange.tab_drag = Some(TabDrag { insert, ..drag });
        if moved {
            self.motion.page_changed_in_place();
        }
        moved
    }

    /// The release that ends a tab's move: the edit it makes, if any.
    pub(in crate::ui::start) fn tab_drag_released(&mut self) -> Option<LayoutEdit> {
        let drag = self.arrange.tab_drag.take()?;
        self.motion.page_changed_in_place();
        let strip = self.strip_of(drag.panel)?;
        let to = destination(&strip.pills, drag.from, drag.insert)?;
        let count = self.panel_at(drag.panel)?.tabs.len();
        if to == drag.from || to >= count {
            return None;
        }
        Some(LayoutEdit::MoveTab {
            tab: self.tab_address(drag.panel, drag.from)?,
            to,
        })
    }

    /// Where the marker of a tab moving in the panel at `index` shows.
    pub(in crate::ui::start) fn tab_insert_marker(&self, index: usize) -> Option<LogicalRect> {
        let drag = self.arrange.tab_drag.filter(|drag| drag.panel == index)?;
        let strip = self.strip_of(index)?;
        let top = strip.pills.first()?.1.top + MARKER_TOP;
        let left = match strip.pills.get(drag.insert) {
            Some((_, pill)) => pill.left - MARKER_BEFORE,
            None => strip.pills.last()?.1.right + MARKER_AFTER,
        };
        Some(LogicalRect {
            left,
            top,
            right: left + MARKER_WIDTH,
            bottom: top + MARKER_HEIGHT,
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{destination, insert_at};
    use crate::render::LogicalRect;

    fn pills(tabs: &[usize]) -> Vec<(usize, LogicalRect)> {
        tabs.iter()
            .enumerate()
            .map(|(place, tab)| {
                let left = place as f32 * 80.0;
                (*tab, LogicalRect { left, top: 0.0, right: left + 72.0, bottom: 28.0 })
            })
            .collect()
    }

    #[test]
    fn the_pointer_goes_before_the_first_pill_whose_middle_is_right_of_it() {
        let shown = pills(&[0, 1, 2]);
        assert_eq!(insert_at(&shown, 10.0), 0);
        assert_eq!(insert_at(&shown, 40.0), 1);
        assert_eq!(insert_at(&shown, 500.0), 3);
    }

    #[test]
    fn a_tab_lands_where_its_marker_shows_and_nowhere_when_it_is_its_own_gap() {
        let shown = pills(&[0, 1, 2]);
        assert_eq!(destination(&shown, 0, 3), Some(2), "to the end");
        assert_eq!(destination(&shown, 2, 0), Some(0), "to the front");
        assert_eq!(destination(&shown, 0, 2), Some(1), "past one");
        assert_eq!(destination(&shown, 1, 1), Some(1), "its own place");
        assert_eq!(destination(&shown, 1, 2), Some(1), "the gap after it");
        // A strip with tabs folded: the shown tab 3 sits after tab 0.
        let folded = pills(&[0, 3]);
        assert_eq!(destination(&folded, 3, 0), Some(0));
        assert_eq!(destination(&folded, 0, 2), Some(3));
    }
}
