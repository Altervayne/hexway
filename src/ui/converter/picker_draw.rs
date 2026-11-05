//! Drawing the unit picker: the raised sheet over the right column (premium a
//! rounded plate, console a chamfered one), the lines of the open kind under
//! their group headers, the unit shown marked with the accent, the unit
//! highlighted or under the pointer washed, the marks at each line's end, a
//! scroll thumb and the jump chip with the letters typed. Every line answers a
//! press, and so does the sheet around them, so nothing under it does.

// -- Crate Imports --
use super::marks::{draw_marks, marks_width};
use super::picker::{Picker, PickerLine, SHEET_PADDING, sheet_rect};
use super::window::{ConverterTarget, Drawn, Scene};
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::copy::console_upper;
use crate::ui::start::converter_core::UnitRef;

const JUMP: TextKey = TextKey::new("converter.jump");

/// The sheet's corner in the premium style, and the cut of the console's.
const SHEET_RADIUS: f32 = 8.0;
const SHEET_CUT: f32 = 8.0;
/// A unit line's words start this far in; its symbol takes a column, then
/// the name; the marks end this far from the line's right edge.
const LINE_START: f32 = 14.0;
pub(super) const SYMBOL_WIDTH: f32 = 78.0;
const COLUMN_GAP: f32 = 8.0;
const LINE_END: f32 = 8.0;
/// The accent tick on the unit shown.
const TICK_LEFT: f32 = 3.0;
const TICK_WIDTH: f32 = 3.0;
const TICK_HEIGHT: f32 = 14.0;
/// A header's words start this far in; its rule runs on from them.
const HEADER_START: f32 = 10.0;
/// The scroll thumb, inset from the lines' right edge.
const THUMB_LEFT: f32 = 5.0;
const THUMB_RIGHT: f32 = 2.0;
const THUMB_MINIMUM: f32 = 32.0;
/// The jump chip: its height, the room round its words, the gap between the
/// letters and its word, and where it sits off the sheet's corner.
const CHIP_HEIGHT: f32 = 22.0;
const CHIP_PADDING: f32 = 8.0;
const CHIP_GAP: f32 = 6.0;
const CHIP_RIGHT: f32 = 14.0;
const CHIP_BOTTOM: f32 = 10.0;

/// Draw the picker, recording what answers (before everything else) and
/// where the list ended up.
pub(super) fn draw_picker(context: &mut RenderContext<'_>, scene: &Scene<'_>, picker: &Picker, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let placed = picker.placed();
    let content = placed.last().map_or(0.0, |last| last.bottom);
    let sheet = sheet_rect(scene.size.height, content);
    let list = LogicalRect {
        left: sheet.left + SHEET_PADDING,
        top: sheet.top + SHEET_PADDING,
        right: sheet.right - SHEET_PADDING,
        bottom: sheet.bottom - SHEET_PADDING,
    };
    draw_sheet(context, scene, sheet)?;
    let (scroll, limit) = picker.settled(&placed, list.height());
    let scroll = context.dpi_scale().snap(scroll).clamp(0.0, limit);
    drawn.picker = (scroll, limit, list.height());
    let mut hits = Vec::new();
    context.with_clip(list, |context| {
        for shown in &placed {
            let bounds = LogicalRect { top: list.top + shown.top - scroll, bottom: list.top + shown.bottom - scroll, ..list };
            if bounds.bottom <= list.top || bounds.top >= list.bottom {
                continue;
            }
            match shown.line {
                PickerLine::Header(key) => draw_header(context, scene, key, bounds)?,
                PickerLine::Unit(unit) => {
                    draw_unit(context, scene, picker, unit, bounds)?;
                    let seen = LogicalRect { top: bounds.top.max(list.top), bottom: bounds.bottom.min(list.bottom), ..bounds };
                    hits.push((seen, ConverterTarget::Picker(unit)));
                }
            }
        }
        Ok(())
    })?;
    if limit > 0.0 {
        let length = (list.height() * list.height() / (list.height() + limit)).max(THUMB_MINIMUM);
        let top = list.top + (list.height() - length) * (scroll / limit);
        let thumb = LogicalRect { left: list.right - THUMB_LEFT, top, right: list.right - THUMB_RIGHT, bottom: top + length };
        context.fill_shape(&Shape::RoundedRect { bounds: thumb, radius: 1.5 }, Fill::Solid(palette.stroke_strong))?;
    }
    if let Some(typed) = scene.chip {
        draw_chip(context, scene, typed, sheet)?;
    }
    hits.push((sheet, ConverterTarget::PickerSheet));
    drawn.hits.splice(0..0, hits);
    Ok(())
}

/// The sheet's plate, its shadow under it.
fn draw_sheet(context: &mut RenderContext<'_>, scene: &Scene<'_>, sheet: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let shape = match scene.style {
        BarStyle::Premium => Shape::RoundedRect { bounds: sheet, radius: SHEET_RADIUS },
        BarStyle::Console => Shape::Chamfer { bounds: sheet, cut: SHEET_CUT },
    };
    let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
    context.draw_shadow(&[shape], shadow)?;
    let fill = match scene.style {
        BarStyle::Premium => Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom },
        BarStyle::Console => Fill::Solid(palette.surface_raised),
    };
    context.fill_shape(&shape, fill)?;
    context.outline_shape(&shape, palette.stroke_strong)
}

