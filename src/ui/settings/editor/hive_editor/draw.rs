//! The hive editor's controls, drawn: a hive's Edit (or Close) in the list,
//! the open hive's name field, its colours as hexagons (the chosen one
//! ringed), a member's Make lead and Remove, and the arrangement on the
//! screen map: the connected screens in true proportion, each member in its
//! zone with its title where it fits, the lead outlined.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use super::super::super::layout::RowLayout;
use super::super::super::model::SettingsModel;
use super::super::super::row_controls::RowButton;
use super::super::super::rows::RowId;
use super::super::super::target::Target;
use super::open_hive;
use crate::render::theme::{OBJECT_COLOURS, Palette, object_colour};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{
    BUTTON_HEIGHT, ButtonKind, FIELD_HEIGHT, FieldLook, button_width, desktop_layout,
    draw_text_field,
};

/// The name field's width.
pub(super) const NAME_WIDTH: f32 = 240.0;
/// The arrangement map's height.
pub(super) const MAP_HEIGHT: f32 = 208.0;
/// A colour swatch and the gap between two.
const SWATCH_WIDTH: f32 = 28.0;
const SWATCH_HEIGHT: f32 = 24.0;
const SWATCH_GAP: f32 = 8.0;

/// The colours a hive can take: Hexway's by name, then the person's own.
pub(super) fn colour_choices(model: &SettingsModel) -> Vec<String> {
    OBJECT_COLOURS
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .chain(model.settings.look.object_colors.iter().map(|colour| colour.canonical_text()))
        .collect()
}

fn per_line(room: f32) -> usize {
    (((room + SWATCH_GAP) / (SWATCH_WIDTH + SWATCH_GAP)).floor() as usize).max(1)
}

/// The colour row's height in `room`.
pub(super) fn swatches_height(model: &SettingsModel, room: f32) -> f32 {
    let lines = colour_choices(model).len().div_ceil(per_line(room));
    lines as f32 * (SWATCH_HEIGHT + SWATCH_GAP) - SWATCH_GAP
}

