//! The instrument bar a screen tool shows on the screen under the pointer,
//! and the hint under it. The bar is the bar popup family's plate, 44 DIP
//! tall: segmented choices (an option may carry a glyph; a small choice is
//! 24 DIP tall), dividers, toggles that show on in the accent, and icon
//! buttons, 8 DIP apart. The hint is one line on a contrast plate 6 DIP
//! under it, in the primary ink when it warns. The bar knows its parts only
//! by their place: what each one does is the tool's.

// -- Crate Imports --
use super::contrast_plate::draw_contrast_plate;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_corner_ticks, draw_icon_button};

/// The bar's height and padding, the room between parts, a button's side,
/// a divider's height, the hint's height, padding and gap under the bar,
/// and the room its shadow takes round it.
const HEIGHT: f32 = 44.0;
const PADDING: f32 = 6.0;
const GAP: f32 = 8.0;
const BUTTON: f32 = 32.0;
const DIVIDER: f32 = 20.0;
const HINT_HEIGHT: f32 = 24.0;
const HINT_PADDING: f32 = 8.0;
const HINT_GAP: f32 = 6.0;
const SHADOW_ROOM: f32 = 12.0;
/// A choice's track inset and the gap between its options; an option's
/// padding, plain and small, and the glyph and its gap before the label.
const INSET: f32 = 2.0;
const OPTION_GAP: f32 = 2.0;
const OPTION_PADDING: (f32, f32) = (12.0, 8.0);
const OPTION_GLYPH: f32 = 16.0;
const GLYPH_GAP: f32 = 6.0;

/// One part of the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum BarPart<'a> {
    /// A segmented choice: each option's glyph and label, the one chosen,
    /// and whether it is the small kind.
    Choice { options: &'a [(Option<&'static Glyph>, &'a str)], chosen: usize, small: bool },
    Divider,
    /// A glyph button that stays on or off.
    Toggle { glyph: &'static Glyph, on: bool },
    /// A glyph button, its glyph `side` DIPs.
    Button { glyph: &'static Glyph, side: f32 },
}

/// A control the pointer can be on: a part by its place on the bar, and an
/// option of a choice (0 for any other part).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct BarControl {
    pub(in crate::ui) part: usize,
    pub(in crate::ui) option: usize,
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

/// Where the bar's plate, hint and controls sit, in the overlay's DIPs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct BarPlaced {
    pub(in crate::ui) plate: LogicalRect,
    pub(in crate::ui) hint: LogicalRect,
    parts: Vec<LogicalRect>,
    controls: Vec<(BarControl, LogicalRect)>,
}

impl BarPlaced {
    /// The control under `point`.
    pub(in crate::ui) fn control_at(&self, point: LogicalPoint) -> Option<BarControl> {
        self.controls.iter().find(|(_, bounds)| bounds.contains(point)).map(|(control, _)| *control)
    }

    /// Everything the bar paints, its shadow included.
    pub(in crate::ui) fn bounds(&self) -> LogicalRect {
        LogicalRect {
            left: self.plate.left.min(self.hint.left) - SHADOW_ROOM,
            top: self.plate.top - SHADOW_ROOM,
            right: self.plate.right.max(self.hint.right) + SHADOW_ROOM,
            bottom: self.hint.bottom + SHADOW_ROOM,
        }
    }
}

#[cfg(test)]
impl BarPlaced {
    /// A bar holding `controls`, its plate round them all.
    pub(in crate::ui) fn with_controls(controls: Vec<(BarControl, LogicalRect)>) -> BarPlaced {
        let plate = controls.iter().fold(LogicalRect::default(), |plate, (_, bounds)| LogicalRect {
            right: plate.right.max(bounds.right),
            bottom: plate.bottom.max(bounds.bottom),
            ..plate
        });
        BarPlaced { plate, controls, ..BarPlaced::default() }
    }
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
            BarPart::Divider => {}
            BarPart::Toggle { .. } | BarPart::Button { .. } => {
                placed.controls.push((BarControl { part: index, option: 0 }, bounds));
            }
        }
        placed.parts.push(bounds);
        left += part_width + GAP;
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
            BarPart::Toggle { glyph, on: true } => {
                context.fill_shape(&control_plate(style, *bounds, 6.0), Fill::Solid(palette.accent_wash))?;
                context.stroke_glyph(glyph, centred_box(*bounds, OPTION_GLYPH), palette.accent, finish(style))?;
            }
            BarPart::Toggle { glyph, on: false } => {
                let ink = (glyph, OPTION_GLYPH, palette.text_secondary);
                draw_icon_button(context, palette, style, *bounds, ink, look(control))?;
            }
            BarPart::Button { glyph, side } => {
                draw_icon_button(context, palette, style, *bounds, (glyph, side, palette.text_secondary), look(control))?;
            }
        }
    }
    draw_contrast_plate(context, palette, style, placed.hint)?;
    let ink = if bar.warn { palette.text_primary } else { palette.text_secondary };
    context.draw_text(bar.hint, TextStyle::Caption, placed.hint, ink, TextAlignment::Center)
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
