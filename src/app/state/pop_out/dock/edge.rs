//! What a dock that hides has on its edge: the parts of its window that take
//! the pointer, and the line it leaves.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::bar_instance::BarInstance;
use super::super::super::bar_reservation::{never_empty, rest_region};
use super::super::PopOut;
use super::super::overlay::EdgeOverlay;
use super::super::rules::{TRIGGER_ROWS, trigger_span};
use super::FRAME_TIMER;
use crate::config::HiddenLook;
use crate::platform::{PhysicalSize, ScreenRectangle};
use crate::render::DpiScale;
use crate::ui::{DOCK_CALL_HOP, DOCK_LINE_AWAY, DOCK_LINE_BAND, DockLine, MagnifyRest, draw_dock_line};

/// A frame of the line while it moves.
const FRAME: Duration = Duration::from_millis(15);
/// The rows that hear the pointer above a Windows taskbar, in DIPs: the pointer
/// does not stop there as it does at the screen's edge.
const ROWS_ON_TASKBAR: f32 = 4.0;

impl BarInstance {
    /// How many rows hear the pointer while this dock is away.
    fn dock_rows(&self) -> i32 {
        if self.band().bottom == self.monitor_bounds.bottom {
            return TRIGGER_ROWS;
        }
        DpiScale::from_dots_per_inch(self.surface.scale_and_size().0).logical_to_physical(ROWS_ON_TASKBAR)
    }

    /// Those rows, under the dock's own length, in its window's pixels.
    pub(in crate::app::state::pop_out) fn dock_rows_in_window(&self, (dpi, size): (u32, PhysicalSize)) -> Option<ScreenRectangle> {
        let (plate, scale) = (self.bar.dock_rest()?, DpiScale::from_dots_per_inch(dpi));
        let (size, along) = (
            (size.width as i32, size.height as i32),
            (scale.logical_to_physical(plate.left), scale.logical_to_physical(plate.right)),
        );
        Some(ScreenRectangle { top: size.1 - self.dock_rows(), ..trigger_span(self.spec.edge, size, along) })
    }

    /// The same on the desktop.
    pub(super) fn dock_edge_rows(&self) -> Option<ScreenRectangle> {
        let (rows, window) = (self.dock_rows_in_window(self.surface.scale_and_size())?, self.handle.screen_bounds());
        Some(ScreenRectangle {
            left: rows.left + window.left,
            top: rows.top + window.top,
            right: rows.right + window.left,
            bottom: rows.bottom + window.top,
        })
    }
}

/// What of `parts` lies above `row`.
pub(super) fn above_row(parts: Vec<ScreenRectangle>, row: i32) -> Vec<ScreenRectangle> {
    let cut = parts.into_iter().map(|part| ScreenRectangle { bottom: part.bottom.min(row), ..part });
    cut.filter(|part| part.bottom > part.top).collect()
}

