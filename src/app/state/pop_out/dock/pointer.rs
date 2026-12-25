//! The pointer on a dock that is away or on its way out: the edge that steps
//! aside for it and the looks that follow it, the dock coming back under it,
//! and a file held at the edge.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::super::rules::rest_holds;
use super::edge_watch::{EdgeStep, EdgeWatch, Seen};
use super::{DockHiding, LOOK_TIMER, PopOut};
use crate::platform::{
    MouseEvent, PhysicalPoint, PointerKind, WindowHandle, buttons_since_look, cursor_position, input_is_touch,
};
use crate::render::LogicalPoint;

impl AppState {
    fn dock_hiding(&self, index: usize) -> Option<&DockHiding> {
        self.bars.get(index)?.pop.as_ref()?.dock.as_ref()
    }

    /// Run `act` on the edge of the dock at `index`; `None` for any other bar.
    fn on_edge(&mut self, index: usize, act: impl FnOnce(&mut EdgeWatch) -> EdgeStep) -> Option<EdgeStep> {
        self.bars[index].pop.as_mut().and_then(PopOut::hiding).map(|hiding| act(&mut hiding.edge))
    }

    /// `point` of the desktop in the DIPs of the bar at `index`.
    fn on_bar_at(&self, index: usize, point: PhysicalPoint) -> LogicalPoint {
        let origin = self.bars[index].handle.client_origin();
        self.bars[index].surface.to_bar_local(PhysicalPoint { x: point.x - origin.x, y: point.y - origin.y })
    }

    /// The pointer, while it is on the last rows under the dock at `index`,
    /// and that dock is away with no film over it.
    fn pointer_on_edge(&self, index: usize) -> Option<PhysicalPoint> {
        let instance = &self.bars[index];
        instance.pop.as_ref().filter(|pop| !pop.shown && !pop.aside)?;
        let (rows, point) = (instance.dock_edge_rows()?, cursor_position()?);
        let on = point.x >= rows.left && point.x < rows.right && point.y >= rows.top && point.y < rows.bottom;
        on.then_some(point)
    }

    /// A pointer event on the window of the dock at `index` while it is away or
    /// leaving. Returns whether the event is taken: one on a dock that comes
    /// back under it is the dock's own.
    pub(in crate::app::state::pop_out) fn on_hidden_dock_mouse(&mut self, index: usize, event: MouseEvent) -> bool {
        let position = match event {
            MouseEvent::Moved { position } | MouseEvent::Pressed { position, .. } | MouseEvent::Wheel { position, .. } => position,
            // The pointer leaves the edge that steps aside: the looks tell
            // where it goes. The release of a press dropped below ends here too.
            _ => return true,
        };
        let row = position.y + self.bars[index].handle.client_origin().y;
        let above = self.bars[index].dock_edge_rows().is_none_or(|rows| row < rows.top);
        if above && self.dock_hiding(index).is_some_and(|hiding| hiding.leaving) {
            self.show_popped(index);
            return self.bars[index].pop.as_ref().is_some_and(|pop| !pop.shown);
        }
        match event {
            // A finger has no rest: its tap brings the dock.
            MouseEvent::Pressed { kind: PointerKind::Touch, .. } => self.show_popped(index),
            // It came before the edge was out of its way and is dropped: what
            // it was meant for may no longer be under the pointer.
            MouseEvent::Pressed { .. } => {
                let step = self.on_edge(index, |edge| edge.pressed(Instant::now()));
                self.follow_edge_step(index, step);
            }
            _ if !input_is_touch() => self.meet_edge(index),
            _ => {}
        }
        true
    }

    /// The pointer is on the edge of the dock at `index`, if it is: the edge
    /// steps out of its way and its rest begins. Not under a file held there,
    /// which only an edge in its way hears of.
    pub(super) fn meet_edge(&mut self, index: usize) {
        let dragged = self.bars[index].pop.as_ref().is_some_and(|pop| pop.dragged_over);
        if dragged || self.dock_hiding(index).is_none_or(|hiding| hiding.edge.is_out()) {
            return;
        }
        let Some(point) = self.pointer_on_edge(index) else {
            return;
        };
        let instance = &self.bars[index];
        let Some(pop) = instance.pop.as_ref() else {
            return;
        };
        let whole = Duration::from_millis(u64::from(pop.settings.reveal_delay_on(instance.spec.edge)));
        // A click elsewhere before now is no press on the edge.
        let seen = Seen { at: Some(self.on_bar_at(index, point)), pressed: buttons_since_look().0 };
        let step = self.on_edge(index, |edge| edge.met(Instant::now(), seen, whole));
        self.follow_edge_step(index, step);
    }

