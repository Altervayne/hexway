//! Placing the expanded step's window: the small zone picker in its Place
//! row (the template's zones on each connected screen, and "Where the app
//! puts it") and the layout stage under the steps, the same screens larger,
//! with every step that places a window shown in its zone by its number. A
//! click on a zone in either places the expanded step there.

// -- Crate Imports --
use super::step_kind::step_kind;
use super::zones::{TEMPLATES, placed_screen, zone_rect};
use crate::config::{ScreenBox, StepEntries};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, button_width, desktop_layout, flow};
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::target::Target;

/// The picker's screens, and the stage's.
pub(in crate::ui) const PICKER_MAP: f32 = 68.0;
pub(in crate::ui) const STAGE_MAP: f32 = 208.0;
const GAP: f32 = 8.0;

/// The gap between template buttons, across and down.
const TEMPLATE_GAP: f32 = 6.0;

/// The template buttons' widths, in the template choices' order.
pub(in crate::ui) fn template_widths(measure: &dyn Fn(&str) -> f32, catalog: &Catalog) -> Vec<f32> {
    copy::TEMPLATE_CHOICES
        .iter()
        .map(|label| (measure(catalog.text(*label)) + 16.0).ceil())
        .collect()
}

/// The template buttons' height in `room`, wrapped.
fn templates_height(measure: &dyn Fn(&str) -> f32, catalog: &Catalog, room: f32) -> f32 {
    let lines = flow(&template_widths(measure, catalog), TEMPLATE_GAP, room)
        .len()
        .max(1) as f32;
    lines * SMALL_BUTTON_HEIGHT + (lines - 1.0) * TEMPLATE_GAP
}

/// The picker's height in `room`: its templates, its screens, its button.
pub(in crate::ui) fn picker_height(
    measure: &dyn Fn(&str) -> f32,
    catalog: &Catalog,
    room: f32,
) -> f32 {
    templates_height(measure, catalog, room) + GAP + PICKER_MAP + GAP + SMALL_BUTTON_HEIGHT
}

/// The stage's height in `room`: its templates and its screens.
pub(in crate::ui) fn stage_height(
    measure: &dyn Fn(&str) -> f32,
    catalog: &Catalog,
    room: f32,
) -> f32 {
    templates_height(measure, catalog, room) + GAP + STAGE_MAP
}

impl SettingsView {
    /// The connected screens' boxes, and which one is main.
    fn screen_boxes(&self) -> (Vec<ScreenBox>, usize) {
        let screens = &self.model.screens;
        let main = screens
            .iter()
            .position(|line| line.bar.is_main)
            .unwrap_or(0);
        (screens.iter().map(|line| line.bounds).collect(), main)
    }

    /// The zone picker of the expanded step in `bounds`.
    pub(in crate::ui) fn draw_zone_picker(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let top = self.draw_templates(context, palette, bounds)? + GAP;
        let map = LogicalRect {
            top,
            bottom: top + PICKER_MAP,
            ..bounds
        };
        self.draw_zone_map(context, palette, map, false)?;
        let label = self.catalog.text(copy::WHERE_THE_APP_PUTS_IT);
        let width = button_width(context, label, true);
        let button = LogicalRect {
            left: bounds.left,
            top: map.bottom + GAP,
            right: bounds.left + width,
            bottom: map.bottom + GAP + SMALL_BUTTON_HEIGHT,
        };
        let unplaced = self
            .model
            .editor
            .expanded_step()
            .is_some_and(|(_, step)| step.keys.value("zone").is_none());
        let kind = if unplaced {
            ButtonKind::Accent
        } else {
            ButtonKind::Plain
        };
        let row_button = RowButton {
            label,
            target: Target::Unplace,
            kind,
            disabled: false,
        };
        self.draw_row_button(context, palette, button, row_button)
    }

    /// The layout stage in `bounds`.
    pub(in crate::ui) fn draw_layout_stage(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let top = self.draw_templates(context, palette, bounds)? + GAP;
        let map = LogicalRect {
            top,
            bottom: top + STAGE_MAP,
            ..bounds
        };
        self.draw_zone_map(context, palette, map, true)
    }

