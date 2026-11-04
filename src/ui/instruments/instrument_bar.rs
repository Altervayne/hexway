//! The instrument bar a screen tool shows on the screen under the pointer,
//! and the hint under it. The bar is the bar popup family's plate, 44 DIP
//! tall: segmented choices (an option may carry a glyph; a small choice is
//! 24 DIP tall), dividers, a line of words, toggles that show on in the
//! accent, icon buttons, and a chip of a swatch and its value, 8 DIP apart.
//! The hint is one line on a contrast plate 6 DIP under it (none when a tool
//! has no words for it), in the primary ink when it warns. A toggle or a button may carry a tip, which
//! the bar keeps beside its place for the tool to show on a rest. The bar
//! knows its parts only by their place: what each one does is the tool's.

// -- Crate Imports --
use super::bar_state::{BarControl, BarPlaced};
use super::contrast_plate::draw_contrast_plate;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_corner_ticks, draw_icon_button};

/// The bar's height and padding, the room between parts, a button's side,
/// a divider's height, and the hint's height, padding and gap under the bar.
const HEIGHT: f32 = 44.0;
const PADDING: f32 = 6.0;
const GAP: f32 = 8.0;
const BUTTON: f32 = 32.0;
const DIVIDER: f32 = 20.0;
const HINT_HEIGHT: f32 = 24.0;
const HINT_PADDING: f32 = 8.0;
const HINT_GAP: f32 = 6.0;
/// A choice's track inset and the gap between its options; an option's
/// padding, plain and small, and the glyph and its gap before the label; and
/// the room each side of a text part's words.
const INSET: f32 = 2.0;
const OPTION_GAP: f32 = 2.0;
const OPTION_PADDING: (f32, f32) = (12.0, 8.0);
const OPTION_GLYPH: f32 = 16.0;
const GLYPH_GAP: f32 = 6.0;
const TEXT_PADDING: f32 = 6.0;
/// A chip's swatch and the gap after it.
const CHIP_SWATCH: f32 = 16.0;
const CHIP_GAP: f32 = 6.0;

/// One part of the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum BarPart<'a> {
    /// A segmented choice: each option's glyph and label, the one chosen,
    /// and whether it is the small kind.
    Choice { options: &'a [(Option<&'static Glyph>, &'a str)], chosen: usize, small: bool },
    Divider,
    /// A line of words in the bar itself, where the tool has no modes to
    /// choose.
    Text(&'a str),
    /// A glyph button that stays on or off, with its tip.
    Toggle { glyph: &'static Glyph, on: bool, tip: &'a str },
    /// A glyph button, its glyph `side` DIPs, with its tip.
    Button { glyph: &'static Glyph, side: f32, tip: &'a str },
    /// A colour's swatch and its value in words.
    Chip { swatch: (u8, u8, u8), text: &'a str },
}

/// The bar as a tool shows it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct InstrumentBar<'a> {
    pub(in crate::ui) parts: &'a [BarPart<'a>],
    pub(in crate::ui) hint: &'a str,
    pub(in crate::ui) warn: bool,
    pub(in crate::ui) hovered: Option<BarControl>,
    pub(in crate::ui) pressed: Option<BarControl>,
}

fn option_style(small: bool) -> TextStyle {
    if small { TextStyle::Caption } else { TextStyle::Body }
}

/// Each option's width in a choice.
fn option_widths(context: &RenderContext<'_>, options: &[(Option<&'static Glyph>, &str)], small: bool) -> Vec<f32> {
    let padding = if small { OPTION_PADDING.1 } else { OPTION_PADDING.0 };
    options
        .iter()
        .map(|(glyph, label)| {
            let glyph_room = if glyph.is_some() { OPTION_GLYPH + GLYPH_GAP } else { 0.0 };
            padding * 2.0 + glyph_room + context.measure_text(label, option_style(small)).width.ceil()
        })
        .collect()
}

/// Each part's width and height.
fn part_size(context: &RenderContext<'_>, part: &BarPart<'_>) -> (f32, f32) {
    match part {
        BarPart::Choice { options, small, .. } => {
            let widths = option_widths(context, options, *small);
            let gaps = OPTION_GAP * widths.len().saturating_sub(1) as f32;
            (widths.iter().sum::<f32>() + gaps + INSET * 2.0, if *small { 24.0 } else { 32.0 })
        }
        BarPart::Divider => (context.dpi_scale().device_pixel(), DIVIDER),
        BarPart::Text(words) => (context.measure_text(words, TextStyle::Caption).width.ceil() + TEXT_PADDING * 2.0, 32.0),
        BarPart::Chip { text, .. } => {
            let words = context.measure_text(text, TextStyle::Caption).width.ceil();
            (TEXT_PADDING * 2.0 + CHIP_SWATCH + CHIP_GAP + words, 32.0)
        }
        BarPart::Toggle { .. } | BarPart::Button { .. } => (BUTTON, BUTTON),
    }
}

