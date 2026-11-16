//! The instrument bar a screen tool shows on the screen under the pointer,
//! and the hint under it. The bar is the bar popup family's plate, 44 DIP
//! tall: segmented choices (an option may carry a glyph; a small choice is
//! 24 DIP tall), dividers, toggles that show on in the accent, icon
//! buttons, a chip of a swatch and its value, and a recording's parts (its
//! Record button, toggles that say their state, a size in words), 8 DIP
//! apart.
//! The hint under it is `hint_list`'s: the tool's keys, or a warning. A
//! toggle or a button may carry a tip, which the bar keeps beside its place
//! for the tool to show on a rest. The bar knows its parts only by their
//! place: what each one does is the tool's.

// -- Crate Imports --
use super::bar_parts::{draw_chip, draw_choice, draw_menu_button, finish};
use super::bar_state::{BarControl, BarPlaced};
use super::hint_list::{ALL_KEYS, BarHint, draw_hint, place_hint};
use super::record_parts::{RECORD_DOT, draw_record_button, draw_switch};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_icon_button};

/// The bar's height and padding, the room between parts, a button's side,
/// and a divider's height.
pub(in crate::ui) const HEIGHT: f32 = 44.0;
const PADDING: f32 = 6.0;
const GAP: f32 = 8.0;
const BUTTON: f32 = 32.0;
const DIVIDER: f32 = 20.0;
/// A choice's track inset and the gap between its options; an option's
/// padding, plain and small, and the glyph and its gap before the label; and
/// the room each side of a chip's content.
const INSET: f32 = 2.0;
const OPTION_GAP: f32 = 2.0;
pub(super) const OPTION_PADDING: (f32, f32) = (12.0, 8.0);
pub(super) const OPTION_GLYPH: f32 = 16.0;
pub(super) const GLYPH_GAP: f32 = 6.0;
pub(super) const TEXT_PADDING: f32 = 6.0;
/// A chip's swatch and the gap after it.
pub(super) const CHIP_SWATCH: f32 = 16.0;
pub(super) const CHIP_GAP: f32 = 6.0;
/// A menu button's chevron.
pub(super) const CHEVRON: f32 = 12.0;

/// One part of the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum BarPart<'a> {
    /// A segmented choice: each option's glyph and label, the one chosen,
    /// whether it is the small kind, and the option that cannot be taken
    /// now, drawn dim and taking no click.
    Choice { options: &'a [(Option<&'static Glyph>, &'a str)], chosen: usize, small: bool, disabled: Option<usize> },
    /// A button that opens a menu under it: its glyph, its words and whether
    /// the menu is open.
    Menu { glyph: &'static Glyph, label: &'a str, open: bool },
    Divider,
    /// A glyph button that stays on or off, with its tip.
    Toggle { glyph: &'static Glyph, on: bool, tip: &'a str },
    /// A glyph button, its glyph `side` DIPs, with its tip.
    Button { glyph: &'static Glyph, side: f32, tip: &'a str },
    /// A colour's swatch and its value in words.
    Chip { swatch: (u8, u8, u8), text: &'a str },
    /// The accent button that takes the held area: its glyph, or the record
    /// dot with none, and its words; dim and taking no click while it cannot.
    Record { label: &'a str, glyph: Option<&'static Glyph>, disabled: bool },
    /// A toggle with its glyph, its words and the word for its state, on in
    /// the accent; dim and taking no click while it cannot turn.
    Switch { glyph: &'static Glyph, label: &'a str, state: &'a str, on: bool, disabled: bool },
    /// Words in the secondary ink, such as a size.
    Words { text: &'a str },
}

/// The bar as a tool shows it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct InstrumentBar<'a> {
    pub(in crate::ui) parts: &'a [BarPart<'a>],
    pub(in crate::ui) hint: BarHint<'a>,
    pub(in crate::ui) hovered: Option<BarControl>,
    pub(in crate::ui) pressed: Option<BarControl>,
}

pub(super) fn option_style(small: bool) -> TextStyle {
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
        BarPart::Menu { label, .. } => {
            let words = context.measure_text(label, TextStyle::Body).width.ceil();
            (OPTION_PADDING.1 * 2.0 + OPTION_GLYPH + GLYPH_GAP * 2.0 + words + CHEVRON, BUTTON)
        }
        BarPart::Divider => (context.dpi_scale().device_pixel(), DIVIDER),
        BarPart::Chip { text, .. } => {
            let words = context.measure_text(text, TextStyle::Caption).width.ceil();
            (TEXT_PADDING * 2.0 + CHIP_SWATCH + CHIP_GAP + words, 32.0)
        }
        BarPart::Toggle { .. } | BarPart::Button { .. } => (BUTTON, BUTTON),
        BarPart::Record { label, glyph, .. } => {
            let words = context.measure_text(label, TextStyle::BodyStrong).width.ceil();
            let mark = if glyph.is_some() { OPTION_GLYPH } else { RECORD_DOT };
            (OPTION_PADDING.0 * 2.0 + mark + GLYPH_GAP + words, BUTTON)
        }
        BarPart::Switch { label, state, .. } => {
            let words = context.measure_text(label, TextStyle::Caption).width + context.measure_text(state, TextStyle::Caption).width;
            (OPTION_PADDING.1 * 2.0 + OPTION_GLYPH + GLYPH_GAP * 2.0 + words.ceil(), BUTTON)
        }
        BarPart::Words { text } => (TEXT_PADDING * 2.0 + context.measure_text(text, TextStyle::Caption).width.ceil(), BUTTON),
    }
}

