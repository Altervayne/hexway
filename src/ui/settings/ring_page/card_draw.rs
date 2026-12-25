//! Drawing the items' card: how to start while the ring holds nothing; else
//! the ring as it opens, scaled to its box, a line per slot with its number,
//! icon, name, kind and buttons, and the foot. An empty slot keeps its line
//! and has no button.

// -- Crate Imports --
use super::RingPart;
use super::card_plan::{CROSS_WIDTH, CardPlan, GAP, NAME_LEFT, PADDING, PREVIEW, TEXT_LINE, button_room, first_use};
use super::model::{RingKind, RingLine};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext, TextAlignment, TextStyle,
};
use crate::ring::slot_angle;
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, SMALL_BUTTON_HEIGHT};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::settings::layout::{RowLayout, rect};
use crate::ui::settings::page_words::row_help;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::{RingFace, RingIcon, RingStage, RingView, draw_quick_ring, draw_ring_icon, ring_back, ring_form, ring_icon_requests};

/// The ring's size in its box, unless the box holds only a smaller one, and
/// the room kept round it for its shadow.
const PREVIEW_SIZE: f32 = 0.9;
const PREVIEW_MARGIN: f32 = 4.0;
/// An item's icon on a line.
pub(super) const ICON: f32 = 18.0;
const CROSS: f32 = 8.0;

/// A box `height` tall round `middle`.
pub(super) fn centred(left: f32, right: f32, middle: f32, height: f32) -> LogicalRect {
    let top = (middle - height / 2.0).round();
    rect(left, top, right, top + height)
}

impl SettingsView {
    /// The items' card in `bounds`.
    pub(in crate::ui) fn draw_ring_card(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if self.model.ring.is_first_use() {
            let help = row_help(&row.spec, self.catalog).unwrap_or_default();
            return self.draw_ring_first_use(context, palette, &help, bounds);
        }
        let plan = CardPlan::of(&self.model.ring, bounds.width(), &|text, style| context.measure_text(text, style).width, self.catalog);
        self.draw_ring_head(context, palette, bounds)?;
        let preview = LogicalRect { top: bounds.top + plan.head, bottom: bounds.top + plan.head + PREVIEW, ..bounds };
        self.draw_ring_preview(context, palette, preview)?;
        let lines = self.model.ring.shown().to_vec();
        for (at, line) in lines.iter().enumerate() {
            self.draw_ring_line(context, palette, (at, line.as_ref(), lines.len()), &plan, bounds)?;
        }
        self.draw_ring_foot(context, palette, &plan, bounds)
    }

    fn draw_ring_first_use(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        help: &str,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let (lines, _) = first_use(bounds.width(), &measure, help);
        let words = [copy::RING_ADD, copy::RING_SUGGEST].map(|key| self.catalog.text(key));
        let widths = words.map(|words| button_room(&measure, words, false));
        let content = 24.0 + lines.len() as f32 * TEXT_LINE + 16.0 + BUTTON_HEIGHT;
        let mut top = ((bounds.top + bounds.bottom - content) / 2.0).round();
        let across = |top: f32, height: f32| rect(bounds.left + PADDING, top, bounds.right - PADDING, top + height);
        let title = self.catalog.text(copy::RING_EMPTY_TITLE);
        context.draw_text(title, TextStyle::Body, across(top, 20.0), palette.text_primary, TextAlignment::Center)?;
        top += 24.0;
        for line in &lines {
            context.draw_text(line, TextStyle::Caption, across(top, TEXT_LINE), palette.text_secondary, TextAlignment::Center)?;
            top += TEXT_LINE;
        }
        top += 16.0;
        let mut left = ((bounds.left + bounds.right - widths[0] - widths[1] - 8.0) / 2.0).round();
        for ((label, width), part) in words.into_iter().zip(widths).zip([RingPart::Add, RingPart::Suggest]) {
            self.draw_ring_button(context, palette, rect(left, top, left + width, top + BUTTON_HEIGHT), (label, part), false)?;
            left += width + 8.0;
        }
        Ok(())
    }

    /// Over a second ring, the way back to the first and the ring's name.
    fn draw_ring_head(&mut self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let Some(name) = self.model.ring.inside().map(|(_, line)| line.face.name.clone()) else {
            return Ok(());
        };
        let back = self.catalog.text(copy::RING_BACK_TO_FIRST);
        let width = button_room(&|text, style| context.measure_text(text, style).width, back, true);
        let middle = bounds.top + 26.0;
        let button = centred(bounds.left + PADDING, bounds.left + PADDING + width, middle, SMALL_BUTTON_HEIGHT);
        self.draw_ring_button(context, palette, button, (back, RingPart::Back), false)?;
        let words = centred(button.right + 12.0, bounds.right - PADDING, middle, 20.0);
        context.draw_text(&name, TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading)
    }

