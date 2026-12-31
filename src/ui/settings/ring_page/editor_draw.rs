//! Drawing the ring in the card, whole and as it opens. Where it is changed,
//! each slot answers, a free one with its cross, and a plus between two
//! items adds there; beside the list it only shows. What it drew is kept for
//! a drag to aim at.

// -- Crate Imports --
use super::RingPart;
use super::aim::{RingMap, RingOver};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape};
use crate::ring::{Cell, Layout, Point, slot_angle};
use crate::ui::glyphs::glyph_edit::{CLOSE, PLUS};
use crate::ui::settings::layout::rect;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::{RingFace, RingMarks, RingStage, RingView, draw_marked_ring, ring_back, ring_form, ring_icon_requests};

/// The ring's size beside the list, unless the box holds only a smaller one,
/// and the room kept round it.
const BESIDE_SIZE: f32 = 0.9;
const MARGIN: f32 = 6.0;
/// The plus between two items: its distance from the ring's centre in ring
/// units, and its side.
const GAP_RADIUS: f64 = 60.0;
const GAP_SIDE: f32 = 18.0;
const SHUT_SIDE: f32 = 20.0;
const SMALL_GLYPH: f32 = 8.0;

/// The ring a card shows: its faces as it opens, the way back before them in
/// a second ring, and how they are laid out.
struct Shown {
    faces: Vec<Option<RingFace>>,
    layout: Layout,
    /// How many cells come before the first slot's.
    offset: usize,
}

impl SettingsView {
    fn ring_cells(&self, narrow: bool) -> Shown {
        let ring = &self.model.ring;
        let mut faces: Vec<Option<RingFace>> =
            (0..ring.places()).map(|at| ring.line(at).map(|line| line.face.clone())).collect();
        // A second ring opens with its way back toward the first.
        let (offset, from) = match ring.inside() {
            Some((at, _)) => {
                faces.insert(0, Some(ring_back(self.catalog)));
                (1, slot_angle(at, ring.lines.len(), 0.0) + 180.0)
            }
            None => (0, 0.0),
        };
        let form = ring_form(self.model.settings.ring.shape, &faces, &[]);
        let form = if narrow { form.narrowed() } else { form };
        let layout = form.layout(None, faces.len(), from);
        Shown { faces, layout, offset }
    }

