//! What the pointer and the keys land on in the calendar panel: the header's
//! date, the title, the arrows, a day or a month, an agenda row, the link;
//! and the order Tab walks them in.

// -- Crate Imports --
use super::geometry::{Geometry, ROW, day_plate};
use super::{AgendaFeed, CalendarPanel, Target, View};
use crate::render::LogicalPoint;

impl CalendarPanel {
    /// The targets Tab walks, in order.
    pub(super) fn focus_order(&self) -> Vec<Target> {
        let mut order = vec![Target::Today, Target::Title, Target::Previous, Target::Next];
        match self.view {
            View::Month => order.push(self.selected_target()),
            View::Year(_) => order.push(Target::Month(self.shown.1)),
        }
        order.extend((0..self.day_rows.events.len()).map(Target::Event));
        if self.link_shown() {
            order.push(Target::Link);
        }
        order
    }

    pub(super) fn next_focus(&self, back: bool) -> Target {
        let order = self.focus_order();
        let at = order.iter().position(|target| *target == self.focus).unwrap_or(0);
        let length = order.len();
        let next = if back { (at + length - 1) % length } else { (at + 1) % length };
        order[next]
    }

    /// Whether a link shows: "Add a calendar file..." with none set, or
    /// "Choose another..." when no file reads.
    pub(super) fn link_shown(&self) -> bool {
        match &self.feed.agenda {
            AgendaFeed::NoFile => true,
            AgendaFeed::Off => false,
            AgendaFeed::Files { .. } => self.choose_shown(),
        }
    }

    /// The target under `point`, in the panel's own DIPs.
    pub(super) fn target_at(&self, point: LogicalPoint) -> Option<Target> {
        let geometry = self.geometry();
        let header = geometry.header_line();
        let date = crate::render::LogicalRect {
            right: header.left + self.date_width,
            ..header
        };
        if date.contains(point) {
            return Some(Target::Today);
        }
        if geometry.title_button(self.title_width).contains(point) {
            return Some(Target::Title);
        }
        for (down, target) in [(false, Target::Previous), (true, Target::Next)] {
            if geometry.arrow(down).contains(point) {
                return Some(target);
            }
        }
        match self.view {
            View::Month => {
                if let Some(index) = (0..self.days.len()).find(|index| day_plate(geometry.cell(*index)).contains(point)) {
                    return Some(Target::Day(index));
                }
            }
            View::Year(_) => {
                if let Some(month) = (1..=12u8).find(|month| geometry.month_cell(*month).contains(point)) {
                    return Some(Target::Month(month));
                }
            }
        }
        self.agenda_target_at(&geometry, point)
    }

    fn agenda_target_at(&self, geometry: &Geometry, point: LogicalPoint) -> Option<Target> {
        let Some(agenda) = geometry.agenda else {
            return (self.link_shown() && geometry.foot.contains(point)).then_some(Target::Link);
        };
        if !agenda.viewport.contains(point) {
            return None;
        }
        if self.trouble().is_some() {
            let second = agenda.viewport.top + ROW;
            let on_link = self.choose_shown() && point.y >= second && point.y < second + ROW;
            return on_link.then_some(Target::Link);
        }
        let y = point.y - agenda.viewport.top + self.scroll;
        let (tops, _) = self.day_rows.tops(self.opened());
        tops.iter()
            .position(|(top, height)| y >= *top && y < top + height)
            .map(Target::Event)
    }
}
