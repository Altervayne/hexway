//! Drawing one row of the history lists, the panel's and the window's: its
//! plate (hovered, pressed, with a ring after a key), the well with the
//! thumbnail or the kind's glyph, the play badge and length of a recording,
//! the two lines of text, and the actions of a hovered or focused row. A
//! file's state is a mark and words, never a colour alone; a row that says
//! "Copied" shows no actions. The surface that holds the rows places each one
//! (`RowBoxes`) and says how it looks (`RowLook`).

// -- Crate Imports --
use super::layout::{self, rect};
use super::rows::{DetailInk, DetailMark, HistoryRow, RowAct, RowThumb, Well};
use super::{HistoryPanel, Target};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_focus_ring, draw_press_plate};
use crate::ui::copy::{HISTORY_COPIED, HISTORY_NOT_COPIED};
use crate::ui::glyphs::glyph_edit::{CHECK, EXTERNAL, FOLDER, LETTERS};
use crate::ui::glyphs::glyph_instruments::{RULER, VIDEO};
use crate::ui::glyphs::glyph_tools::{CLIPBOARD, DUPLICATE};
use crate::ui::glyphs::place_glyphs::PICTURES;
use crate::ui::glyphs::shell_glyphs::BALLOON_WARNING;
use crate::ui::glyphs::status_glyphs::PLAY;

/// A swatch darker than this, in the sum of its channels, gets an outline.
const DARK_SWATCH: u32 = 120;
/// The alpha of the plate under a badge and a length.
const BADGE_ALPHA: f32 = 0.86;
/// A mark ahead of a second line, and the room after it.
const MARK: f32 = 12.0;
const MARK_GAP: f32 = 4.0;

/// Where the parts of one row sit.
pub(in crate::ui) struct RowBoxes {
    pub(in crate::ui) plate: LogicalRect,
    pub(in crate::ui) well: LogicalRect,
    pub(in crate::ui) first: LogicalRect,
    pub(in crate::ui) second: LogicalRect,
    /// The hover actions, left to right; empty while the row shows none.
    pub(in crate::ui) actions: Vec<LogicalRect>,
}

impl RowBoxes {
    /// A row's height.
    pub(in crate::ui) const HEIGHT: f32 = layout::ROW;

    /// The parts of the row that spans `left..right` from `top`, with its
    /// `shown` hover actions out of `count` the row has, `shown` being
    /// `count` or none.
    pub(in crate::ui) fn at(left: f32, right: f32, top: f32, (shown, count): (bool, usize)) -> RowBoxes {
        let showing = if shown { count } else { 0 };
        let (first, second) = layout::row_lines(left, top, layout::row_text_right(right, showing));
        RowBoxes {
            plate: layout::row_plate(left, right, top),
            well: layout::row_well(left, top),
            first,
            second,
            actions: (0..showing).map(|index| layout::row_action(right, top, index, showing)).collect(),
        }
    }
}

/// How one row looks now.
pub(in crate::ui) struct RowLook<'a> {
    /// The title, cut to fit its line.
    pub(in crate::ui) title: &'a str,
    pub(in crate::ui) thumb: RowThumb,
    pub(in crate::ui) hovered: bool,
    pub(in crate::ui) pressed: bool,
    /// A key put the focus here: the ring shows.
    pub(in crate::ui) ring: bool,
    /// The row says how its copy went: whether it failed.
    pub(in crate::ui) copied: Option<bool>,
    /// The hover action the pointer is on, and the one pressed, by place.
    pub(in crate::ui) action_hovered: Option<usize>,
    pub(in crate::ui) action_pressed: Option<usize>,
}

/// The glyph finish a style strokes with.
pub(in crate::ui) fn glyph_finish(style: BarStyle) -> GlyphFinish {
    match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    }
}