impl SettingsView {
    /// Draw `row`'s control when it is one of the hive editor's; returns
    /// whether it was.
    pub(in crate::ui) fn draw_hive_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        match row.spec.id {
            RowId::HiveItem(index) => {
                let open = self.model.hives.get(index).map(|hive| hive.id.as_str())
                    == self.model.editor.view.hive.as_deref();
                let label = if open { copy::CLOSE_HIVE_BUTTON } else { copy::EDIT_HIVE_BUTTON };
                self.draw_hive_button(context, palette, (bounds.left, bounds.top), (label, Target::Button(row.spec.id), ButtonKind::Plain))?;
            }
            RowId::HiveName => self.draw_hive_name(context, palette, bounds)?,
            RowId::HiveColour => self.draw_hive_colours(context, palette, bounds)?,
            RowId::HiveMember(index) => {
                let lead = open_hive(&self.model)
                    .and_then(|hive| hive.members.get(index))
                    .is_some_and(|member| member.lead);
                // Take out keeps its place at the right on every row; the
                // lead has no Make it lead before it.
                let remove = button_width(context, self.catalog.text(copy::REMOVE_MEMBER_BUTTON), false);
                let make = button_width(context, self.catalog.text(copy::MAKE_LEAD_BUTTON), false);
                let remove_left = bounds.right - remove;
                if !lead {
                    let target = Target::Line(row.spec.id, 0);
                    let at = (remove_left - 8.0 - make, bounds.top);
                    self.draw_hive_button(context, palette, at, (copy::MAKE_LEAD_BUTTON, target, ButtonKind::Plain))?;
                }
                let target = Target::Line(row.spec.id, 1);
                let at = (remove_left, bounds.top);
                self.draw_hive_button(context, palette, at, (copy::REMOVE_MEMBER_BUTTON, target, ButtonKind::Critical))?;
            }
            RowId::HiveArrangement => self.draw_hive_map(context, palette, bounds)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A button at `at`, returning where the next one may start.
    fn draw_hive_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (left, top): (f32, f32),
        (label, target, kind): (crate::locale::TextKey, Target, ButtonKind),
    ) -> Result<f32, RenderError> {
        let label = self.catalog.text(label);
        let width = button_width(context, label, false);
        let top = top + (FIELD_HEIGHT - BUTTON_HEIGHT) / 2.0;
        let button = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + BUTTON_HEIGHT,
        };
        self.draw_row_button(
            context,
            palette,
            button,
            RowButton {
                label,
                target,
                kind,
                disabled: false,
            },
        )?;
        Ok(button.right + 8.0)
    }

    fn draw_hive_name(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let id = RowId::HiveName;
        let field = LogicalRect {
            right: (bounds.left + NAME_WIDTH).min(bounds.right),
            bottom: bounds.top + FIELD_HEIGHT,
            ..bounds
        };
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let name = open_hive(&self.model).map(|hive| hive.name.clone()).unwrap_or_default();
        let look = FieldLook {
            text: &name,
            placeholder: "",
            editing,
            refused: false,
            disabled: false,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, false)
    }

    fn draw_hive_colours(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let chosen = open_hive(&self.model).and_then(|hive| hive.colour.clone());
        let per_line = per_line(bounds.width());
        for (index, name) in colour_choices(&self.model).iter().enumerate() {
            let Some(fill) = object_colour(name) else {
                continue;
            };
            let left = bounds.left + (index % per_line) as f32 * (SWATCH_WIDTH + SWATCH_GAP);
            let top = bounds.top + (index / per_line) as f32 * (SWATCH_HEIGHT + SWATCH_GAP);
            let cell = LogicalRect {
                left,
                top,
                right: left + SWATCH_WIDTH,
                bottom: top + SWATCH_HEIGHT,
            };
            let hexagon = |cell: LogicalRect| Shape::Hexagon {
                bounds: cell,
                point_depth: 7.0,
                axis: ShapeAxis::Horizontal,
            };
            context.fill_shape(&hexagon(cell), Fill::Solid(fill))?;
            let target = Target::Line(RowId::HiveColour, index);
            let ringed = chosen.as_deref().is_some_and(|chosen| chosen.eq_ignore_ascii_case(name));
            if ringed || self.hover == Some(target) {
                let ring = LogicalRect {
                    left: cell.left - 2.0,
                    top: cell.top - 2.0,
                    right: cell.right + 2.0,
                    bottom: cell.bottom + 2.0,
                };
                let colour = if ringed { palette.accent } else { palette.stroke_strong };
                context.stroke_shape(&hexagon(ring), 2.0, colour)?;
            }
            self.hits.push((cell, target));
        }
        Ok(())
    }

    fn draw_hive_map(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let boxes: Vec<_> = self.model.screens.iter().map(|screen| screen.bounds).collect();
        let screens = desktop_layout(&boxes, bounds, 4.0);
        for screen in &screens {
            context.fill_shape(&self.plate(*screen, 4.0), Fill::Solid(palette.surface_base))?;
            context.outline_shape(&self.plate(*screen, 4.0), palette.stroke_strong)?;
        }
        let Some(hive) = open_hive(&self.model).cloned() else {
            return Ok(());
        };
        for zone in &hive.zones {
            let Some(screen) = self
                .model
                .screens
                .iter()
                .position(|line| line.device_name.eq_ignore_ascii_case(&zone.screen))
                .and_then(|index| screens.get(index))
            else {
                continue;
            };
            let [left, top, width, height] = zone.rect;
            let area = LogicalRect {
                left: (screen.left + screen.width() * left + 1.0).round(),
                top: (screen.top + screen.height() * top + 1.0).round(),
                right: (screen.left + screen.width() * (left + width) - 1.0).round(),
                bottom: (screen.top + screen.height() * (top + height) - 1.0).round(),
            };
            let Some(member) = hive.members.get(zone.member) else {
                continue;
            };
            let plate = self.plate(area, 4.0);
            let fill = if member.open {
                palette.plate_hover
            } else {
                palette.surface_control.with_alpha(0.5)
            };
            context.fill_shape(&plate, Fill::Solid(fill))?;
            if member.lead {
                context.outline_shape(&plate, palette.text_primary)?;
            }
            if area.width() >= 48.0 && area.height() >= 24.0 {
                let ink = if member.open {
                    palette.text_primary
                } else {
                    palette.text_tertiary
                };
                let words = LogicalRect {
                    left: area.left + 6.0,
                    right: area.right - 6.0,
                    ..area
                };
                context.draw_text(&member.title, TextStyle::Caption, words, ink, TextAlignment::Center)?;
            }
        }
        Ok(())
    }
}
