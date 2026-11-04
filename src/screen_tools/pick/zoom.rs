//! The loupe's zoom and whether it shows. A loupe cell is 4, 8, 12 or 16 DIP
//! on a side, so at every scale in quarters it is a whole number of device
//! pixels; the wheel and the plus and minus keys step along that ladder and
//! stop at its ends. The `zoom` key Hexpick's file stores is a cell size in
//! DIPs and any value from 2 to 32 reads: it opens the loupe on the nearest
//! step, a tie going to the larger cell, and the file is never rewritten to
//! fit.

/// The cell sizes, in DIPs, narrowest first.
const STEPS: [u32; 4] = [4, 8, 12, 16];

/// A step of the zoom ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zoom {
    step: usize,
}

impl Zoom {
    /// The step nearest a stored cell size of `cell` DIPs, the larger one on
    /// a tie.
    pub fn nearest(cell: u32) -> Zoom {
        let distance = |step: &u32| (i64::from(*step) - i64::from(cell)).unsigned_abs();
        let step = (0..STEPS.len()).rev().min_by_key(|index| distance(&STEPS[*index])).unwrap_or(0);
        Zoom { step }
    }

    /// The cell's side, in DIPs.
    pub fn cell_dips(self) -> u32 {
        STEPS[self.step]
    }

    /// Whether lines separate the cells: only from 8 DIP up, where they leave
    /// room for the pixels.
    pub fn shows_grid(self) -> bool {
        self.cell_dips() >= 8
    }

    /// One step larger, or the same at the top.
    pub fn larger(self) -> Zoom {
        Zoom { step: (self.step + 1).min(STEPS.len() - 1) }
    }

    /// One step smaller, or the same at the bottom.
    pub fn smaller(self) -> Zoom {
        Zoom { step: self.step.saturating_sub(1) }
    }
}

/// The loupe of one session: whether it shows, and how far it zooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loupe {
    shown: bool,
    zoom: Zoom,
}

impl Loupe {
    pub fn new(shown: bool, zoom: Zoom) -> Loupe {
        Loupe { shown, zoom }
    }

    pub fn shown(self) -> bool {
        self.shown
    }

    pub fn zoom(self) -> Zoom {
        self.zoom
    }

    pub fn toggle(&mut self) {
        self.shown = !self.shown;
    }

    /// Step the zoom, larger for a wheel turned away from the person.
    /// Returns whether it changed.
    pub fn step(&mut self, larger: bool) -> bool {
        let stepped = if larger { self.zoom.larger() } else { self.zoom.smaller() };
        std::mem::replace(&mut self.zoom, stepped) != stepped
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Loupe, Zoom};

    #[test]
    fn a_stored_cell_opens_on_the_nearest_step_and_a_tie_goes_to_the_larger() {
        let cells = |stored: &[u32]| stored.iter().map(|cell| Zoom::nearest(*cell).cell_dips()).collect::<Vec<_>>();
        assert_eq!(cells(&[2, 3, 4, 5]), [4, 4, 4, 4]);
        assert_eq!(cells(&[6, 7, 8, 9, 10]), [8, 8, 8, 8, 12], "6 sits between 4 and 8, 10 between 8 and 12");
        assert_eq!(cells(&[11, 12, 13, 14]), [12, 12, 12, 16]);
        assert_eq!(cells(&[15, 16, 17, 32]), [16, 16, 16, 16]);
    }

    #[test]
    fn the_wheel_steps_along_the_ladder_and_stops_at_its_ends() {
        let mut loupe = Loupe::new(false, Zoom::nearest(8));
        assert!(!loupe.shown());
        loupe.toggle();
        assert!(loupe.shown());
        let mut seen = Vec::new();
        for _ in 0..4 {
            loupe.step(true);
            seen.push(loupe.zoom().cell_dips());
        }
        assert_eq!(seen, [12, 16, 16, 16]);
        assert!(!loupe.step(true), "the top step stays");
        for _ in 0..5 {
            loupe.step(false);
        }
        assert_eq!(loupe.zoom().cell_dips(), 4);
        assert!(!loupe.step(false));
        assert!(!loupe.zoom().shows_grid() && loupe.zoom().larger().shows_grid());
    }
}