/// Draw `row` in `boxes`, as `look` says.
pub(in crate::ui) fn draw_history_row(
    context: &mut RenderContext<'_>,
    (palette, style, catalog): (&Palette, BarStyle, &Catalog),
    row: &HistoryRow,
    (boxes, look): (&RowBoxes, &RowLook<'_>),
) -> Result<(), RenderError> {
    let press = PressLook { hovered: look.hovered, pressed: look.pressed, disabled: false };
    draw_press_plate(context, palette, style, boxes.plate, press)?;
    if look.ring {
        draw_focus_ring(context, palette, style, boxes.plate, 6.0)?;
    }
    draw_well(context, palette, style, (row, look.thumb), boxes.well)?;
    let ink = if row.dimmed { palette.text_tertiary } else { palette.text_primary };
    context.draw_text(look.title, TextStyle::BodyStrong, boxes.first, ink, TextAlignment::Leading)?;
    draw_detail(context, (palette, style, catalog), row, boxes.second, look.copied)?;
    for (position, (action, bounds)) in row.actions.iter().zip(&boxes.actions).enumerate() {
        let (hovered, pressed) = (look.action_hovered == Some(position), look.action_pressed == Some(position));
        let lit = action.enabled && (hovered || pressed);
        if lit {
            context.fill_shape(&control_plate(style, *bounds, 6.0), Fill::Solid(palette.surface_pressed))?;
        }
        let ink = match (action.enabled, lit) {
            (false, _) => palette.text_disabled,
            (true, true) => palette.text_primary,
            (true, false) => palette.text_secondary,
        };
        draw_action(context, palette, style, action.act, *bounds, ink)?;
    }
    Ok(())
}

impl HistoryPanel {
    pub(super) fn draw_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        origin: LogicalPoint,
        slot: usize,
    ) -> Result<(), RenderError> {
        let index = self.first_row + slot;
        let Some(row) = self.feed.rows.get(index) else {
            return Ok(());
        };
        let (hot, copied) = (self.hot(index), self.copy_state(index));
        let top = origin.y + layout::HEADER + layout::ROW * slot as f32;
        let boxes = RowBoxes::at(origin.x, origin.x + layout::WIDTH, top, (hot && copied.is_none(), row.actions.len()));
        let title = self.titles.get(index).map_or(row.title.as_str(), |(resting, busy)| if hot { busy } else { resting });
        let hovered_action = match self.hovered {
            Some(Target::Action(row_index, position)) if row_index == index => Some(position),
            _ => None,
        };
        let pressed_action = match self.pressed {
            Some(Target::Action(row_index, position)) if row_index == index => Some(position),
            _ => None,
        };
        let look = RowLook {
            title,
            thumb: row.thumb,
            hovered: hot,
            pressed: self.pressed == Some(Target::Row(index)),
            ring: self.ring && !self.link_focus && self.focus == Some(index),
            copied,
            action_hovered: hovered_action,
            action_pressed: pressed_action,
        };
        draw_history_row(context, (self.frame.plate_palette(palette, hot || look.pressed), self.style, self.catalog), row, (&boxes, &look))
    }
}

/// The row's second line: its mark and words, or how its copy went
/// (`copied` says whether it failed).
fn draw_detail(
    context: &mut RenderContext<'_>,
    (palette, style, catalog): (&Palette, BarStyle, &Catalog),
    row: &HistoryRow,
    line: LogicalRect,
    copied: Option<bool>,
) -> Result<(), RenderError> {
    let (mark, mark_ink, text, ink) = if let Some(failed) = copied {
        if failed {
            (Some(&BALLOON_WARNING), palette.status_critical, catalog.text(HISTORY_NOT_COPIED), palette.status_critical)
        } else {
            (Some(&CHECK), palette.accent, catalog.text(HISTORY_COPIED), palette.text_primary)
        }
    } else {
        let ink = match row.detail.ink {
            DetailInk::Secondary => palette.text_secondary,
            DetailInk::Tertiary => palette.text_tertiary,
            DetailInk::Critical => palette.status_critical,
        };
        let (glyph, mark_ink) = match row.detail.mark {
            Some(DetailMark::Warning) => (Some(&BALLOON_WARNING), ink),
            Some(DetailMark::Clipboard) => (Some(&CLIPBOARD), palette.text_tertiary),
            None => (None, ink),
        };
        (glyph, mark_ink, row.detail.text.as_str(), ink)
    };
    let mut text_box = line;
    if let Some(glyph) = mark {
        let place = LogicalRect {
            left: line.left,
            top: line.top + (line.height() - MARK) / 2.0,
            right: line.left + MARK,
            bottom: line.top + (line.height() + MARK) / 2.0,
        };
        context.stroke_glyph(glyph, place, mark_ink, glyph_finish(style))?;
        text_box.left += MARK + MARK_GAP;
    }
    context.draw_text(text, TextStyle::Caption, text_box, ink, TextAlignment::Leading)
}

/// One hover action's icon: a glyph of 16, or the favourite's hexagon.
fn draw_action(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    act: RowAct,
    bounds: LogicalRect,
    ink: Color,
) -> Result<(), RenderError> {
    let glyph = match act {
        RowAct::Copy | RowAct::CopyFile | RowAct::CopyImage => &DUPLICATE,
        RowAct::ShowInFolder => &FOLDER,
        RowAct::Open => &EXTERNAL,
        RowAct::Edit => &crate::ui::glyphs::editor_glyphs::PEN,
        RowAct::Star { on } => {
            let mark = Shape::Hexagon { bounds: centred_rect(bounds, 12.0, 10.0), point_depth: 3.0, axis: ShapeAxis::Horizontal };
            if on {
                return context.fill_shape(&mark, Fill::Solid(palette.accent));
            }
            return context.stroke_shape(&mark, 1.0, ink);
        }
    };
    context.stroke_glyph(glyph, centred_box(bounds, 16.0), ink, glyph_finish(style))
}

