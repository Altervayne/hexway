//! Drawing the list: the groups' names, and a row for each item in view: a
//! thumbnail, a swatch or a glyph, its line with what the search found
//! marked, its tags, and at the right its pin, the app it came from and its
//! age. The row chosen lies on an accent wash with a bar at its left.

// -- Crate Imports --
use super::draw::Scene;
use super::layout::{ROW_PADDING, THUMB_SIDES, rect};
use super::lines::Line;
use super::words::{age_words, app_words, hidden_words, line_words};
use super::{BoardPanel, board_thumb_key};
use crate::config::BarStyle;
use crate::hexboard::{Item, Kind};
use crate::locale::{TextKey, folded_needle, locate};
use crate::render::theme::{Palette, parse_colour};
use crate::render::{Color, Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate};
use crate::ui::copy::{BOARD_FORMATTED, BOARD_MISSING, console_upper, upper_letter};
use crate::ui::glyphs::board_glyphs::{LINK, PALETTE};
use crate::ui::glyphs::editor_glyphs::TEXT;
use crate::ui::glyphs::glyph_edit::PIN;
use crate::ui::glyphs::glyph_set::PAGE;
use crate::ui::glyphs::place_glyphs::PICTURES;
use crate::ui::status::glyph_finish;

/// Between a row's parts, and between the marks at its right.
const GAP: f32 = 10.0;
const MARK_GAP: f32 = 6.0;
const BADGE: f32 = 14.0;
const PIN_SIDE: f32 = 12.0;
const SWATCH: f32 = 20.0;
const TAG_HEIGHT: f32 = 16.0;

impl BoardPanel {
    pub(super) fn draw_list(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, list: LogicalRect) -> Result<(), RenderError> {
        let layout = self.layout();
        let in_view = layout.lines_in_view(&self.lines, self.scroll);
        context.with_clip(scene.at(layout.rows_seen()), |context| {
            for (line, place) in self.lines.iter().zip(layout.line_rects(&self.lines, self.scroll)).take(in_view.end).skip(in_view.start) {
                match line {
                    Line::Group(name) => self.draw_group(context, scene, *name, scene.at(place))?,
                    Line::Item(id) => {
                        if let Some(item) = self.listed.get(*id) {
                            self.draw_row(context, scene, item, scene.at(place))?;
                        }
                    }
                }
            }
            Ok(())
        })?;
        if let Some(thumb) = layout.thumb(&self.lines, self.scroll) {
            let shape = match self.style {
                BarStyle::Premium => Shape::RoundedRect { bounds: scene.at(thumb), radius: 2.0 },
                BarStyle::Console => Shape::Rect(scene.at(thumb)),
            };
            context.fill_shape(&shape, Fill::Solid(scene.palette.stroke_strong))?;
        }
        self.draw_said(context, scene, scene.at(list))
    }

    fn draw_group(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, name: TextKey, place: LogicalRect) -> Result<(), RenderError> {
        let words = &console_upper(self.catalog.text(name));
        let width = context.measure_text(words, TextStyle::Label).width.ceil() + 1.0;
        let text = LogicalRect { left: place.left + ROW_PADDING, right: place.left + ROW_PADDING + width, ..place };
        context.draw_text(words, TextStyle::Label, text, scene.palette.text_secondary, TextAlignment::Leading)?;
        let middle = ((place.top + place.bottom) / 2.0).round();
        let rule = LogicalRect { left: text.right + 8.0, top: middle, right: place.right - ROW_PADDING, bottom: middle + context.dpi_scale().device_pixel() };
        context.fill_rect(rule, scene.palette.stroke_subtle)
    }

