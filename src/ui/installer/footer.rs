//! The installer window's footer: a 56 DIP band under a hairline, with the
//! language switch or the reason Cancel is off at its start and the buttons
//! at its end, the primary last. An open confirm takes the band: its
//! question over its two buttons, the one that acts at half strength until
//! it arms. The footer never scrolls; the body ends at its top.

// -- Crate Imports --
use super::InstallerView;
use super::confirm::confirm_words;
use super::page::{FooterStart, PageSpec};
use super::target::Target;
use crate::config::BarStyle;
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, ButtonState, SegmentedLook, button_width, draw_button, draw_segmented, wrap,
};

/// The band's height, its side insets and the gap between its buttons.
const FOOTER_HEIGHT: f32 = 56.0;
const FOOTER_INSET: f32 = 32.0;
const BUTTON_GAP: f32 = 8.0;
/// An open confirm's padding above and below, and its question's lines.
const CONFIRM_PADDING: f32 = 14.0;
const QUESTION_LINE: f32 = 20.0;
const SEGMENTED_HEIGHT: f32 = 32.0;

/// The languages the switch offers, each named in its own.
pub(super) fn language_choices() -> Vec<(&'static str, &'static str)> {
    offered_languages().filter_map(|tag| Catalog::bundled(tag).map(|catalog| (tag, catalog.name()))).collect()
}

impl InstallerView {
    /// Draw the footer, recording its targets. Returns its top.
    pub(super) fn draw_footer(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        spec: &PageSpec,
    ) -> Result<f32, RenderError> {
        let width = self.size.width;
        let room = width - FOOTER_INSET * 2.0;
        let question_lines = self.confirm.as_ref().map(|(id, _)| {
            let words = confirm_words(*id, &self.model, self.catalog);
            let body = |text: &str| context.measure_text(text, TextStyle::Body).width;
            (wrap(&body, &words.question, room), words)
        });
        let height = match &question_lines {
            Some((lines, _)) => CONFIRM_PADDING * 2.0 + lines.len() as f32 * QUESTION_LINE + BUTTON_GAP + BUTTON_HEIGHT,
            None => FOOTER_HEIGHT,
        };
        let top = self.size.height - height;
        let band = LogicalRect { top, ..self.bounds() };
        context.fill_rect(band, palette.surface_base)?;
        let scale = context.dpi_scale();
        let hairline = LogicalRect { bottom: scale.snap(top) + scale.device_pixel(), top: scale.snap(top), ..band };
        context.fill_rect(hairline, self.divider_ink(palette))?;
        match question_lines {
            Some((lines, words)) => {
                for (index, text) in lines.iter().enumerate() {
                    let line_top = top + CONFIRM_PADDING + index as f32 * QUESTION_LINE;
                    let bounds = LogicalRect {
                        left: FOOTER_INSET,
                        top: line_top,
                        right: width - FOOTER_INSET,
                        bottom: line_top + QUESTION_LINE,
                    };
                    context.draw_text(text, TextStyle::Body, bounds, palette.text_primary, TextAlignment::Leading)?;
                }
                let buttons_top = top + CONFIRM_PADDING + lines.len() as f32 * QUESTION_LINE + BUTTON_GAP;
                let armed = self.confirm.as_ref().is_some_and(|(_, arming)| arming.arms_at().is_none());
                let yes_width = button_width(context, &words.yes, false);
                let yes = LogicalRect {
                    left: FOOTER_INSET,
                    top: buttons_top,
                    right: FOOTER_INSET + yes_width,
                    bottom: buttons_top + BUTTON_HEIGHT,
                };
                self.draw_confirm_yes(context, palette, yes, &words.yes, armed)?;
                let no_width = button_width(context, &words.no, false);
                let no = LogicalRect { left: yes.right + BUTTON_GAP, right: yes.right + BUTTON_GAP + no_width, ..yes };
                self.draw_footer_button(context, palette, no, (&words.no, ButtonKind::Plain, false), Target::ConfirmNo)?;
            }
            None => self.draw_footer_band(context, palette, spec, top)?,
        }
        Ok(top)
    }