impl AppState {
    /// Set what takes the pointer on the dock at `index`: what it draws while
    /// it shows, the last rows under its own length while it is away, and
    /// nothing under a film or while a pointer that came on those rows is watched.
    pub(in crate::app::state::pop_out) fn apply_dock_region(&mut self, index: usize) {
        let instance = &self.bars[index];
        let Some((pop, hiding)) = instance.pop.as_ref().and_then(|pop| Some((pop, pop.dock.as_ref()?))) else {
            return;
        };
        let frame = instance.surface.scale_and_size();
        let size = (frame.1.width as i32, frame.1.height as i32);
        let parts = if pop.aside {
            Vec::new()
        } else if pop.shown || hiding.leaving {
            let reach = instance.bar.drawn_reach(Instant::now()).unwrap_or_default();
            let drawn = rest_region(instance.spec.edge, Some(&reach), frame).unwrap_or_default();
            // While it leaves, the pointer at the edge is the app's and what is
            // still seen above it the dock's.
            if hiding.edge.is_out() { above_row(drawn, size.1 - instance.dock_rows()) } else { drawn }
        } else if hiding.edge.is_out() {
            Vec::new()
        } else {
            // An empty dock still draws the app that comes to it next.
            never_empty(instance.dock_rows_in_window(frame).into_iter().collect(), size)
        };
        if pop.region.as_ref() == Some(&parts) {
            return;
        }
        instance.handle.set_hit_region(&parts);
        let aside = pop.aside;
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.region = Some(parts);
            if aside && let Some(overlay) = pop.overlay.as_mut() {
                overlay.hide();
            }
        }
    }

    /// Draw the line of the dock at `index` as it is now, and again while it
    /// moves; nothing once the dock is out, nor over a film.
    pub(in crate::app::state::pop_out) fn show_dock_line(&mut self, index: usize) {
        let (now, motion) = (Instant::now(), self.motion_scale);
        let contrast = self.magnify_rest == Some(MagnifyRest::ContrastTheme);
        let instance = &mut self.bars[index];
        let (place, handle) = ((instance.band(), instance.dpi), instance.handle);
        let (plate, calls) = (instance.bar.dock_rest(), instance.bar.dock_calls());
        let Some(pop) = instance.pop.as_mut() else {
            return;
        };
        let Some(hiding) = pop.dock.as_ref() else {
            return;
        };
        let look = hiding.line.at(now, pop.shown, motion);
        if hiding.line.moves(now, motion) && !pop.aside {
            let _ = handle.start_interval_timer(FRAME_TIMER, FRAME);
        }
        let line = plate.filter(|_| pop.settings.hidden_look == HiddenLook::Line).map(|plate| {
            let length = DOCK_LINE_AWAY.min(plate.width());
            ((plate.left + plate.right) / 2.0, length + (plate.width() - length) * look.grown)
        });
        if pop.aside || look.call_opacity <= 0.0 || (line.is_none() && calls.is_empty()) {
            if let Some(overlay) = pop.overlay.as_mut() {
                overlay.hide();
            }
            return;
        }
        if pop.overlay.is_none() {
            match EdgeOverlay::new(&self.render_device, place.0, place.1) {
                Ok(overlay) => pop.overlay = Some(overlay),
                Err(error) => {
                    eprintln!("hexway: a hidden dock's line cannot show: {error}");
                    return;
                }
            }
        }
        let (opacity, call_opacity, hop) = (look.opacity, look.call_opacity, look.hop * DOCK_CALL_HOP);
        let line = DockLine { line, opacity, call_opacity, calls, hop, contrast, on_glass: self.settings.bar_glass.is_some() };
        // It stands on no bar, so it draws as the panels do.
        let (palette, edge) = (&self.settings.palette, instance.spec.edge);
        let drawn = pop.overlay.as_mut().map(|overlay| {
            overlay.show_drawn(&self.render_device, place, (edge, DOCK_LINE_BAND), |context| {
                draw_dock_line(context, palette, &line)
            })
        });
        if let Some(Err(error)) = drawn {
            self.note_render_failure("dock line draw failed", &error);
        }
    }

    /// The dock at `index` drew a frame: its window follows what it drew, its
    /// line the icons, and its place its length.
    pub(in crate::app::state) fn follow_dock_frame(&mut self, index: usize) {
        self.apply_dock_region(index);
        self.show_dock_line(index);
        self.weigh_drawn_dock(index);
    }

    /// The hidden dock at `index` has something new to draw. It draws it where
    /// nobody sees, since its line and its place follow its icons; under a film
    /// it waits.
    pub(in crate::app::state) fn draw_hidden_dock(&mut self, index: usize) {
        if self.bars[index].pop.as_ref().is_none_or(PopOut::draws_nothing) {
            return;
        }
        match self.draw_bar_in_colours(index) {
            Ok(()) => self.follow_dock_frame(index),
            Err(error) => self.note_render_failure("frame draw failed", &error),
        }
    }
}