    fn draw_row(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, item: &Item, row: LogicalRect) -> Result<(), RenderError> {
        let chosen = self.selected == Some(item.id);
        let palette = if chosen { scene.lit } else { scene.palette };
        if chosen {
            let plate = LogicalRect { left: row.left + 4.0, top: row.top + 1.0, right: row.right - 4.0, bottom: row.bottom - 1.0 };
            context.fill_shape(&control_plate(self.style, plate, 6.0), Fill::Solid(palette.accent_wash))?;
            let bar = rect(row.left + 4.0, row.top + 12.0, 3.0, 16.0);
            context.fill_rect(bar, palette.accent)?;
        }
        let thumb = rect(row.left + ROW_PADDING, row.top + (row.height() - THUMB_SIDES.height) / 2.0, THUMB_SIDES.width, THUMB_SIDES.height);
        self.draw_thumb(context, palette, item, thumb)?;

        // From the right: the age, the app, the pin, the tags.
        let mut right = row.right - ROW_PADDING;
        let mut place = |width: f32, gap: f32| {
            let place = LogicalRect { left: right - width, right, ..row };
            right = place.left - gap;
            place
        };
        let age = age_words(item.used, self.clock, self.catalog);
        let width = context.measure_text(&age, TextStyle::Caption).width.ceil();
        context.draw_text(&age, TextStyle::Caption, place(width, MARK_GAP), palette.text_tertiary, TextAlignment::Trailing)?;
        if let Some(app) = app_words(item) {
            draw_badge(context, palette, self.style, &app, centred_box(place(BADGE, MARK_GAP), BADGE))?;
        }
        if item.pinned {
            context.stroke_glyph(&PIN, centred_box(place(PIN_SIDE, MARK_GAP), PIN_SIDE), palette.text_secondary, glyph_finish(self.style))?;
        }
        let gone = self.missing.contains(&item.id);
        for tag in [(item.kind == Kind::Rich, BOARD_FORMATTED), (gone, BOARD_MISSING)].into_iter().filter(|(shows, _)| *shows) {
            let words = self.catalog.text(tag.1);
            let width = tag_width(context, words);
            draw_tag(context, palette, words, place(width, MARK_GAP))?;
        }

        let text = LogicalRect { left: thumb.right + GAP, right: right + MARK_GAP - GAP, ..row };
        if self.is_blind(item.id) {
            return context.draw_text(&hidden_words(item, self.catalog), TextStyle::Body, text, palette.text_secondary, TextAlignment::Leading);
        }
        let ink = if gone { palette.text_tertiary } else { palette.text_primary };
        self.draw_marked(context, palette, &line_words(item, self.catalog), text, ink)
    }

    /// The image itself, the colour, or what kind of item it is; a hidden one
    /// always the last.
    fn draw_thumb(&self, context: &mut RenderContext<'_>, palette: &Palette, item: &Item, place: LogicalRect) -> Result<(), RenderError> {
        let finish = glyph_finish(self.style);
        let hidden = self.is_blind(item.id);
        if hidden || item.kind == Kind::Image {
            let ink = palette.text_tertiary;
            let key = (!hidden).then(|| board_thumb_key(item.id));
            return draw_well(context, (palette, self.style), place, key, |context, inner| {
                context.stroke_glyph(kind_glyph(item.kind), centred_box(inner, 16.0), ink, finish)
            });
        }
        match colour_of(item) {
            Some(colour) => draw_swatch(context, (palette, self.style), centred_box(place, SWATCH), colour),
            None => context.stroke_glyph(kind_glyph(item.kind), centred_box(place, 16.0), palette.text_secondary, finish),
        }
    }

    /// `text` on one line, the part the search found in bold on a wash.
    pub(super) fn draw_marked(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        text: &str,
        line: LogicalRect,
        ink: Color,
    ) -> Result<(), RenderError> {
        let Some((start, end, _)) = locate(text, &folded_needle(self.query.text())) else {
            return context.draw_text(text, TextStyle::Body, line, ink, TextAlignment::Leading);
        };
        // Measured from the start, so a space at a part's end keeps its room.
        let before = context.caret_stops(&text[..start], TextStyle::Body).last().copied().unwrap_or(0.0);
        let width = context.caret_stops(&text[start..end], TextStyle::BodyStrong).last().copied().unwrap_or(0.0);
        if line.left + before + width > line.right {
            return context.draw_text(text, TextStyle::Body, line, ink, TextAlignment::Leading);
        }
        let hit = LogicalRect { left: line.left + before, right: line.left + before + width, ..line };
        context.draw_text(&text[..start], TextStyle::Body, LogicalRect { right: hit.left + 1.0, ..line }, ink, TextAlignment::Leading)?;
        let middle = (line.top + line.bottom) / 2.0;
        let wash = LogicalRect { top: middle - 10.0, bottom: middle + 10.0, ..hit };
        context.fill_rect(wash, palette.accent_wash)?;
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(LogicalRect { top: wash.bottom - pixel, ..wash }, palette.accent)?;
        context.draw_text(&text[start..end], TextStyle::BodyStrong, LogicalRect { right: hit.right + 1.0, ..hit }, ink, TextAlignment::Leading)?;
        context.draw_text(&text[end..], TextStyle::Body, LogicalRect { left: hit.right, ..line }, ink, TextAlignment::Leading)
    }

