//! All apps, drawn into the grid column in place of the page:
//! only the lines in view, each letter's header with its corridor hairline,
//! each app's row with its icon, its name, a "New" chip until its first
//! launch and a pin when it is on Start. The selected row takes the results'
//! plate and rail. Until the first enumeration lands the list says it is
//! loading. The letter grid sits over the list while open.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::copy::upper_letter;
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::all_apps::AppLine;
use crate::ui::start::app_faces::{shown_face, shown_module_logo};
use crate::ui::start::apps::pinned_place;
use crate::ui::start::icons::IconOf;
use crate::ui::start::start_copy::{LOADING_APPS, NEW_APP};
use crate::ui::start::tiles::TileGlyph;
use crate::ui::start::{Start, Target};

impl Start {
    pub(super) fn draw_all_apps(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let viewport = self.all_apps_viewport();
        if !self.apps.known {
            let line = LogicalRect {
                top: viewport.top + 40.0,
                bottom: viewport.top + 60.0,
                ..viewport
            };
            return context.draw_text(
                self.text(LOADING_APPS),
                TextStyle::Body,
                line,
                palette.text_secondary,
                TextAlignment::Center,
            );
        }
        let places = self.app_line_places();
        let selected = self.arrange.all_apps.and_then(|view| view.selected);
        context.with_clip(viewport, |context| {
            for (line, bounds) in &places {
                match line {
                    AppLine::Header(letter) => {
                        self.draw_app_header(context, palette, *letter, *bounds)?
                    }
                    AppLine::App(index) => self.draw_app_row(
                        context,
                        palette,
                        *index,
                        *bounds,
                        selected == Some(*index),
                    )?,
                }
            }
            Ok(())
        })?;
        for (line, bounds) in places {
            if let AppLine::App(index) = line {
                let visible = LogicalRect {
                    top: bounds.top.max(viewport.top),
                    bottom: bounds.bottom.min(viewport.bottom),
                    ..bounds
                };
                self.hits.push((visible, Target::AppRow(index)));
            } else if let AppLine::Header(_) = line {
                self.hits.push((bounds, Target::LettersButton));
            }
        }
        if self.arrange.all_apps.is_some_and(|view| view.letters) {
            self.draw_letter_grid(context, palette)?;
        }
        Ok(())
    }

    fn draw_app_header(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        letter: char,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let text_box = LogicalRect {
            left: bounds.left + 16.0,
            right: bounds.left + 48.0,
            ..bounds
        };
        context.draw_text(
            &letter.to_string(),
            TextStyle::Label,
            text_box,
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let pixel = context.dpi_scale().device_pixel();
        let hairline = LogicalRect {
            left: bounds.left + 36.0,
            top: middle,
            right: bounds.right - 16.0,
            bottom: middle + pixel,
        };
        context.fill_rect(hairline, palette.stroke_subtle)
    }

    fn draw_app_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        bounds: LogicalRect,
        selected: bool,
    ) -> Result<(), RenderError> {
        let Some(app) = self.apps.apps.get(index) else {
            return Ok(());
        };
        let palette = self.plate_palette(palette, selected);
        let middle = (bounds.top + bounds.bottom) / 2.0;
        if selected {
            let plate = LogicalRect {
                left: bounds.left + 8.0,
                right: bounds.right - 8.0,
                top: bounds.top + 2.0,
                bottom: bounds.bottom - 2.0,
            };
            let wash = if self.pressed == Some(Target::AppRow(index)) {
                palette.accent_wash_strong
            } else {
                palette.accent_wash
            };
            context.fill_shape(&self.plate_shape(plate, 6.0), Fill::Solid(wash))?;
            let rail = LogicalRect {
                left: plate.left + 4.0,
                top: middle - 8.0,
                right: plate.left + 7.0,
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
        let icon = LogicalRect {
            left: bounds.left + 16.0,
            top: middle - 12.0,
            right: bounds.left + 40.0,
            bottom: middle + 12.0,
        };
        let letter = app
            .name
            .chars()
            .find(|character| character.is_alphanumeric())
            .unwrap_or('?');
        let letter = upper_letter(letter);
        let of = IconOf::App(app.parsing_name.clone());
        let (of, glyph) = shown_face(&self.layout.app_icons, Some(of), TileGlyph::Letter(letter));
        let module = shown_module_logo(&self.layout.app_icons, app);
        self.draw_app_icon(context, palette, (glyph, module), (icon, 1.0), of.as_ref())?;
        let name_width = context.measure_text(&app.name, TextStyle::Body).width;
        let name_box = LogicalRect {
            left: bounds.left + 52.0,
            right: (bounds.left + 52.0 + name_width + 1.0).min(bounds.right - 120.0),
            ..bounds
        };
        context.draw_text(
            &app.name,
            TextStyle::Body,
            name_box,
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        let mut left = name_box.right + 12.0;
        if app.is_new {
            let label = self.styled(self.text(NEW_APP));
            let width = context.measure_text(&label, TextStyle::Label).width + 12.0;
            let chip = LogicalRect {
                left,
                top: middle - 8.0,
                right: left + width,
                bottom: middle + 8.0,
            };
            context.fill_shape(
                &Shape::RoundedRect {
                    bounds: chip,
                    radius: 4.0,
                },
                Fill::Solid(palette.surface_control),
            )?;
            context.draw_text(
                &label,
                TextStyle::Label,
                chip,
                self.plate_palette(palette, true).text_secondary,
                TextAlignment::Center,
            )?;
            left = chip.right + 12.0;
        }
        if pinned_place(&self.layout, &app.parsing_name).is_some() {
            let pin = LogicalRect {
                left,
                top: middle - 6.0,
                right: left + 12.0,
                bottom: middle + 6.0,
            };
            context.stroke_glyph(&glyph_edit::PIN, pin, palette.text_tertiary, self.finish())?;
        }
        Ok(())
    }

    fn draw_letter_grid(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let palette = &self.solid_palette(palette).to_owned();
        let (plate, cells) = self.letter_grid();
        let shape = self.plate_shape(plate, 8.0);
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 12.0 },
                blur: 32.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_subtle)?;
        self.hits.push((plate, Target::Plate));
        for (letter, cell) in cells {
            let present = self.has_letter(letter);
            if present {
                self.control_plate(
                    context,
                    palette,
                    Target::Letter(letter),
                    cell,
                    Some(palette.surface_control),
                    false,
                )?;
                self.hits.push((cell, Target::Letter(letter)));
            }
            let color = if present {
                palette.text_primary
            } else {
                palette.text_disabled
            };
            context.draw_text(
                &letter.to_string(),
                TextStyle::BodyStrong,
                cell,
                color,
                TextAlignment::Center,
            )?;
        }
        Ok(())
    }
}
