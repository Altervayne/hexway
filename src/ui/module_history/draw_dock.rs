//! Drawing the Colours view's docked column: the colour shown as a hexagon
//! beside its swatch and the Pick button, the formats card (a click on a row
//! copies that format, the copy format wears the tick) and, pinned at the
//! foot, the contrast card: the colour as text on the one it is set against,
//! Swap, the ratio and the three levels, each with a glyph, never colour
//! alone. The parts are Hexpick's (`ui/hexpick`: the formats, the marks and
//! the partner rule); only where they sit is the column's.

// -- Crate Imports --
use super::WindowTarget;
use super::dock::{DockParts, RATIO_LINE, dock_parts};
use super::draw::{Drawn, Scene};
use super::draw_colours::paint;
use super::layout::{Frame, rect};
use crate::config::{CopyFormat, HexColour};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate, draw_focus_ring};
use crate::ui::glyphs::glyph_edit::{CHECK, CLOSE};
use crate::ui::glyphs::glyph_instruments::{EYEDROPPER, SWAP};
use crate::ui::glyphs::glyph_tools::DUPLICATE;
use crate::ui::hexpick::{FORMAT_ROW, FORMATS, colour_in_format, marks_between, partner_of};
use crate::ui::settings_copy::{
    HISTORY_BODY_TEXT, HISTORY_LARGE_TEXT, HISTORY_NONE, HISTORY_PICK, HISTORY_RATIO, HISTORY_READABLE, HISTORY_SAMPLE,
    HISTORY_STRICTER,
};

/// The key the row of format `index` answers to when a copy says how it went.
pub(in crate::ui) fn format_key(index: usize) -> u64 {
    u64::MAX - index as u64
}

/// The hexagon's point depth, in a hexagon 112 wide.
const LOUPE_DEPTH: f32 = 28.0;
/// The swap cell's side, and how far in from the specimen's end it sits.
const SWAP_CELL: f32 = 28.0;
const SWAP_INSET: f32 = 10.0;

/// Draw the column, recording what answers.
pub(super) fn draw_dock(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let Some(dock) = frame.dock.filter(|_| scene.state.colours_view()) else {
        return Ok(());
    };
    context.fill_rect(dock, scene.palette.surface_raised)?;
    if let Some(line) = frame.dock_rule() {
        context.fill_rect(line, scene.divider())?;
    }
    let (parts, colour) = (dock_parts(dock), scene.state.shown_colour());
    draw_head(context, scene, &parts, colour, drawn)?;
    draw_formats(context, scene, &parts, colour, drawn)?;
    draw_contrast(context, scene, &parts, colour, drawn)
}

/// The colour shown as a hexagon and a swatch, with Pick under the swatch;
/// before any colour, the hexagon's outline with the dropper in it.
fn draw_head(context: &mut RenderContext<'_>, scene: &Scene<'_>, parts: &DockParts, colour: Option<HexColour>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let fill = colour.map_or(palette.surface_control, paint);
    let hexagon = Shape::Hexagon { bounds: parts.loupe, point_depth: LOUPE_DEPTH, axis: ShapeAxis::Horizontal };
    context.fill_shape(&hexagon, Fill::Solid(fill))?;
    context.outline_shape(&hexagon, palette.stroke_strong)?;
    if colour.is_none() {
        context.stroke_glyph(&EYEDROPPER, centred_box(parts.loupe, 24.0), palette.text_tertiary, scene.finish())?;
    }
    context.fill_shape(&scene.shape(parts.swatch), Fill::Solid(fill))?;
    context.outline_shape(&scene.shape(parts.swatch), palette.stroke_strong)?;
    let target = WindowTarget::ColourPick;
    let (hovered, pressed) = scene.is_hot(target);
    let button = if pressed { palette.accent_pressed } else if hovered { palette.accent_hover } else { palette.accent };
    context.fill_shape(&scene.shape(parts.pick), Fill::Solid(button))?;
    let label = scene.catalog.text(HISTORY_PICK);
    let width = context.measure_text(label, TextStyle::CaptionStrong).width.ceil();
    let left = ((parts.pick.left + parts.pick.right) - (width + 22.0)) / 2.0;
    let glyph = rect(left, parts.pick.top + 8.0, left + 16.0, parts.pick.top + 24.0);
    context.stroke_glyph(&EYEDROPPER, glyph, palette.on_accent, scene.finish())?;
    let text = LogicalRect { left: left + 22.0, ..parts.pick };
    context.draw_text(label, TextStyle::CaptionStrong, text, palette.on_accent, TextAlignment::Leading)?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, parts.pick, scene.corner())?;
    }
    drawn.hits.push((parts.pick, target));
    Ok(())
}

