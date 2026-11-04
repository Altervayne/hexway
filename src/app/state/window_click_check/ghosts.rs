//! The windows the check gave up on: kept off the bars, so the pin's button
//! no longer holds a window nobody can see, until the window is gone or an
//! event about it, or the clock's tick, reads it as shown. Only a window the
//! check fired on is kept off; a window sized to nothing or fading in is
//! never judged by look alone.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use crate::app::windows::click_net::keeps_ghost;
use crate::app::windows::click_trace::NetLine;
use crate::platform::{ForeignWindow, WindowChange, trace_click, window_presence};

impl AppState {
    /// Keep `window` off the bars.
    pub(in crate::app::state) fn mark_ghost(&mut self, window: ForeignWindow) {
        if !self.windows.net.hides(window) {
            self.windows.net.ghosts.push(window);
            trace_click(|| NetLine::Ghost { bits: window.bits() }.to_string());
        }
    }

    /// Windows changed: a ghost an event names that is gone or shows now
    /// goes back on the bars.
    pub(in crate::app::state) fn ghosts_saw_marks(&mut self, marks: &[(isize, WindowChange)]) {
        self.release_ghosts(|ghost| marks.iter().any(|(bits, _)| *bits == ghost.bits()));
    }

    /// The clock's one-second tick: each ghost (rarely more than one, most
    /// often none) is read again, since one can move on screen, grow or
    /// raise its alpha with no event Hexway hears; and a fallback launch done
    /// starting is forgotten.
    pub(in crate::app::state) fn click_net_tick(&mut self) {
        let now = Instant::now();
        let starting = &self.windows.starting;
        self.windows.net.settle_fallback(|key| starting.is_pending(key, now));
        self.release_ghosts(|_| true);
    }

    /// Put back on the bars each ghost `reread` names that is gone or shows.
    fn release_ghosts(&mut self, reread: impl Fn(ForeignWindow) -> bool) {
        if self.windows.net.ghosts.is_empty() {
            return;
        }
        let (kept, freed): (Vec<ForeignWindow>, Vec<ForeignWindow>) =
            self.windows.net.ghosts.iter().copied().partition(|ghost| {
                let marked = reread(*ghost);
                keeps_ghost(marked, marked.then(|| window_presence(*ghost)).flatten())
            });
        if freed.is_empty() {
            return;
        }
        for ghost in &freed {
            trace_click(|| NetLine::Unghosted { bits: ghost.bits() }.to_string());
        }
        self.windows.net.ghosts = kept;
        self.refresh_window_lists();
    }
}
