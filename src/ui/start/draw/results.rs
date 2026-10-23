//! Results, in the frame Home leaves: the answer card, the section headers
//! with their corridor hairlines, the rows with the matched run in bold, the
//! selection (a washed plate with the accent rail, or the console's pointed
//! plate), an inline confirm under a row that asks first, the empty state, and
//! the footer of key hints. The selection follows the keys exactly; it never
//! glides.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::draw_keycap;
use crate::ui::copy::KEY_ENTER;
use crate::ui::start::catalog::{CONFIRM_ROW_HEIGHT, Entry, ResultLine};
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::geometry::{RESULTS_PADDING, SIDE_INSET, StartGeometry};
use crate::ui::start::start_copy::ENTER_TO_COPY;
use crate::ui::start::{Start, Target};

const ROW_INSET: f32 = 8.0;

impl Start {
    pub(super) fn draw_results(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let viewport = LogicalRect {
            top: geometry.results.top + 1.0,
            ..geometry.results
        };
        self.scroll = self.scroll.clamp(0.0, self.maximum_scroll());
        if self.lines.is_empty() {
            self.draw_no_matches(context, palette, viewport)?;
        }
        let lines = self.lines.clone();
        let mut top = viewport.top + RESULTS_PADDING - self.scroll;
        let mut hits = Vec::new();
        context.with_clip(viewport, |context| {
            for (index, line) in lines.iter().enumerate() {
                let confirming = matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Row(index));
                let height = if confirming { CONFIRM_ROW_HEIGHT } else { line.height() };
                let bounds = LogicalRect { left: geometry.column.left, top, right: geometry.column.right, bottom: top + height };
                top += height;
                if bounds.bottom <= viewport.top || bounds.top >= viewport.bottom {
                    continue;
                }
                let selected = self.selected == Some(index);
                match line {
                    ResultLine::Header(label) => self.draw_section_header(context, palette, self.text(*label), bounds)?,
                    ResultLine::Answer(answer) => {
                        let card = LogicalRect { left: bounds.left + ROW_INSET, right: bounds.right - ROW_INSET, bottom: bounds.top + 72.0, ..bounds };
                        let shape = self.plate_shape(card, 8.0);
                        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
                        if selected {
                            context.outline_shape(&shape, palette.accent)?;
                        }
                        let echo = LogicalRect { left: card.left + 16.0, top: card.top + 10.0, right: card.right - 16.0, bottom: card.top + 26.0 };
                        context.draw_text(&answer.echo, TextStyle::Caption, echo, palette.text_secondary, TextAlignment::Leading)?;
                        let mut value_left = card.left + 16.0;
                        if let Some((red, green, blue)) = answer.swatch {
                            let swatch = LogicalRect { left: value_left, top: card.top + 36.0, right: value_left + 24.0, bottom: card.top + 60.0 };
                            let swatch_shape = Shape::RoundedRect { bounds: swatch, radius: 6.0 };
                            context.fill_shape(&swatch_shape, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
                            context.outline_shape(&swatch_shape, palette.stroke_strong)?;
                            value_left += 32.0;
                        }
                        let keycap = draw_keycap(context, palette, self.style, self.text(KEY_ENTER), card.right - 16.0, card.top + 48.0, true)?;
                        let (hint_text, hint_right) = (self.text(ENTER_TO_COPY), keycap.left - 8.0);
                        let hint_left = (hint_right - context.measure_text(hint_text, TextStyle::Label).width.ceil()).min(card.right - 160.0);
                        context.draw_text(hint_text, TextStyle::Label, LogicalRect { left: hint_left, top: card.top + 40.0, right: hint_right, bottom: card.top + 56.0 }, palette.text_tertiary, TextAlignment::Trailing)?;
                        context.draw_text(&answer.value, TextStyle::Answer, LogicalRect { left: value_left, top: card.top + 30.0, right: (card.right - 140.0).min(hint_left - 8.0), bottom: card.top + 66.0 }, palette.text_primary, TextAlignment::Leading)?;
                        hits.push((card, Target::Row(index)));
                    }
                    ResultLine::Entry(entry) => {
                        let row = LogicalRect { bottom: bounds.top + 44.0, ..bounds };
                        self.draw_row(context, palette, entry, row, selected, Target::Row(index))?;
                        hits.push((row, Target::Row(index)));
                        if confirming {
                            self.draw_confirm(context, palette, row, &mut hits)?;
                        }
                    }
                }
            }
            Ok(())
        })?;
        for (bounds, target) in hits {
            let visible = LogicalRect {
                top: bounds.top.max(viewport.top),
                bottom: bounds.bottom.min(viewport.bottom),
                ..bounds
            };
            self.hits.push((visible, target));
        }
        self.draw_results_footer(context, palette, geometry)
    }

