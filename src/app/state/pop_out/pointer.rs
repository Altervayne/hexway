//! The pointer on a popped-out bar. While the bar hides, only its outermost
//! rows hear the pointer: a rest there (no button held, never sliding along
//! more than a few DIPs) shows the bar after the edge's delay, longer in a
//! caption corner; a press in the Start corner opens Start at once, a press
//! anywhere else only shows the bar. While it shows, leaving it starts its
//! linger and coming back stops it. A file dragged from another app onto the
//! hidden edge shows the bar after a short rest, so the drop can reach its
//! buttons; once the drag leaves, the bar lingers and hides.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::start_lifecycle::StartSource;
use super::rules::{CORNER_REST, in_caption_corner, rest_holds};
use super::{HIDE_TIMER, REST_TIMER};
use crate::platform::{MouseButton, MouseEvent, WindowHandle, mouse_button_held};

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
                if mouse_button_held() {
                    self.end_rest(index);
                    return true;
                }
                let edge = self.bars[index].spec.edge;
                let length = self.bars[index].bar.length();
                let pop = self.bars[index].pop.as_mut().expect("checked above");
                if pop.rest_from.is_some_and(|from| rest_holds(from, local)) {
                    return true;
                }
                pop.rest_from = Some(local);
                let rest = if in_caption_corner(edge, local, length) {
                    CORNER_REST
                } else {
                    Duration::from_millis(u64::from(pop.settings.reveal_delay_on(edge)))
                };
                if window.start_interval_timer(REST_TIMER, rest).is_err() {
                    self.show_popped(index);
                }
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
            MouseEvent::Exited | MouseEvent::CaptureLost => self.end_rest(index),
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
            pop.rest_from = None;
        }
        self.dock_rest_ended(index);
    }

    /// A rest on the edge lasted long enough: the bar shows, unless a button
    /// went down meanwhile.
    pub(super) fn on_rest_due(&mut self, index: usize) {
        self.bars[index].handle.stop_timer(REST_TIMER);
        let (resting, dragged) = self.bars[index]
            .pop
            .as_ref()
            .map_or((false, false), |pop| (pop.rest_from.is_some(), pop.dragged_over));
        if dragged || (resting && !mouse_button_held()) {
            let island = self.island_resting(index);
            self.show_popped_at(index, island);
            self.dock_meets_pointer(index);
        } else {
            self.end_rest(index);
        }
    }

    /// A file dragged from another app is over the bar `over`, or over none:
    /// a hidden popped-out bar under it shows after a short rest, and one it
    /// left lingers and hides.
    pub(in crate::app::state) fn follow_drag_on_pop(&mut self, over: Option<WindowHandle>) {
        self.restart_wandering_drag(over);
        for index in 0..self.bars.len() {
            let handle = self.bars[index].handle;
            let Some(pop) = self.bars[index].pop.as_mut() else {
                continue;
            };
            let here = over == Some(handle);
            if here && !pop.dragged_over {
                pop.dragged_over = true;
                if !pop.shown {
                    self.dock_rest_began(index, DRAG_REST);
                    if handle.start_interval_timer(REST_TIMER, DRAG_REST).is_err() {
                        self.show_popped(index);
                    }
                }
            } else if !here && pop.dragged_over {
                pop.dragged_over = false;
                pop.rest_from = None;
                let shown = pop.shown;
                handle.stop_timer(REST_TIMER);
                self.dock_rest_ended(index);
                if shown && !self.pop_held(index) {
                    self.arm_pop_hide(index);
                }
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

    /// The island the pointer rests on, on the bar at `index`.
    fn island_resting(&self, index: usize) -> Option<usize> {
        let instance = &self.bars[index];
        let from = instance.pop.as_ref()?.rest_from?;
        let along = if instance.spec.edge.is_horizontal() {
            from.x
        } else {
            from.y
        };
        instance.bar.island_at(along)
    }
}
