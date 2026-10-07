//! Home's chrome: the band of quick actions, the page header with its corridor
//! hairline, and the footer (the person, the page indicator, settings and
//! power). Hover is a compositor veil; what these draw is rest, pressed, held
//! and focus.

// -- Crate Imports --
use super::panel_shape::fill_panel_part;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_set;
use crate::ui::start::activation::BAND_ACTIONS;
use crate::ui::start::geometry::{
    CHIP_HEIGHT, CHIP_TOP, HEADER_HEIGHT, HEADER_TOP, SIDE_INSET, StartGeometry,
};
use crate::ui::start::{Start, Target};
use crate::ui::widget::QuickAction;

const CHIP_GAP: f32 = 8.0;
const BUTTON_SIZE: f32 = 32.0;

impl Start {
    pub(super) fn draw_band(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let mut left = SIDE_INSET;
        for (index, (label, action)) in BAND_ACTIONS.iter().enumerate() {
            let text = self.styled(label);
            let style = match self.style {
                BarStyle::Premium => TextStyle::Caption,
                BarStyle::Console => TextStyle::Label,
            };
            let label_width = context.measure_text(&text, style).width;
            let width = ((30.0 + label_width + 12.0) / 4.0).ceil() * 4.0;
            let bounds = LogicalRect {
                left,
                top: CHIP_TOP,
                right: left + width,
                bottom: CHIP_TOP + CHIP_HEIGHT,
            };
            if bounds.right > self.size.width - SIDE_INSET {
                break;
            }
            let target = Target::Chip(index);
            self.control_plate(
                context,
                palette,
                target,
                bounds,
                Some(palette.plate_rest),
                false,
            )?;
            let glyph_box = LogicalRect {
                left: left + 8.0,
                top: CHIP_TOP + 8.0,
                right: left + 24.0,
                bottom: CHIP_TOP + 24.0,
            };
            context.stroke_glyph(
                action_glyph(*action),
                glyph_box,
                palette.text_secondary,
                self.finish(),
            )?;
            let text_bounds = LogicalRect {
                left: left + 30.0,
                ..bounds
            };
            context.draw_text(
                &text,
                style,
                text_bounds,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            self.hits.push((bounds, target));
            left = bounds.right + CHIP_GAP;
        }
        Ok(())
    }

    pub(super) fn draw_header(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let page = self.layout.pages.get(self.page);
        let name = page.and_then(|page| page.name.clone());
        let label = match (self.style, &name) {
            (BarStyle::Premium, Some(name)) => name.clone(),
            (BarStyle::Premium, None) => format!("Page {}", self.page + 1),
            (BarStyle::Console, Some(name)) => {
                format!("PAGE {:02} // {}", self.page + 1, name.to_uppercase())
            }
            (BarStyle::Console, None) => format!("PAGE {:02}", self.page + 1),
        };
        let row = LogicalRect {
            left: SIDE_INSET,
            top: HEADER_TOP,
            right: geometry.panel.right - SIDE_INSET,
            bottom: HEADER_TOP + HEADER_HEIGHT,
        };
        let label_width = context.measure_text(&label, TextStyle::Label).width;
        context.draw_text(
            &label,
            TextStyle::Label,
            row,
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let mut hairline_end = row.right;
        if self.style == BarStyle::Console {
            let count = page.map_or(0, |page| page.items.len()).to_string();
            let count_width = context.measure_text(&count, TextStyle::Label).width;
            context.draw_text(
                &count,
                TextStyle::Label,
                row,
                palette.text_tertiary,
                TextAlignment::Trailing,
            )?;
            hairline_end -= count_width + 8.0;
        }
        let middle = HEADER_TOP + HEADER_HEIGHT / 2.0;
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                left: row.left + label_width + 8.0,
                top: middle,
                right: hairline_end,
                bottom: middle + pixel,
            },
            palette.stroke_subtle,
        )
    }

    pub(super) fn draw_footer(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let footer = geometry.footer;
        fill_panel_part(
            context,
            self.style,
            self.flush_edge,
            geometry.panel,
            footer,
            palette.surface_base,
        )?;
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                bottom: footer.top + pixel,
                ..footer
            },
            palette.stroke_subtle,
        )?;
        let middle = (footer.top + footer.bottom) / 2.0;

        // The person.
        let avatar = LogicalRect {
            left: SIDE_INSET,
            top: middle - 14.0,
            right: SIDE_INSET + 28.0,
            bottom: middle + 14.0,
        };
        match self.style {
            BarStyle::Premium => context.fill_shape(
                &Shape::RoundedRect {
                    bounds: avatar,
                    radius: 14.0,
                },
                Fill::Solid(palette.surface_control),
            )?,
            BarStyle::Console => {
                let hexagon = Shape::Hexagon {
                    bounds: LogicalRect {
                        top: middle - 12.0,
                        bottom: middle + 12.0,
                        ..avatar
                    },
                    point_depth: 7.0,
                    axis: ShapeAxis::Horizontal,
                };
                context.fill_shape(&hexagon, Fill::Solid(palette.surface_control))?;
                context.outline_shape(&hexagon, palette.stroke_strong)?;
            }
        }
        let glyph_box = LogicalRect {
            left: avatar.left + 6.0,
            top: middle - 8.0,
            right: avatar.left + 22.0,
            bottom: middle + 8.0,
        };
        context.stroke_glyph(
            &glyph_set::PERSON,
            glyph_box,
            palette.text_secondary,
            self.finish(),
        )?;
        let (name, name_style) = match self.style {
            BarStyle::Premium => (self.user_name.clone(), TextStyle::Body),
            BarStyle::Console => (self.user_name.to_uppercase(), TextStyle::Label),
        };
        let name_bounds = LogicalRect {
            left: 52.0,
            top: footer.top,
            right: footer.right / 2.0 - 60.0,
            bottom: footer.bottom,
        };
        context.draw_text(
            &name,
            name_style,
            name_bounds,
            palette.text_primary,
            TextAlignment::Leading,
        )?;

        self.draw_page_indicator(context, palette, footer)?;

        // Settings and power.
        let power = LogicalRect {
            left: footer.right - SIDE_INSET - BUTTON_SIZE,
            top: middle - BUTTON_SIZE / 2.0,
            right: footer.right - SIDE_INSET,
            bottom: middle + BUTTON_SIZE / 2.0,
        };
        let gear = LogicalRect {
            left: power.left - 8.0 - BUTTON_SIZE,
            right: power.left - 8.0,
            ..power
        };
        let settings_glyph = match self.style {
            BarStyle::Premium => &glyph_set::SETTINGS,
            BarStyle::Console => &glyph_set::SETTINGS_CONSOLE,
        };
        for (bounds, target, glyph, held) in [
            (gear, Target::Gear, settings_glyph, false),
            (
                power,
                Target::Power,
                &glyph_set::POWER,
                self.power_menu_open,
            ),
        ] {
            self.control_plate(context, palette, target, bounds, None, held)?;
            let glyph_box = LogicalRect {
                left: bounds.left + 6.0,
                top: bounds.top + 6.0,
                right: bounds.right - 6.0,
                bottom: bounds.bottom - 6.0,
            };
            context.stroke_glyph(glyph, glyph_box, palette.text_secondary, self.finish())?;
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}

/// The glyph a band chip shows.
fn action_glyph(action: QuickAction) -> &'static crate::render::Glyph {
    match action {
        QuickAction::Lock => &glyph_set::LOCK,
        QuickAction::ShowDesktop => &glyph_set::DESKTOP,
        QuickAction::Snip => &glyph_set::SNIP,
        _ => &glyph_set::SETTINGS,
    }
}