/// The well: its frame, then the thumbnail, or the kind's glyph while there
/// is none, with a recording's badge and length.
fn draw_well(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    (row, thumb): (&HistoryRow, RowThumb),
    well: LogicalRect,
) -> Result<(), RenderError> {
    let radius = 4.0;
    context.fill_shape(&control_plate(style, well, radius), Fill::Solid(palette.surface_control))?;
    context.outline_shape(&control_plate(style, well, radius), palette.stroke_subtle)?;
    let pixel = context.dpi_scale().device_pixel();
    let inner = LogicalRect { left: well.left + pixel, top: well.top + pixel, right: well.right - pixel, bottom: well.bottom - pixel };
    let picture = matches!(row.well, Well::Picture | Well::Video);
    let loading = match thumb {
        RowThumb::Loading => true,
        RowThumb::Image(key) => !context.image_failed(key),
        RowThumb::None => false,
    };
    let drawn = match thumb {
        RowThumb::Image(key) if picture => context.draw_image(key, inner, 1.0)?,
        _ => false,
    };
    let (ink, finish) = (palette.text_tertiary, glyph_finish(style));
    match row.well {
        Well::Picture if !drawn => context.stroke_glyph(&PICTURES, centred_box(inner, 20.0), ink, finish)?,
        Well::Video if !drawn => context.stroke_glyph(&VIDEO, centred_box(inner, 20.0), ink, finish)?,
        Well::Letters => context.stroke_glyph(&LETTERS, centred_box(inner, 24.0), palette.text_secondary, finish)?,
        Well::Ruler => context.stroke_glyph(&RULER, centred_box(inner, 24.0), palette.text_secondary, finish)?,
        Well::Colour(red, green, blue) => {
            let swatch = Shape::Hexagon { bounds: centred_rect(inner, 40.0, 35.0), point_depth: 10.0, axis: ShapeAxis::Horizontal };
            context.fill_shape(&swatch, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
            if u32::from(red) + u32::from(green) + u32::from(blue) < DARK_SWATCH {
                context.outline_shape(&swatch, palette.stroke_strong)?;
            }
        }
        _ => {}
    }
    if row.well == Well::Video && (drawn || !loading) {
        draw_badge(context, palette, inner)?;
        if let Some(length) = row.length.as_ref().filter(|_| drawn) {
            draw_length(context, palette, style, inner, length)?;
        }
    }
    Ok(())
}

/// The play badge, a hexagon with a triangle, at the well's bottom left.
pub(in crate::ui) fn draw_badge(context: &mut RenderContext<'_>, palette: &Palette, inner: LogicalRect) -> Result<(), RenderError> {
    let badge = rect(inner.left + 2.0, inner.bottom - 2.0 - 18.0, 20.0, 18.0);
    let shape = Shape::Hexagon { bounds: badge, point_depth: 5.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&shape, Fill::Solid(palette.surface_base.with_alpha(BADGE_ALPHA)))?;
    context.fill_glyph(&PLAY, centred_box(badge, 12.0), palette.text_primary)
}

/// A recording's length, in a chip at the well's bottom right.
pub(in crate::ui) fn draw_length(context: &mut RenderContext<'_>, palette: &Palette, style: BarStyle, inner: LogicalRect, length: &str) -> Result<(), RenderError> {
    let width = context.measure_text(length, TextStyle::Label).width + 6.0;
    let chip = rect(inner.right - 2.0 - width, inner.bottom - 2.0 - 14.0, width, 14.0);
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: chip, radius: 2.0 },
        BarStyle::Console => Shape::Rect(chip),
    };
    context.fill_shape(&shape, Fill::Solid(palette.surface_base.with_alpha(BADGE_ALPHA)))?;
    context.draw_text(length, TextStyle::Label, chip, palette.text_primary, TextAlignment::Center)
}

/// A box of `width` by `height` centred in `bounds`.
fn centred_rect(bounds: LogicalRect, width: f32, height: f32) -> LogicalRect {
    let (x, y) = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
    LogicalRect { left: x - width / 2.0, top: y - height / 2.0, right: x + width / 2.0, bottom: y + height / 2.0 }
}
