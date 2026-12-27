//! A dock that hides: a popped-out bar that also knows its place. It stays out
//! while no window covers that place, or always hides, as `[dock] room` says;
//! it claims no slot of its edge and reserves nothing, so no window moves with
//! it. Away, it answers a rest of the pointer under its own length alone, shows
//! it on a line that grows, and takes no press there from the app beneath.

// Submodules.
#[cfg(test)]
mod band_tests;
mod covers;
mod edge;
#[cfg(test)]
mod edge_tests;
mod edge_watch;
mod line_motion;
mod notch;
mod place;
mod pointer;
mod spread;
mod stand;
#[cfg(test)]
mod tests;
mod turn;
#[cfg(test)]
mod turn_tests;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::{HIDE_TIMER, PopOut};
use crate::config::DockRoom;
use crate::platform::{PlacedWatch, ScreenRectangle, TimerId, mouse_button_held};
use covers::{Counted, Stillness};
use edge_watch::EdgeWatch;
use line_motion::LineMotion;
use stand::{Around, Cause, Move, next_move};
pub(in crate::app::state) use turn::Turning;

/// The line's next frame, the next look at the pointer, and the end of the
/// first line's words: one-shot timers on the dock's window.
const FRAME_TIMER: TimerId = TimerId(80);
const LOOK_TIMER: TimerId = TimerId(81);
const WORDS_TIMER: TimerId = TimerId(83);
/// The wait for windows that move by themselves, on the host window.
const STILL_TIMER: TimerId = TimerId(82);

/// How often a press beside the dock is looked for while it lingers: no event
/// tells of one, and the linger is short.
const PRESS_LOOK: Duration = Duration::from_millis(50);
/// How long a hidden dock's first line stays when nobody follows it.
const WORDS_STAY: Duration = Duration::from_secs(8);

/// What a dock that hides keeps, besides what every popped-out bar does.
pub(super) struct DockHiding {
    room: DockRoom,
    /// Whether its place is taken, as last decided.
    covered: bool,
    /// The place that was decided on, in screen pixels.
    weighed: Option<ScreenRectangle>,
    edge: EdgeWatch,
    /// Whether it is on its way out: what is seen of it stays its own until it
    /// is gone.
    leaving: bool,
    line: LineMotion,
}

impl DockHiding {
    pub(super) fn new(room: DockRoom) -> DockHiding {
        let covered = room == DockRoom::AlwaysHides;
        DockHiding { room, covered, weighed: None, edge: EdgeWatch::default(), leaving: false, line: LineMotion::default() }
    }

    /// Whether nothing takes the dock's place, which holds it out.
    pub(super) fn is_free(&self) -> bool {
        !self.covered
    }
}

/// What follows other programs' windows for the docks.
#[derive(Default)]
pub(in crate::app::state) struct DockWatch {
    /// The hooks that hear windows change place, while a dock or the notch
    /// follows them.
    placed: Option<PlacedWatch>,
    /// The windows being dragged when the hooks were last set for the notch
    /// alone.
    dragged: Vec<isize>,
    stillness: Stillness,
    counted: Counted,
    /// The window in front as last seen.
    front: isize,
}

impl PopOut {
    /// Whether this dock is out now; `None` for a bar that is no hiding dock.
    pub(in crate::app::state) fn dock_is_out(&self) -> Option<bool> {
        self.dock.as_ref().map(|_| self.shown && !self.aside)
    }

    fn hiding(&mut self) -> Option<&mut DockHiding> {
        self.dock.as_mut()
    }
}

impl AppState {
    /// Bring the dock at `index`, now or still hiding, in line with its way of
    /// making room: `first` for one that just began.
    pub(super) fn follow_dock_room(&mut self, index: usize, first: bool) {
        let room = self.settings.effective.dock.room;
        let seen = self.pop_out_seen(index);
        let Some(hiding) = self.bars[index].pop.as_mut().and_then(PopOut::hiding) else {
            return;
        };
        // One that just began was made with the way in use.
        let changed = std::mem::replace(&mut hiding.room, room) != room;
        if room == DockRoom::AlwaysHides {
            hiding.covered = true;
        } else if first || changed {
            let covered = self.reads_covered(index);
            if let Some(hiding) = self.bars[index].pop.as_mut().and_then(PopOut::hiding) {
                hiding.covered = covered.unwrap_or(false);
            }
        }
        let taken = self.bars[index].pop.as_ref().and_then(|pop| pop.dock.as_ref()).is_some_and(|hiding| hiding.covered);
        if first {
            if let Some(pop) = self.bars[index].pop.as_mut() {
                // One that always hides starts out shown the very first time.
                pop.staying = room == DockRoom::AlwaysHides;
            }
            if taken && (seen || room == DockRoom::MovesAside) {
                self.rest_hidden(index);
            }
        } else {
            self.settle_dock(index, if changed { Cause::Sent } else { Cause::Settled });
        }
        self.apply_pop_region(index);
        self.show_edge_line(index);
        if first && room == DockRoom::AlwaysHides {
            self.offer_pop_out_line(index);
        } else if first && taken {
            self.say_dock_line(index);
        }
    }

    /// What is true around the dock at `index`; `None` for a bar that is no
    /// hiding dock.
    fn around_dock(&self, index: usize) -> Option<(bool, Around)> {
        let pop = self.bars[index].pop.as_ref()?;
        let covered = pop.dock.as_ref()?.covered;
        let (held, pointer_on) = (covered && self.pop_held(index), covered && pop.shown && self.pointer_on_bar(index));
        Some((pop.shown, Around { covered, held, pointer_on, aside: pop.aside }))
    }

