//! The accent's verdict on both grounds, drawn under its sliders: a line per
//! ground with the accent as that ground draws it, the raised surface it is
//! measured on, and the contrast between them, in the critical colour where
//! the guards refuse it.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::GroundVerdict;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};

/// One verdict's line, and the gap above the two.
const VERDICT_LINE: f32 = 22.0;
const VERDICT_GAP: f32 = 4.0;
/// The ground's name past the accent's hexagon, then the colours and the
/// ratio after them.
const DOT_SIDE: f32 = 12.0;
const NAME_LEFT: f32 = 20.0;
const NAME_WIDTH: f32 = 88.0;
const RATIO_WIDTH: f32 = 64.0;

/// The verdicts' whole height.
pub(super) const VERDICTS_HEIGHT: f32 = VERDICT_GAP + VERDICT_LINE * 2.0;

impl SettingsView {
    /// Draw the accent's verdict on the dark ground, then the light one, in
    /// `bounds`.
    pub(super) fn draw_verdicts(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let names = [copy::ON_DARK, copy::ON_LIGHT];
        let verdicts = self.model.colours.verdicts;
        for (index, (verdict, name)) in verdicts.iter().zip(names).enumerate() {
            let top = bounds.top + VERDICT_GAP + index as f32 * VERDICT_LINE;
            let line = LogicalRect {
                top,
                bottom: top + VERDICT_LINE,
                ..bounds
            };
            self.draw_verdict(context, palette, line, (verdict, name))?;
        }
        Ok(())
    }

    fn draw_verdict(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
        (verdict, name): (&GroundVerdict, crate::locale::TextKey),
    ) -> Result<(), RenderError> {
        let middle = (line.top + line.bottom) / 2.0;
        let dot = Shape::Hexagon {
            bounds: LogicalRect {
                left: line.left,
                top: middle - DOT_SIDE / 2.0,
                right: line.left + DOT_SIDE,
                bottom: middle + DOT_SIDE / 2.0,
            },
            point_depth: 3.0,
            axis: ShapeAxis::Horizontal,
        };
        context.fill_shape(&dot, Fill::Solid(verdict.drawn.to_color()))?;
        context.outline_shape(&dot, palette.stroke_subtle)?;
        let label = LogicalRect {
            left: line.left + NAME_LEFT,
            right: line.left + NAME_WIDTH,
            ..line
        };
        context.draw_text(self.catalog.text(name), TextStyle::Caption, label, palette.text_secondary, TextAlignment::Leading)?;
        let hex = |colour: crate::render::theme::Rgb8| format!("#{:02X}{:02X}{:02X}", colour.red, colour.green, colour.blue);
        let pair = self.catalog.fill(copy::VERDICT_ON, [&hex(verdict.drawn), &hex(verdict.raised)]);
        let colours = LogicalRect {
            left: label.right,
            right: line.right - RATIO_WIDTH,
            ..line
        };
        context.draw_text(&pair, TextStyle::Caption, colours, palette.text_primary, TextAlignment::Leading)?;
        let ratio = self.catalog.decimal_text(&format!("{:.1}", verdict.ratio));
        let ink = if verdict.passes { palette.text_secondary } else { palette.status_critical };
        let figure = LogicalRect {
            left: colours.right,
            ..line
        };
        context.draw_text(&self.catalog.fill(copy::CHECK_RATIO, [&ratio]), TextStyle::BarValue, figure, ink, TextAlignment::Trailing)
    }
}