/// Lay the bar out centred at the top of `work_area`, `top_gap` under it.
pub(in crate::ui) fn place_bar(
    context: &RenderContext<'_>,
    bar: &InstrumentBar<'_>,
    work_area: LogicalRect,
    top_gap: f32,
) -> BarPlaced {
    let sizes: Vec<(f32, f32)> = bar.parts.iter().map(|part| part_size(context, part)).collect();
    let gaps = GAP * sizes.len().saturating_sub(1) as f32;
    let width = (sizes.iter().map(|(width, _)| width).sum::<f32>() + gaps + PADDING * 2.0).ceil();
    let origin = super::placement::centred_at_top(work_area, width, top_gap);
    let plate = LogicalRect { left: origin.x, top: origin.y, right: origin.x + width, bottom: origin.y + HEIGHT };
    let middle = plate.top + HEIGHT / 2.0;
    let mut placed = BarPlaced { plate, ..BarPlaced::default() };
    let mut left = plate.left + PADDING;
    for (index, (part, (part_width, part_height))) in bar.parts.iter().zip(sizes).enumerate() {
        let (top, bottom) = (middle - part_height / 2.0, middle + part_height / 2.0);
        let bounds = LogicalRect { left, top, right: left + part_width, bottom };
        match part {
            BarPart::Choice { options, small, .. } => {
                let mut option_left = bounds.left + INSET;
                for (option, option_width) in option_widths(context, options, *small).into_iter().enumerate() {
                    let right = option_left + option_width;
                    let option_box = LogicalRect { left: option_left, right, top: top + INSET, bottom: bottom - INSET };
                    placed.controls.push((BarControl { part: index, option }, option_box));
                    option_left = right + OPTION_GAP;
                }
            }
            BarPart::Divider | BarPart::Text(_) | BarPart::Chip { .. } => {}
            BarPart::Toggle { tip, .. } | BarPart::Button { tip, .. } => {
                let control = BarControl { part: index, option: 0 };
                placed.controls.push((control, bounds));
                if !tip.is_empty() {
                    placed.tips.push((control, (*tip).to_owned()));
                }
            }
        }
        placed.parts.push(bounds);
        left += part_width + GAP;
    }
    if bar.hint.is_empty() {
        // No hint: an empty rectangle on the plate's lower edge, which
        // nothing hits and which adds no room below the plate.
        placed.hint = LogicalRect { left: plate.left, top: plate.bottom, right: plate.right, bottom: plate.bottom };
        return placed;
    }
    let hint_width = (context.measure_text(bar.hint, TextStyle::Caption).width + HINT_PADDING * 2.0).ceil();
    let hint_left = ((plate.left + plate.right - hint_width) / 2.0).round();
    let hint_top = plate.bottom + HINT_GAP;
    let hint_right = hint_left + hint_width;
    placed.hint = LogicalRect { left: hint_left, top: hint_top, right: hint_right, bottom: hint_top + HINT_HEIGHT };
    placed
}