    /// Move the dock at `index` as what is around it asks; nothing on a bar
    /// that is no hiding dock.
    fn settle_dock(&mut self, index: usize, cause: Cause) {
        let Some((out, around)) = self.around_dock(index) else {
            return;
        };
        match next_move(out, around, cause) {
            Move::Stay => {}
            Move::Show => {
                self.drop_dock_words(index);
                self.show_popped(index);
            }
            Move::Leave => {
                self.send_dock_away(index);
                self.say_dock_line(index);
            }
            Move::Linger => self.arm_pop_hide(index),
        }
    }

    /// The dock at `index`, if it is one, looks around again: something that
    /// held it went, or a film over it ended.
    pub(super) fn resettle_dock(&mut self, index: usize) {
        self.settle_dock(index, Cause::Settled);
    }

    fn send_dock_away(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(HIDE_TIMER);
        self.bars[index].handle.stop_timer(LOOK_TIMER);
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.staying = false;
            pop.hide_armed = false;
        }
        self.hide_popped(index);
    }

    /// The dock at `index` began to linger: a press beside it in the meantime
    /// sends it away at once.
    pub(super) fn dock_lingers(&self, index: usize) {
        let instance = &self.bars[index];
        if instance.pop.as_ref().is_some_and(|pop| pop.dock.is_some()) {
            let _ = instance.handle.start_interval_timer(LOOK_TIMER, PRESS_LOOK);
        }
    }

    /// Another program's window came forward: a dock lingering over it goes.
    pub(super) fn send_lingering_docks(&mut self) {
        for index in 0..self.bars.len() {
            if self.bars[index].pop.as_ref().is_some_and(|pop| pop.dock.is_some() && pop.shown && pop.hide_armed) {
                self.settle_dock(index, Cause::Sent);
            }
        }
    }

    /// The look at the pointer is due on the dock at `index`.
    fn on_dock_look(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(LOOK_TIMER);
        if self.look_at_edge(index) {
            return;
        }
        if self.bars[index].pop.as_ref().is_some_and(|pop| pop.shown && pop.hide_armed) {
            if mouse_button_held() {
                self.settle_dock(index, Cause::Sent);
            } else {
                self.dock_lingers(index);
            }
        }
    }

    /// The first time a dock leaves for a window on its screen, say how to
    /// bring it back, for a while.
    fn say_dock_line(&mut self, index: usize) {
        let away = self.bars[index].pop.as_ref().is_some_and(|pop| !pop.shown && !pop.aside);
        if away && !self.pop_out_seen(index) {
            self.offer_pop_out_line(index);
            let _ = self.bars[index].handle.start_interval_timer(WORDS_TIMER, WORDS_STAY);
        }
    }

    /// The dock is back by itself: its words go, to be said another time.
    fn drop_dock_words(&mut self, index: usize) {
        let handle = self.bars[index].handle;
        handle.stop_timer(WORDS_TIMER);
        if self.screens.pop_out_line.as_ref().is_some_and(|line| line.bar == handle) {
            self.screens.pop_out_line = None;
        }
    }

    /// A timer of a dock that hides fired on the bar at `index`. Returns
    /// whether it was one.
    pub(super) fn on_dock_timer(&mut self, index: usize, timer: TimerId) -> bool {
        let handle = self.bars[index].handle;
        match timer {
            FRAME_TIMER => {
                handle.stop_timer(FRAME_TIMER);
                self.show_edge_line(index);
            }
            LOOK_TIMER => self.on_dock_look(index),
            WORDS_TIMER => {
                handle.stop_timer(WORDS_TIMER);
                self.end_pop_out_line(index);
            }
            _ => return false,
        }
        true
    }

    /// Run `act` on the line of the dock at `index`, at the present moment, and
    /// draw it.
    fn move_dock_line(&mut self, index: usize, act: impl FnOnce(&mut LineMotion, Instant)) {
        if let Some(hiding) = self.bars[index].pop.as_mut().and_then(PopOut::hiding) {
            act(&mut hiding.line, Instant::now());
            self.show_edge_line(index);
        }
    }

    /// The pointer began to rest under the dock at `index`, for `whole`.
    pub(super) fn dock_rest_began(&mut self, index: usize, whole: Duration) {
        self.move_dock_line(index, |line, now| line.rests(now, whole));
    }

    /// The pointer stopped resting there.
    pub(super) fn dock_rest_ended(&mut self, index: usize) {
        self.move_dock_line(index, LineMotion::lets_go);
    }

    /// The dock at `index` slides, in or out.
    pub(super) fn dock_slides(&mut self, index: usize) {
        if let Some(pop) = self.bars[index].pop.as_mut() {
            let leaving = !pop.shown;
            if let Some(hiding) = pop.hiding() {
                hiding.leaving = leaving;
                hiding.edge = EdgeWatch::default();
            }
        }
        self.move_dock_line(index, LineMotion::slides);
    }

    /// The dock at `index` is gone. A pointer that waits at the edge already
    /// says nothing by itself.
    pub(super) fn dock_slid(&mut self, index: usize) {
        if let Some(hiding) = self.bars[index].pop.as_mut().and_then(PopOut::hiding) {
            hiding.leaving = false;
            self.meet_edge(index);
        }
    }

    /// The linger of the dock at `index` ended: it goes, unless something
    /// holds it or the pointer came back.
    pub(super) fn dock_linger_ended(&mut self, index: usize) {
        self.settle_dock(index, Cause::Sent);
    }

    /// An app of the dock at `index` newly calls.
    pub(super) fn dock_called(&mut self, index: usize) {
        self.move_dock_line(index, LineMotion::calls);
    }
}