/// A unit's line: the wash for the unit shown, the highlight or the pointer,
/// its symbol and name, and its marks.
fn draw_unit(context: &mut RenderContext<'_>, scene: &Scene<'_>, picker: &Picker, unit: UnitRef, bounds: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(ConverterTarget::Picker(unit));
    let middle = (bounds.top + bounds.bottom) / 2.0;
    if scene.state.model.unit(picker.side()) == unit {
        let wash = if pressed { palette.accent_wash_strong } else { palette.accent_wash };
        context.fill_shape(&scene.shape(bounds), Fill::Solid(wash))?;
        let tick = LogicalRect {
            left: bounds.left + TICK_LEFT,
            top: middle - TICK_HEIGHT / 2.0,
            right: bounds.left + TICK_LEFT + TICK_WIDTH,
            bottom: middle + TICK_HEIGHT / 2.0,
        };
        context.fill_shape(&Shape::RoundedRect { bounds: tick, radius: TICK_WIDTH / 2.0 }, Fill::Solid(palette.accent))?;
    } else if pressed || hovered || picker.highlighted() == Some(unit) {
        let wash = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&scene.shape(bounds), Fill::Solid(wash))?;
    }
    let symbol = unit.symbol(scene.catalog);
    let name = scene.catalog.text(unit.name());
    let right = bounds.right - LINE_END;
    let marks = marks_width(unit);
    let text_right = if marks > 0.0 { right - marks - COLUMN_GAP } else { right };
    let left = bounds.left + LINE_START;
    if symbol.to_lowercase() == name.to_lowercase() {
        let words = LogicalRect { left, right: text_right, ..bounds };
        context.draw_text(name, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
    } else {
        let column = LogicalRect { left, right: left + SYMBOL_WIDTH, ..bounds };
        context.draw_text(&symbol, TextStyle::Body, column, palette.text_primary, TextAlignment::Leading)?;
        let words = LogicalRect { left: column.right + COLUMN_GAP, right: text_right, ..bounds };
        context.draw_text(name, TextStyle::Caption, words, palette.text_tertiary, TextAlignment::Leading)?;
    }
    draw_marks(context, unit, (right, middle), (palette.text_tertiary, scene.finish()))
}

/// A group's header: its words in the label style (capitals in the console)
/// and a hairline running on from them.
fn draw_header(context: &mut RenderContext<'_>, scene: &Scene<'_>, key: TextKey, bounds: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let words = match scene.style {
        BarStyle::Premium => scene.catalog.text(key).to_owned(),
        BarStyle::Console => console_upper(scene.catalog.text(key)),
    };
    let width = context.measure_text(&words, TextStyle::Label).width.ceil();
    let text = LogicalRect { left: bounds.left + HEADER_START, right: bounds.left + HEADER_START + width, ..bounds };
    context.draw_text(&words, TextStyle::Label, text, palette.text_tertiary, TextAlignment::Leading)?;
    let pixel = context.dpi_scale().device_pixel();
    let middle = context.dpi_scale().snap((bounds.top + bounds.bottom) / 2.0);
    let rule = LogicalRect { left: text.right + COLUMN_GAP, top: middle, right: bounds.right - LINE_END, bottom: middle + pixel };
    if rule.right > rule.left {
        context.fill_rect(rule, palette.stroke_subtle)?;
    }
    Ok(())
}

/// The jump chip at the sheet's foot: the letters typed and the word for what
/// they do.
fn draw_chip(context: &mut RenderContext<'_>, scene: &Scene<'_>, typed: &str, sheet: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let word = scene.catalog.text(JUMP);
    let word_width = context.measure_text(word, TextStyle::Caption).width.ceil();
    // The letters that fit the sheet: the tail of what was typed.
    let room = sheet.width() - CHIP_RIGHT * 2.0;
    let letters_room = room - CHIP_PADDING * 2.0 - CHIP_GAP - word_width;
    let measure = |text: &str| context.measure_text(text, TextStyle::CaptionStrong).width.ceil();
    let skip = (0..typed.chars().count()).find(|&skip| measure(&typed.chars().skip(skip).collect::<String>()) <= letters_room);
    let typed: String = typed.chars().skip(skip.unwrap_or(typed.chars().count().saturating_sub(1))).collect();
    let typed = typed.as_str();
    let typed_width = measure(typed);
    let width = (CHIP_PADDING * 2.0 + typed_width + CHIP_GAP + word_width).min(room);
    let right = sheet.right - CHIP_RIGHT;
    let bottom = sheet.bottom - CHIP_BOTTOM;
    let chip = LogicalRect { left: right - width, top: bottom - CHIP_HEIGHT, right, bottom };
    let shape = match scene.style {
        BarStyle::Premium => Shape::RoundedRect { bounds: chip, radius: CHIP_HEIGHT / 2.0 },
        BarStyle::Console => Shape::Rect(chip),
    };
    context.fill_shape(&shape, Fill::Solid(palette.surface_pressed))?;
    context.outline_shape(&shape, palette.stroke_strong)?;
    let letters = LogicalRect { left: chip.left + CHIP_PADDING, right: chip.left + CHIP_PADDING + typed_width, ..chip };
    context.draw_text(typed, TextStyle::CaptionStrong, letters, palette.text_primary, TextAlignment::Leading)?;
    let said = LogicalRect { left: letters.right + CHIP_GAP, right: chip.right - CHIP_PADDING, ..chip };
    context.draw_text(word, TextStyle::Caption, said, palette.text_tertiary, TextAlignment::Leading)
}