    /// The band's start and its buttons.
    fn draw_footer_band(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        spec: &PageSpec,
        top: f32,
    ) -> Result<(), RenderError> {
        let width = self.size.width;
        let center = top + FOOTER_HEIGHT / 2.0;
        let mut right = width - FOOTER_INSET;
        let mut placed = Vec::new();
        for button in spec.buttons.iter().rev() {
            let button_width = button_width(context, &button.label, false);
            let bounds = LogicalRect {
                left: right - button_width,
                top: center - BUTTON_HEIGHT / 2.0,
                right,
                bottom: center + BUTTON_HEIGHT / 2.0,
            };
            right = bounds.left - BUTTON_GAP;
            placed.push((bounds, button));
        }
        for (bounds, button) in placed.into_iter().rev() {
            let target = Target::Button(button.id);
            self.draw_footer_button(context, palette, bounds, (&button.label, button.kind, button.disabled), target)?;
        }
        match &spec.start {
            FooterStart::None => Ok(()),
            FooterStart::Language => self.draw_language_switch(context, palette, center),
            FooterStart::Reason(words) => {
                let hexagon = Shape::Hexagon {
                    bounds: LogicalRect {
                        left: FOOTER_INSET,
                        top: center - 6.0,
                        right: FOOTER_INSET + 10.0,
                        bottom: center + 6.0,
                    },
                    point_depth: 3.0,
                    axis: ShapeAxis::Vertical,
                };
                context.outline_shape(&hexagon, palette.text_tertiary)?;
                let bounds = LogicalRect {
                    left: FOOTER_INSET + 20.0,
                    top: center - 8.0,
                    right: right - 16.0,
                    bottom: center + 8.0,
                };
                context.draw_text(words, TextStyle::Caption, bounds, palette.text_secondary, TextAlignment::Leading)
            }
        }
    }

    /// The language switch: each language named in its own, the shown one
    /// chosen.
    fn draw_language_switch(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        center: f32,
    ) -> Result<(), RenderError> {
        let choices = language_choices();
        let labels: Vec<&str> = choices.iter().map(|(_, name)| *name).collect();
        let chosen = choices.iter().position(|(tag, _)| *tag == self.catalog.tag());
        let hovered = match self.hover {
            Some(Target::Language(index)) => Some(index),
            _ => None,
        };
        let look = SegmentedLook { labels: &labels, chosen, hovered, disabled: false };
        let bounds = LogicalRect {
            left: FOOTER_INSET,
            top: center - SEGMENTED_HEIGHT / 2.0,
            right: self.size.width / 2.0,
            bottom: center + SEGMENTED_HEIGHT / 2.0,
        };
        let boxes = draw_segmented(context, palette, self.style, bounds, &look)?;
        for (index, option) in boxes.into_iter().enumerate() {
            self.hits.push((option, Target::Language(index)));
        }
        Ok(())
    }

    /// One footer button, recorded as `target`.
    fn draw_footer_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (label, kind, disabled): (&str, ButtonKind, bool),
        target: Target,
    ) -> Result<(), RenderError> {
        let state = ButtonState {
            hovered: self.hover == Some(target),
            pressed: self.pressed == Some(target),
            disabled,
            small: false,
        };
        draw_button(context, palette, self.style, bounds, label, kind, state)?;
        if !disabled {
            self.hits.push((bounds, target));
        }
        Ok(())
    }

    /// The button that acts: the critical one, at half strength until the
    /// confirm arms.
    fn draw_confirm_yes(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        armed: bool,
    ) -> Result<(), RenderError> {
        if armed {
            return self.draw_footer_button(context, palette, bounds, (label, ButtonKind::Critical, false), Target::ConfirmYes);
        }
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Rect(bounds),
        };
        let ink = palette.status_critical.with_alpha(palette.status_critical.alpha * 0.5);
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape, ink)?;
        context.draw_text(label, TextStyle::Caption, bounds, ink, TextAlignment::Center)?;
        self.hits.push((bounds, Target::ConfirmYes));
        Ok(())
    }
}
