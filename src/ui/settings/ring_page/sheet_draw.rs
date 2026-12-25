//! Drawing the sheet that adds an item, over the whole window: its title and
//! Close, the filter, the list of what it offers, "A second ring here" under
//! the list where a second ring may go, and the foot that says what is left
//! out and picks an app, file or folder. Nothing under the sheet answers
//! while it is open but the caption.

// -- Crate Imports --
use super::RingPart;
use super::card_draw::{ICON, centred};
use super::card_plan::{GAP, PADDING, TEXT_LINE, button_room};
use super::model::RingSheet;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{
    BUTTON_HEIGHT, FIELD_HEIGHT, FieldLook, SMALL_BUTTON_HEIGHT, SegmentedLook, draw_focus_ring, draw_segmented, draw_text_field,
    segmented_size, wrap,
};
use crate::ui::converter::thumb_span;
use crate::ui::glyphs::glyph_edit::PLUS;
use crate::ui::settings::geometry::{STATUS_HEIGHT, TITLE_HEIGHT};
use crate::ui::settings::layout::rect;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::start::PathKind;

const WIDTH: f32 = 560.0;
const TALLEST: f32 = 560.0;
/// The room kept between the sheet and the window's sides, and between it
/// and the caption and the status bar.
const MARGIN: f32 = 16.0;
const GAP_TO_BARS: f32 = 8.0;
const TITLE: f32 = 56.0;
pub(super) const ROW: f32 = 40.0;
/// Where a row's words start: past its icon.
const WORDS_LEFT: f32 = PADDING + ICON + 12.0;

/// Whether `target` still answers while the sheet is open.
fn answers_under(target: Target) -> bool {
    matches!(target, Target::Caption(_) | Target::Undo | Target::Redo | Target::GuardKeep | Target::GuardRevert)
}