/// The formats card: a row for each of HEX, RGB and HSL.
fn draw_formats(context: &mut RenderContext<'_>, scene: &Scene<'_>, parts: &DockParts, colour: Option<HexColour>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let (palette, chosen) = (scene.palette, scene.state.format());
    let card = parts.card;
    context.fill_shape(&scene.shape(card), Fill::Solid(palette.surface_base))?;
    context.outline_shape(&scene.shape(card), palette.stroke_subtle)?;
    for (index, (format, name)) in FORMATS.into_iter().enumerate() {
        let top = card.top + FORMAT_ROW * index as f32;
        let row = LogicalRect { top, bottom: top + FORMAT_ROW, ..card };
        let target = WindowTarget::ColourFormat(index);
        let (hovered, pressed) = scene.is_hot(target);
        if index > 0 {
            context.fill_rect(LogicalRect { left: row.left + 12.0, right: row.right - 12.0, bottom: row.top + 1.0, ..row }, palette.stroke_subtle)?;
        }
        let plate = LogicalRect { left: row.left + 4.0, top: row.top + 4.0, right: row.right - 4.0, bottom: row.bottom - 4.0 };
        let copied = scene.state.copied_for(format_key(index), scene.now);
        if copied == Some(false) {
            context.fill_shape(&control_plate(scene.style, plate, 6.0), Fill::Solid(palette.accent_wash_strong))?;
        } else if colour.is_some() && (hovered || pressed) {
            let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
            context.fill_shape(&control_plate(scene.style, plate, 6.0), Fill::Solid(fill))?;
        }
        let label = LogicalRect { left: row.left + 12.0, right: row.left + 46.0, ..row };
        context.draw_text(scene.catalog.text(name), TextStyle::Label, label, palette.text_tertiary, TextAlignment::Leading)?;
        let value = LogicalRect { left: row.left + 48.0, right: row.right - 52.0, ..row };
        match colour {
            Some(colour) => context.draw_text(&colour_in_format(format, colour), TextStyle::Body, value, palette.text_primary, TextAlignment::Leading)?,
            None => context.draw_text(scene.catalog.text(HISTORY_NONE), TextStyle::Body, value, palette.text_tertiary, TextAlignment::Leading)?,
        }
        if colour.is_some() && format == chosen {
            let tick = rect(row.right - 48.0, row.top + 12.0, row.right - 36.0, row.top + 24.0);
            context.stroke_glyph(&CHECK, tick, palette.text_tertiary, scene.finish())?;
        }
        let ink = match (colour.is_some(), hovered, copied) {
            (_, _, Some(true)) => palette.status_critical,
            (false, ..) => palette.text_disabled,
            (true, true, _) => palette.text_primary,
            (true, false, _) => palette.text_tertiary,
        };
        context.stroke_glyph(&DUPLICATE, rect(row.right - 32.0, row.top + 10.0, row.right - 16.0, row.top + 26.0), ink, scene.finish())?;
        if scene.shows_focus(target) {
            draw_focus_ring(context, palette, scene.style, row, scene.corner())?;
        }
        if colour.is_some() {
            drawn.hits.push((row, target));
        }
    }
    Ok(())
}