    /// The ring as it opens, at rest, whole in `bounds`.
    fn draw_ring_preview(&mut self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let ring = &self.model.ring;
        let mut faces: Vec<Option<RingFace>> = ring.shown().iter().map(|line| line.as_ref().map(|line| line.face.clone())).collect();
        // A second ring opens with its way back toward the first.
        let from = match ring.inside() {
            Some((at, _)) => {
                faces.insert(0, Some(ring_back(self.catalog)));
                slot_angle(at, ring.lines.len(), 0.0) + 180.0
            }
            None => 0.0,
        };
        for request in ring_icon_requests(&faces, context.dpi_scale()) {
            self.want_picture(request);
        }
        let layout = ring_form(self.model.settings.ring.shape, &faces, &[]).layout(None, faces.len(), from);
        let reach = layout.extent();
        let (width, height) = ((reach.right - reach.left) as f32, (reach.bottom - reach.top) as f32);
        let room = |side: f32| side - PREVIEW_MARGIN * 2.0;
        let size = PREVIEW_SIZE.min(room(bounds.width()) / width).min(room(bounds.height()) / height);
        let middle = |low: f64, high: f64| (low + high) as f32 / 2.0 * size;
        let stage = RingStage {
            centre: LogicalPoint {
                x: (bounds.left + bounds.right) / 2.0 - middle(reach.left, reach.right),
                y: (bounds.top + bounds.bottom) / 2.0 - middle(reach.top, reach.bottom),
            },
            size,
            screen: LogicalSize { width: self.size.width, height: self.size.height },
        };
        let view = RingView {
            faces: &faces,
            layout: &layout,
            aim: None,
            focus: None,
            numbers: false,
            first: None,
            centre_words: None,
            only: None,
        };
        draw_quick_ring(context, palette, self.style, self.catalog, &view, stage)
    }

