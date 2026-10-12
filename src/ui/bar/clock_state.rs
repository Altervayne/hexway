//! What a bar's clock shares with the application besides the time: the
//! event its date line names in the ten minutes before it starts, the world
//! clocks' readings, and whether its calendar is open. Each setter reports
//! whether what the bar shows changed, so the caller repaints only then; a
//! new number of world clocks lays the bar out again.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use crate::ui::widgets::WorldReading;

/// The clock's shared state.
#[derive(Default)]
pub(super) struct ClockState {
    pub(super) next_event: Rc<RefCell<Option<String>>>,
    pub(super) world: Rc<RefCell<Vec<WorldReading>>>,
    pub(super) calendar_open: bool,
}

impl ClockState {
    /// How many world clocks show.
    pub(super) fn world_count(&self) -> u8 {
        u8::try_from(self.world.borrow().len()).unwrap_or(u8::MAX)
    }
}

impl Bar {
    /// The event the date line names, `None` for the date.
    pub fn set_next_event(&self, event: Option<String>) -> bool {
        let changed = *self.clock_state.next_event.borrow() != event;
        self.clock_state.next_event.replace(event);
        changed
    }

    /// The world clocks' readings, in order.
    pub fn set_world_clocks(&mut self, readings: Vec<WorldReading>) -> bool {
        if *self.clock_state.world.borrow() == readings {
            return false;
        }
        let recount = self.clock_state.world.borrow().len() != readings.len();
        self.clock_state.world.replace(readings);
        if recount {
            let spec = self.spec;
            self.rebuild_zones(&spec);
            self.layout = BarLayout::default();
        }
        true
    }

    /// Mark whether the calendar opened from this bar's clock is on screen.
    pub fn set_calendar_open(&mut self, open: bool) -> bool {
        let changed = self.clock_state.calendar_open != open;
        self.clock_state.calendar_open = open;
        changed
    }

    pub(super) fn calendar_open(&self) -> bool {
        self.clock_state.calendar_open
    }
}