    /// The ring where it is changed, its hub in the middle of `bounds`.
    pub(super) fn draw_ring_editor(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        narrow: bool,
    ) -> Result<(), RenderError> {
        let shown = self.ring_cells(narrow);
        let reach = shown.layout.extent();
        let tall = (-reach.top).max(reach.bottom) as f32;
        let wide = (-reach.left).max(reach.right) as f32;
        // An empty ring is its hub and one slot over it, set by what it draws;
        // any other keeps its hub in the middle.
        let empty = self.model.ring.is_first_use();
        let (down, lift) = match empty {
            true => ((reach.bottom - reach.top) as f32 / 2.0, (reach.bottom + reach.top) as f32 / 2.0),
            false => (tall, 0.0),
        };
        let size = 1.0f32.min((bounds.height() / 2.0 - MARGIN) / down).min((bounds.width() / 2.0 - MARGIN) / wide);
        let centre = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 - lift * size };
        let stage = RingStage { centre, size, screen: LogicalSize { width: self.size.width, height: self.size.height } };
        self.draw_shown(context, palette, &shown, stage)?;
        self.ring_hits(context, palette, &shown, stage)?;
        self.ring_input.map = RingMap {
            stage: Some(stage),
            cells: shown.layout.cells,
            offset: shown.offset,
            ..std::mem::take(&mut self.ring_input.map)
        };
        Ok(())
    }

    /// The ring beside the list, or over it: it only shows.
    pub(super) fn draw_ring_beside(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shown = self.ring_cells(false);
        let reach = shown.layout.extent();
        let (width, height) = ((reach.right - reach.left) as f32, (reach.bottom - reach.top) as f32);
        let room = |side: f32| side - MARGIN * 2.0;
        let size = BESIDE_SIZE.min(room(bounds.width()) / width).min(room(bounds.height()) / height);
        let middle = |low: f64, high: f64| (low + high) as f32 / 2.0 * size;
        let centre = LogicalPoint {
            x: (bounds.left + bounds.right) / 2.0 - middle(reach.left, reach.right),
            y: (bounds.top + bounds.bottom) / 2.0 - middle(reach.top, reach.bottom),
        };
        let stage = RingStage { centre, size, screen: LogicalSize { width: self.size.width, height: self.size.height } };
        self.draw_shown(context, palette, &shown, stage)
    }

    fn draw_shown(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        shown: &Shown,
        stage: RingStage,
    ) -> Result<(), RenderError> {
        for request in ring_icon_requests(&shown.faces, context.dpi_scale()) {
            self.want_picture(request);
        }
        let ring = &self.model.ring;
        let cell = |slot: usize| slot + shown.offset;
        let focus = match self.focus {
            Some(target @ Target::Ring(RingPart::Slot(at))) if self.shows_focus(target) => Some(cell(at)),
            _ => None,
        };
        let marks = RingMarks {
            chosen: ring.view.chosen.map(cell),
            target: match self.drag_over() {
                Some(RingOver::Slot(at)) => Some(cell(at)),
                Some(RingOver::Back) => Some(0),
                _ => None,
            },
            moving: self.carried_slot().map(cell),
            add_here: self.catalog.text(copy::RING_ADD_HERE),
        };
        let view = RingView {
            faces: &shown.faces,
            layout: &shown.layout,
            aim: None,
            focus,
            numbers: false,
            first: None,
            centre_words: None,
            only: None,
        };
        draw_marked_ring(context, palette, self.style, self.catalog, &view, (stage, Some(&marks)))
    }

    /// The crosses, the pluses between items and the slots themselves, in the
    /// order they answer.
    fn ring_hits(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        shown: &Shown,
        stage: RingStage,
    ) -> Result<(), RenderError> {
        let finish = self.finish();
        let places = self.model.ring.places();
        let boxed = |cell: &Cell| stage.rect(cell.content);
        let slots = shown.layout.cells.iter().skip(shown.offset).enumerate();
        // The one slot of an empty ring has nothing to close.
        let closes = |at: usize| self.ring_is_free(at) && !self.model.ring.is_first_use();
        let free: Vec<(usize, &Cell)> = slots.clone().filter(|(at, _)| closes(*at)).collect();
        for (at, cell) in free {
            let area = boxed(cell);
            let (right, top) = (area.right + 4.0, area.top - 2.0);
            let cross = rect(right - SHUT_SIDE, top, right, top + SHUT_SIDE);
            let (x, y) = ((cross.left + cross.right) / 2.0, (cross.top + cross.bottom) / 2.0);
            let mark = rect(x - SMALL_GLYPH / 2.0, y - SMALL_GLYPH / 2.0, x + SMALL_GLYPH / 2.0, y + SMALL_GLYPH / 2.0);
            self.disc(context, palette, cross)?;
            context.stroke_glyph(&CLOSE, mark, palette.text_secondary, finish)?;
            self.hits.push((cross, Target::Ring(RingPart::Shut(at))));
        }
        let dragged = self.drag_over();
        for gap in self.ring_gaps() {
            let angle = self.gap_angle(&shown.layout, shown.offset, gap);
            let middle = stage.point(Point::polar(angle, GAP_RADIUS));
            let plus = rect(middle.x - GAP_SIDE / 2.0, middle.y - GAP_SIDE / 2.0, middle.x + GAP_SIDE / 2.0, middle.y + GAP_SIDE / 2.0);
            if dragged.is_none() {
                self.disc(context, palette, plus)?;
                let mark = rect(middle.x - SMALL_GLYPH / 2.0, middle.y - SMALL_GLYPH / 2.0, middle.x + SMALL_GLYPH / 2.0, middle.y + SMALL_GLYPH / 2.0);
                context.stroke_glyph(&PLUS, mark, palette.text_secondary, finish)?;
                self.hits.push((plus, Target::Ring(RingPart::Gap(gap))));
            }
        }
        if let Some(RingOver::Gap(gap)) = dragged {
            let angle = self.gap_angle(&shown.layout, shown.offset, gap);
            let [from, to] = [44.0, 80.0].map(|radius| stage.point(Point::polar(angle, radius)));
            context.draw_line(from, to, 4.0, palette.accent)?;
        }
        for (at, cell) in slots.filter(|(at, _)| *at < places) {
            self.hits.push((boxed(cell), Target::Ring(RingPart::Slot(at))));
        }
        if shown.offset == 1
            && let Some(cell) = shown.layout.cells.first()
        {
            self.hits.push((boxed(cell), Target::Ring(RingPart::BackCell)));
        }
        Ok(())
    }

    fn disc(&self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let shape = Shape::RoundedRect { bounds, radius: bounds.width() / 2.0 };
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape, palette.stroke_strong)
    }

    /// The direction of the gap before slot `gap`, from 0: half a slot short
    /// of where that slot, or the one after the last, stands.
    fn gap_angle(&self, layout: &Layout, offset: usize, gap: usize) -> f64 {
        let step = 360.0 / layout.cells.len().max(1) as f64;
        let first = layout.cells.first().map_or(0.0, |cell| cell.angle);
        first + ((gap + offset) as f64 - 0.5) * step
    }
}
