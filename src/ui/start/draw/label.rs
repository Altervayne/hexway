//! A label on the page, in the page header's grammar (`label_layout`): its
//! lines in the Label style and secondary ink, the console's "// " lead in
//! tertiary ink and its words in capitals, and the corridor hairline beside
//! them, or across the whole label when it holds no text. No plate, no veil,
//! no press: a heading, not a button. In edit mode its cells are outlined so
//! a divider or a short label can be seen and grabbed.

// -- Crate Imports --
use crate::config::{BarStyle, StartLabel};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::start::Start;
use crate::ui::start::label_layout::{LINE, label_layout};

/// The console's lead before a label's words.
const CONSOLE_LEAD: &str = "// ";

impl Start {
    /// `label` in `bounds`; outlined in edit mode.
    pub(in crate::ui::start) fn draw_label(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        label: &StartLabel,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let console = self.style == BarStyle::Console;
        let shown = self.styled(&label.text);
        let lead = match console && !shown.is_empty() {
            true => context.measure_text(CONSOLE_LEAD, TextStyle::Label).width,
            false => 0.0,
        };
        let measure = |text: &str| context.measure_text(text, TextStyle::Label).width;
        let layout = label_layout(&shown, label.align, (bounds.width(), bounds.height()), lead, &measure);
        for line in &layout.lines {
            let mut left = bounds.left + line.x;
            let top = bounds.top + line.y;
            let at = |left: f32, width: f32| LogicalRect {
                left,
                top,
                right: left + width + 1.0,
                bottom: top + LINE,
            };
            if line.prefix && lead > 0.0 {
                context.draw_text(CONSOLE_LEAD, TextStyle::Label, at(left, lead), palette.text_tertiary, TextAlignment::Leading)?;
                left += lead;
            }
            let width = if line.prefix { line.width - lead } else { line.width };
            context.draw_text(&line.text, TextStyle::Label, at(left, width), palette.text_secondary, TextAlignment::Leading)?;
        }
        let pixel = context.dpi_scale().device_pixel();
        for (left, width) in &layout.hairlines {
            let hairline = LogicalRect {
                left: bounds.left + left,
                top: bounds.top + layout.hairline_y,
                right: bounds.left + left + width,
                bottom: bounds.top + layout.hairline_y + pixel,
            };
            context.fill_rect(hairline, palette.stroke_subtle)?;
        }
        if self.arrange.editing {
            context.outline_shape(&self.label_box(bounds), palette.stroke_subtle)?;
        }
        Ok(())
    }

    /// A label's cell box, as edit mode outlines it and its focus rings it.
    pub(in crate::ui::start) fn label_box(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
        }
    }
}
