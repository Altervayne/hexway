//! The page indicator in the page bar's centre: tabs when any page has a name,
//! otherwise dots (premium) or hexagon markers with "01 / 03" (console). It
//! marks position, not feedback, so it is never orange. One page shows none.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::start::start_copy::PAGE_NUMBER;
use crate::ui::start::{Start, Target};

const TAB_HEIGHT: f32 = 28.0;
const TAB_PADDING: f32 = 12.0;
const GAP: f32 = 2.0;
const DOT_CELL: f32 = 14.0;
const CURRENT_CELL: f32 = 24.0;
const MARKER_CELL: f32 = 14.0;

impl Start {
    pub(super) fn draw_page_indicator(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        footer: LogicalRect,
    ) -> Result<(), RenderError> {
        let count = self.layout.pages.len();
        if count < 2 {
            return Ok(());
        }
        let middle = (footer.top + footer.bottom) / 2.0;
        let named = self.layout.pages.iter().any(|page| page.name.is_some());
        if named {
            let labels: Vec<String> = self
                .layout
                .pages
                .iter()
                .enumerate()
                .map(|(index, page)| {
                    self.styled(&page.name.clone().unwrap_or_else(|| {
                        self.catalog.fill(PAGE_NUMBER, [&(index + 1).to_string()])
                    }))
                })
                .collect();
            let widths: Vec<f32> = labels
                .iter()
                .map(|label| {
                    (context.measure_text(label, TextStyle::Caption).width + TAB_PADDING * 2.0)
                        .ceil()
                })
                .collect();
            let total: f32 = widths.iter().sum::<f32>() + GAP * (count - 1) as f32;
            let mut left = ((footer.left + footer.right - total) / 2.0).round();
            for (index, (label, width)) in labels.iter().zip(widths).enumerate() {
                let bounds = LogicalRect {
                    left,
                    top: middle - TAB_HEIGHT / 2.0,
                    right: left + width,
                    bottom: middle + TAB_HEIGHT / 2.0,
                };
                let current = index == self.page;
                let target = Target::PageDot(index);
                let rest = current.then_some(palette.plate_hover);
                self.control_plate(context, palette, target, bounds, rest, false)?;
                let color = if current {
                    palette.text_primary
                } else {
                    self.plate_palette(palette, self.pressed == Some(target)).text_secondary
                };
                context.draw_text(
                    label,
                    TextStyle::Caption,
                    bounds,
                    color,
                    TextAlignment::Center,
                )?;
                self.hits.push((bounds, target));
                left += width + GAP;
            }
            return Ok(());
        }
        let console = self.style == BarStyle::Console;
        let cell_width = |index: usize| match (console, index == self.page) {
            (true, _) => MARKER_CELL,
            (false, true) => CURRENT_CELL,
            (false, false) => DOT_CELL,
        };
        let total: f32 = (0..count).map(cell_width).sum::<f32>() + GAP * (count - 1) as f32;
        let counter = format!("{:02} / {:02}", self.page + 1, count);
        let counter_width = if console {
            context.measure_text(&counter, TextStyle::Label).width + 8.0
        } else {
            0.0
        };
        let mut left = ((footer.left + footer.right - total - counter_width) / 2.0).round();
        for index in 0..count {
            let width = cell_width(index);
            let cell = LogicalRect {
                left,
                top: middle - 12.0,
                right: left + width,
                bottom: middle + 12.0,
            };
            let current = index == self.page;
            let center = (cell.left + cell.right) / 2.0;
            if console {
                let marker = Shape::Hexagon {
                    bounds: LogicalRect {
                        left: center - 4.0,
                        top: middle - 3.5,
                        right: center + 4.0,
                        bottom: middle + 3.5,
                    },
                    point_depth: 2.0,
                    axis: ShapeAxis::Horizontal,
                };
                if current {
                    context.fill_shape(&marker, Fill::Solid(palette.text_primary))?;
                } else {
                    context.outline_shape(&marker, palette.stroke_strong)?;
                }
            } else {
                let half = if current { 8.0 } else { 3.0 };
                let dot = Shape::RoundedRect {
                    bounds: LogicalRect {
                        left: center - half,
                        top: middle - 3.0,
                        right: center + half,
                        bottom: middle + 3.0,
                    },
                    radius: 3.0,
                };
                let color = if current {
                    palette.text_primary
                } else {
                    palette.text_tertiary
                };
                context.fill_shape(&dot, Fill::Solid(color))?;
            }
            self.hits.push((cell, Target::PageDot(index)));
            left += width + GAP;
        }
        if console {
            let bounds = LogicalRect {
                left: left + 6.0,
                top: footer.top,
                right: left + 6.0 + counter_width,
                bottom: footer.bottom,
            };
            context.draw_text(
                &counter,
                TextStyle::Label,
                bounds,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }
}
