//! What a popped-out bar puts on its edge: the parts of its window that take
//! the pointer, and the line it leaves while it hides. A docked bar takes the
//! pointer across its band while it shows and on its outermost rows while it
//! hides. An islands bar takes it on each island that shows (reaching the
//! screen edge) and on the outermost rows under each island that hides; its
//! line runs under the hidden islands alone.

// -- Crate Imports --
use super::super::AppState;
use super::overlay::EdgeOverlay;
use super::rules::{islands_to_edge, trigger_row, trigger_span};
use crate::config::HiddenLook;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect};
use crate::ui::EdgeLine;

impl AppState {
    /// Set what takes the pointer on the bar at `index`: nothing while it is
    /// aside; on a docked bar its outermost rows while it hides and its whole
    /// band while it shows; on an islands bar each island that shows and the
    /// rows under each that hides.
    pub(in crate::app::state) fn apply_pop_region(&mut self, index: usize) {
        let instance = &self.bars[index];
        let Some(pop) = instance.pop.as_ref() else {
            return;
        };
        let bounds = instance.handle.screen_bounds();
        let size = (bounds.width(), bounds.height());
        let scale = DpiScale::from_dots_per_inch(instance.dpi);
        let edge = instance.spec.edge;
        let physical = |rect: LogicalRect| ScreenRectangle {
            left: scale.logical_to_physical(rect.left),
            top: scale.logical_to_physical(rect.top),
            right: scale.logical_to_physical(rect.right),
            bottom: scale.logical_to_physical(rect.bottom),
        };
        let parts: Vec<ScreenRectangle> = if pop.aside {
            Vec::new()
        } else {
            match instance.bar.island_rects() {
                None if pop.shown => Vec::new(),
                None => vec![trigger_row(edge, size)],
                Some(islands) => {
                    let hiding = self.hiding_islands(index);
                    let logical = (
                        scale.physical_to_logical(size.0),
                        scale.physical_to_logical(size.1),
                    );
                    let shown: Vec<LogicalRect> = islands
                        .iter()
                        .enumerate()
                        .filter(|(island, _)| !hiding.contains(island))
                        .map(|(_, rect)| *rect)
                        .collect();
                    let spans = instance.bar.island_spans();
                    let mut parts: Vec<ScreenRectangle> = islands_to_edge(edge, &shown, logical)
                        .into_iter()
                        .map(physical)
                        .collect();
                    parts.extend(hiding.iter().filter_map(|island| {
                        let (start, end) = *spans.get(*island)?;
                        let span = (
                            scale.logical_to_physical(start),
                            scale.logical_to_physical(end),
                        );
                        Some(trigger_span(edge, size, span))
                    }));
                    parts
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
        let place = (instance.handle.screen_bounds(), instance.dpi);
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
