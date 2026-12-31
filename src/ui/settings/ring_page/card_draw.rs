//! Drawing the items' card: how to start while the ring holds nothing; else
//! its head, the ring or the lines with the ring beside them, the strip about
//! the chosen item and the foot.

// -- Crate Imports --
use super::RingPart;
use super::card_plan::{CardPlan, EMPTY_RING, HEAD, PADDING, TEXT_LINE, button_room, first_use};
use super::model::RingLine;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, SMALL_BUTTON_HEIGHT, SegmentedLook, draw_focus_ring, draw_segmented, draw_toggles, segmented_size};
use crate::ui::settings::layout::{RowLayout, rect};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::page_words::row_help;
use crate::ui::settings::rows::Control;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::{RingFace, RingIcon, draw_ring_icon};

/// An item's icon on a line of the sheet.
pub(super) const ICON: f32 = 18.0;

/// A box `height` tall round `middle`.
pub(super) fn centred(left: f32, right: f32, middle: f32, height: f32) -> LogicalRect {
    let top = (middle - height / 2.0).round();
    rect(left, top, right, top + height)
}

/// A row's choice track from `bounds`: one option chosen, or for the click's
/// keys each held one.
pub(in crate::ui) fn draw_choice(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    (look, control, model): (&SegmentedLook<'_>, Control, &SettingsModel),
) -> Result<Vec<LogicalRect>, RenderError> {
    match control {
        Control::Toggles(_) => draw_toggles(context, palette, style, bounds, (look, &super::keys_held(model))),
        _ => draw_segmented(context, palette, style, bounds, look),
    }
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
        self.ring_input.map = Default::default();
        if self.model.ring.is_first_use() {
            let help = row_help(&row.spec, self.catalog).unwrap_or_default();
            return self.draw_ring_first_use(context, palette, &help, bounds);
        }
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let plan = CardPlan::of(&self.model, bounds.width(), &measure, self.catalog);
        self.draw_ring_head(context, palette, bounds)?;
        let at = |part: LogicalRect| {
            rect(bounds.left + part.left, bounds.top + part.top, bounds.left + part.right, bounds.top + part.bottom)
        };
        if plan.list {
            self.draw_ring_lines(context, palette, &plan, bounds)?;
            self.draw_ring_beside(context, palette, at(plan.ring))?;
        } else {
            self.draw_ring_editor(context, palette, at(plan.ring), plan.narrow_ring)?;
        }
        self.draw_ring_strip(context, palette, &plan.strip, bounds)?;
        self.draw_ring_foot(context, palette, &plan, bounds)
    }

    /// A ring with nothing in it: its one free slot, and how to start.
    fn draw_ring_first_use(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        help: &str,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let ring = LogicalRect { top: bounds.top + 16.0, bottom: bounds.top + EMPTY_RING, ..bounds };
        self.draw_ring_editor(context, palette, ring, false)?;
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let (lines, _) = first_use(bounds.width(), &measure, help);
        let words = [copy::RING_ADD, copy::RING_SUGGEST].map(|key| self.catalog.text(key));
        let widths = words.map(|words| button_room(&measure, words, false));
        let content = 24.0 + lines.len() as f32 * TEXT_LINE + 16.0 + BUTTON_HEIGHT;
        let mut top = ((ring.bottom + bounds.bottom - content) / 2.0).round();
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

    /// Over a second ring the way back to the first and the ring's name; at
    /// the end, the choice of the ring or the list.
    fn draw_ring_head(&mut self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let middle = bounds.top + HEAD / 2.0;
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let names = copy::RING_VIEWS.map(|key| self.catalog.text(key));
        let widths = names.map(|name| measure(name, TextStyle::Body));
        let size = segmented_size(&widths, bounds.width() / 2.0);
        let track = centred(bounds.right - PADDING - size.0, bounds.right - PADDING, middle, size.1);
        let back = self.catalog.text(copy::RING_BACK_TO_FIRST);
        let width = button_room(&measure, back, true);
        if let Some(name) = self.model.ring.inside().map(|(_, line)| line.face.name.clone()) {
            let button = centred(bounds.left + PADDING, bounds.left + PADDING + width, middle, SMALL_BUTTON_HEIGHT);
            self.draw_ring_button(context, palette, button, (back, RingPart::Back), false)?;
            let words = centred(button.right + 12.0, track.left - 12.0, middle, 20.0);
            context.draw_text(&name, TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading)?;
        }
        let chosen = self.ring_view_index();
        let locked = self.ring_view_locked();
        let look = SegmentedLook {
            labels: &names,
            chosen: Some(chosen),
            hovered: match self.hover {
                Some(Target::Ring(RingPart::View(index))) => Some(index),
                _ => None,
            },
            disabled: locked,
        };
        for (index, option) in draw_segmented(context, palette, self.style, track, &look)?.into_iter().enumerate() {
            let target = Target::Ring(RingPart::View(index));
            if !locked {
                self.hits.push((option, target));
            }
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, option, 4.0)?;
            }
        }
        Ok(())
    }

    /// An item's name and, after it, what it opens and why it cannot run; the
    /// name gives way first, down to a third of `room`.
    pub(super) fn draw_ring_names(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: &RingLine,
        room: LogicalRect,
    ) -> Result<(), RenderError> {
        let kind = line.kind.word().map(|key| self.catalog.text(key));
        let after = match (kind, &line.face.why) {
            (Some(kind), Some(why)) => self.catalog.fill(copy::RING_KIND_WHY, [kind, why]),
            (Some(words), None) => words.to_owned(),
            (None, why) => why.clone().unwrap_or_default(),
        };
        let name_width = context.measure_text(&line.face.name, TextStyle::Body).width.ceil() + 1.0;
        let after_width = context.measure_text(&after, TextStyle::Caption).width.ceil() + 1.0;
        // A kind with no room beside the name is left out; a reason is not.
        let fits = name_width + 12.0 + after_width <= room.width();
        let name_room = match line.face.why {
            Some(_) => (room.width() - after_width - 12.0).max(room.width() / 3.0).min(name_width),
            None => name_width,
        };
        let ink = if line.face.why.is_some() { palette.text_secondary } else { palette.text_primary };
        let name = LogicalRect { right: (room.left + name_room).min(room.right), ..room };
        context.draw_text(&line.face.name, TextStyle::Body, name, ink, TextAlignment::Leading)?;
        let after_box = LogicalRect { left: (name.right + 12.0).min(room.right), ..room };
        if !fits && line.face.why.is_none() {
            return Ok(());
        }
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
        let middle = (bounds.top + plan.foot_top + bounds.bottom) / 2.0;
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