    /// Why an item was not pasted, over the list's foot.
    fn draw_said(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, list: LogicalRect) -> Result<(), RenderError> {
        let Some((words, _)) = self.said else {
            return Ok(());
        };
        let opaque = self.frame.glass.as_deref().map_or(scene.palette, |glass| &glass.opaque);
        let words = self.catalog.text(words);
        let room = list.width() - ROW_PADDING * 2.0;
        let width = (context.measure_text(words, TextStyle::Caption).width.ceil() + 21.0).min(room);
        let chip = rect(list.left + (list.width() - width) / 2.0, list.bottom - 44.0, width, 32.0);
        let shape = control_plate(self.style, chip, 6.0);
        context.fill_shape(&shape, Fill::Solid(opaque.surface_raised))?;
        context.outline_shape(&shape, opaque.stroke_strong)?;
        let text = LogicalRect { left: chip.left + 10.0, right: chip.right - 10.0, ..chip };
        context.draw_text(words, TextStyle::Caption, text, opaque.text_primary, TextAlignment::Leading)
    }
}

/// The colour `item` is, when it is one.
pub(super) fn colour_of(item: &Item) -> Option<Color> {
    let parsed = parse_colour(&item.head).filter(|_| item.kind == Kind::Colour)?;
    let rgb = parsed.colour.rgb;
    Some(Color::from_rgb8(rgb.red, rgb.green, rgb.blue))
}

pub(super) fn kind_glyph(kind: Kind) -> &'static Glyph {
    match kind {
        Kind::Text | Kind::Rich => &TEXT,
        Kind::Link => &LINK,
        Kind::Colour => &PALETTE,
        Kind::Image => &PICTURES,
        Kind::Files => &PAGE,
    }
}

/// A framed well with the picture under `key`; `glyph` draws in it when there
/// is no picture to come.
pub(super) fn draw_well(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    place: LogicalRect,
    key: Option<u64>,
    glyph: impl FnOnce(&mut RenderContext<'_>, LogicalRect) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    let shape = control_plate(style, place, 4.0);
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    let pixel = context.dpi_scale().device_pixel();
    let inner = LogicalRect { left: place.left + pixel, top: place.top + pixel, right: place.right - pixel, bottom: place.bottom - pixel };
    let drawn = key.map_or(Ok(false), |key| draw_fitted(context, key, inner))?;
    if !drawn && key.is_none_or(|key| context.image_failed(key)) {
        glyph(context, inner)?;
    }
    context.outline_shape(&shape, palette.stroke_subtle)
}

/// The picture under `key` at its own size in `inner`, centred.
fn draw_fitted(context: &mut RenderContext<'_>, key: u64, inner: LogicalRect) -> Result<bool, RenderError> {
    let Some((width, height)) = context.image_size(key) else {
        return Ok(false);
    };
    let pixel = context.dpi_scale().device_pixel();
    let (width, height) = (width as f32 * pixel, height as f32 * pixel);
    let fits = (inner.width() / width).min(inner.height() / height).min(1.0);
    let (width, height) = (width * fits, height * fits);
    let place = rect(inner.left + (inner.width() - width) / 2.0, inner.top + (inner.height() - height) / 2.0, width, height);
    context.draw_image(key, place, 1.0)
}

pub(super) fn draw_swatch(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    place: LogicalRect,
    colour: Color,
) -> Result<(), RenderError> {
    let shape = control_plate(style, place, 4.0);
    context.fill_shape(&shape, Fill::Solid(colour))?;
    context.outline_shape(&shape, palette.stroke_strong)
}

/// The first letter of an app's name on a small plate.
pub(super) fn draw_badge(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    app: &str,
    place: LogicalRect,
) -> Result<(), RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: place, radius: 3.0 },
        BarStyle::Console => Shape::Rect(place),
    };
    context.fill_shape(&shape, Fill::Solid(palette.surface_pressed))?;
    let letter: String = app.chars().next().map(upper_letter).into_iter().collect();
    context.draw_text(&letter, TextStyle::Label, LogicalRect { left: place.left - 2.0, right: place.right + 2.0, ..place }, palette.text_primary, TextAlignment::Center)
}

pub(super) fn tag_width(context: &RenderContext<'_>, words: &str) -> f32 {
    context.measure_text(words, TextStyle::Label).width.ceil() + 9.0
}

/// A word in a thin frame, as tall as its place allows.
pub(super) fn draw_tag(context: &mut RenderContext<'_>, palette: &Palette, words: &str, place: LogicalRect) -> Result<(), RenderError> {
    let middle = (place.top + place.bottom) / 2.0;
    let frame = LogicalRect { top: middle - TAG_HEIGHT / 2.0, bottom: middle + TAG_HEIGHT / 2.0, ..place };
    context.outline_shape(&Shape::RoundedRect { bounds: frame, radius: 3.0 }, palette.stroke_strong)?;
    context.draw_text(words, TextStyle::Label, frame, palette.text_secondary, TextAlignment::Center)
}
