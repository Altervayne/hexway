//! What a popped-out bar puts on its edge: the parts of its window that take
//! the pointer, and the line it leaves while it hides. A docked bar takes the
//! pointer across its band while it shows and on its outermost rows while it
//! hides. An islands bar takes it on each island that shows (reaching the
//! screen edge) and on the outermost rows under each island that hides; its
//! line runs under the hidden islands alone.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_reservation::never_empty;
use super::overlay::EdgeOverlay;
use super::rules::{near_rows, region_to_edge, trigger_row, trigger_span};
use crate::config::HiddenLook;
use crate::platform::{PhysicalPoint, ScreenRectangle, cursor_position};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::EdgeLine;

impl AppState {
    /// The outermost rows that hear the pointer on the bar at `index` while it,
    /// or an island of it, is away, in its window's pixels.
    fn hidden_rows(&self, index: usize) -> Vec<ScreenRectangle> {
        let instance = &self.bars[index];
        let frame = instance.surface.scale_and_size();
        if instance.pop.as_ref().is_some_and(|pop| pop.dock.is_some()) {
            return instance.dock_rows_in_window(frame).into_iter().collect();
        }
        let (edge, size) = (instance.spec.edge, (frame.1.width as i32, frame.1.height as i32));
        if instance.bar.island_rects().is_none() {
            return vec![trigger_row(edge, size)];
        }
        let (scale, spans) = (DpiScale::from_dots_per_inch(frame.0), instance.bar.island_spans());
        let hiding = self.hiding_islands(index).into_iter().filter_map(|island| spans.get(island).copied());
        hiding.map(|(start, end)| trigger_span(edge, size, (scale.logical_to_physical(start), scale.logical_to_physical(end)))).collect()
    }

    /// The pointer, while it is within `reach` DIPs of the rows of the bar at
    /// `index`, and that bar is away with no film over it. It is looked at
    /// wherever it is: past the rows no window of the bar is in its way.
    pub(super) fn pointer_by_rows(&self, index: usize, reach: f32) -> Option<PhysicalPoint> {
        let instance = &self.bars[index];
        instance.pop.as_ref().filter(|pop| !pop.aside && (!pop.shown || pop.layered))?;
        let (point, window) = (cursor_position()?, instance.handle.screen_bounds());
        let reach = DpiScale::from_dots_per_inch(instance.surface.scale_and_size().0).logical_to_physical(reach);
        let local = PhysicalPoint { x: point.x - window.left, y: point.y - window.top };
        near_rows(&self.hidden_rows(index), local, reach).then_some(point)
    }

    /// Set what takes the pointer on the bar at `index`: nothing while it is
    /// aside; on a docked bar its outermost rows while it hides and its whole
    /// band while it shows; on an islands bar each island that shows and the
    /// rows under each that hides.
    pub(in crate::app::state) fn apply_pop_region(&mut self, index: usize) {
        let instance = &self.bars[index];
        let Some(pop) = instance.pop.as_ref() else {
            return;
        };
        if pop.dock.is_some() {
            return self.apply_dock_region(index);
        }
        let (dpi, frame) = instance.surface.scale_and_size();
        let size = (frame.width as i32, frame.height as i32);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let edge = instance.spec.edge;
        let parts: Vec<ScreenRectangle> = if pop.aside {
            Vec::new()
        } else {
            match instance.bar.island_rects() {
                None if pop.shown => Vec::new(),
                None => self.hidden_rows(index),
                Some(islands) => {
                    let hiding = self.hiding_islands(index);
                    let shown: Vec<LogicalRect> = islands
                        .iter()
                        .enumerate()
                        .filter(|(island, _)| !hiding.contains(island))
                        .map(|(_, rect)| *rect)
                        .collect();
                    let mut parts = region_to_edge(edge, &shown, size, scale);
                    parts.extend(self.hidden_rows(index));
                    never_empty(parts, size)
                }
            }
        };
        let whole_band = !pop.aside && pop.shown && instance.bar.island_rects().is_none();
        if whole_band {
            instance.handle.clear_hit_region();
        } else {
            instance.handle.set_hit_region(&parts);
        }
        let aside = pop.aside;
        if let Some(pop) = self.bars[index].pop.as_mut() {
            pop.region = if whole_band { None } else { Some(parts) };
            if aside && let Some(overlay) = pop.overlay.as_mut() {
                overlay.hide();
            }
        }
    }

    /// Make every popped-out bar's edge line again, on a rebuilt render
    /// device: the old windows go, and each line shows again where it did.
    pub(in crate::app::state) fn remake_edge_lines(&mut self) {
        for index in 0..self.bars.len() {
            if let Some(pop) = self.bars[index].pop.as_mut() {
                pop.overlay = None;
            }
            self.show_edge_line(index);
        }
    }

    /// Draw the hidden bar's line on its edge: the rule and the corridor
    /// unless the bar leaves nothing, and a bead per app that calls for the
    /// person; on an islands bar, under the hidden islands alone.
    pub(in crate::app::state) fn show_edge_line(&mut self, index: usize) {
        let instance = &self.bars[index];
        let Some(pop) = instance.pop.as_ref() else {
            return;
        };
        if pop.dock.is_some() {
            return self.show_dock_line(index);
        }
        let spans = instance.bar.island_rects().map(|_| {
            let all = instance.bar.island_spans();
            self.hiding_islands(index)
                .into_iter()
                .filter_map(|island| all.get(island).copied())
                .collect::<Vec<(f32, f32)>>()
        });
        let hides = match &spans {
            Some(spans) => !spans.is_empty(),
            None => !pop.shown,
        };
        let within = |centre: f32| {
            spans.as_ref().is_none_or(|spans| {
                spans
                    .iter()
                    .any(|(start, end)| centre >= *start && centre < *end)
            })
        };
        let rule = pop.settings.hidden_look == HiddenLook::Line;
        let line = EdgeLine {
            edge: instance.spec.edge,
            rule,
            corridor: instance
                .bar
                .start_span()
                .filter(|_| pop.settings.corridor_on_line)
                .map(|(start, end)| (start + end) / 2.0)
                .filter(|centre| within(*centre)),
            beads: instance
                .bar
                .call_beads()
                .into_iter()
                .filter(|(centre, _)| within(*centre))
                .collect(),
            spans,
        };
        let place = (instance.band(), instance.dpi);
        let silent = !rule && line.beads.is_empty();
        if pop.aside || !hides || silent {
            if let Some(overlay) = self.bars[index]
                .pop
                .as_mut()
                .and_then(|pop| pop.overlay.as_mut())
            {
                overlay.hide();
            }
            return;
        }
        let palette = self.settings.instrument_palette;
        let device = &self.render_device;
        let pop = self.bars[index].pop.as_mut().expect("checked above");
        if pop.overlay.is_none() {
            match EdgeOverlay::new(device, place.0, place.1) {
                Ok(overlay) => pop.overlay = Some(overlay),
                Err(error) => {
                    eprintln!("hexway: a popped-out bar's line cannot show: {error}");
                    return;
                }
            }
        }
        if let Some(overlay) = pop.overlay.as_mut()
            && let Err(error) = overlay.show(device, &palette, place, &line)
        {
            self.note_render_failure("edge line draw failed", &error);
        }
    }
}