/// The contrast card: the specimen, Swap, and under them the ratio and the
/// three levels. Before any colour it holds the control's colours and a dash.
fn draw_contrast(context: &mut RenderContext<'_>, scene: &Scene<'_>, parts: &DockParts, colour: Option<HexColour>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let partner = colour.map(|colour| partner_of(colour, scene.state.against_colour()));
    let specimen = parts.specimen;
    context.fill_shape(&scene.shape(specimen), Fill::Solid(partner.map_or(palette.surface_control, paint)))?;
    context.outline_shape(&scene.shape(specimen), palette.stroke_subtle)?;
    let ink = colour.map_or(palette.text_disabled, paint);
    let heading = LogicalRect { left: specimen.left + 12.0, right: specimen.left + 52.0, ..specimen };
    context.draw_text(scene.catalog.text(HISTORY_SAMPLE), TextStyle::Heading, heading, ink, TextAlignment::Leading)?;
    let words = LogicalRect { left: specimen.left + 54.0, right: specimen.right - SWAP_CELL - 2.0 * SWAP_INSET + 4.0, ..specimen };
    context.draw_text(scene.catalog.text(HISTORY_READABLE), TextStyle::Body, words, ink, TextAlignment::Leading)?;
    let (Some(colour), Some(partner)) = (colour, partner) else {
        let dash = rect(parts.inner.0, parts.ratio_top, parts.inner.1, parts.ratio_top + RATIO_LINE);
        return context.draw_text(scene.catalog.text(HISTORY_NONE), TextStyle::BarValue, dash, palette.text_tertiary, TextAlignment::Leading);
    };
    draw_swap(context, scene, specimen, drawn)?;
    draw_marks(context, scene, parts, colour, partner)
}

/// Swap: the colour set against becomes the one shown.
fn draw_swap(context: &mut RenderContext<'_>, scene: &Scene<'_>, specimen: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let target = WindowTarget::ColourSwap;
    let top = specimen.top + (specimen.height() - SWAP_CELL) / 2.0;
    let cell = rect(specimen.right - SWAP_INSET - SWAP_CELL, top, specimen.right - SWAP_INSET, top + SWAP_CELL);
    let (hovered, pressed) = scene.is_hot(target);
    let fill = if pressed { palette.surface_pressed } else if hovered { palette.plate_hover } else { palette.surface_control };
    context.fill_shape(&control_plate(scene.style, cell, 6.0), Fill::Solid(fill))?;
    context.stroke_glyph(&SWAP, centred_box(cell, 16.0), palette.text_primary, scene.finish())?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, cell, scene.corner())?;
    }
    drawn.hits.push((cell, target));
    Ok(())
}

/// The ratio, then Body text, Large text and Stricter level, each with a tick
/// when passed and a cross when not, wrapping onto a second line when they do
/// not fit the column.
fn draw_marks(context: &mut RenderContext<'_>, scene: &Scene<'_>, parts: &DockParts, colour: HexColour, partner: HexColour) -> Result<(), RenderError> {
    let (palette, marks) = (scene.palette, marks_between(colour, partner));
    let (side, end) = parts.inner;
    let ratio = scene.catalog.fill(HISTORY_RATIO, [&scene.catalog.decimal_text(&marks.shown())]);
    let (mut left, mut top) = (side, parts.ratio_top);
    let width = context.measure_text(&ratio, TextStyle::BarValue).width.ceil();
    context.draw_text(&ratio, TextStyle::BarValue, rect(left, top, left + width, top + RATIO_LINE), palette.text_primary, TextAlignment::Leading)?;
    left += width + 12.0;
    for (name, passed) in [(HISTORY_BODY_TEXT, marks.body_text), (HISTORY_LARGE_TEXT, marks.large_text), (HISTORY_STRICTER, marks.stricter)] {
        let text = scene.catalog.text(name);
        let text_width = context.measure_text(text, TextStyle::Caption).width.ceil();
        let whole = 16.0 + text_width;
        if left + whole > end && left > side {
            (left, top) = (side, top + RATIO_LINE);
        }
        let ink = if passed { palette.text_secondary } else { palette.status_critical };
        let glyph = if passed { &CHECK } else { &CLOSE };
        context.stroke_glyph(glyph, rect(left, top + 3.0, left + 12.0, top + 15.0), ink, scene.finish())?;
        let label = rect(left + 16.0, top, left + 16.0 + text_width + 2.0, top + RATIO_LINE);
        context.draw_text(text, TextStyle::Caption, label, ink, TextAlignment::Leading)?;
        left += whole + 12.0;
    }
    Ok(())
}

/// The format the card's row `index` copies.
pub(in crate::ui) fn format_at(index: usize) -> Option<CopyFormat> {
    FORMATS.get(index).map(|(format, _)| *format)
}