/// Draw the bar and its hint where `placed` says.
pub(in crate::ui) fn draw_bar(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bar: &InstrumentBar<'_>,
    placed: &BarPlaced,
) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: placed.plate, radius: 8.0 },
        BarStyle::Console => Shape::Chamfer { bounds: placed.plate, cut: 6.0 },
    };
    if style == BarStyle::Premium {
        let offset = LogicalPoint { x: 0.0, y: 2.0 };
        context.draw_shadow(&[plate], Shadow { offset, blur: 8.0, color: palette.shadow_key })?;
    }
    context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
    let frame = if style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong };
    context.outline_shape(&plate, frame)?;
    let look = |control: BarControl| PressLook {
        hovered: bar.hovered == Some(control),
        pressed: bar.pressed == Some(control),
        disabled: false,
    };
    for (index, (part, bounds)) in bar.parts.iter().zip(&placed.parts).enumerate() {
        let control = BarControl { part: index, option: 0 };
        match *part {
            BarPart::Choice { options, chosen, small } => {
                let ours = placed.controls.iter().filter(|(control, _)| control.part == index);
                let boxes: Vec<LogicalRect> = ours.map(|(_, bounds)| *bounds).collect();
                let option_look = |option| look(BarControl { part: index, option });
                draw_choice(context, (palette, style), (*bounds, &boxes), (options, chosen, small), option_look)?;
            }
            BarPart::Divider => {
                let middle = (bounds.top + bounds.bottom) / 2.0;
                let line = LogicalRect { top: middle - DIVIDER / 2.0, bottom: middle + DIVIDER / 2.0, ..*bounds };
                context.fill_rect(line, palette.stroke_subtle)?;
            }
            BarPart::Text(words) => {
                let text = LogicalRect { left: bounds.left + TEXT_PADDING, right: bounds.right - TEXT_PADDING, ..*bounds };
                context.draw_text(words, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)?;
            }
            BarPart::Chip { swatch, text } => draw_chip(context, (palette, style), *bounds, (swatch, text))?,
            BarPart::Toggle { glyph, on: true, .. } => {
                context.fill_shape(&control_plate(style, *bounds, 6.0), Fill::Solid(palette.accent_wash))?;
                context.stroke_glyph(glyph, centred_box(*bounds, OPTION_GLYPH), palette.accent, finish(style))?;
            }
            BarPart::Toggle { glyph, on: false, .. } => {
                let ink = (glyph, OPTION_GLYPH, palette.text_secondary);
                draw_icon_button(context, palette, style, *bounds, ink, look(control))?;
            }
            BarPart::Button { glyph, side, .. } => {
                draw_icon_button(context, palette, style, *bounds, (glyph, side, palette.text_secondary), look(control))?;
            }
        }
    }
    if bar.hint.is_empty() {
        return Ok(());
    }
    draw_contrast_plate(context, palette, style, placed.hint)?;
    let ink = if bar.warn { palette.text_primary } else { palette.text_secondary };
    context.draw_text(bar.hint, TextStyle::Caption, placed.hint, ink, TextAlignment::Center)
}

/// A chip: a control plate holding the swatch and the value.
fn draw_chip(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    ((red, green, blue), text): ((u8, u8, u8), &str),
) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&plate, palette.stroke_subtle)?;
    let (left, middle) = (bounds.left + TEXT_PADDING, (bounds.top + bounds.bottom) / 2.0);
    let swatch = LogicalRect { left, top: middle - CHIP_SWATCH / 2.0, right: left + CHIP_SWATCH, bottom: middle + CHIP_SWATCH / 2.0 };
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: swatch, radius: 3.0 },
        BarStyle::Console => Shape::Rect(swatch),
    };
    context.fill_shape(&shape, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
    context.outline_shape(&shape, palette.stroke_strong)?;
    let words = LogicalRect { left: swatch.right + CHIP_GAP, right: bounds.right - TEXT_PADDING, ..bounds };
    context.draw_text(text, TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)
}

fn finish(style: BarStyle) -> GlyphFinish {
    match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    }
}

/// A choice's track, its chosen option on the pressed plate, each option's
/// glyph and label.
fn draw_choice(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (track, boxes): (LogicalRect, &[LogicalRect]),
    (options, chosen, small): (&[(Option<&'static Glyph>, &str)], usize, bool),
    look: impl Fn(usize) -> PressLook,
) -> Result<(), RenderError> {
    let shape = |bounds: LogicalRect, radius: f32| match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&shape(track, 6.0), Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape(track, 6.0), palette.stroke_subtle)?;
    let padding = if small { OPTION_PADDING.1 } else { OPTION_PADDING.0 };
    for (index, ((glyph, label), option)) in options.iter().zip(boxes).enumerate() {
        let state = look(index);
        let plate = match (index == chosen, state.hovered || state.pressed) {
            (true, _) => Some(palette.surface_pressed),
            (false, true) => Some(palette.plate_hover),
            (false, false) => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&shape(*option, 4.0), Fill::Solid(plate))?;
        }
        if index == chosen && style == BarStyle::Console {
            draw_corner_ticks(context, palette, *option)?;
        }
        let ink = if index == chosen || state.hovered { palette.text_primary } else { palette.text_secondary };
        let mut text = LogicalRect { left: option.left + padding, right: option.right - padding, ..*option };
        if let Some(glyph) = glyph {
            let (middle, half) = ((option.top + option.bottom) / 2.0, OPTION_GLYPH / 2.0);
            let glyph_box =
                LogicalRect { left: text.left, top: middle - half, right: text.left + OPTION_GLYPH, bottom: middle + half };
            context.stroke_glyph(glyph, glyph_box, ink, finish(style))?;
            text.left += OPTION_GLYPH + GLYPH_GAP;
        }
        context.draw_text(label, option_style(small), text, ink, TextAlignment::Leading)?;
    }
    Ok(())
}
