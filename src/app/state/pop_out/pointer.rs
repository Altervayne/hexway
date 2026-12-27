//! The pointer on a popped-out bar. While the bar hides, only its outermost
//! rows hear the pointer: a rest that begins there with no button held shows
//! the bar after the edge's delay, longer in a caption corner, and ends once
//! the pointer leaves the band around those rows or presses; a press in the Start corner opens Start at once, a press
//! anywhere else only shows the bar. While it shows, leaving it starts its
//! linger and coming back stops it. A file dragged from another app onto the
//! hidden edge shows the bar after a short rest, so the drop can reach its
//! buttons; once the drag leaves, the bar lingers and hides.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::start_lifecycle::StartSource;
use super::rest::{REST_BAND, Rest};
use super::rules::{in_caption_corner, nearest_span};
use super::{HIDE_TIMER, REST_TIMER};
use crate::platform::{
    MouseButton, MouseEvent, PhysicalPoint, WindowHandle, buttons_since_look, cursor_position, mouse_button_held,
};
use crate::render::LogicalPoint;

/// How long a file dragged onto the hidden edge rests before the bar shows.
const DRAG_REST: Duration = Duration::from_millis(600);

impl AppState {
    /// A pointer event on the bar `window`, if it pops out. Returns whether
    /// the event is taken here, and goes no further.
    pub(in crate::app::state) fn on_pop_mouse(
        &mut self,
        window: WindowHandle,
        event: MouseEvent,
    ) -> bool {
        let Some(index) = self.bars.iter().position(|bar| bar.handle == window) else {
            return false;
        };
        let Some(pop) = self.bars[index].pop.as_ref() else {
            return false;
        };
        if pop.layered {
            return self.on_layered_pop_mouse(index, window, event);
        }
        if pop.shown {
            self.on_shown_pop_mouse(index, window, event);
            return false;
        }
        if pop.dock.is_some() {
            return self.on_hidden_dock_mouse(index, event);
        }
        match event {
            MouseEvent::Moved { position } => {
                let local = self.bars[index].surface.to_bar_local(position);
                self.rest_on_rows(index, local);
            }
            MouseEvent::Pressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let local = self.bars[index].surface.to_bar_local(position);
                let along = if self.bars[index].spec.edge.is_horizontal() {
                    local.x
                } else {
                    local.y
                };
                let on_start = self.bars[index]
                    .bar
                    .start_span()
                    .is_some_and(|(start, end)| along >= start && along < end);
                self.show_popped(index);
                if on_start {
                    let anchor = self.bars[index].bar.start_button_anchor();
                    if let Some(anchor) = anchor {
                        self.open_start(StartSource::Bar { window, anchor });
                    }
                }
            }
            MouseEvent::CaptureLost => self.end_rest(index),
            // The looks tell whether the pointer that left the rows rests on.
            _ => {}
        }
        true
    }

    /// A pointer event on a popped-out bar that shows: leaving it starts its
    /// linger, and coming back stops it.
    pub(super) fn on_shown_pop_mouse(&mut self, index: usize, window: WindowHandle, event: MouseEvent) {
        let Some(pop) = self.bars[index].pop.as_mut() else {
            return;
        };
        match event {
            MouseEvent::Exited => {
                pop.staying = false;
                self.end_pop_out_line(index);
                if !self.pop_held(index) {
                    self.arm_pop_hide(index);
                }
            }
            MouseEvent::Moved { .. } | MouseEvent::Pressed { .. } if pop.hide_armed => {
                pop.hide_armed = false;
                window.stop_timer(HIDE_TIMER);
            }
            _ => {}
        }
    }

    /// The pointer stopped resting on the edge.
    pub(super) fn end_rest(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(REST_TIMER);
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.rest = None;
        }
        self.dock_rest_ended(index);
    }

    /// The pointer moved over the bar at `index`, which is away, `at` in its
    /// DIPs: its rest runs on, or begins on the rows, which a bar still sliding
    /// out reaches past. A held button ends it.
    pub(super) fn rest_on_rows(&mut self, index: usize, at: LogicalPoint) {
        if mouse_button_held() {
            return self.end_rest(index);
        }
        if self.pointer_by_rows(index, 0.0).is_none() {
            return;
        }
        let (now, corner) = (Instant::now(), self.in_corner(index, at));
        let edge = self.bars[index].spec.edge;
        let Some(pop) = self.bars[index].pop.as_mut().filter(|pop| pop.rest.is_none()) else {
            return;
        };
        let mut rest = Rest::new(now, at, Duration::from_millis(u64::from(pop.settings.reveal_delay_on(edge))));
        if corner {
            rest.enters_corner(now);
        }
        // A click elsewhere before now is no press on the edge.
        buttons_since_look();
        self.watch_rest(index, rest, rest.next_look(now));
    }

    fn in_corner(&self, index: usize, at: LogicalPoint) -> bool {
        in_caption_corner(self.bars[index].spec.edge, at, self.bars[index].bar.length())
    }

    /// Look at `rest` on the edge of the bar at `index` again after `look`.
    fn watch_rest(&mut self, index: usize, rest: Rest, look: Duration) {
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.rest = Some(rest);
        }
        if self.bars[index].handle.start_interval_timer(REST_TIMER, look).is_err() {
            self.show_rested(index, rest);
        }
    }

    /// `rest` on the edge of the bar at `index` lasted long enough.
    fn show_rested(&mut self, index: usize, rest: Rest) {
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.rest = None;
        }
        let island = self.island_resting(index, rest.at());
        self.show_popped_at(index, island);
        self.popped_meets_pointer(index);
    }

    /// The look at a rest on the edge is due: the bar shows once it lasted long
    /// enough, unless the pointer left the band, a button went down meanwhile
    /// or the file was dropped.
    pub(super) fn on_rest_due(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(REST_TIMER);
        let Some((mut rest, over)) = self.bars[index].pop.as_ref().and_then(|pop| Some((pop.rest?, pop.dragged_over))) else {
            return;
        };
        let near = self.pointer_by_rows(index, REST_BAND).map(|point| self.on_bar_at(index, point));
        let Some(at) = near.filter(|_| !rest.ends_with(buttons_since_look(), over)) else {
            return self.end_rest(index);
        };
        let now = Instant::now();
        if !rest.is_of_file() && self.in_corner(index, at) {
            rest.enters_corner(now);
        }
        match rest.look(now, at) {
            Some(look) => self.watch_rest(index, rest, look),
            None => self.show_rested(index, rest),
        }
    }

    /// The bar at `index` was called up by a pointer at the edge: the icon
    /// under it answers at once, and its leaving is heard though no move over
    /// the bar came before. With the pointer off it already the bar lingers and
    /// goes; where a dock could not come, its line falls back.
    pub(super) fn popped_meets_pointer(&mut self, index: usize) {
        let window = self.bars[index].handle;
        let Some((shown, dock)) = self.bars[index].pop.as_ref().map(|pop| (pop.shown, pop.dock.is_some())) else {
            return;
        };
        if !shown {
            self.dock_rest_ended(index);
            return window.invalidate_all();
        }
        if !self.pointer_on_bar(index) {
            if dock {
                self.resettle_dock(index);
            } else if !self.pop_held(index) {
                self.arm_pop_hide(index);
            }
            return;
        }
        window.hear_leave();
        if let Some(point) = cursor_position() {
            let origin = window.client_origin();
            let position = PhysicalPoint { x: point.x - origin.x, y: point.y - origin.y };
            self.on_bar_mouse_input(window, MouseEvent::Moved { position });
        }
    }

    /// A file dragged from another app is over the bar `over`, or over none:
    /// a hidden popped-out bar under it shows after a short rest, which goes on
    /// in the band as a pointer's does, and a shown one it left lingers and
    /// hides.
    pub(in crate::app::state) fn follow_drag_on_pop(&mut self, over: Option<WindowHandle>) {
        for index in 0..self.bars.len() {
            let handle = self.bars[index].handle;
            let Some(pop) = self.bars[index].pop.as_mut() else {
                continue;
            };
            let here = over == Some(handle);
            if std::mem::replace(&mut pop.dragged_over, here) == here {
                continue;
            }
            let shown = pop.shown;
            if !here {
                if shown && !self.pop_held(index) {
                    self.arm_pop_hide(index);
                }
            } else if !shown && !pop.rest.as_ref().is_some_and(Rest::is_of_file) {
                let at = cursor_position().map_or(LogicalPoint { x: 0.0, y: 0.0 }, |point| self.on_bar_at(index, point));
                let now = Instant::now();
                let rest = Rest::of_file(now, at, DRAG_REST);
                self.dock_rest_began(index, DRAG_REST);
                self.watch_rest(index, rest, rest.next_look(now));
            }
        }
    }

    /// Start opens from the bar `window`: a hidden popped-out bar shows
    /// first, and Start holds it out.
    pub(in crate::app::state) fn show_bar_for_start(&mut self, window: WindowHandle) {
        if let Some(index) = self.bars.iter().position(|bar| bar.handle == window) {
            let island = self.bars[index].bar.start_island();
            self.show_popped_at(index, island);
        }
    }

    /// Show the bar at `index`: with its islands one by one, the island
    /// `island`, or every island for `None`.
    pub(super) fn show_popped_at(&mut self, index: usize, island: Option<usize>) {
        if self.bars[index].pop.as_ref().is_some_and(|pop| pop.layered) {
            self.show_islands(index, island);
        } else {
            self.show_popped(index);
        }
    }

    /// The hidden island of the bar at `index` that a rest `at` a point near
    /// its rows is for: the nearest one, between two of them.
    fn island_resting(&self, index: usize, at: LogicalPoint) -> Option<usize> {
        let instance = &self.bars[index];
        let along = if instance.spec.edge.is_horizontal() { at.x } else { at.y };
        let spans = instance.bar.island_spans();
        let hiding = self.hiding_islands(index).into_iter();
        nearest_span(hiding.filter_map(|island| Some((island, *spans.get(island)?))), along)
    }
}