    /// The plate shape of a row or card in this style.
    pub(super) fn plate_shape(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: radius / 2.0,
            },
        }
    }

    fn draw_section_header(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        label: &str,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let mut left = bounds.left + SIDE_INSET;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        if self.style == BarStyle::Console {
            let bullet = Shape::Hexagon {
                bounds: LogicalRect {
                    left,
                    top: middle - 3.5,
                    right: left + 8.0,
                    bottom: middle + 3.5,
                },
                point_depth: 2.0,
                axis: ShapeAxis::Horizontal,
            };
            context.outline_shape(&bullet, palette.text_secondary)?;
            left += 14.0;
        }
        let text = self.styled(label);
        let width = context.measure_text(&text, TextStyle::Label).width;
        let label_bounds = LogicalRect {
            left,
            right: left + width + 1.0,
            ..bounds
        };
        context.draw_text(
            &text,
            TextStyle::Label,
            label_bounds,
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let pixel = context.dpi_scale().device_pixel();
        let hairline = LogicalRect {
            left: left + width + 8.0,
            top: middle,
            right: bounds.right - SIDE_INSET,
            bottom: middle + pixel,
        };
        context.fill_rect(hairline, palette.stroke_subtle)
    }

    fn draw_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        entry: &Entry,
        row: LogicalRect,
        selected: bool,
        target: Target,
    ) -> Result<(), RenderError> {
        let middle = (row.top + row.bottom) / 2.0;
        if selected {
            let wash = if self.pressed == Some(target) {
                palette.accent_wash_strong
            } else {
                palette.accent_wash
            };
            let plate = LogicalRect {
                left: row.left + ROW_INSET,
                right: row.right - ROW_INSET,
                ..row
            };
            match self.style {
                BarStyle::Premium => {
                    context.fill_shape(
                        &Shape::RoundedRect {
                            bounds: plate,
                            radius: 6.0,
                        },
                        Fill::Solid(wash),
                    )?;
                    let rail = LogicalRect {
                        left: row.left + 12.0,
                        top: middle - 8.0,
                        right: row.left + 15.0,
                        bottom: middle + 8.0,
                    };
                    context.fill_shape(
                        &Shape::RoundedRect {
                            bounds: rail,
                            radius: 1.5,
                        },
                        Fill::Solid(palette.accent),
                    )?;
                }
                BarStyle::Console => {
                    let pointed = Shape::LeadingPoint {
                        bounds: plate,
                        point_depth: 12.0,
                    };
                    context.fill_shape(&pointed, Fill::Solid(wash))?;
                    context.outline_shape(&pointed, palette.accent)?;
                }
            }
        }
        let icon = LogicalRect {
            left: row.left + 20.0,
            top: middle - 12.0,
            right: row.left + 44.0,
            bottom: middle + 12.0,
        };
        let image = entry.icon.as_ref();
        let alpha = if entry.off { 0.4 } else { 1.0 };
        self.draw_icon(context, palette, entry.glyph, icon, alpha, image)?;
        let edge = row.right - SIDE_INSET;
        let hint_left = if selected {
            let enter = self.text(KEY_ENTER);
            let cap = draw_keycap(context, palette, self.style, enter, edge, middle, true)?;
            cap.left
        } else {
            let hint_text = self.text(entry.hint);
            let width = context.measure_text(hint_text, TextStyle::Caption).width;
            let hint = LogicalRect {
                left: edge - width - 1.0,
                top: row.top,
                right: edge,
                bottom: row.bottom,
            };
            context.draw_text(
                hint_text,
                TextStyle::Caption,
                hint,
                palette.text_tertiary,
                TextAlignment::Trailing,
            )?;
            hint.left
        };
        let text_right = hint_left - 12.0;
        let title = LogicalRect {
            left: row.left + 56.0,
            top: row.top + 4.0,
            right: text_right,
            bottom: row.top + 24.0,
        };
        context.with_clip(title, |context| {
            draw_matched(context, palette, entry, title)
        })?;
        let subtitle = LogicalRect {
            top: row.top + 24.0,
            bottom: row.top + 40.0,
            ..title
        };
        context.draw_text(
            &entry.subtitle,
            TextStyle::Caption,
            subtitle,
            palette.text_secondary,
            TextAlignment::Leading,
        )
    }
}

/// The title with its matched run in bold.
fn draw_matched(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    entry: &Entry,
    bounds: LogicalRect,
) -> Result<(), RenderError> {
    let (start, end) = entry.matched;
    let parts = [
        (&entry.title[..start], TextStyle::Body),
        (&entry.title[start..end], TextStyle::BodyStrong),
        (&entry.title[end..], TextStyle::Body),
    ];
    let mut left = bounds.left;
    let ink = if entry.off { palette.text_disabled } else { palette.text_primary };
    for (text, style) in parts {
        if text.is_empty() {
            continue;
        }
        let width = context.measure_text(text, style).width;
        let part = LogicalRect { left, ..bounds };
        context.draw_text(text, style, part, ink, TextAlignment::Leading)?;
        left += width;
    }
    Ok(())
}