/// The plate's width for `parts`, its padding included.
pub(in crate::ui) fn bar_width(context: &RenderContext<'_>, parts: &[BarPart<'_>]) -> f32 {
    let widths: Vec<f32> = parts.iter().map(|part| part_size(context, part).0).collect();
    let gaps = GAP * widths.len().saturating_sub(1) as f32;
    (widths.iter().sum::<f32>() + gaps + PADDING * 2.0).ceil()
}

/// Lay the bar out centred at the top of `work_area`, `top_gap` under it, and
/// its hint under the plate.
pub(in crate::ui) fn place_bar(
    context: &RenderContext<'_>,
    bar: &InstrumentBar<'_>,
    work_area: LogicalRect,
    top_gap: f32,
) -> BarPlaced {
    let sizes: Vec<(f32, f32)> = bar.parts.iter().map(|part| part_size(context, part)).collect();
    let width = bar_width(context, bar.parts);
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
            BarPart::Menu { .. } | BarPart::Record { disabled: false, .. } | BarPart::Switch { disabled: false, .. } => {
                placed.controls.push((BarControl { part: index, option: 0 }, bounds));
            }
            BarPart::Divider | BarPart::Chip { .. } | BarPart::Record { .. } | BarPart::Switch { .. } | BarPart::Words { .. } => {}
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
    let measure = |text: &str, style: TextStyle| context.measure_text(text, style).width;
    let (hint, laid) = place_hint(&measure, &bar.hint, plate, work_area.width());
    if let Some(link) = laid.link {
        placed.controls.push((ALL_KEYS, link));
    }
    BarPlaced { hint, laid, ..placed }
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
            BarPart::Choice { options, chosen, small, disabled } => {
                let ours = placed.controls.iter().filter(|(control, _)| control.part == index);
                let boxes: Vec<LogicalRect> = ours.map(|(_, bounds)| *bounds).collect();
                let option_look = |option| match disabled == Some(option) {
                    true => PressLook { hovered: false, pressed: false, disabled: true },
                    false => look(BarControl { part: index, option }),
                };
                draw_choice(context, (palette, style), (*bounds, &boxes), (options, chosen, small), option_look)?;
            }
            BarPart::Menu { glyph, label, open } => {
                draw_menu_button(context, (palette, style), *bounds, (glyph, label, open), look(control))?;
            }
            BarPart::Divider => {
                let middle = (bounds.top + bounds.bottom) / 2.0;
                let line = LogicalRect { top: middle - DIVIDER / 2.0, bottom: middle + DIVIDER / 2.0, ..*bounds };
                context.fill_rect(line, palette.stroke_subtle)?;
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
            BarPart::Record { label, glyph, disabled } => {
                let look = PressLook { disabled, ..look(control) };
                draw_record_button(context, (palette, style), *bounds, (label, glyph), look)?;
            }
            BarPart::Switch { glyph, label, state, on, disabled } => {
                let look = PressLook { disabled, ..look(control) };
                draw_switch(context, (palette, style), *bounds, (glyph, label, state, on), look)?;
            }
            BarPart::Words { text } => {
                let words = LogicalRect { left: bounds.left + TEXT_PADDING, right: bounds.right - TEXT_PADDING, ..*bounds };
                context.draw_text(text, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
            }
        }
    }
    draw_hint(context, (palette, style), &bar.hint, (placed, bar.hovered == Some(ALL_KEYS)))
}

