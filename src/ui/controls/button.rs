//! The button: a 28 DIP plate with its label, plain or critical; the small
//! one is 24 tall. Console squares it. Hovered, pressed and disabled
//! each have their own colours, never a wash.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

pub(in crate::ui) const BUTTON_HEIGHT: f32 = 28.0;
pub(in crate::ui) const SMALL_BUTTON_HEIGHT: f32 = 24.0;

/// What kind of button it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ButtonKind {
    Plain,
    /// Plain, with its outline and label in the critical colour: the button
    /// that ends something.
    Critical,
    /// Filled with the accent: the one choice a moment asks for.
    Accent,
}

/// One button's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct ButtonState {
    pub(in crate::ui) hovered: bool,
    pub(in crate::ui) pressed: bool,
    pub(in crate::ui) disabled: bool,
    pub(in crate::ui) small: bool,
}

/// The width a button with `label` takes.
pub(in crate::ui) fn button_width(context: &RenderContext<'_>, label: &str, small: bool) -> f32 {
    let padding = if small { 8.0 } else { 12.0 };
    (context.measure_text(label, TextStyle::Caption).width + padding * 2.0).ceil()
}

/// Draw a button at `bounds`.
pub(in crate::ui) fn draw_button(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    label: &str,
    kind: ButtonKind,
    state: ButtonState,
) -> Result<(), RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 6.0,
        },
        BarStyle::Console => Shape::Rect(bounds),
    };
    let (fill, outline, ink, text_style) = if state.disabled {
        (
            palette.surface_raised,
            palette.stroke_subtle,
            palette.text_disabled,
            TextStyle::Caption,
        )
    } else {
        match kind {
            ButtonKind::Plain | ButtonKind::Critical => {
                let fill = if state.pressed {
                    palette.surface_pressed
                } else if state.hovered {
                    palette.plate_hover
                } else {
                    palette.surface_control
                };
                let (outline, ink) = if kind == ButtonKind::Critical {
                    (palette.written.critical, palette.written.critical)
                } else {
                    (palette.stroke_strong, palette.text_primary)
                };
                (fill, outline, ink, TextStyle::Caption)
            }
            ButtonKind::Accent => {
                let fill = if state.pressed {
                    palette.accent_pressed
                } else if state.hovered {
                    palette.accent_hover
                } else {
                    palette.accent
                };
                (fill, fill, palette.on_accent, TextStyle::CaptionStrong)
            }
        }
    };
    context.fill_shape(&shape, Fill::Solid(fill))?;
    context.outline_shape(&shape, outline)?;
    context.draw_text(label, text_style, bounds, ink, TextAlignment::Center)
}