    /// The look at the pointer is due on the edge of the dock at `index`.
    /// Returns whether the edge asked for it.
    pub(super) fn look_at_edge(&mut self, index: usize) -> bool {
        if self.dock_hiding(index).is_none_or(|hiding| !hiding.edge.is_out()) {
            return false;
        }
        let at = self.pointer_on_edge(index).map(|point| self.on_bar_at(index, point));
        let seen = Seen { at, pressed: buttons_since_look().1 };
        let step = self.on_edge(index, |edge| edge.look(Instant::now(), seen));
        self.follow_edge_step(index, step);
        true
    }

    fn follow_edge_step(&mut self, index: usize, step: Option<EdgeStep>) {
        // The edge steps aside, or back, before anything is drawn.
        self.apply_dock_region(index);
        let look = match step {
            None => return,
            Some(EdgeStep::Rest { whole, look }) => {
                self.dock_rest_began(index, whole);
                look
            }
            Some(EdgeStep::Look(look)) => look,
            Some(EdgeStep::Refuse(look)) => {
                self.dock_rest_ended(index);
                look
            }
            Some(EdgeStep::Show) => {
                self.show_popped(index);
                return self.dock_meets_pointer(index);
            }
            Some(EdgeStep::Back) => {
                self.dock_rest_ended(index);
                // An empty region loses the paints asked for while it holds.
                return self.bars[index].handle.invalidate_all();
            }
        };
        if self.bars[index].handle.start_interval_timer(LOOK_TIMER, look).is_err() {
            // Nobody would look again: the edge stands as before.
            if let Some(hiding) = self.bars[index].pop.as_mut().and_then(PopOut::hiding) {
                hiding.edge = EdgeWatch::default();
            }
            self.dock_rest_ended(index);
            self.apply_dock_region(index);
        }
    }

    /// The dock at `index` was called up by a pointer at the edge: the icon
    /// over it answers at once, and its leaving is heard though no move over
    /// the dock came before. With the pointer gone already the dock lingers and
    /// goes; where it could not come, its line falls back.
    pub(in crate::app::state::pop_out) fn dock_meets_pointer(&mut self, index: usize) {
        let window = self.bars[index].handle;
        let Some(shown) = self.bars[index].pop.as_ref().filter(|pop| pop.dock.is_some()).map(|pop| pop.shown) else {
            return;
        };
        if !shown {
            self.dock_rest_ended(index);
            return window.invalidate_all();
        }
        if !self.pointer_on_bar(index) {
            return self.resettle_dock(index);
        }
        window.hear_leave();
        if let Some(point) = cursor_position() {
            let origin = window.client_origin();
            let position = PhysicalPoint { x: point.x - origin.x, y: point.y - origin.y };
            self.on_bar_mouse_input(window, MouseEvent::Moved { position });
        }
    }

    /// A file held over the edge of a dock that is away, moved further than a
    /// rest may: its rest starts again.
    pub(in crate::app::state::pop_out) fn restart_wandering_drag(&mut self, over: Option<WindowHandle>) {
        let Some((index, point)) = self.bars.iter().position(|bar| over == Some(bar.handle)).zip(cursor_position()) else {
            return;
        };
        let local = self.on_bar_at(index, point);
        let Some(pop) = self.bars[index].pop.as_mut().filter(|pop| pop.dock.is_some() && !pop.shown) else {
            return;
        };
        if pop.dragged_over && pop.rest_from.is_some_and(|from| rest_holds(from, local)) {
            return;
        }
        pop.rest_from = Some(local);
        // It counts as come anew.
        pop.dragged_over = false;
    }
}