impl SettingsView {
    /// The sheet, while it is open.
    pub(in crate::ui) fn draw_ring_sheet(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let Some(sheet) = self.model.ring.view.sheet.clone() else {
            return Ok(());
        };
        self.hits.retain(|(_, target)| answers_under(*target));
        let width = WIDTH.min(self.size.width - MARGIN * 2.0).floor();
        let names: Vec<&str> = copy::RING_FILTERS.iter().map(|key| self.catalog.text(*key)).collect();
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let widths: Vec<f32> = names.iter().map(|name| measure(name, TextStyle::Body)).collect();
        let filter = segmented_size(&widths, width - PADDING * 2.0);
        let words = self.catalog.text(copy::RING_NOT_OFFERED);
        let foot = wrap(&|text| measure(text, TextStyle::Caption), words, width - PADDING * 2.0);
        let second = self.model.ring.inside().is_none();
        let filter_height = filter.1 + 24.0;
        let foot_height = 12.0 + foot.len() as f32 * TEXT_LINE + 8.0 + SMALL_BUTTON_HEIGHT + 12.0;
        let around = TITLE + filter_height + if second { ROW } else { 0.0 } + foot_height;
        // As tall whatever the filter keeps, so the sheet holds still.
        let (highest, lowest) = (TITLE_HEIGHT + GAP_TO_BARS, self.size.height - STATUS_HEIGHT - GAP_TO_BARS);
        let most = TALLEST.min(lowest - highest) - around;
        let list_height = (self.model.ring.offers.len().max(1) as f32 * ROW).min(most).max(ROW);
        let height = around + list_height;
        let left = ((self.size.width - width) / 2.0).round();
        let top = ((self.size.height - height) / 2.0).min(lowest - height).max(highest).round();
        let bounds = rect(left, top, left + width, top + height);
        self.draw_ring_plate(context, palette, bounds)?;
        self.draw_ring_sheet_title(context, palette, LogicalRect { bottom: top + TITLE, ..bounds })?;
        let mut y = top + TITLE;
        let look = SegmentedLook {
            labels: &names,
            chosen: Some(sheet.filter),
            hovered: match self.hover {
                Some(Target::Segment(RowId::RingFilter, index)) => Some(index),
                _ => None,
            },
            disabled: false,
        };
        let track = rect(left + PADDING, y + 12.0, left + PADDING + filter.0, y + 12.0 + filter.1);
        for (index, option) in draw_segmented(context, palette, self.style, track, &look)?.into_iter().enumerate() {
            let target = Target::Segment(RowId::RingFilter, index);
            self.hits.push((option, target));
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, option, 4.0)?;
            }
        }
        y += filter_height;
        self.draw_ring_rule(context, palette, bounds, y)?;
        self.draw_ring_offers(context, palette, &sheet, LogicalRect { top: y, bottom: y + list_height, ..bounds })?;
        y += list_height;
        self.draw_ring_rule(context, palette, bounds, y)?;
        if second {
            self.draw_ring_second(context, palette, sheet.naming.is_some(), LogicalRect { top: y, bottom: y + ROW, ..bounds })?;
            y += ROW;
            self.draw_ring_rule(context, palette, bounds, y)?;
        }
        y += 12.0;
        for line in &foot {
            let words = rect(left + PADDING, y, bounds.right - PADDING, y + TEXT_LINE);
            context.draw_text(line, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
            y += TEXT_LINE;
        }
        y += 8.0;
        let mut x = left + PADDING;
        for (key, kind) in [(copy::ADD_APP_OR_FILE, PathKind::File), (copy::ADD_FOLDER, PathKind::Folder)] {
            let label = self.catalog.text(key);
            let wide = button_room(&|text, style| context.measure_text(text, style).width, label, true);
            let button = rect(x, y, x + wide, y + SMALL_BUTTON_HEIGHT);
            self.draw_ring_button(context, palette, button, (label, RingPart::Browse(kind)), false)?;
            x += wide + GAP;
        }
        self.hits.push((bounds, Target::Ring(RingPart::Sheet)));
        Ok(())
    }

    fn draw_ring_plate(&self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let (shape, fill) = match self.style {
            BarStyle::Premium => (
                Shape::RoundedRect { bounds, radius: 8.0 },
                Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom },
            ),
            BarStyle::Console => (Shape::Chamfer { bounds, cut: 8.0 }, Fill::Solid(palette.surface_raised)),
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 8.0 }, blur: 24.0, color: palette.shadow_key };
        context.draw_shadow(&[shape], shadow)?;
        context.fill_shape(&shape, fill)?;
        context.outline_shape(&shape, palette.stroke_strong)
    }

    fn draw_ring_sheet_title(&mut self, context: &mut RenderContext<'_>, palette: &Palette, bounds: LogicalRect) -> Result<(), RenderError> {
        let slot = (self.model.ring.next_free() + 1).to_string();
        let title = match self.model.ring.inside() {
            Some((_, line)) => self.catalog.fill(copy::RING_SHEET_TITLE_SECOND, [&line.face.name, &slot]),
            None => self.catalog.fill(copy::RING_SHEET_TITLE, [&slot]),
        };
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let close = self.catalog.text(copy::CLOSE_BUTTON);
        let width = button_room(&|text, style| context.measure_text(text, style).width, close, false);
        let button = centred(bounds.right - PADDING - width, bounds.right - PADDING, middle, BUTTON_HEIGHT);
        let words = centred(bounds.left + PADDING, button.left - 12.0, middle, 20.0);
        context.draw_text(&title, TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading)?;
        self.draw_ring_rule(context, palette, bounds, bounds.bottom)?;
        self.draw_ring_button(context, palette, button, (close, RingPart::Close), false)
    }

    /// What the filter keeps, scrolled in `list`.
    fn draw_ring_offers(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        sheet: &RingSheet,
        list: LogicalRect,
    ) -> Result<(), RenderError> {
        let offered = self.model.ring.offered();
        if offered.is_empty() {
            let words = LogicalRect { left: list.left + PADDING, bottom: list.top + ROW, ..list };
            let none = self.catalog.text(copy::NO_CHOICES);
            context.draw_text(none, TextStyle::Body, words, palette.text_secondary, TextAlignment::Leading)?;
        }
        let limit = (offered.len() as f32 * ROW - list.height()).max(0.0);
        let mut scroll = sheet.scroll;
        let focused = offered.iter().position(|at| self.focus == Some(Target::Ring(RingPart::Offer(*at))));
        if let Some(at) = focused.filter(|_| sheet.reveal) {
            let top = at as f32 * ROW;
            scroll = scroll.min(top).max(top + ROW - list.height());
        }
        let scroll = context.dpi_scale().snap(scroll.clamp(0.0, limit)).min(limit);
        if let Some(held) = self.model.ring.view.sheet.as_mut() {
            (held.scroll, held.limit, held.shown, held.reveal) = (scroll, limit, list.height(), false);
        }
        context.with_clip(list, |context| {
            for (index, at) in offered.iter().enumerate() {
                let top = list.top + index as f32 * ROW - scroll;
                let row = rect(list.left, top, list.right, top + ROW);
                if row.bottom > list.top && row.top < list.bottom {
                    self.draw_ring_offer(context, palette, *at, (row, list))?;
                }
            }
            Ok(())
        })?;
        let Some((offset, length)) = thumb_span(list.height(), scroll, limit).filter(|_| limit > 0.0) else {
            return Ok(());
        };
        let thumb = rect(list.right - 7.0, list.top + offset, list.right - 3.0, list.top + offset + length);
        context.fill_shape(&self.plate(thumb, 2.0), Fill::Solid(palette.stroke_strong))
    }

    fn draw_ring_offer(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        at: usize,
        (row, list): (LogicalRect, LogicalRect),
    ) -> Result<(), RenderError> {
        let Some(offer) = self.model.ring.offers.get(at).cloned() else {
            return Ok(());
        };
        let after = offer.kind.word().map_or("", |key| self.catalog.text(key));
        self.draw_ring_sheet_row(context, palette, RingPart::Offer(at), (&offer.face.name, after), row)?;
        let icon = centred(row.left + PADDING, row.left + PADDING + ICON, (row.top + row.bottom) / 2.0, ICON);
        self.draw_line_icon(context, palette, &offer.face, icon)?;
        self.draw_ring_rule(context, palette, row, row.bottom)?;
        let seen = LogicalRect { top: row.top.max(list.top), bottom: row.bottom.min(list.bottom), ..row };
        self.hits.push((seen, Target::Ring(RingPart::Offer(at))));
        Ok(())
    }

    /// "A second ring here", or the field that names it with its Add.
    fn draw_ring_second(&mut self, context: &mut RenderContext<'_>, palette: &Palette, naming: bool, row: LogicalRect) -> Result<(), RenderError> {
        let middle = (row.top + row.bottom) / 2.0;
        let plus = centred(row.left + PADDING, row.left + PADDING + ICON, middle, ICON);
        if !naming {
            let words = (self.catalog.text(copy::RING_SECOND), self.catalog.text(copy::RING_SECOND_HELP));
            self.draw_ring_sheet_row(context, palette, RingPart::Second, words, row)?;
            context.stroke_glyph(&PLUS, plus, palette.text_primary, self.finish())?;
            self.hits.push((row, Target::Ring(RingPart::Second)));
            return Ok(());
        }
        context.stroke_glyph(&PLUS, plus, palette.text_primary, self.finish())?;
        let add = self.catalog.text(copy::RING_SECOND_ADD);
        let width = button_room(&|text, style| context.measure_text(text, style).width, add, false);
        let button = centred(row.right - PADDING - width, row.right - PADDING, middle, BUTTON_HEIGHT);
        let field = centred(row.left + WORDS_LEFT, button.left - 8.0, middle, FIELD_HEIGHT);
        let text = self.ring_name_text();
        let editing = self.field.as_ref().filter(|field| field.row == Some(RowId::RingName)).map(|field| &field.edit);
        let look = FieldLook {
            text: &text,
            placeholder: self.catalog.text(copy::RING_SECOND_NAME),
            editing,
            refused: false,
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, RowId::RingName, false)?;
        self.draw_ring_button(context, palette, button, (add, RingPart::AddSecond), text.trim().is_empty())
    }

    /// A row of the sheet: its wash, its words from the left and at the
    /// right.
    fn draw_ring_sheet_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: RingPart,
        (name, after): (&str, &str),
        row: LogicalRect,
    ) -> Result<(), RenderError> {
        let target = Some(Target::Ring(part));
        let plate = rect(row.left + 4.0, row.top + 3.0, row.right - 10.0, row.bottom - 2.0);
        if self.hover == target || self.shows_focus(Target::Ring(part)) {
            let fill = if self.pressed == target { palette.surface_pressed } else { palette.surface_control };
            context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(fill))?;
        }
        if self.shows_focus(Target::Ring(part)) {
            draw_focus_ring(context, palette, self.style, plate, 6.0)?;
        }
        let middle = (row.top + row.bottom) / 2.0;
        let after_width = context.measure_text(after, TextStyle::Caption).width.ceil() + 1.0;
        let right = row.right - PADDING;
        let after_box = centred(right - after_width, right, middle, TEXT_LINE);
        let name_box = centred(row.left + WORDS_LEFT, after_box.left - 12.0, middle, 20.0);
        context.draw_text(name, TextStyle::Body, name_box, palette.text_primary, TextAlignment::Leading)?;
        context.draw_text(after, TextStyle::Caption, after_box, palette.text_secondary, TextAlignment::Trailing)
    }
}