    /// The template choices along `bounds`' top; returns their bottom.
    fn draw_templates(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<f32, RenderError> {
        let chosen = self.model.editor.view.stage_template;
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let widths = template_widths(&measure, self.catalog);
        let lines = flow(&widths, TEMPLATE_GAP, bounds.width());
        let mut bottom = bounds.top;
        for (line_index, line) in lines.into_iter().enumerate() {
            let top = bounds.top + line_index as f32 * (SMALL_BUTTON_HEIGHT + TEMPLATE_GAP);
            let mut left = bounds.left;
            for index in line {
                let label = self.catalog.text(copy::TEMPLATE_CHOICES[index]);
                let cell = LogicalRect {
                    left,
                    top,
                    right: left + widths[index],
                    bottom: top + SMALL_BUTTON_HEIGHT,
                };
                let kind = if index == chosen {
                    ButtonKind::Accent
                } else {
                    ButtonKind::Plain
                };
                let button = RowButton {
                    label,
                    target: Target::Template(index),
                    kind,
                    disabled: false,
                };
                self.draw_row_button(context, palette, cell, button)?;
                left = cell.right + TEMPLATE_GAP;
                bottom = cell.bottom;
            }
        }
        Ok(bottom)
    }

    /// The screens in `map`, each with the template's zones; on the stage,
    /// every placed step in its zone by number.
    fn draw_zone_map(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        map: LogicalRect,
        stage: bool,
    ) -> Result<(), RenderError> {
        let (boxes, main) = self.screen_boxes();
        let screens = desktop_layout(&boxes, map, 4.0);
        let template = TEMPLATES
            .get(self.model.editor.view.stage_template)
            .copied()
            .unwrap_or(TEMPLATES[0]);
        let expanded = self
            .model
            .editor
            .expanded_step()
            .map(|(_, step)| step.keys.clone());
        let steps: Vec<StepEntries> = self
            .model
            .editor
            .open_routine()
            .map(|routine| routine.steps.clone())
            .unwrap_or_default();
        let records = &self.model.editor.screen_records.clone();
        for (screen_index, screen) in screens.iter().enumerate() {
            context.fill_shape(&self.plate(*screen, 4.0), Fill::Solid(palette.surface_base))?;
            context.outline_shape(&self.plate(*screen, 4.0), palette.stroke_strong)?;
            for (zone_index, zone) in template.iter().enumerate() {
                let Some(area) = zone_rect(zone, *screen) else {
                    continue;
                };
                let inset = LogicalRect {
                    left: area.left + 2.0,
                    top: area.top + 2.0,
                    right: area.right - 2.0,
                    bottom: area.bottom - 2.0,
                };
                let target = Target::Zone(screen_index, zone_index);
                let chosen = expanded.as_ref().is_some_and(|keys| {
                    keys.value("zone")
                        .is_some_and(|held| held.eq_ignore_ascii_case(zone))
                        && placed_screen(&boxes, records, main, keys.value("screen"))
                            == Some(screen_index)
                });
                let fill = if chosen {
                    palette.accent_wash_strong
                } else if self.hover == Some(target) {
                    palette.plate_pressed
                } else {
                    palette.plate_hover
                };
                context.fill_shape(&self.plate(inset, 2.0), Fill::Solid(fill))?;
                if chosen {
                    context.outline_shape(&self.plate(inset, 2.0), palette.accent)?;
                }
                self.hits.push((inset, target));
            }
            if stage {
                self.draw_placed_steps(
                    context,
                    palette,
                    (&boxes, main),
                    (screen_index, *screen),
                    &steps,
                )?;
            }
        }
        Ok(())
    }

    /// Each step that places its window on the screen at `screen_index`, by
    /// number in its zone.
    fn draw_placed_steps(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (boxes, main): (&[ScreenBox], usize),
        (screen_index, screen): (usize, LogicalRect),
        steps: &[StepEntries],
    ) -> Result<(), RenderError> {
        for (number, step) in steps.iter().enumerate() {
            let keys = &step.keys;
            if !step.readable || !step_kind(keys).opens_window(keys) {
                continue;
            }
            let Some(zone) = keys.value("zone") else {
                continue;
            };
            let records = &self.model.editor.screen_records;
            if placed_screen(boxes, records, main, keys.value("screen")) != Some(screen_index) {
                continue;
            }
            let Some(area) = zone_rect(zone, screen) else {
                continue;
            };
            let badge = LogicalRect {
                left: area.left + 6.0,
                top: area.top + 6.0,
                right: area.left + 30.0,
                bottom: area.top + 24.0,
            };
            context.fill_shape(
                &self.plate(badge, 4.0),
                Fill::Solid(palette.surface_control),
            )?;
            context.outline_shape(&self.plate(badge, 4.0), palette.stroke_strong)?;
            context.draw_text(
                &format!("{:02}", number + 1),
                TextStyle::Label,
                badge,
                palette.text_primary,
                TextAlignment::Center,
            )?;
        }
        Ok(())
    }
}