    /// Line `at` of `count`: its number, then its item or "Empty".
    fn draw_ring_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (at, line, count): (usize, Option<&RingLine>, usize),
        plan: &CardPlan,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (name_middle, button_middle) = plan.line_middles(at);
        let (name_middle, button_middle) = (bounds.top + name_middle, bounds.top + button_middle);
        self.draw_ring_rule(context, palette, bounds, bounds.top + plan.line_top(at + 1))?;
        let number = centred(bounds.left + PADDING, bounds.left + PADDING + 14.0, name_middle, TEXT_LINE);
        context.draw_text(&(at + 1).to_string(), TextStyle::Caption, number, palette.text_secondary, TextAlignment::Leading)?;
        let left = bounds.left + NAME_LEFT;
        let right = bounds.right - PADDING;
        let Some(line) = line else {
            let words = crate::ui::ring_empty_word(self.catalog);
            return context.draw_text(words, TextStyle::Body, centred(left, right, name_middle, 20.0), palette.text_secondary, TextAlignment::Leading);
        };
        let icon = centred(left - 12.0 - ICON, left - 12.0, name_middle, ICON);
        self.draw_line_icon(context, palette, &line.face, icon)?;
        let mut edge = right;
        let buttons = [
            (Some(""), RingPart::Remove(at), false),
            (Some(self.catalog.text(copy::RING_DOWN)), RingPart::Down(at), at + 1 == count),
            (Some(self.catalog.text(copy::RING_UP)), RingPart::Up(at), at == 0),
            ((line.kind == RingKind::Second).then(|| self.catalog.text(copy::RING_EDIT_SECOND)), RingPart::Edit(at), false),
        ];
        // Placed from the line's end, drawn in reading order, as Tab goes.
        let mut placed = Vec::new();
        for (label, part, disabled) in buttons {
            let Some(label) = label else {
                continue;
            };
            let width = match part {
                RingPart::Remove(_) => CROSS_WIDTH,
                _ => button_room(&|text, style| context.measure_text(text, style).width, label, true),
            };
            placed.push((centred(edge - width, edge, button_middle, SMALL_BUTTON_HEIGHT), label, part, disabled));
            edge -= width + GAP;
        }
        for (button, label, part, disabled) in placed.into_iter().rev() {
            self.draw_ring_button(context, palette, button, (label, part), disabled)?;
            if let RingPart::Remove(_) = part {
                let (x, y) = ((button.left + button.right) / 2.0, (button.top + button.bottom) / 2.0);
                let cross = rect(x - CROSS / 2.0, y - CROSS / 2.0, x + CROSS / 2.0, y + CROSS / 2.0);
                context.stroke_glyph(&CLOSE, cross, palette.text_primary, self.finish())?;
            }
        }
        let name_right = if plan.wraps() { right } else { edge - 6.0 };
        self.draw_ring_names(context, palette, line, centred(left, name_right, name_middle, 20.0))
    }

    /// An item's name and, after it, what it opens and why it cannot run; the
    /// name gives way first, down to a third of `room`.
    fn draw_ring_names(&self, context: &mut RenderContext<'_>, palette: &Palette, line: &RingLine, room: LogicalRect) -> Result<(), RenderError> {
        let kind = line.kind.word().map(|key| self.catalog.text(key));
        let after = match (kind, &line.face.why) {
            (Some(kind), Some(why)) => self.catalog.fill(copy::RING_KIND_WHY, [kind, why]),
            (Some(words), None) => words.to_owned(),
            (None, why) => why.clone().unwrap_or_default(),
        };
        let name_width = context.measure_text(&line.face.name, TextStyle::Body).width.ceil() + 1.0;
        let after_width = context.measure_text(&after, TextStyle::Caption).width.ceil() + 1.0;
        let name_room = (room.width() - after_width - 12.0).max(room.width() / 3.0).min(name_width);
        let ink = if line.face.why.is_some() { palette.text_secondary } else { palette.text_primary };
        let name = LogicalRect { right: room.left + name_room, ..room };
        context.draw_text(&line.face.name, TextStyle::Body, name, ink, TextAlignment::Leading)?;
        let after_box = LogicalRect { left: name.right + 12.0, ..room };
        context.draw_text(&after, TextStyle::Caption, after_box, palette.text_secondary, TextAlignment::Leading)
    }

    /// An item's icon on a line, its picture asked for.
    pub(super) fn draw_line_icon(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        face: &RingFace,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if let RingIcon::Picture(of) = &face.icon {
            let pixels = context.dpi_scale().logical_to_physical(bounds.width()).max(1) as u32;
            self.want_picture(IconRequest { key: icon_key(of, pixels), of: of.clone(), pixels });
        }
        let ink = if face.why.is_some() { palette.text_disabled } else { palette.text_primary };
        let alpha = if face.why.is_some() { 0.45 } else { 1.0 };
        draw_ring_icon(context, palette, self.style, face, bounds, (ink, alpha))
    }

    fn draw_ring_foot(&mut self, context: &mut RenderContext<'_>, palette: &Palette, plan: &CardPlan, bounds: LogicalRect) -> Result<(), RenderError> {
        let middle = (bounds.top + plan.line_top(plan.lines) + bounds.bottom) / 2.0;
        let (held, most) = self.model.ring.count();
        let count = self.catalog.fill(copy::RING_COUNT, [&held.to_string(), &most.to_string()]);
        let count_width = context.measure_text(&count, TextStyle::Body).width.ceil() + 1.0;
        let left = bounds.left + PADDING;
        let count_box = centred(left, left + count_width, middle, 20.0);
        context.draw_text(&count, TextStyle::Body, count_box, palette.text_primary, TextAlignment::Leading)?;
        let add = self.catalog.text(copy::RING_ADD);
        let width = button_room(&|text, style| context.measure_text(text, style).width, add, false);
        let button = centred(bounds.right - PADDING - width, bounds.right - PADDING, middle, BUTTON_HEIGHT);
        let mut top = (middle - plan.help.len() as f32 * TEXT_LINE / 2.0).round();
        for line in &plan.help {
            let words = rect(count_box.right + 11.0, top, button.left - 8.0, top + TEXT_LINE);
            context.draw_text(line, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
            top += TEXT_LINE;
        }
        self.draw_ring_button(context, palette, button, (add, RingPart::Add), self.model.ring.is_full())
    }

    /// The rule across `bounds` at `y`.
    pub(super) fn draw_ring_rule(&self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect, y: f32) -> Result<(), RenderError> {
        let scale = context.dpi_scale();
        let top = scale.snap(y);
        context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..bounds }, palette.stroke_subtle)
    }

    pub(super) fn draw_ring_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (label, part): (&str, RingPart),
        disabled: bool,
    ) -> Result<(), RenderError> {
        let button = RowButton { label, target: Target::Ring(part), kind: ButtonKind::Plain, disabled };
        self.draw_row_button(context, palette, bounds, button)
    }
}
